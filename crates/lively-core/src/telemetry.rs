//! One machine-wide source of each kind, subscribed only for active wallpaper demand.
use lively_sysinfo::{
    CallbackSubscription, EventSource, HardwareSampler, HardwareUsage, Source, audio, now_playing,
};
use serde_json::{Value, json};
use std::sync::{Arc, RwLock};
use tokio::sync::{mpsc::UnboundedSender, watch};

/// Pre-formatted audio spectrum frame shared across all subscribed web wallpapers.
/// Delivered over a `watch` channel so stalled consumers automatically coalesce to the latest frame
/// without unbounded queueing or per-sample `serde_json::Value` heap allocations.
#[derive(Debug, Clone)]
pub struct AudioFrame {
    pub targets: Vec<String>,
    pub array_json: String,
}

/// Format 128 spectrum samples directly into a compact JSON array string (`[0.0,0.125,...]`)
/// via `serde_json`'s fast float serializer without allocating 128 `serde_json::Value` items.
pub fn format_audio_array(frame: &[f64; 128]) -> String {
    let mut clean = [0.0f64; 128];
    for (dst, &src) in clean.iter_mut().zip(frame.iter()) {
        if src.is_finite() {
            *dst = src;
        }
    }
    serde_json::to_string(clean.as_slice()).unwrap_or_else(|_| "[]".into())
}

#[derive(Default)]
struct Targets {
    hardware: Vec<String>,
    audio: Vec<String>,
    track: Vec<String>,
}
type HardwareSubscription = CallbackSubscription<Result<HardwareUsage, String>>;
type AudioSubscription = CallbackSubscription<Result<[f64; 128], String>>;
type TrackSubscription = CallbackSubscription<Result<Option<now_playing::NowPlaying>, String>>;
/// The chosen visualiser device; `None` is the default output.
fn audio_device(settings: &lively_models::SettingsModel) -> Option<String> {
    settings
        .visualizer_audio_device_id
        .clone()
        .filter(|id| !id.is_empty())
}
pub struct Telemetry {
    hardware: Source<HardwareUsage>,
    audio: EventSource<Result<[f64; 128], String>>,
    audio_device: Option<String>,
    track: EventSource<Result<Option<now_playing::NowPlaying>, String>>,
    hardware_subscription: Option<HardwareSubscription>,
    audio_subscription: Option<AudioSubscription>,
    track_subscription: Option<TrackSubscription>,
    /// Main-thread shadow of `targets` so unchanged main-loop ticks do zero heap allocations
    /// and zero `RwLock` acquisitions.
    cached: Targets,
    targets: Arc<RwLock<Targets>>,
    sender: UnboundedSender<Value>,
    audio_watch: Option<watch::Sender<Option<Arc<AudioFrame>>>>,
}
impl Telemetry {
    pub fn new(settings: &lively_models::SettingsModel, sender: UnboundedSender<Value>) -> Self {
        let audio_device = audio_device(settings);
        Self {
            hardware: HardwareSampler::source(),
            audio: audio::source(audio_device.clone()),
            audio_device,
            track: now_playing::source(),
            hardware_subscription: None,
            audio_subscription: None,
            track_subscription: None,
            cached: Targets::default(),
            targets: Arc::new(RwLock::new(Targets::default())),
            sender,
            audio_watch: None,
        }
    }
    /// Deliver audio spectrum frames over a bounded/latest-value `watch` channel instead of the
    /// unbounded command channel.
    #[must_use]
    pub fn with_audio_watch(mut self, sender: watch::Sender<Option<Arc<AudioFrame>>>) -> Self {
        self.audio_watch = Some(sender);
        self
    }
    /// AUD-06: capture from the chosen device as soon as the setting is saved. The next refresh
    /// subscribes again if a wallpaper listens.
    pub fn settings_changed(&mut self, settings: &lively_models::SettingsModel) {
        let device = audio_device(settings);
        if device != self.audio_device {
            self.audio_subscription = None;
            self.audio = audio::source(device.clone());
            self.audio_device = device;
        }
    }
    pub fn refresh(&mut self, wallpapers: &crate::wallpapers::Wallpapers) {
        self.refresh_many([wallpapers]);
    }
    pub fn refresh_many<'a>(
        &mut self,
        wallpapers: impl IntoIterator<Item = &'a crate::wallpapers::Wallpapers>,
    ) {
        // Runs on every message of the main loop: compare against the main-thread shadow copy
        // first so steady-state ticks allocate nothing and take no locks.
        let mut sources = [None; 8];
        let mut extra_sources = Vec::new();
        let mut count = 0usize;
        for w in wallpapers {
            if count < sources.len() {
                sources[count] = Some(w);
                count += 1;
            } else {
                extra_sources.push(w);
            }
        }
        let iter_running = || {
            sources[..count]
                .iter()
                .flatten()
                .copied()
                .chain(extra_sources.iter().copied())
                .flat_map(|w| &w.running)
        };

        let (mut hi, mut ai, mut ti) = (0usize, 0usize, 0usize);
        let mut unchanged = true;
        for (id, running) in iter_running() {
            if running.ready && !running.paused {
                if running.hardware {
                    if self.cached.hardware.get(hi).map(String::as_str) != Some(id.as_str()) {
                        unchanged = false;
                        break;
                    }
                    hi += 1;
                }
                if running.audio {
                    if self.cached.audio.get(ai).map(String::as_str) != Some(id.as_str()) {
                        unchanged = false;
                        break;
                    }
                    ai += 1;
                }
                if running.now_playing {
                    if self.cached.track.get(ti).map(String::as_str) != Some(id.as_str()) {
                        unchanged = false;
                        break;
                    }
                    ti += 1;
                }
            }
        }
        if unchanged
            && hi == self.cached.hardware.len()
            && ai == self.cached.audio.len()
            && ti == self.cached.track.len()
        {
            let demand = (
                !self.cached.hardware.is_empty(),
                !self.cached.audio.is_empty(),
                !self.cached.track.is_empty(),
            );
            if demand.0 == self.hardware_subscription.is_some()
                && demand.1 == self.audio_subscription.is_some()
                && demand.2 == self.track_subscription.is_some()
            {
                return;
            }
        } else {
            self.cached.hardware.clear();
            self.cached.audio.clear();
            self.cached.track.clear();
            for (id, running) in iter_running() {
                if running.ready && !running.paused {
                    if running.hardware {
                        self.cached.hardware.push(id.clone());
                    }
                    if running.audio {
                        self.cached.audio.push(id.clone());
                    }
                    if running.now_playing {
                        self.cached.track.push(id.clone());
                    }
                }
            }
            if let Ok(mut targets) = self.targets.write() {
                targets.hardware.clone_from(&self.cached.hardware);
                targets.audio.clone_from(&self.cached.audio);
                targets.track.clone_from(&self.cached.track);
            }
        }
        let demand = (
            !self.cached.hardware.is_empty(),
            !self.cached.audio.is_empty(),
            !self.cached.track.is_empty(),
        );
        if !demand.0 {
            self.hardware_subscription = None;
        } else if self.hardware_subscription.is_none() {
            let targets = self.targets.clone();
            let sender = self.sender.clone();
            self.hardware_subscription =
                Some(self.hardware.subscribe_with(move |event| match event {
                    Ok(info) => {
                        if let Ok(targets) = targets.read() {
                            for id in &targets.hardware {
                                let _ = sender.send(json!({"id":id,"msg":{"Type":10,"Info":info}}));
                            }
                        }
                    }
                    Err(error) => tracing::warn!("hardware source: {error}"),
                }));
        }
        if !demand.1 {
            self.audio_subscription = None;
        } else if self.audio_subscription.is_none() {
            let targets = self.targets.clone();
            let sender = self.sender.clone();
            let audio_watch = self.audio_watch.clone();
            self.audio_subscription = Some(self.audio.subscribe_with(move |event| match event {
                Ok(frame) => {
                    if let Ok(targets) = targets.read() {
                        if targets.audio.is_empty() {
                            return;
                        }
                        if let Some(watch) = &audio_watch {
                            let array_json = format_audio_array(frame);
                            let _ = watch.send_replace(Some(Arc::new(AudioFrame {
                                targets: targets.audio.clone(),
                                array_json,
                            })));
                        } else {
                            for id in &targets.audio {
                                let _ = sender.send(json!({"id":id,"audio":frame.as_slice()}));
                            }
                        }
                    }
                }
                Err(error) => tracing::warn!("audio source: {error}"),
            }));
        }
        if !demand.2 {
            self.track_subscription = None;
        } else if self.track_subscription.is_none() {
            let targets = self.targets.clone();
            let sender = self.sender.clone();
            self.track_subscription = Some(self.track.subscribe_with(move |event| match event {
                Ok(info) => {
                    if let Ok(targets) = targets.read() {
                        for id in &targets.track {
                            let _ = sender.send(json!({"id":id,"msg":{"Type":11,"Info":info}}));
                        }
                    }
                }
                Err(error) => tracing::warn!("now-playing source: {error}"),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wallpapers::{Running, Wallpapers, WindowLayer};
    use std::{
        sync::atomic::{AtomicUsize, Ordering},
        time::{Duration, Instant},
    };
    #[test]
    // WEB-22, WEB-23, TYPE-06: wallpapers set through the core with each opt-in get that data
    // and no other wallpaper does; `--audio` and the `webaudio` type both get samples.
    fn opted_in_wallpapers_alone_receive_each_kind_of_data() {
        let root = tempfile::tempdir().unwrap();
        let paths =
            lively_common::CommonPaths::new(root.path().join("data"), root.path().join("tmp"));
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut wallpapers = Wallpapers::new(
            (1..=5)
                .map(|index| lively_models::DisplayMonitor {
                    device_id: Some(format!("test-{index}")),
                    index,
                    is_primary: index == 1,
                    bounds: lively_models::Rectangle::new(index * 100, 0, 100, 100),
                    ..Default::default()
                })
                .collect(),
            Box::new(WindowLayer),
            sender.clone(),
        );
        let settings = lively_models::SettingsModel {
            wallpaper_dir: Some(root.path().join("Library").to_string_lossy().into_owned()),
            ..Default::default()
        };
        // Display, type and arguments: nothing, information and track, `--audio`, `webaudio`, a
        // pause listener, which takes nothing from these sources.
        let cases = [
            (1, "", ""),
            (2, "--system-information --system-nowplaying", ""),
            (3, "--audio", ""),
            (4, "", "webaudio"),
            (5, "--pause-event", ""),
        ];
        for (index, arguments, _) in cases {
            let folder = root.path().join(format!("page{index}"));
            std::fs::create_dir(&folder).unwrap();
            let kind = if index == 4 { 2 } else { 1 };
            lively_common::JsonStorage::store(
                folder.join("LivelyInfo.json"),
                &serde_json::json!({"Type":kind,"FileName":"index.html","Arguments":arguments}),
            )
            .unwrap();
            std::fs::write(folder.join("index.html"), "<html></html>").unwrap();
            wallpapers
                .set(&paths, &settings, &folder, &format!("test-{index}"), true)
                .unwrap();
        }
        for running in wallpapers.running.values_mut() {
            running.ready = true;
        }
        while receiver.try_recv().is_ok() {}
        let mut telemetry = Telemetry {
            hardware: Source::new(Duration::from_millis(2), || {
                Ok(Box::new(|| Ok(HardwareUsage::default())))
            }),
            audio: EventSource::new(|_, emit| emit(Ok([0.5; 128]))),
            audio_device: None,
            track: EventSource::new(|_, emit| emit(Ok(None))),
            hardware_subscription: None,
            audio_subscription: None,
            track_subscription: None,
            cached: Targets::default(),
            targets: Arc::new(RwLock::new(Targets::default())),
            sender,
            audio_watch: None,
        };
        telemetry.refresh(&wallpapers);
        let (mut hardware, mut audio, mut track) = (Vec::new(), Vec::new(), Vec::new());
        let deadline = Instant::now() + Duration::from_secs(5);
        while hardware.is_empty() || audio.len() < 2 || track.is_empty() {
            assert!(
                Instant::now() < deadline,
                "{hardware:?} {audio:?} {track:?}"
            );
            if let Ok(value) = receiver.try_recv() {
                let id = value["id"].as_str().unwrap().to_owned();
                if value.get("audio").is_some() {
                    assert_eq!(value["audio"][0], 0.5);
                    audio.push(id);
                } else if value.pointer("/msg/Type").and_then(Value::as_i64) == Some(10) {
                    hardware.push(id);
                } else if value.pointer("/msg/Type").and_then(Value::as_i64) == Some(11) {
                    track.push(id);
                }
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        audio.sort();
        audio.dedup();
        hardware.dedup();
        track.dedup();
        assert_eq!(hardware, ["2"]);
        assert_eq!(track, ["2"]);
        assert_eq!(audio, ["3", "4"]);
    }

    #[test]
    // HW-01/HW-02, AV-01, NP-01: one subscription per source, only loaded unpaused demand.
    fn sources_have_shared_demand_and_stop_when_paused_or_closed() {
        let starts = Arc::new(AtomicUsize::new(0));
        let observed = starts.clone();
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut telemetry = Telemetry {
            hardware: Source::new(Duration::from_millis(2), move || {
                observed.fetch_add(1, Ordering::SeqCst);
                Ok(Box::new(|| Ok(HardwareUsage::default())))
            }),
            audio: EventSource::new(|_, emit| emit(Ok([0.; 128]))),
            audio_device: None,
            track: EventSource::new(|_, emit| emit(Ok(None))),
            hardware_subscription: None,
            audio_subscription: None,
            track_subscription: None,
            cached: Targets::default(),
            targets: Arc::new(RwLock::new(Targets::default())),
            sender: sender.clone(),
            audio_watch: None,
        };
        let mut preview = Wallpapers::new(vec![], Box::new(WindowLayer), sender.clone());
        let mut wallpapers = Wallpapers::new(vec![], Box::new(WindowLayer), sender);
        for id in 1..=2 {
            wallpapers.running.insert(
                id.to_string(),
                Running {
                    backend: crate::plugins::Backend::Web,
                    pid: None,
                    volume: 100,
                    id: lively_desktop::contract::WallpaperId(id),
                    model: Default::default(),
                    display: Default::default(),
                    property: String::new(),
                    exited: false,
                    ready: false,
                    paused: false,
                    paused_at: None,
                    hardware: true,
                    audio: true,
                    now_playing: true,
                    window: None,
                    muted: false,
                    input: Default::default(),
                    created: None,
                    shared_actor: None,
                    output_index: None,
                },
            );
        }
        telemetry.refresh(&wallpapers);
        assert_eq!(starts.load(Ordering::SeqCst), 0);
        assert!(telemetry.hardware_subscription.is_none());
        preview.running = wallpapers.running.split_off("2");
        preview.running.get_mut("2").unwrap().ready = true;
        // Preview-only demand starts the same one source used by ordinary wallpapers.
        telemetry.refresh_many([&wallpapers, &preview]);
        assert_eq!(telemetry.targets.read().unwrap().hardware, ["2"]);
        for running in wallpapers.running.values_mut() {
            running.ready = true;
        }
        telemetry.refresh_many([&wallpapers, &preview]);
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut hardware_ids = std::collections::BTreeSet::new();
        while hardware_ids.len() < 2 {
            if let Ok(value) = receiver.try_recv()
                && value.pointer("/msg/Type").and_then(Value::as_i64) == Some(10)
            {
                hardware_ids.insert(value["id"].as_str().unwrap().to_owned());
            }
            assert!(
                Instant::now() < deadline,
                "missing shared hardware delivery"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        preview.running.get_mut("2").unwrap().paused = true;
        telemetry.refresh_many([&wallpapers, &preview]);
        assert_eq!(telemetry.targets.read().unwrap().hardware, ["1"]);
        for running in wallpapers.running.values_mut() {
            running.paused = true;
        }
        telemetry.refresh_many([&wallpapers, &preview]);
        assert!(
            telemetry.hardware_subscription.is_none()
                && telemetry.audio_subscription.is_none()
                && telemetry.track_subscription.is_none()
        );
        wallpapers.running.clear();
        preview.running.clear();
        telemetry.refresh_many([&wallpapers, &preview]);
        assert_eq!(starts.load(Ordering::SeqCst), 1);
    }

    #[test]
    // AUD-06, SET-82: another visualiser device ends the running capture and is used from then on.
    fn a_new_audio_device_replaces_the_running_capture() {
        let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut settings = lively_models::SettingsModel::default();
        let mut telemetry = Telemetry::new(&settings, sender);
        // A capture that opens no device.
        telemetry.audio = EventSource::new(|_, _| {});
        telemetry.audio_subscription = Some(telemetry.audio.subscribe_with(|_| {}));

        // Other settings, and an empty name for the default output, leave the capture alone.
        settings.visualizer_audio_device_id = Some(String::new());
        telemetry.settings_changed(&settings);
        assert!(telemetry.audio_subscription.is_some());

        settings.visualizer_audio_device_id = Some("another output".into());
        telemetry.settings_changed(&settings);
        assert!(telemetry.audio_subscription.is_none());
        assert_eq!(telemetry.audio_device.as_deref(), Some("another output"));
    }

    #[test]
    fn rpc_refresh_keeps_screensaver_only_subscriptions() {
        use crate::{
            host::telemetry_players, preview::Preview, screensaver::Screensaver, state::State,
            viewer::Viewers,
        };
        use windows::Win32::Foundation::HWND;

        let root = tempfile::tempdir().unwrap();
        let mut state = State::open(root.path(), true).unwrap();
        let (web, _commands) = tokio::sync::mpsc::unbounded_channel();
        let (native, _native_commands) = tokio::sync::mpsc::unbounded_channel();
        let mut screensaver = Screensaver::new(HWND::default(), web.clone(), native.clone(), true);
        screensaver.players.running.insert(
            "saver".into(),
            Running {
                backend: crate::plugins::Backend::Web,
                pid: None,
                volume: 100,
                id: lively_desktop::contract::WallpaperId(1),
                model: Default::default(),
                display: Default::default(),
                property: String::new(),
                exited: false,
                ready: true,
                paused: false,
                paused_at: None,
                hardware: false,
                audio: true,
                now_playing: false,
                window: None,
                muted: false,
                input: Default::default(),
                created: None,
                shared_actor: None,
                output_index: None,
            },
        );
        state.screensaver = Some(screensaver);
        let preview = Preview::new(HWND::default(), web.clone(), native.clone());
        let viewers = Viewers::new(web.clone(), native);
        let mut telemetry = Telemetry::new(&state.settings, web);
        let (started, starts) = std::sync::mpsc::channel();
        telemetry.audio = EventSource::new(move |_, _| started.send(()).unwrap());

        telemetry.refresh(&state.screensaver.as_ref().unwrap().players);
        starts.recv_timeout(Duration::from_secs(2)).unwrap();
        telemetry.refresh_many(telemetry_players(&state, &preview, &viewers));
        assert!(telemetry.audio_subscription.is_some());
        assert_eq!(telemetry.targets.read().unwrap().audio, ["saver"]);

        state.screensaver = None;
        telemetry.refresh_many(telemetry_players(&state, &preview, &viewers));
        assert!(telemetry.audio_subscription.is_none());
        assert!(starts.try_recv().is_err());
    }

    #[test]
    // The main loop refreshes on every message: unchanged demand must not rebuild the target
    // lists, and a changed one must.
    fn unchanged_demand_leaves_the_targets_alone() {
        let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut telemetry = Telemetry {
            hardware: Source::new(Duration::from_secs(60), || {
                Ok(Box::new(|| Ok(HardwareUsage::default())))
            }),
            audio: EventSource::new(|_, _| {}),
            audio_device: None,
            track: EventSource::new(|_, _| {}),
            hardware_subscription: None,
            audio_subscription: None,
            track_subscription: None,
            cached: Targets::default(),
            targets: Arc::new(RwLock::new(Targets::default())),
            sender: sender.clone(),
            audio_watch: None,
        };
        let mut wallpapers = Wallpapers::new(vec![], Box::new(WindowLayer), sender);
        for id in 1..=2 {
            wallpapers.running.insert(
                id.to_string(),
                Running {
                    backend: crate::plugins::Backend::Web,
                    pid: None,
                    volume: 100,
                    id: lively_desktop::contract::WallpaperId(id),
                    model: Default::default(),
                    display: Default::default(),
                    property: String::new(),
                    exited: false,
                    ready: id == 1,
                    paused: false,
                    paused_at: None,
                    hardware: true,
                    audio: false,
                    now_playing: false,
                    window: None,
                    muted: false,
                    input: Default::default(),
                    created: None,
                    shared_actor: None,
                    output_index: None,
                },
            );
        }
        let storage = |telemetry: &Telemetry| {
            let targets = telemetry.targets.read().unwrap();
            (targets.hardware.clone(), targets.hardware.as_ptr())
        };
        telemetry.refresh(&wallpapers);
        let (ids, first) = storage(&telemetry);
        assert_eq!(ids, ["1"]);
        for _ in 0..3 {
            telemetry.refresh(&wallpapers);
        }
        assert_eq!(storage(&telemetry).1, first, "rebuilt for the same demand");
        wallpapers.running.get_mut("2").unwrap().ready = true;
        telemetry.refresh(&wallpapers);
        assert_eq!(storage(&telemetry).0, ["1", "2"]);
        wallpapers.running.get_mut("1").unwrap().paused = true;
        telemetry.refresh(&wallpapers);
        assert_eq!(storage(&telemetry).0, ["2"]);
        wallpapers.running.clear();
        telemetry.refresh(&wallpapers);
        assert!(storage(&telemetry).0.is_empty());
    }

    #[test]
    fn format_audio_array_matches_json_and_sanitizes_non_finite() {
        let mut samples = [0.0f64; 128];
        samples[0] = 0.5;
        samples[1] = f64::NAN;
        samples[2] = f64::INFINITY;
        samples[127] = 1.25;
        let json = format_audio_array(&samples);
        let parsed: Vec<f64> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), 128);
        assert_eq!(parsed[0], 0.5);
        assert_eq!(parsed[1], 0.0);
        assert_eq!(parsed[2], 0.0);
        assert_eq!(parsed[127], 1.25);
    }
}
