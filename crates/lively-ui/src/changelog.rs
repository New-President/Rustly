//! What is new, on the Updates page (`UI-55`): the notes of this project's releases, fetched from
//! GitHub and made into one page without scripts in the colours of the interface.
use crate::UiError;
use serde::Deserialize;
use std::sync::OnceLock;

/// GitHub's list of the releases, newest first.
pub const RELEASES_URL: &str =
    "https://api.github.com/repos/New-President/Rustly/releases?per_page=30";
/// The same for a person, for when the list cannot be fetched.
pub const RELEASES_PAGE: &str = "https://github.com/New-President/Rustly/releases";

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    pub published_at: Option<String>,
    /// The notes, which GitHub has made into HTML and cleaned.
    pub body_html: Option<String>,
}

struct FetchJob {
    url: String,
    reply: std::sync::mpsc::SyncSender<Result<Vec<Release>, UiError>>,
}

fn fetch_sender() -> Result<&'static std::sync::mpsc::Sender<FetchJob>, UiError> {
    static SENDER: OnceLock<Result<std::sync::mpsc::Sender<FetchJob>, String>> = OnceLock::new();
    SENDER
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::channel::<FetchJob>();
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            let build_client = |https_only: bool| {
                reqwest::Client::builder()
                    .user_agent(concat!("Lively/", env!("CARGO_PKG_VERSION")))
                    .timeout(std::time::Duration::from_secs(20))
                    .https_only(https_only)
                    .build()
                    .map_err(|e| e.to_string())
            };
            let https_client = build_client(true)?;
            let any_client = build_client(false)?;
            std::thread::Builder::new()
                .name("lively-changelog-http".into())
                .spawn(move || {
                    for job in rx {
                        // Only the window test has another address.
                        let http = if job.url == RELEASES_URL {
                            &https_client
                        } else {
                            &any_client
                        };
                        let result = runtime.block_on(async {
                            let bytes = http
                                .get(&job.url)
                                .header("Accept", "application/vnd.github.html+json")
                                .send()
                                .await
                                .map_err(|e| UiError(e.to_string()))?
                                .error_for_status()
                                .map_err(|e| UiError(e.to_string()))?
                                .bytes()
                                .await
                                .map_err(|e| UiError(e.to_string()))?;
                            Ok(serde_json::from_slice(&bytes)?)
                        });
                        let _ = job.reply.send(result);
                    }
                })
                .map_err(|e| e.to_string())?;
            Ok(tx)
        })
        .as_ref()
        .map_err(|e| UiError(e.clone()))
}

/// Fetch the releases. It waits for the network, so it is not for the UI thread.
pub fn fetch(url: &str) -> Result<Vec<Release>, UiError> {
    let sender = fetch_sender()?;
    let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel(1);
    sender
        .send(FetchJob {
            url: url.to_owned(),
            reply: reply_tx,
        })
        .map_err(|_| UiError("changelog worker stopped".into()))?;
    reply_rx
        .recv()
        .map_err(|_| UiError("changelog worker dropped reply".into()))?
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The page around `content`. Its links open in the browser, and nothing in it can run.
fn page(dark: bool, content: &str) -> String {
    let (
        scheme,
        back,
        card,
        card_border,
        shadow,
        text,
        muted,
        faint,
        line,
        link,
        code_bg,
        latest_bg,
        latest_fg,
        beta_bg,
        beta_fg,
        scroll_thumb,
        scroll_hover,
    ) = if dark {
        (
            "dark",
            "#1c1c1c",
            "#252525",
            "#ffffff16",
            "0 2px 8px #00000038",
            "#f5f5f5",
            "#d6d6d6",
            "#ffffff9e",
            "#ffffff14",
            "#60cdff",
            "#ffffff12",
            "#60cdff22",
            "#7cd6ff",
            "#fce10022",
            "#fce100",
            "#ffffff30",
            "#ffffff4d",
        )
    } else {
        (
            "light",
            "#fafafa",
            "#ffffff",
            "#00000014",
            "0 1px 4px #0000000d",
            "#1a1a1a",
            "#383838",
            "#0000008c",
            "#00000012",
            "#0067c0",
            "#0000000a",
            "#0067c018",
            "#005a9e",
            "#9d5d0018",
            "#8a5000",
            "#00000028",
            "#00000044",
        )
    };
    format!(
        "<!doctype html><html><head><meta charset='utf-8'>\
        <meta http-equiv='Content-Security-Policy' content=\"default-src 'none'; style-src 'unsafe-inline'; img-src https:\">\
        <base target='_blank'><style>\
        :root{{color-scheme:{scheme}}}\
        *{{box-sizing:border-box}}\
        body{{margin:0;padding:16px 20px 28px 20px;background:{back};color:{text};font:14.5px/1.6 'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif;-webkit-font-smoothing:antialiased}}\
        .releases{{display:flex;flex-direction:column;gap:16px;max-width:920px}}\
        .release{{background:{card};border:1px solid {card_border};border-radius:10px;padding:20px 24px;box-shadow:{shadow}}}\
        .release-header{{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:10px;padding-bottom:14px;margin-bottom:14px;border-bottom:1px solid {line}}}\
        .release-title{{display:flex;align-items:center;gap:10px;flex-wrap:wrap}}\
        h2{{margin:0;font-size:20px;font-weight:600;letter-spacing:-0.01em;line-height:1.25}}\
        .badge{{display:inline-flex;align-items:center;padding:2px 9px;border-radius:999px;font-size:11.5px;font-weight:600;letter-spacing:0.02em;line-height:1.5}}\
        .badge-latest{{background:{latest_bg};color:{latest_fg}}}\
        .badge-beta{{background:{beta_bg};color:{beta_fg}}}\
        time{{color:{faint};font-size:12.5px;font-weight:500;font-variant-numeric:tabular-nums}}\
        .release-body{{color:{muted}}}\
        .release-body>:first-child{{margin-top:0}}\
        .release-body>:last-child{{margin-bottom:0}}\
        h3,h4{{margin:18px 0 8px;color:{text};font-size:15px;font-weight:600;line-height:1.35}}\
        p{{margin:0 0 10px}}\
        ul,ol{{margin:6px 0 12px;padding-left:22px}}\
        li{{margin:5px 0;padding-left:2px}}\
        li::marker{{color:{link}}}\
        strong,b{{color:{text};font-weight:600}}\
        a{{color:{link};text-decoration:none}}\
        a:hover{{text-decoration:underline}}\
        hr{{border:0;border-top:1px solid {line};margin:16px 0}}\
        code{{font-family:'Cascadia Code',Consolas,monospace;font-size:13px;background:{code_bg};padding:2px 6px;border-radius:5px;color:{text}}}\
        pre{{background:{code_bg};padding:12px 14px;border-radius:8px;overflow-x:auto;border:1px solid {line}}}\
        pre code{{background:transparent;padding:0;border-radius:0}}\
        blockquote{{margin:12px 0;padding:8px 14px;border-left:3px solid {link};background:{code_bg};border-radius:0 6px 6px 0;color:{muted}}}\
        img{{max-width:100%;height:auto;border-radius:8px;margin:8px 0}}\
        table{{border-collapse:collapse;width:100%;margin:12px 0;font-size:13.5px}}\
        td,th{{padding:8px 12px;text-align:left;border-bottom:1px solid {line}}}\
        th{{color:{text};font-weight:600}}\
        .notice{{background:{card};border:1px solid {card_border};border-radius:10px;padding:20px 24px;box-shadow:{shadow};max-width:720px}}\
        .notice p{{margin:0 0 8px}}\
        .notice p:last-child{{margin-bottom:0}}\
        ::-webkit-scrollbar{{width:8px;height:8px}}\
        ::-webkit-scrollbar-track{{background:transparent}}\
        ::-webkit-scrollbar-thumb{{background:{scroll_thumb};border-radius:4px}}\
        ::-webkit-scrollbar-thumb:hover{{background:{scroll_hover}}}\
        </style></head><body>{content}</body></html>"
    )
}

/// The page of the releases of the app; the beta version also shows its test releases.
pub fn releases_page(releases: &[Release], beta: bool, dark: bool) -> String {
    let mut content = String::from("<div class='releases'>");
    let mut shown = 0usize;
    for release in releases {
        let version = release.tag_name.trim_start_matches('v');
        // Not every release is an app: the wallpaper packs have one too.
        if !version.starts_with(|c: char| c.is_ascii_digit()) || (release.prerelease && !beta) {
            continue;
        }
        let day = release
            .published_at
            .as_deref()
            .unwrap_or_default()
            .split('T')
            .next()
            .unwrap_or_default();
        let mut badges = String::new();
        if shown == 0 {
            badges.push_str("<span class='badge badge-latest'>Latest</span>");
        }
        if release.prerelease {
            badges.push_str("<span class='badge badge-beta'>Beta</span>");
        }
        let date_html = if day.is_empty() {
            String::new()
        } else {
            format!("<time>{}</time>", escape(day))
        };
        content += &format!(
            "<section class='release'><header class='release-header'><div class='release-title'><h2>{}</h2>{}</div>{}</header><div class='release-body'>{}</div></section>",
            escape(version),
            badges,
            date_html,
            release.body_html.as_deref().unwrap_or_default(),
        );
        shown += 1;
    }
    content.push_str("</div>");
    page(dark, &content)
}

/// The page before the list has arrived.
pub fn empty_page(dark: bool) -> String {
    page(dark, "")
}

/// The page when the list cannot be fetched: `message` and where to read it instead.
pub fn error_page(message: &str, dark: bool) -> String {
    let message = escape(message);
    page(
        dark,
        &format!(
            "<div class='notice'><p>{message}</p><p><a href='{RELEASES_PAGE}'>{RELEASES_PAGE}</a></p></div>"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UI-55: versions of the app only, test releases only in the beta version, and no foreign
    /// markup outside the notes that GitHub has cleaned.
    #[test]
    fn the_page_lists_the_releases_of_the_app() {
        let releases: Vec<Release> = serde_json::from_str(
            r#"[{"tag_name":"v3.1.0<b>","prerelease":true,"published_at":"2027-01-02T03:04:05Z","body_html":"<p>try this</p>"},
                {"tag_name":"v3.0.1","prerelease":false,"published_at":"2026-12-25T21:26:14Z","body_html":"<ul><li>fixed</li></ul>"},
                {"tag_name":"v3.0.0","published_at":null,"body_html":null},
                {"tag_name":"wallpaper-packs-2","prerelease":true,"published_at":null,"body_html":"<p>packs</p>"}]"#,
        )
        .unwrap();
        let stable = releases_page(&releases, false, false);
        assert!(stable.contains("padding:16px 20px 28px 20px"));
        assert!(stable.contains("<section class='release'>"));
        assert!(stable.contains(
            "<h2>3.0.1</h2><span class='badge badge-latest'>Latest</span></div><time>2026-12-25</time>"
        ));
        assert!(stable.contains("<div class='release-body'><ul><li>fixed</li></ul></div>"));
        assert!(stable.contains("<h2>3.0.0</h2>"));
        assert!(!stable.contains("try this") && !stable.contains("packs"));
        let beta = releases_page(&releases, true, true);
        assert!(beta.contains(
            "<h2>3.1.0&lt;b&gt;</h2><span class='badge badge-latest'>Latest</span><span class='badge badge-beta'>Beta</span>"
        ));
        assert!(beta.contains("try this"));
        assert!(beta.contains("<h2>3.0.1</h2>") && !beta.contains("packs"));
        assert!(beta.contains("color-scheme:dark") && stable.contains("color-scheme:light"));
        assert!(error_page("a<b", false).contains("<p>a&lt;b</p>"));
    }
}
