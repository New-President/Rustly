//! Bounded tile previews and backgrounds. Decode/resize run on the worker.
use crate::UiError;
use slint::{Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// A small picture. Its copies, and the images the window shows, share the same pixels.
#[derive(Debug, Clone)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pixels: Pixels,
}

#[derive(Debug, Clone)]
enum Pixels {
    /// Without transparency nothing is blended when it is drawn, and it needs less memory.
    Opaque(SharedPixelBuffer<Rgb8Pixel>),
    Transparent(SharedPixelBuffer<Rgba8Pixel>),
}

impl Thumbnail {
    pub fn new(picture: image::DynamicImage) -> Self {
        let (width, height) = (picture.width(), picture.height());
        let opaque = !picture.color().has_alpha()
            || picture
                .as_rgba8()
                .is_some_and(|picture| picture.pixels().all(|pixel| pixel[3] == 255));
        let pixels = if opaque {
            let rgb = picture.into_rgb8();
            Pixels::Opaque(SharedPixelBuffer::clone_from_slice(&rgb, width, height))
        } else {
            let rgba = picture.into_rgba8();
            Pixels::Transparent(SharedPixelBuffer::clone_from_slice(&rgba, width, height))
        };
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn to_rgba(&self) -> image::RgbaImage {
        let bytes = match &self.pixels {
            Pixels::Opaque(pixels) => pixels
                .as_slice()
                .iter()
                .flat_map(|pixel| [pixel.r, pixel.g, pixel.b, 255])
                .collect(),
            Pixels::Transparent(pixels) => pixels.as_bytes().to_vec(),
        };
        image::RgbaImage::from_raw(self.width, self.height, bytes)
            .expect("the pixels fill the picture")
    }

    pub fn image(&self) -> slint::Image {
        match &self.pixels {
            Pixels::Opaque(pixels) => slint::Image::from_rgb8(pixels.clone()),
            Pixels::Transparent(pixels) => slint::Image::from_rgba8(pixels.clone()),
        }
    }

    fn bytes(&self) -> &[u8] {
        match &self.pixels {
            Pixels::Opaque(pixels) => pixels.as_bytes(),
            Pixels::Transparent(pixels) => pixels.as_bytes(),
        }
    }

    /// Whether both are copies of one picture, not only alike.
    pub fn is_same(&self, other: &Self) -> bool {
        std::ptr::eq(self.bytes(), other.bytes())
    }
}
struct Entry {
    modified: Option<SystemTime>,
    length: u64,
    accessed: u64,
    thumbnail: Thumbnail,
}

const DISK_MAGIC: &[u8; 4] = b"LTH1";

fn disk_cache_key(path: &Path, modified: Option<SystemTime>, length: u64) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    };
    mix(path.to_string_lossy().as_bytes());
    mix(&length.to_le_bytes());
    if let Some(nanos) = modified
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
    {
        mix(&nanos.to_le_bytes());
    }
    hash
}

fn read_disk_thumbnail(dir: &Path, key: u64) -> Option<Thumbnail> {
    let bytes = std::fs::read(dir.join(format!("{key:016x}.lthumb"))).ok()?;
    if bytes.len() < 13 || &bytes[0..4] != DISK_MAGIC {
        return None;
    }
    let width = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    let height = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
    let opaque = bytes[12];
    let payload = &bytes[13..];
    let pixels_count = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?;
    match opaque {
        1 if payload.len() == pixels_count.checked_mul(3)? => Some(Thumbnail {
            width,
            height,
            pixels: Pixels::Opaque(SharedPixelBuffer::clone_from_slice(payload, width, height)),
        }),
        0 if payload.len() == pixels_count.checked_mul(4)? => Some(Thumbnail {
            width,
            height,
            pixels: Pixels::Transparent(SharedPixelBuffer::clone_from_slice(
                payload, width, height,
            )),
        }),
        _ => None,
    }
}

const DISK_MAX_FILES: usize = 256;
const DISK_MAX_BYTES: u64 = 64 * 1024 * 1024;

fn prune_disk_thumbnails(dir: &Path, max_files: usize, max_bytes: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("lthumb") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let len = meta.len();
        let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        total_bytes = total_bytes.saturating_add(len);
        files.push((modified, len, path));
    }
    if files.len() <= max_files && total_bytes <= max_bytes {
        return;
    }
    files.sort_by_key(|(modified, _, _)| *modified);
    let mut count = files.len();
    for (_, len, path) in files {
        if count <= max_files && total_bytes <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            count -= 1;
            total_bytes = total_bytes.saturating_sub(len);
        }
    }
}

fn write_disk_thumbnail(dir: &Path, key: u64, thumbnail: &Thumbnail) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let opaque = u8::from(matches!(thumbnail.pixels, Pixels::Opaque(_)));
    let payload = thumbnail.bytes();
    let mut buf = Vec::with_capacity(13 + payload.len());
    buf.extend_from_slice(DISK_MAGIC);
    buf.extend_from_slice(&thumbnail.width.to_le_bytes());
    buf.extend_from_slice(&thumbnail.height.to_le_bytes());
    buf.push(opaque);
    buf.extend_from_slice(payload);
    let final_path = dir.join(format!("{key:016x}.lthumb"));
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp_path = dir.join(format!("{key:016x}.{}.{seq}.tmp", std::process::id()));
    if std::fs::write(&tmp_path, &buf).is_ok() {
        if std::fs::rename(&tmp_path, &final_path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
        } else {
            prune_disk_thumbnails(dir, DISK_MAX_FILES, DISK_MAX_BYTES);
        }
    }
}

pub struct ThumbnailCache {
    entries: HashMap<PathBuf, Entry>,
    order: VecDeque<(PathBuf, u64)>,
    budget: usize,
    used: usize,
    clock: u64,
    disk_dir: Option<PathBuf>,
}
impl Default for ThumbnailCache {
    fn default() -> Self {
        Self::new(8 * 1024 * 1024)
    }
}
impl ThumbnailCache {
    pub fn new(budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            budget,
            used: 0,
            clock: 0,
            disk_dir: None,
        }
    }
    pub fn with_disk_cache(mut self, dir: PathBuf) -> Self {
        self.disk_dir = Some(dir);
        self
    }
    pub fn bytes_used(&self) -> usize {
        self.used
    }
    fn touch_order(&mut self, path: &Path, clock: u64) {
        self.order.push_back((path.to_path_buf(), clock));
        if self.order.len() > self.entries.len().saturating_mul(4) + 64 {
            let entries = &self.entries;
            self.order
                .retain(|(p, c)| entries.get(p).is_some_and(|e| e.accessed == *c));
        }
    }
    pub fn load(&mut self, path: &Path) -> Result<Thumbnail, UiError> {
        let metadata = std::fs::metadata(path).map_err(|e| UiError(e.to_string()))?;
        if !metadata.is_file() || metadata.len() > 16 * 1024 * 1024 {
            return Err(UiError(
                "Thumbnail must be a file smaller than 16 MiB".into(),
            ));
        }
        let modified = metadata.modified().ok();
        let length = metadata.len();
        self.clock += 1;
        let clock = self.clock;
        if let Some(entry) = self.entries.get_mut(path)
            && entry.modified == modified
            && entry.length == length
        {
            entry.accessed = clock;
            let thumbnail = entry.thumbnail.clone();
            self.touch_order(path, clock);
            return Ok(thumbnail);
        }
        if let Some(stale) = self.entries.remove(path) {
            self.used -= stale.thumbnail.bytes().len();
        }
        let disk_key = self
            .disk_dir
            .as_ref()
            .map(|_| disk_cache_key(path, modified, length));
        let thumbnail = if let (Some(dir), Some(key)) = (&self.disk_dir, disk_key)
            && let Some(cached) = read_disk_thumbnail(dir, key)
        {
            cached
        } else {
            let decoded = decode(path, 320, 180)?;
            if let (Some(dir), Some(key)) = (&self.disk_dir, disk_key) {
                write_disk_thumbnail(dir, key, &decoded);
            }
            decoded
        };
        while self.used + thumbnail.bytes().len() > self.budget && !self.entries.is_empty() {
            let Some((oldest, queued_clock)) = self.order.pop_front() else {
                break;
            };
            if self
                .entries
                .get(&oldest)
                .is_some_and(|entry| entry.accessed == queued_clock)
                && let Some(removed) = self.entries.remove(&oldest)
            {
                self.used -= removed.thumbnail.bytes().len();
            }
        }
        if thumbnail.bytes().len() <= self.budget {
            self.used += thumbnail.bytes().len();
            self.entries.insert(
                path.to_path_buf(),
                Entry {
                    modified,
                    length,
                    accessed: clock,
                    thumbnail: thumbnail.clone(),
                },
            );
            self.touch_order(path, clock);
        }
        Ok(thumbnail)
    }
}

fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    limits
}

#[derive(Default)]
pub(crate) struct BackdropCache {
    entry: Option<(PathBuf, Option<SystemTime>, u64, Thumbnail)>,
}

impl BackdropCache {
    pub(crate) fn load(&mut self, path: Option<PathBuf>) -> Result<Option<Thumbnail>, UiError> {
        let Some(path) = path else {
            self.entry = None;
            return Ok(None);
        };
        let metadata = path
            .metadata()
            .map_err(|error| UiError(error.to_string()))?;
        let modified = metadata.modified().ok();
        let length = metadata.len();
        if let Some((cached, time, size, picture)) = &self.entry
            && path == *cached
            && modified == *time
            && length == *size
        {
            return Ok(Some(picture.clone()));
        }
        let picture = backdrop(&path)?;
        self.entry = Some((path, modified, length, picture.clone()));
        Ok(Some(picture))
    }
}

/// The picture behind the window (THEME-15): blurred here, once, so that the page over it
/// needs no work per frame. A blurred picture needs few pixels, which keeps it small too.
pub fn backdrop(path: &Path) -> Result<Thumbnail, UiError> {
    let mut picture = decode(path, 640, 400)?.to_rgba();
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let pixels: &mut [u8] = &mut picture;
    let radius = (width.max(height) / 50).max(1);
    // Three box blurs look like a Gaussian one.
    for _ in 0..3 {
        box_blur(pixels, height, width, width, 1, radius);
        box_blur(pixels, width, 1, height, width, radius);
    }
    Ok(Thumbnail::new(picture.into()))
}

/// Average every pixel with `radius` neighbours on both sides, along `lines` lines of `length`
/// pixels. `next_line` and `step` are the distances between lines and between their pixels.
fn box_blur(
    pixels: &mut [u8],
    lines: usize,
    next_line: usize,
    length: usize,
    step: usize,
    radius: usize,
) {
    let pixels = pixels.as_chunks_mut::<4>().0;
    let count = (2 * radius + 1) as u32;
    let mut line = vec![[0u8; 4]; length];
    for first in (0..lines).map(|line| line * next_line) {
        for (index, pixel) in line.iter_mut().enumerate() {
            *pixel = pixels[first + index * step];
        }
        // The edge pixels continue outside the picture.
        let at = |index: isize| line[index.clamp(0, length as isize - 1) as usize];
        let reach = radius as isize;
        let mut sum = [0u32; 4];
        for index in -reach..=reach {
            for (sum, value) in sum.iter_mut().zip(at(index)) {
                *sum += u32::from(value);
            }
        }
        for index in 0..length {
            pixels[first + index * step] = sum.map(|sum| (sum / count) as u8);
            let index = index as isize;
            let (enters, leaves) = (at(index + reach + 1), at(index - reach));
            for ((sum, enters), leaves) in sum.iter_mut().zip(enters).zip(leaves) {
                *sum = *sum + u32::from(enters) - u32::from(leaves);
            }
        }
    }
}

/// Decode a still picture no larger than `width` x `height`, keeping its shape.
pub fn decode(path: &Path, width: u32, height: u32) -> Result<Thumbnail, UiError> {
    let (decoded, _) =
        lively_ml::read_picture(path, limits()).map_err(|error| UiError(error.to_string()))?;
    Ok(Thumbnail::new(decoded.thumbnail(
        decoded.width().min(width),
        decoded.height().min(height),
    )))
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub image: Thumbnail,
    pub delay: std::time::Duration,
}

/// One animated preview may hold at most this many decoded bytes.
pub const ANIMATION_BUDGET: usize = 16 * 1024 * 1024;

/// The frames of a preview clip, shrunk to tile size. A long clip is cut at the
/// memory budget and loops from there.
pub fn animation(path: &Path) -> Result<Vec<Frame>, UiError> {
    use image::{AnimationDecoder, ImageDecoder};
    let error = |e: &dyn std::fmt::Display| UiError(e.to_string());
    let file = std::fs::File::open(path).map_err(|e| error(&e))?;
    let mut decoder = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file))
        .map_err(|e| error(&e))?;
    decoder.set_limits(limits()).map_err(|e| error(&e))?;
    let mut frames = Vec::new();
    let mut used = 0;
    for frame in decoder.into_frames() {
        let frame = frame.map_err(|e| error(&e))?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let milliseconds = u64::from(numerator / denominator.max(1));
        let full = image::DynamicImage::ImageRgba8(frame.into_buffer());
        let image = Thumbnail::new(full.thumbnail(full.width().min(240), full.height().min(135)));
        used += image.bytes().len();
        if used > ANIMATION_BUDGET {
            break;
        }
        frames.push(Frame {
            // Like browsers, treat a missing or tiny delay as 100 ms.
            delay: std::time::Duration::from_millis(if milliseconds < 20 {
                100
            } else {
                milliseconds
            }),
            image,
        });
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_png(path: &Path, color: [u8; 3]) {
        let img = image::RgbImage::from_pixel(16, 16, image::Rgb(color));
        img.save(path).unwrap();
    }

    #[test]
    fn lru_evicts_least_recently_used_and_disk_cache_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let disk = dir.path().join("disk");
        let a = dir.path().join("a.png");
        let b = dir.path().join("b.png");
        let c = dir.path().join("c.png");
        write_png(&a, [255, 0, 0]);
        write_png(&b, [0, 255, 0]);
        write_png(&c, [0, 0, 255]);

        // 16x16 RGB8 = 768 bytes per entry; budget holds 2 entries.
        let mut cache = ThumbnailCache::new(1600).with_disk_cache(disk.clone());
        let first_a = cache.load(&a).unwrap();
        let _ = cache.load(&b).unwrap();
        // Touch `a` so `b` becomes least recently used.
        assert!(cache.load(&a).unwrap().is_same(&first_a));
        // Loading `c` evicts `b`, keeping `a`.
        let _ = cache.load(&c).unwrap();
        assert!(cache.entries.contains_key(&a));
        assert!(!cache.entries.contains_key(&b));
        assert!(cache.entries.contains_key(&c));

        // Fresh in-memory cache with the same disk cache directory loads from disk.
        let mut cold = ThumbnailCache::new(8 * 1024 * 1024).with_disk_cache(disk);
        let reloaded = cold.load(&a).unwrap();
        assert_eq!((reloaded.width, reloaded.height), (16, 16));
        assert_eq!(reloaded.bytes(), first_a.bytes());
    }

    #[test]
    fn disk_cache_prunes_oldest_entries_above_limits() {
        let dir = tempfile::tempdir().unwrap();
        let disk = dir.path().join("disk");
        std::fs::create_dir_all(&disk).unwrap();
        let thumb = Thumbnail::new(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            16,
            16,
            image::Rgb([10, 20, 30]),
        )));
        for key in 1u64..=5 {
            write_disk_thumbnail(&disk, key, &thumb);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        prune_disk_thumbnails(&disk, 2, u64::MAX);
        let remaining: Vec<_> = std::fs::read_dir(&disk)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("lthumb"))
            .collect();
        assert_eq!(remaining.len(), 2);
        // Byte limit prunes down further even when file count is within limit.
        prune_disk_thumbnails(&disk, 10, 800);
        let after_bytes: Vec<_> = std::fs::read_dir(&disk)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("lthumb"))
            .collect();
        assert_eq!(after_bytes.len(), 1);
    }
}
