//! The audio stream for a song: the visionOS player's answer, which gives plain URLs that
//! need neither signature deobfuscation nor a PO token, and the iOS Producer player for
//! songs visionOS refuses (Made for Kids). Adapted from Aeri `src/innertube.rs`, GPL-3.0.
//! When playback breaks, compare with that file first.

use anyhow::anyhow;
use base64::Engine;
use serde_json::{Value, json};

use crate::api;

const IOS_PRODUCER_UA: &str = "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";

struct Client {
    name: &'static str,
    id: &'static str,
    version: &'static str,
    ua: &'static str,
    model: &'static str,
    os: &'static str,
    os_version: &'static str,
}

const VISIONOS: Client = Client {
    name: "VISIONOS",
    id: "101",
    version: "1.02",
    ua: api::UA,
    model: "RealityDevice17,1",
    os: "visionOS",
    os_version: "26.5.23O471",
};

/// Plays Made for Kids songs, which visionOS says aren't available: direct AAC files.
const IOS_PRODUCER: Client = Client {
    name: "IOS_PRODUCER",
    id: "92",
    version: "0.147.945",
    ua: IOS_PRODUCER_UA,
    model: "iPhone16,2",
    os: "iPhone",
    os_version: "18.3.2.22D82",
};

/// The audio format with `itag`, in the video's own language. A video with dubbed audio
/// lists each itag once for every language, the dubs first. The original track says so in
/// its `xtags`; failing that, the default one.
fn audio_format(formats: &[Value], itag: u64) -> Option<&Value> {
    let same = || formats.iter().filter(move |f| f["itag"] == itag);
    same()
        .find(|f| f["xtags"].as_str().is_some_and(is_original))
        .or_else(|| same().find(|f| f["audioTrack"]["audioIsDefault"] == true))
        .or_else(|| same().next())
}

/// `xtags` (URL-safe base64 of a protobuf of key/value pairs) holds `acont=original` for a
/// video's original audio track, where a dub has `acont=dubbed` or `acont=dubbed-auto`.
fn is_original(xtags: &str) -> bool {
    // The pair's key and value, each after its field tag and length.
    const PAIR: &[u8] = b"\x05acont\x12\x08original";
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(xtags.trim_end_matches('='))
        .is_ok_and(|b| b.windows(PAIR.len()).any(|w| w == PAIR))
}

fn unreachable(e: reqwest::Error) -> anyhow::Error {
    let why = if e.is_timeout() {
        " (timed out)"
    } else if e.is_connect() {
        " (no connection)"
    } else {
        ""
    };
    anyhow!("Couldn't reach YouTube{why}")
}

async fn player(video_id: &str, visitor: &str, client: &Client) -> anyhow::Result<Value> {
    let body = json!({
        "context": {"client": {
            "clientName": client.name,
            "clientVersion": client.version,
            "deviceMake": "Apple",
            "deviceModel": client.model,
            "userAgent": client.ua,
            "osName": client.os,
            "osVersion": client.os_version,
            "hl": "en",
            "gl": "US",
            "visitorData": visitor,
        }},
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true,
    });
    let resp: Value = api::http()
        .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
        .header("User-Agent", client.ua)
        .header("X-YouTube-Client-Name", client.id)
        .header("X-YouTube-Client-Version", client.version)
        .header("X-Goog-Visitor-Id", visitor)
        .header("Origin", "https://www.youtube.com")
        .json(&body)
        .send()
        .await
        .map_err(unreachable)?
        .error_for_status()
        .map_err(unreachable)?
        .json()
        .await?;
    let status = &resp["playabilityStatus"];
    if status["status"] != "OK" {
        let reason = status["reason"].as_str().filter(|r| !r.is_empty()).unwrap_or("This song can't be played");
        anyhow::bail!("{reason}");
    }
    Ok(resp)
}

/// The audio to play: `{url, hls}`. Opus (itag 251) when the song has it, else AAC.
/// `hls` is the fallback for networks where YouTube cuts the direct URL off partway.
fn pick_audio(resp: &Value) -> anyhow::Result<Value> {
    let formats = resp["streamingData"]["adaptiveFormats"].as_array().map(Vec::as_slice).unwrap_or_default();
    let url = [251u64, 140, 139]
        .iter()
        .find_map(|itag| audio_format(formats, *itag)?.get("url")?.as_str())
        .ok_or_else(|| anyhow!("This song has no audio stream"))?;
    Ok(json!({ "url": url, "hls": resp["streamingData"]["hlsManifestUrl"] }))
}

async fn visionos(video_id: &str, visitor: &str) -> anyhow::Result<Value> {
    let resp = player(video_id, visitor, &VISIONOS).await?;
    let mut audio = pick_audio(&resp)?;
    audio["userAgent"] = json!(VISIONOS.ua);
    Ok(audio)
}

async fn ios_producer(video_id: &str, visitor: &str) -> anyhow::Result<Value> {
    let resp = player(video_id, visitor, &IOS_PRODUCER).await?;
    let mut audio = pick_audio(&resp)?;
    audio["userAgent"] = json!(IOS_PRODUCER.ua);
    Ok(audio)
}

/// The stream for `video_id`: `{url, userAgent, hls}`.
pub async fn stream(video_id: &str) -> anyhow::Result<Value> {
    let visitor = api::ensure_visitor().await?;
    match visionos(video_id, &visitor).await {
        Ok(audio) => Ok(audio),
        Err(e) => ios_producer(video_id, &visitor).await.map_err(|_| e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    #[test]
    fn prefers_the_original_language_then_the_default() {
        let original = URL_SAFE_NO_PAD.encode(b"\x0a\x10\x05acont\x12\x08original");
        let dubbed = URL_SAFE_NO_PAD.encode(b"\x0a\x0f\x05acont\x12\x07dubbed");
        let formats = vec![
            json!({"itag": 140, "url": "aac"}),
            json!({"itag": 251, "url": "dub", "xtags": dubbed}),
            json!({"itag": 251, "url": "original", "xtags": original}),
            json!({"itag": 251, "url": "default", "audioTrack": {"audioIsDefault": true}}),
        ];
        assert_eq!(audio_format(&formats, 251).unwrap()["url"], "original");
        assert_eq!(audio_format(&formats[..2], 251).unwrap()["url"], "dub");
        let formats = [
            json!({"itag": 251, "url": "dub", "audioTrack": {"audioIsDefault": false}}),
            json!({"itag": 251, "url": "default", "audioTrack": {"audioIsDefault": true}}),
        ];
        assert_eq!(audio_format(&formats, 251).unwrap()["url"], "default");
        assert!(audio_format(&formats, 140).is_none());
    }

    #[test]
    fn picks_opus_then_aac_and_keeps_the_hls_fallback() {
        let resp = json!({"streamingData": {"adaptiveFormats": [{"itag": 140, "url": "aac"}], "hlsManifestUrl": "https://hls"}});
        let audio = pick_audio(&resp).unwrap();
        assert_eq!(audio["url"], "aac");
        assert_eq!(audio["hls"], "https://hls");
        let resp = json!({"streamingData": {"adaptiveFormats": [{"itag": 251, "url": "opus"}, {"itag": 140, "url": "aac"}]}});
        let audio = pick_audio(&resp).unwrap();
        assert_eq!(audio["url"], "opus");
        assert!(audio["hls"].is_null());
        assert!(pick_audio(&json!({})).is_err());
        assert!(pick_audio(&json!({"streamingData": {"adaptiveFormats": []}})).is_err());
    }
}
