//! InnerTube transport: music.youtube.com's own API, called the way its web client
//! (`WEB_REMIX`) does, signed out or with the cookies from the sign-in window.
//! Adapted from Aeri `src/ytmapi.rs` and `src/webmusic.rs`, GPL-3.0.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use anyhow::{Context, anyhow};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

const ORIGIN: &str = "https://music.youtube.com";
/// The client version music.youtube.com was sending when this was last updated.
const VERSION: &str = "1.20261006.10.00";
pub const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
/// Accepts YouTube's cookie consent, so anonymous requests get content, not a consent page.
const CONSENT: &str = "SOCS=CAISAiAD";

/// The visitor ID InnerTube gave in its last answer. The player needs one too.
static VISITOR: Mutex<String> = Mutex::new(String::new());

/// The signed-in YouTube session, from the cookies the Android sign-in window captured.
#[derive(Clone)]
struct Account {
    cookie: String,
    session_index: u32,
    page_id: Option<String>,
    visitor_data: Option<String>,
}

static ACCOUNT: Mutex<Option<Account>> = Mutex::new(None);

pub fn signed_in() -> bool {
    ACCOUNT.lock().unwrap().is_some()
}

fn cookie_value<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    cookie.split(';').find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k == name).then_some(v.trim())
    })
}

fn has_auth_cookie(cookie: &str) -> bool {
    ["SAPISID", "__Secure-1PAPISID"].iter().any(|name| cookie_value(cookie, name).is_some_and(|v| !v.is_empty()))
}

/// `SAPISIDHASH` authorization, as YouTube's web client sends it.
fn authorization(account: &Account) -> anyhow::Result<String> {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let mut parts = Vec::new();
    for (scheme, name) in [("SAPISIDHASH", "SAPISID"), ("SAPISID1PHASH", "__Secure-1PAPISID"), ("SAPISID3PHASH", "__Secure-3PAPISID")] {
        let Some(sid) = cookie_value(&account.cookie, name) else { continue };
        let hash = Sha1::digest(format!("{ts} {sid} {ORIGIN}"));
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        parts.push(format!("{scheme} {ts}_{hex}"));
    }
    anyhow::ensure!(!parts.is_empty(), "The sign-in has no SAPISID cookie");
    Ok(parts.join(" "))
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let rest = &s[i..];
    let j = rest.find(end)?;
    Some(&rest[..j])
}

/// Use a saved cookie without checking it with YouTube, so a launch offline keeps it.
pub fn restore(cookie: &str) -> anyhow::Result<()> {
    let cookie = cookie.trim();
    anyhow::ensure!(!cookie.is_empty(), "no YouTube cookies found");
    anyhow::ensure!(has_auth_cookie(cookie), "The saved sign-in has no YouTube session");
    *ACCOUNT.lock().unwrap() = Some(Account {
        cookie: cookie.to_owned(),
        session_index: 0,
        page_id: None,
        visitor_data: None,
    });
    Ok(())
}

/// Check a sign-in's cookies with YouTube, then keep them for every call.
pub async fn sign_in(cookie: &str) -> anyhow::Result<()> {
    let cookie = cookie.trim();
    anyhow::ensure!(!cookie.is_empty(), "no YouTube cookies found");
    anyhow::ensure!(has_auth_cookie(cookie), "The sign-in didn't include YouTube's session cookies");
    let resp = http()
        .get("https://www.youtube.com/results?search_query=")
        .header("User-Agent", UA)
        .header("Cookie", cookie)
        .send()
        .await
        .map_err(|e| anyhow!("Couldn't reach YouTube{}", if e.is_timeout() { " (timed out)" } else { "" }))?;
    let status = resp.status();
    let html = resp.text().await?;
    anyhow::ensure!(status.is_success(), "YouTube answered {status}");
    anyhow::ensure!(html.contains("\"USER_SESSION_ID\":\""), "YouTube didn't accept that sign-in, try again");
    let datasync = between(&html, "\"datasyncId\":\"", "\"").and_then(|d| d.split_once("||"));
    let page_id = datasync.and_then(|(page, user)| (!user.is_empty()).then(|| page.to_owned()));
    let session_index = between(&html, "\"SESSION_INDEX\":\"", "\"").and_then(|s| s.parse().ok()).unwrap_or(0);
    let visitor_data = between(&html, "\"VISITOR_DATA\":\"", "\"").filter(|v| !v.is_empty()).map(str::to_owned);
    *ACCOUNT.lock().unwrap() = Some(Account {
        cookie: cookie.to_owned(),
        session_index,
        page_id,
        visitor_data,
    });
    Ok(())
}

pub fn sign_out() {
    *ACCOUNT.lock().unwrap() = None;
}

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

/// POST `body` to `/youtubei/v1/<endpoint>`, signed out or as the signed-in account.
pub async fn call(endpoint: &str, mut body: Value) -> anyhow::Result<Value> {
    let account = ACCOUNT.lock().unwrap().clone();
    // Signed in, requests carry the browser's own visitor ID, as the site sends.
    let visitor_data = account
        .as_ref()
        .and_then(|a| a.visitor_data.clone())
        .unwrap_or_else(|| visitor().unwrap_or_default());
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
        .header("X-YouTube-Client-Version", VERSION);
    if !visitor_data.is_empty() {
        req = req.header("X-Goog-Visitor-Id", &visitor_data);
    }
    req = match &account {
        Some(a) => {
            let mut signed = req
                .header("Cookie", &a.cookie)
                .header("Authorization", authorization(a)?)
                .header("X-Goog-AuthUser", a.session_index.to_string());
            if let Some(page_id) = &a.page_id {
                signed = signed.header("X-Goog-PageId", page_id);
            }
            signed
        }
        None => req.header("Cookie", CONSENT),
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_requests_with_sapisid_hashes() {
        let account = Account {
            cookie: "SID=x; SAPISID=abc; __Secure-1PAPISID=def".to_owned(),
            session_index: 2,
            page_id: None,
            visitor_data: None,
        };
        let auth = authorization(&account).unwrap();
        assert!(auth.starts_with("SAPISIDHASH "));
        assert!(auth.contains(" SAPISID1PHASH "));
        assert!(!auth.contains("SAPISID3PHASH"));
        assert!(has_auth_cookie(&account.cookie));
        assert!(!has_auth_cookie("SID=x"));
        assert_eq!(between("a\"SESSION_INDEX\":\"3\"b", "\"SESSION_INDEX\":\"", "\""), Some("3"));
    }
}
