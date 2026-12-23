//! The Rust library behind the Android app: YouTube Music pages and audio streams, called
//! over JNI. Each function takes its arguments as strings and returns JSON, or
//! `{"error": "…"}` when something went wrong. Calls block on the network, so Java must
//! never make them on its main thread.
//!
//! Adapted from Aeri (github.com/grapedjuice/ytm-rs), GPL-3.0.

mod api;
mod model;
mod parse;
mod stream;

use std::future::Future;
use std::sync::OnceLock;

use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring};
use serde_json::{Value, json};

fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio runtime"))
}

fn arg(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

/// Runs `work` on the shared runtime and returns its JSON, or `{"error": …}`.
/// A panic must not cross into Java.
fn reply<F, Fut>(env: &mut JNIEnv, work: F) -> jstring
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = anyhow::Result<Value>>,
{
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| runtime().block_on(work())))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("internal error")))
        .unwrap_or_else(|e| json!({ "error": format!("{e:#}") }));
    env.new_string(out.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn page<T: serde::Serialize>(result: anyhow::Result<T>) -> anyhow::Result<Value> {
    Ok(serde_json::to_value(result?)?)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_home<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, params: JString<'a>) -> jstring {
    let params = arg(&mut env, &params);
    reply(&mut env, || async { page(parse::home(&params).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_search<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    query: JString<'a>,
    filter: JString<'a>,
) -> jstring {
    let query = arg(&mut env, &query);
    let filter = arg(&mut env, &filter);
    reply(&mut env, || async { page(parse::search(&query, &filter).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_album<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, id: JString<'a>) -> jstring {
    let id = arg(&mut env, &id);
    reply(&mut env, || async { page(parse::album(&id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_playlist<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, id: JString<'a>) -> jstring {
    let id = arg(&mut env, &id);
    reply(&mut env, || async { page(parse::playlist(&id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_playlistMore<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, token: JString<'a>) -> jstring {
    let token = arg(&mut env, &token);
    reply(&mut env, || async { page(parse::playlist_more(&token).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_artist<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, id: JString<'a>) -> jstring {
    let id = arg(&mut env, &id);
    reply(&mut env, || async { page(parse::artist(&id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_stream<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, video_id: JString<'a>) -> jstring {
    let video_id = arg(&mut env, &video_id);
    reply(&mut env, || stream::stream(&video_id))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_lyrics<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, video_id: JString<'a>) -> jstring {
    let video_id = arg(&mut env, &video_id);
    reply(&mut env, || async { page(parse::lyrics(&video_id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_setCookie<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, cookie: JString<'a>) -> jstring {
    let cookie = arg(&mut env, &cookie);
    reply(&mut env, || async {
        api::sign_in(&cookie).await?;
        Ok(json!({ "signed_in": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_restoreCookie<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, cookie: JString<'a>) -> jstring {
    let cookie = arg(&mut env, &cookie);
    reply(&mut env, || async {
        api::restore(&cookie)?;
        Ok(json!({ "signed_in": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_signOut<'a>(mut env: JNIEnv<'a>, _: JClass<'a>) -> jstring {
    reply(&mut env, || async {
        api::sign_out();
        Ok(json!({ "signed_in": false }))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_signedIn<'a>(mut env: JNIEnv<'a>, _: JClass<'a>) -> jstring {
    reply(&mut env, || async { Ok(json!({ "signed_in": api::signed_in() })) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_library<'a>(mut env: JNIEnv<'a>, _: JClass<'a>) -> jstring {
    reply(&mut env, || async { page(parse::library().await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_account<'a>(mut env: JNIEnv<'a>, _: JClass<'a>) -> jstring {
    reply(&mut env, || async { page(parse::account().await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_songRating<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, video_id: JString<'a>) -> jstring {
    let video_id = arg(&mut env, &video_id);
    reply(&mut env, || async { page(parse::song_rating(&video_id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_setLike<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    video_id: JString<'a>,
    like: jboolean,
) -> jstring {
    let video_id = arg(&mut env, &video_id);
    let like = like != 0;
    reply(&mut env, || async { page(parse::set_like(&video_id, like).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_addToPlaylist<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    playlist_id: JString<'a>,
    video_id: JString<'a>,
) -> jstring {
    let playlist_id = arg(&mut env, &playlist_id);
    let video_id = arg(&mut env, &video_id);
    reply(&mut env, || async { page(parse::add_to_playlist(&playlist_id, &video_id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_createPlaylist<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    title: JString<'a>,
    video_id: JString<'a>,
) -> jstring {
    let title = arg(&mut env, &title);
    let video_id = arg(&mut env, &video_id);
    reply(&mut env, || async { page(parse::create_playlist(&title, &video_id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_removeFromPlaylist<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    playlist_id: JString<'a>,
    video_id: JString<'a>,
    set_video_id: JString<'a>,
) -> jstring {
    let playlist_id = arg(&mut env, &playlist_id);
    let video_id = arg(&mut env, &video_id);
    let set_video_id = arg(&mut env, &set_video_id);
    reply(&mut env, || async { page(parse::remove_from_playlist(&playlist_id, &video_id, &set_video_id).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_renamePlaylist<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    playlist_id: JString<'a>,
    title: JString<'a>,
) -> jstring {
    let playlist_id = arg(&mut env, &playlist_id);
    let title = arg(&mut env, &title);
    reply(&mut env, || async { page(parse::rename_playlist(&playlist_id, &title).await) })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_ytmmobile_Core_deletePlaylist<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    playlist_id: JString<'a>,
) -> jstring {
    let playlist_id = arg(&mut env, &playlist_id);
    reply(&mut env, || async { page(parse::delete_playlist(&playlist_id).await) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_serialize_as_json() {
        let out = page(Ok::<_, anyhow::Error>(json!({"a": 1}))).unwrap();
        assert_eq!(out, json!({"a": 1}));
        assert!(page::<u8>(Err(anyhow::anyhow!("boom"))).is_err());
    }
}
