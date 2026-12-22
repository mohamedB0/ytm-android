//! InnerTube transport: music.youtube.com's own API, called the way its web client
//! (`WEB_REMIX`) does, signed out. Adapted from Aeri `src/ytmapi.rs`, GPL-3.0.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, anyhow};
use serde_json::{Value, json};

const ORIGIN: &str = "https://music.youtube.com";
/// The client version music.youtube.com was sending when this was last updated.
const VERSION: &str = "1.20261006.10.00";
pub const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
/// Accepts YouTube's cookie consent, so anonymous requests get content, not a consent page.
const CONSENT: &str = "SOCS=CAISAiAD";

/// The visitor ID InnerTube gave in its last answer. The player needs one too.
static VISITOR: Mutex<String> = Mutex::new(String::new());

pub fn http() -> &'static reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(|| reqwest::Client::builder().timeout(Duration::from_secs(15)).build().expect("HTTP client"))
}

fn visitor() -> Option<String> {
    let v = VISITOR.lock().unwrap();
    (!v.is_empty()).then(|| v.clone())
}

/// The visitor ID InnerTube gave an anonymous request (`responseContext.visitorData`).
fn response_visitor(v: &Value) -> Option<&str> {
    v["responseContext"]["visitorData"].as_str().filter(|s| !s.is_empty())
}

/// A visitor ID, from an earlier answer if there was one, else from a small search.
pub async fn ensure_visitor() -> anyhow::Result<String> {
    if let Some(v) = visitor() {
        return Ok(v);
    }
    // Asked without one, the answer brings a new one, kept in its place.
    call("search", json!({ "query": "music" })).await?;
    visitor().context("couldn't get a YouTube visitor ID")
}

/// POST `body` to `/youtubei/v1/<endpoint>` as an anonymous visitor.
pub async fn call(endpoint: &str, mut body: Value) -> anyhow::Result<Value> {
    let visitor_data = visitor().unwrap_or_default();
    body["context"] = json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": VERSION,
            "platform": "DESKTOP",
            "originalUrl": ORIGIN,
            "visitorData": visitor_data,
            "hl": "en",
            "gl": "US",
        },
        "request": {"useSsl": true},
        "user": {"lockedSafetyMode": false},
    });
    let mut req = http()
        .post(format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false"))
        .header("User-Agent", UA)
        .header("Origin", ORIGIN)
        .header("X-Origin", ORIGIN)
        .header("Referer", ORIGIN)
        .header("X-YouTube-Client-Name", "67")
        .header("X-YouTube-Client-Version", VERSION)
        .header("Cookie", CONSENT);
    if !visitor_data.is_empty() {
        req = req.header("X-Goog-Visitor-Id", &visitor_data);
    }
    let resp = req.json(&body).send().await.map_err(|e| {
        let why = if e.is_timeout() {
            " (timed out)"
        } else if e.is_connect() {
            " (no connection)"
        } else {
            ""
        };
        anyhow!("Couldn't reach YouTube Music{why}")
    })?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
            .unwrap_or_default();
        let tail = if msg.is_empty() { String::new() } else { format!(": {msg}") };
        anyhow::bail!("YouTube Music answered {status}{tail}");
    }
    let v: Value = serde_json::from_str(&text).context("YouTube Music sent an answer that isn't JSON")?;
    if let Some(visitor) = response_visitor(&v)
        && let Ok(mut slot) = VISITOR.lock()
    {
        *slot = visitor.to_owned();
    }
    Ok(v)
}
