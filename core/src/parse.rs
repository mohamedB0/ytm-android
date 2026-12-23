//! Reading YouTube Music's InnerTube answers into the app's model: home, search, albums,
//! playlists and artists. Adapted from Aeri `src/ytm.rs`, GPL-3.0. When YouTube changes
//! a page's shape and something comes back empty, compare with that file first.

use anyhow::anyhow;
use serde_json::{Value, json};

use crate::api;
use crate::model::{Account, ArtistPage, Card, Chip, Collection, HomePage, Library, LikeState, Link, Lyrics, PlaylistChange, PlaylistMore, SearchResult, Shelf, ShelfKind, Target, Thumb, Track};

// ------------------------------------------------------------------------ home

pub async fn home(params: &str) -> anyhow::Result<HomePage> {
    let mut body = json!({ "browseId": "FEmusic_home" });
    if !params.is_empty() {
        body["params"] = json!(params);
    }
    let v = api::call("browse", body).await?;
    Ok(parse_home(&v))
}

fn parse_home(v: &Value) -> HomePage {
    let sec = &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"];
    let chips = arr(&sec["header"]["chipCloudRenderer"]["chips"])
        .iter()
        .map(|c| &c["chipCloudChipRenderer"])
        .filter(|c| !podcasts_chip(c))
        .filter_map(|c| {
            let selected = c["isSelected"].as_bool().unwrap_or(false);
            // A selected chip's own endpoint re-selects it; deselecting returns to the default feed.
            let ep = if selected { &c["onDeselectedCommand"] } else { &c["navigationEndpoint"] };
            Some(Chip { title: text(&c["text"])?, params: ep["browseEndpoint"]["params"].as_str().map(str::to_owned), selected })
        })
        .collect();
    HomePage { chips, shelves: shelves(&sec["contents"], false) }
}

/// Home's Podcasts chip: by its title in English, and in any language by what it selects.
/// Its params are `ggNC` and then one 6-byte entry a chip, in base64 8 characters each:
/// `SgQIDBAD` is chip 12, Podcasts, selected.
fn podcasts_chip(c: &Value) -> bool {
    let params = c["navigationEndpoint"]["browseEndpoint"]["params"].as_str().unwrap_or_default();
    text(&c["text"]).as_deref() == Some("Podcasts")
        || params.strip_prefix("ggNC").is_some_and(|p| p.as_bytes().chunks(8).any(|e| e == b"SgQIDBAD"))
}

// ----------------------------------------------------------------------- search

/// The `search` filters, as the chips on music.youtube.com's results set them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Songs,
    Albums,
    Artists,
    /// Playlists made by YouTube Music (not the community ones).
    Playlists,
    Videos,
}

impl Filter {
    pub fn from_key(key: &str) -> anyhow::Result<Filter> {
        Ok(match key {
            "songs" => Filter::Songs,
            "albums" => Filter::Albums,
            "artists" => Filter::Artists,
            "playlists" => Filter::Playlists,
            "videos" => Filter::Videos,
            _ => anyhow::bail!("unknown search filter: {key}"),
        })
    }

    fn params(&self) -> &'static str {
        match self {
            Filter::Songs => "EgWKAQIIAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Albums => "EgWKAQIYAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Artists => "EgWKAQIgAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
            Filter::Playlists => "EgeKAQQoADgBahIQAxAEEAkQDhAKEAUQERAQEBU%3D",
            Filter::Videos => "EgWKAQIQAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D",
        }
    }
}

pub async fn search(query: &str, filter: &str) -> anyhow::Result<SearchResult> {
    let filter = Filter::from_key(filter)?;
    let v = api::call("search", json!({ "query": query, "params": filter.params() })).await?;
    let (rows, continuation) = search_page_rows(&v);
    Ok(match filter {
        Filter::Songs | Filter::Videos => SearchResult {
            tracks: rows.iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect(),
            cards: Vec::new(),
            continuation,
        },
        _ => SearchResult {
            tracks: Vec::new(),
            cards: rows.iter().filter_map(|i| list_card(&i["musicResponsiveListItemRenderer"])).collect(),
            continuation,
        },
    })
}

/// A search answer's rows and next-page token. Filtered searches put their rows in one
/// shelf; a continuation comes back either as that shelf (`continuationContents`) or as
/// items to append to it, with the next token on its last item.
fn search_page_rows(v: &Value) -> (Vec<Value>, Option<String>) {
    let mut rows = Vec::new();
    let mut token = None;
    let sections = arr(
        &v["contents"]["tabbedSearchResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"],
    );
    if !sections.is_empty() {
        for s in sections {
            let shelf = &s["musicShelfRenderer"];
            if shelf.is_null() {
                continue;
            }
            let items = arr(&shelf["contents"]);
            rows.extend(items.iter().cloned());
            token = token.or_else(|| continuation(shelf)).or_else(|| item_token(items));
        }
        return (rows, token);
    }
    // A continuation: items to append to the shelf, or the next shelf itself.
    let appended = arr(&v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"]);
    if !appended.is_empty() {
        rows.extend(appended.iter().cloned());
        return (rows, item_token(appended));
    }
    let shelf = &v["continuationContents"]["musicShelfContinuation"];
    if !shelf.is_null() {
        let items = arr(&shelf["contents"]);
        rows.extend(items.iter().cloned());
        return (rows, continuation(shelf).or_else(|| item_token(items)));
    }
    (rows, None)
}

// ------------------------------------------------------------- albums, playlists

pub async fn album(id: &str) -> anyhow::Result<Collection> {
    let v = api::call("browse", json!({ "browseId": id })).await?;
    parse_album(&v, id).ok_or_else(|| anyhow!("YouTube Music returned an empty album"))
}

/// The header of an album or playlist page; your own playlists wrap it in an editable one.
fn header(two: &Value) -> Option<&Value> {
    let c = &two["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0];
    [&c["musicResponsiveHeaderRenderer"], &c["musicEditablePlaylistDetailHeaderRenderer"]["header"]["musicResponsiveHeaderRenderer"]]
        .into_iter()
        .find(|h| !h.is_null())
}

fn parse_album(v: &Value, id: &str) -> Option<Collection> {
    let two = &v["contents"]["twoColumnBrowseResultsRenderer"];
    let h = header(two)?;
    let title = text(&h["title"])?;
    let words: Vec<String> = runs(&h["subtitle"])
        .filter_map(|r| r["text"].as_str())
        .filter(|t| t.trim() != "•")
        .map(str::to_owned)
        .collect();
    let kind = words.first().cloned().unwrap_or_else(|| "Album".into());
    let year = words.iter().rev().find(|w| is_year(w)).cloned();
    let artists = links(&h["straplineTextOne"]);
    let names = artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
    let subtitle = [Some(kind), (!names.is_empty()).then_some(names), year].into_iter().flatten().collect::<Vec<_>>().join(" • ");
    let thumbs = thumbs(&h["thumbnail"]["musicThumbnailRenderer"]);
    let link = Link { name: title.clone(), id: Some(id.to_owned()) };
    let rows = arr(&two["secondaryContents"]["sectionListRenderer"]["contents"]).iter().flat_map(|s| arr(&s["musicShelfRenderer"]["contents"]));
    let tracks = rows
        .filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"]))
        .map(|t| album_song(t, &thumbs, &artists, &link))
        .collect();
    Some(Collection {
        id: id.to_owned(),
        kind: "album".to_owned(),
        title,
        subtitle,
        description: text(&h["description"]["musicDescriptionShelfRenderer"]["description"]),
        artists,
        thumbs,
        tracks,
        continuation: None,
        editable: false,
    })
}

/// An album's row, with what it leaves out because the header already says it.
fn album_song(mut t: Track, thumbs: &[Thumb], artists: &[Link], album: &Link) -> Track {
    if t.thumbs.is_empty() {
        t.thumbs = thumbs.to_vec();
    }
    if t.artists.is_empty() {
        t.artists = artists.to_vec();
    } else {
        fill_artist_profiles(&mut t.artists, artists);
    }
    t.album.get_or_insert_with(|| album.clone());
    t
}

fn fill_artist_profiles(artists: &mut [Link], profiles: &[Link]) {
    // A name the row also credits with a profile may be someone else of that name.
    let linked: Vec<String> = artists.iter().filter(|a| a.id.is_some()).map(|a| credit_name(&a.name)).collect();
    for artist in artists.iter_mut().filter(|artist| artist.id.is_none()) {
        if !linked.contains(&credit_name(&artist.name)) {
            artist.id = artist_profile(&artist.name, profiles).map(str::to_owned);
        }
    }
}

/// The profile credits of `name` link to, when they all name the same one. None when any
/// credit of that name has no profile: it may be another artist of the same name.
fn artist_profile<'a>(name: &str, profiles: &'a [Link]) -> Option<&'a str> {
    let name = credit_name(name);
    let mut ids = profiles.iter().filter(|profile| credit_name(&profile.name) == name).map(|profile| profile.id.as_deref());
    let first = ids.next()??;
    ids.all(|id| id == Some(first)).then_some(first)
}

/// A credited name as compared: case and spacing aside.
fn credit_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Library > Songs: the songs liked or saved, as a playlist-like page.
pub const LIBRARY_SONGS: &str = "FEmusic_liked_videos";

/// A playlist (including mixes), first page, and the token for the page after it.
pub async fn playlist(id: &str) -> anyhow::Result<Collection> {
    if id == LIBRARY_SONGS {
        anyhow::ensure!(api::signed_in(), "Sign in to see your liked songs");
        let v = api::call("browse", json!({ "browseId": LIBRARY_SONGS })).await?;
        return Ok(parse_library_songs(&v, LIBRARY_SONGS, "Liked songs"));
    }
    let v = api::call("browse", json!({ "browseId": format!("VL{id}") })).await?;
    let Some((mut pl, _token, count)) = parse_playlist(&v, id) else {
        anyhow::bail!("YouTube Music returned an empty playlist");
    };
    // Mixes (RD…) continue without end: stop at the length the header gives, or at 500.
    let limit = if id.starts_with("RD") { count.map_or(500, |c| c as usize) } else { usize::MAX };
    pl.tracks.truncate(limit);
    if pl.tracks.len() >= limit {
        pl.continuation = None;
    }
    Ok(pl)
}

/// The playlist page after `token`: its songs and the next token.
pub async fn playlist_more(token: &str) -> anyhow::Result<PlaylistMore> {
    let v = api::call("browse", json!({ "continuation": token })).await?;
    let (tracks, continuation) = playlist_continuation(&v).ok_or_else(|| anyhow!("a playlist page with no songs list"))?;
    Ok(PlaylistMore { tracks, continuation })
}

/// The page, the next page's token, and the song count from the header.
fn parse_playlist(v: &Value, id: &str) -> Option<(Collection, Option<String>, Option<u64>)> {
    let two = &v["contents"]["twoColumnBrowseResultsRenderer"];
    let h = header(two)?;
    let first = &two["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"][0];
    let editable = !first["musicEditablePlaylistDetailHeaderRenderer"].is_null();
    let shelf = &two["secondaryContents"]["sectionListRenderer"]["contents"][0];
    let shelf = if shelf["musicPlaylistShelfRenderer"].is_null() { &shelf["musicShelfRenderer"] } else { &shelf["musicPlaylistShelfRenderer"] };
    let (tracks, token) = list_page(arr(&shelf["contents"]));
    let token = token.or_else(|| continuation(shelf));
    // The owner: a channel avatar row on newer pages, a strapline on older ones.
    let face = &h["facepile"]["avatarStackViewModel"];
    let owner = face["text"]["content"].as_str().map(|name| Link {
        name: name.to_owned(),
        id: face["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"]["browseEndpoint"]["browseId"]
            .as_str()
            .map(str::to_owned),
    });
    let owners: Vec<Link> = owner.into_iter().chain(links(&h["straplineTextOne"])).collect();
    let count = song_count(&h["secondSubtitle"]).or(Some(tracks.len() as u64));
    let thumb = &h["thumbnail"];
    let thumb = if thumb["musicThumbnailRenderer"].is_null() { &thumb["croppedSquareThumbnailRenderer"] } else { &thumb["musicThumbnailRenderer"] };
    let title = text(&h["title"])?;
    let subtitle = owners.first().map(|o| o.name.clone()).unwrap_or_default();
    Some((
        Collection {
            id: id.to_owned(),
            kind: "playlist".to_owned(),
            title,
            subtitle,
            description: text(&h["description"]["musicDescriptionShelfRenderer"]["description"]),
            artists: owners.into_iter().filter(|o| o.id.is_some()).collect(),
            thumbs: thumbs(thumb),
            tracks,
            continuation: token.clone(),
            editable,
        },
        token,
        count,
    ))
}

/// A next page's songs; none when it isn't a page of songs.
fn playlist_continuation(v: &Value) -> Option<(Vec<Track>, Option<String>)> {
    let items = &v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"];
    if !items.is_null() {
        return Some(list_page(arr(items)));
    }
    let cont = &v["continuationContents"];
    let shelf = if cont["musicPlaylistShelfContinuation"].is_null() { &cont["musicShelfContinuation"] } else { &cont["musicPlaylistShelfContinuation"] };
    if shelf.is_null() {
        return None;
    }
    let (tracks, token) = list_page(arr(&shelf["contents"]));
    Some((tracks, token.or_else(|| continuation(shelf))))
}

/// A row YouTube Music shows greyed out and won't play: a video that was hidden, made
/// private or deleted, or one this account or country can't have.
fn greyed_out(row: &Value) -> bool {
    row["musicItemRendererDisplayPolicy"].as_str() == Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT")
}

/// Song rows and the token for the next page when the list continues. Rows that can't be
/// played are left out, as YouTube hides them.
fn list_page(items: &[Value]) -> (Vec<Track>, Option<String>) {
    let tracks = items
        .iter()
        .filter_map(|i| {
            let r = &i["musicResponsiveListItemRenderer"];
            if r.is_null() || greyed_out(r) {
                return None;
            }
            list_item(r)
        })
        .collect();
    (tracks, item_token(items))
}

// ----------------------------------------------------------------------- lyrics

/// The lyrics YouTube Music shows on a song's Lyrics tab, as plain text.
pub async fn lyrics(video_id: &str) -> anyhow::Result<Lyrics> {
    let watch = api::call("next", json!({ "videoId": video_id })).await?;
    let Some(id) = lyrics_tab_id(&watch) else { return Ok(Lyrics::default()) };
    let page = api::call("browse", json!({ "browseId": id })).await?;
    Ok(Lyrics { text: parse_lyrics(&page) })
}

/// The Lyrics tab's browse id (`MPLY...`), whatever language the tab's title is in.
fn lyrics_tab_id(watch: &Value) -> Option<&str> {
    let tabs = &watch["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"];
    arr(tabs)
        .iter()
        .filter_map(|t| t["tabRenderer"]["endpoint"]["browseEndpoint"]["browseId"].as_str())
        .find(|id| id.starts_with("MPLY"))
}

fn parse_lyrics(page: &Value) -> String {
    arr(&page["contents"]["sectionListRenderer"]["contents"])
        .iter()
        .flat_map(|s| arr(&s["musicDescriptionShelfRenderer"]["description"]["runs"]))
        .filter_map(|r| r["text"].as_str())
        .collect()
}

// ------------------------------------------------------------------- rating/edits

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rating {
    Like,
    Dislike,
    Indifferent,
}

impl Rating {
    fn from_status(status: &Value) -> Option<Self> {
        match status.as_str()? {
            "DISLIKE" => Some(Self::Dislike),
            "LIKE" => Some(Self::Like),
            "INDIFFERENT" => Some(Self::Indifferent),
            _ => None,
        }
    }
}

/// Whether the signed-in account likes `video_id`.
pub async fn song_rating(video_id: &str) -> anyhow::Result<LikeState> {
    anyhow::ensure!(api::signed_in(), "Sign in to like songs");
    let v = api::call("next", json!({ "videoId": video_id, "isAudioOnly": true })).await?;
    Ok(LikeState { liked: matches!(parse_rating(&v, video_id), Some(Rating::Like)) })
}

fn parse_rating(v: &Value, video_id: &str) -> Option<Rating> {
    let overlay = &v["playerOverlays"]["playerOverlayRenderer"];
    // The segmented player buttons use the current upload's rating entity.
    if v["currentVideoEndpoint"]["watchEndpoint"]["videoId"].as_str() == Some(video_id)
        && let Some(rating) = arr(&overlay["videoActionBar"]["videoActionBarViewModel"]["buttons"]).iter().find_map(|button| {
            let button = button.get("buttonViewModel").unwrap_or(button);
            let like = &button["segmentedLikeDislikeButtonViewModel"]["likeButtonViewModel"];
            let like = like.get("likeButtonViewModel").unwrap_or(like);
            let entity = &like["likeStatusEntity"];
            let updated = like["likeStatusEntityKey"].as_str().or_else(|| entity["key"].as_str()).and_then(|key| {
                arr(&v["frameworkUpdates"]["entityBatchUpdate"]["mutations"]).iter().rev().find_map(|mutation| {
                    let rating = &mutation["payload"]["likeStatusEntity"];
                    (rating["key"].as_str() == Some(key)).then(|| Rating::from_status(&rating["likeStatus"])).flatten()
                })
            });
            updated.or_else(|| Rating::from_status(&entity["likeStatus"]))
        })
    {
        return Some(rating);
    }
    // Older player overlays carry the target and rating directly.
    arr(&overlay["actions"]).iter().find_map(|a| {
        let button = &a["likeButtonRenderer"];
        (button["target"]["videoId"].as_str() == Some(video_id)).then(|| Rating::from_status(&button["likeStatus"])).flatten()
    })
}

/// Like or un-like a song for the signed-in account.
pub async fn set_like(video_id: &str, like: bool) -> anyhow::Result<LikeState> {
    anyhow::ensure!(api::signed_in(), "Sign in to like songs");
    let endpoint = if like { "like/like" } else { "like/removelike" };
    write(endpoint, json!({ "target": { "videoId": video_id } })).await?;
    Ok(LikeState { liked: like })
}

/// Add a song to one of the signed-in account's playlists, skipping duplicates.
pub async fn add_to_playlist(playlist_id: &str, video_id: &str) -> anyhow::Result<PlaylistChange> {
    anyhow::ensure!(api::signed_in(), "Sign in to edit playlists");
    let body = json!({
        "playlistId": playlist_id,
        "actions": [{
            "action": "ACTION_ADD_VIDEO",
            "addedVideoId": video_id,
            "dedupeOption": "DEDUPE_OPTION_DROP_DUPLICATE",
        }],
    });
    write("browse/edit_playlist", body).await?;
    Ok(PlaylistChange { playlist_id: playlist_id.to_owned() })
}

/// Create a private playlist named `title` holding `video_id`.
pub async fn create_playlist(title: &str, video_id: &str) -> anyhow::Result<PlaylistChange> {
    anyhow::ensure!(api::signed_in(), "Sign in to edit playlists");
    let title: String = title.trim().chars().filter(|c| !matches!(c, '<' | '>')).collect();
    anyhow::ensure!(!title.is_empty(), "Name the playlist first");
    let body = json!({ "title": title, "description": "", "privacyStatus": "PRIVATE", "videoIds": [video_id] });
    let value = write("playlist/create", body).await?;
    let id = value["playlistId"].as_str().ok_or_else(|| anyhow!("YouTube Music did not return a playlist"))?;
    Ok(PlaylistChange { playlist_id: id.to_owned() })
}

/// Remove the playlist row `set_video_id` (holding `video_id`) from a playlist.
pub async fn remove_from_playlist(playlist_id: &str, video_id: &str, set_video_id: &str) -> anyhow::Result<PlaylistChange> {
    anyhow::ensure!(api::signed_in(), "Sign in to edit playlists");
    anyhow::ensure!(!playlist_id.is_empty() && !video_id.is_empty() && !set_video_id.is_empty(), "This song can't be removed from the playlist");
    let body = json!({
        "playlistId": playlist_id,
        "actions": [{
            "action": "ACTION_REMOVE_VIDEO",
            "removedVideoId": video_id,
            "setVideoId": set_video_id,
        }],
    });
    write("browse/edit_playlist", body).await?;
    Ok(PlaylistChange { playlist_id: playlist_id.to_owned() })
}

/// Rename one of the signed-in account's playlists.
pub async fn rename_playlist(playlist_id: &str, title: &str) -> anyhow::Result<PlaylistChange> {
    anyhow::ensure!(api::signed_in(), "Sign in to edit playlists");
    let title: String = title.trim().chars().filter(|c| !matches!(c, '<' | '>')).collect();
    anyhow::ensure!(!title.is_empty(), "Name the playlist first");
    let body = json!({
        "playlistId": playlist_id,
        "actions": [{ "action": "ACTION_SET_PLAYLIST_NAME", "playlistName": title }],
    });
    write("browse/edit_playlist", body).await?;
    Ok(PlaylistChange { playlist_id: playlist_id.to_owned() })
}

/// Delete one of the signed-in account's own playlists.
pub async fn delete_playlist(playlist_id: &str) -> anyhow::Result<PlaylistChange> {
    anyhow::ensure!(api::signed_in(), "Sign in to edit playlists");
    let id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
    write("playlist/delete", json!({ "playlistId": id })).await?;
    Ok(PlaylistChange { playlist_id: playlist_id.to_owned() })
}

/// Check the response here so a rejected edit never looks successful in the UI.
async fn write(endpoint: &str, body: Value) -> anyhow::Result<Value> {
    let value = api::call(endpoint, body).await?;
    if value["status"].as_str().is_some_and(|s| !s.contains("SUCCEEDED") && s != "SUCCESS") {
        anyhow::bail!("YouTube Music rejected the change");
    }
    Ok(value)
}

// ----------------------------------------------------------------------- library

const SAVED_PLAYLISTS_TOKEN: &str = "4qmFsgIrEhdGRW11c2ljX2xpa2VkX3BsYXlsaXN0cxoQZ2dNR0tnUUlBQkFCb0FZQg%3D%3D";
const SAVED_ALBUMS_TOKEN: &str = "4qmFsgIoEhRGRW11c2ljX2xpa2VkX2FsYnVtcxoQZ2dNR0tnUUlBQkFCb0FZQg%3D%3D";

/// The signed-in account's saved playlists, saved albums and subscribed artists.
pub async fn library() -> anyhow::Result<Library> {
    anyhow::ensure!(api::signed_in(), "Sign in to see your library");
    let (playlists, albums, artists) = tokio::join!(saved(SAVED_PLAYLISTS_TOKEN), saved(SAVED_ALBUMS_TOKEN), subscribed_artists());
    if playlists.is_err() && albums.is_err() && artists.is_err() {
        return Err(playlists.unwrap_err());
    }
    Ok(Library {
        playlists_failed: playlists.is_err(),
        albums_failed: albums.is_err(),
        artists_failed: artists.is_err(),
        playlists: playlists.unwrap_or_default(),
        albums: albums.unwrap_or_default(),
        artists: artists.unwrap_or_default(),
    })
}

/// A saved-playlists or saved-albums grid, starting from its fixed token and following pages.
async fn saved(token: &str) -> anyhow::Result<Vec<Card>> {
    let v = api::call("browse", json!({ "continuation": token })).await?;
    let sections = arr(&v["continuationContents"]["sectionListContinuation"]["contents"]);
    let mut cards = grid_cards(sections);
    let mut token = sections.iter().find_map(|s| grid_next(&s["gridRenderer"]));
    for _ in 0..100 {
        let Some(t) = token.take() else { break };
        let v = match api::call("browse", json!({ "continuation": t })).await {
            Ok(v) => v,
            Err(_) => break,
        };
        let (more, next) = grid_continuation(&v);
        if more.is_empty() {
            break;
        }
        cards.extend(more);
        token = next;
    }
    Ok(cards)
}

fn grid_cards(sections: &[Value]) -> Vec<Card> {
    sections
        .iter()
        .flat_map(|s| arr(&s["gridRenderer"]["items"]))
        .filter_map(|i| two_row(&i["musicTwoRowItemRenderer"]))
        .collect()
}

fn grid_continuation(v: &Value) -> (Vec<Card>, Option<String>) {
    let appended = &v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"];
    if let Some(items) = appended.as_array() {
        return (two_rows(items), item_token(items));
    }
    let grid = &v["continuationContents"]["gridContinuation"];
    match grid["items"].as_array() {
        Some(items) => (two_rows(items), grid_next(grid)),
        None => (Vec::new(), None),
    }
}

fn grid_next(grid: &Value) -> Option<String> {
    continuation(grid).or_else(|| item_token(arr(&grid["items"])))
}

/// Artists the account subscribes to, listed row by row with a continuation.
async fn subscribed_artists() -> anyhow::Result<Vec<Card>> {
    let v = api::call("browse", json!({ "browseId": "FEmusic_library_corpus_artists" })).await?;
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let Some(shelf) = sections.iter().map(|s| &s["musicShelfRenderer"]).find(|s| !s.is_null()) else {
        return Ok(Vec::new());
    };
    let items = arr(&shelf["contents"]);
    let mut cards = list_cards(items);
    let mut token = continuation(shelf).or_else(|| item_token(items));
    for _ in 0..100 {
        let Some(t) = token.take() else { break };
        let v = match api::call("browse", json!({ "continuation": t })).await {
            Ok(v) => v,
            Err(_) => break,
        };
        let (more, next) = shelf_continuation(&v);
        if more.is_empty() {
            break;
        }
        cards.extend(more);
        token = next;
    }
    Ok(cards)
}

fn shelf_continuation(v: &Value) -> (Vec<Card>, Option<String>) {
    let appended = arr(&v["onResponseReceivedActions"][0]["appendContinuationItemsAction"]["continuationItems"]);
    if !appended.is_empty() {
        return (list_cards(appended), item_token(appended));
    }
    let more = &v["continuationContents"]["musicShelfContinuation"];
    (list_cards(arr(&more["contents"])), continuation(more))
}

fn list_cards(items: &[Value]) -> Vec<Card> {
    items.iter().filter_map(|i| list_card(&i["musicResponsiveListItemRenderer"])).collect()
}

fn parse_library_songs(v: &Value, id: &str, title: &str) -> Collection {
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let shelf = sections.iter().map(|s| &s["musicShelfRenderer"]).find(|s| !s.is_null());
    let (tracks, token) = shelf.map(|s| list_page(arr(&s["contents"]))).unwrap_or_default();
    let token = token.or_else(|| shelf.and_then(continuation));
    let thumbs = tracks.first().map(|t| t.thumbs.clone()).unwrap_or_default();
    Collection {
        id: id.to_owned(),
        kind: "playlist".to_owned(),
        title: title.to_owned(),
        thumbs,
        tracks,
        continuation: token,
        ..Default::default()
    }
}

/// The signed-in account's name and photo, as its account menu shows them.
pub async fn account() -> anyhow::Result<Account> {
    anyhow::ensure!(api::signed_in(), "Sign in to see your account");
    let v = api::call("account/account_menu", json!({})).await?;
    let h = find_key(&v, "activeAccountHeaderRenderer").ok_or_else(|| anyhow!("YouTube Music returned no account menu"))?;
    Ok(Account {
        name: text(&h["accountName"]),
        photo: arr(&h["accountPhoto"]["thumbnails"]).last().and_then(|t| t["url"].as_str()).map(str::to_owned),
    })
}

fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find_key(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_key(x, key)),
        _ => None,
    }
}

// ----------------------------------------------------------------------- artists

pub async fn artist(id: &str) -> anyhow::Result<ArtistPage> {
    let v = api::call("browse", json!({ "browseId": id })).await?;
    parse_artist(&v, id).ok_or_else(|| anyhow!("YouTube Music returned an empty artist page"))
}

fn parse_artist(v: &Value, id: &str) -> Option<ArtistPage> {
    let h = ["musicImmersiveHeaderRenderer", "musicVisualHeaderRenderer"].iter().map(|k| &v["header"][*k]).find(|h| !h.is_null())?;
    let name = text(&h["title"])?;
    let sub = &h["subscriptionButton"]["subscribeButtonRenderer"];
    let subscribers = text(&sub["subscriberCountText"]).or_else(|| text(&sub["shortSubscriberCountText"])).and_then(|t| count(&t));
    let sections = arr(&v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]["sectionListRenderer"]["contents"]);
    let me = Link { name: name.clone(), id: Some(id.to_owned()) };
    let mut page = ArtistPage {
        id: id.to_owned(),
        name,
        description: description(&h["description"]),
        banner: thumbs(&h["thumbnail"]["musicThumbnailRenderer"]),
        subscribers,
        top: Vec::new(),
        top_playlist: None,
        albums: Vec::new(),
        singles: Vec::new(),
        playlists: Vec::new(),
        similar: Vec::new(),
    };
    for s in sections {
        let shelf = &s["musicShelfRenderer"];
        if !shelf.is_null() && page.top.is_empty() {
            page.top = arr(&shelf["contents"]).iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect();
            let ep = if shelf["bottomEndpoint"].is_null() { &shelf["title"]["runs"][0]["navigationEndpoint"] } else { &shelf["bottomEndpoint"] };
            page.top_playlist = ep["browseEndpoint"]["browseId"].as_str().map(|b| b.strip_prefix("VL").unwrap_or(b).to_owned());
            continue;
        }
        if page.description.is_none() {
            page.description = description(&s["musicDescriptionShelfRenderer"]["description"]);
        }
        let carousel = &s["musicCarouselShelfRenderer"];
        let carousel_header = &carousel["header"]["musicCarouselShelfBasicHeaderRenderer"];
        let title = text(&carousel_header["title"]).unwrap_or_default();
        let cards = two_rows(arr(&carousel["contents"]));
        let single = title.starts_with("Single");
        for card in cards {
            match card.target {
                Target::Album { .. } => {
                    let card = artist_release_card(card, &me, single);
                    if single {
                        page.singles.push(card);
                    } else {
                        page.albums.push(card);
                    }
                }
                Target::Playlist { .. } => page.playlists.push(card),
                Target::Artist { .. } => page.similar.push(card),
                Target::Song { .. } => {}
            }
        }
    }
    Some(page)
}

/// A release card on an artist's page: "Album • 2020" / "Single • 2025", the artist left
/// out of its subtitle since the page is theirs.
fn artist_release_card(mut card: Card, artist: &Link, single: bool) -> Card {
    let fallback = if single { "Single" } else { "Album" };
    let (kind, rest) = card.subtitle.split_once(" • ").unwrap_or((fallback, &card.subtitle));
    card.subtitle = [kind, rest].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • ");
    if card.links.is_empty() {
        card.links = vec![artist.clone()];
    }
    card
}

// ------------------------------------------------------------------------ parsing

fn continuation(sec: &Value) -> Option<String> {
    sec["continuations"][0]["nextContinuationData"]["continuation"].as_str().map(str::to_owned)
}

/// The token of a trailing "load more" item: its command, or one of several.
fn item_token(items: &[Value]) -> Option<String> {
    items.iter().find_map(|i| {
        let more = &i["continuationItemRenderer"]["continuationEndpoint"];
        let commands = arr(&more["commandExecutorCommand"]["commands"]);
        std::iter::once(more)
            .chain(commands)
            .find_map(|c| c["continuationCommand"]["token"].as_str())
            .map(str::to_owned)
    })
}

fn two_rows(items: &[Value]) -> Vec<Card> {
    items.iter().filter_map(|i| two_row(&i["musicTwoRowItemRenderer"])).collect()
}

fn shelves(contents: &Value, include_videos: bool) -> Vec<Shelf> {
    // YouTube Music can send the Speed dial in both its old carousel and the newer grid
    // while it rolls the grid out; one shelf is kept, the grid's.
    let parsed: Vec<(bool, Shelf)> = arr(contents)
        .iter()
        .filter_map(|s| {
            let g = &s["musicGridCarouselShelfViewModel"];
            let grid = g.is_object();
            let shelf = if grid { grid_shelf(g, include_videos) } else { shelf(s, include_videos) };
            shelf.map(|shelf| (grid, shelf))
        })
        .collect();
    let grid_speed_dial = parsed.iter().any(|(grid, shelf)| *grid && shelf.title.eq_ignore_ascii_case("speed dial"));
    parsed
        .into_iter()
        .filter(|(grid, shelf)| *grid || !(grid_speed_dial && shelf.title.eq_ignore_ascii_case("speed dial")))
        .map(|(_, shelf)| shelf)
        .collect()
}

/// Whether a `musicGridCarouselShelfViewModel` is the Speed dial: its headline says so
/// (in the feed's language) or its items are typed as Speed dial entries.
fn grid_is_speed_dial(g: &Value) -> bool {
    let headline = g["header"]["sectionHeaderViewModel"]["headline"]["content"].as_str().unwrap_or_default();
    headline.eq_ignore_ascii_case("speed dial")
        || arr(&g["contents"]).iter().any(|i| i["lockupViewModel"]["contentType"].as_str() == Some("LOCKUP_CONTENT_TYPE_SPEED_DIAL"))
}

/// A shelf YouTube Music sends in its view-model form (`musicGridCarouselShelfViewModel`),
/// which the web client uses for the Speed dial: a title above lockup cards whose tap
/// command names the song, album, playlist or artist.
fn grid_shelf(g: &Value, include_videos: bool) -> Option<Shelf> {
    let speed_dial = grid_is_speed_dial(g);
    let headline = g["header"]["sectionHeaderViewModel"]["headline"]["content"].as_str().filter(|t| !t.is_empty());
    let title = match headline {
        Some(t) => t.to_owned(),
        None if speed_dial => "Speed dial".to_owned(),
        None => return None,
    };
    let cards: Vec<Card> = arr(&g["contents"]).iter().filter_map(|i| lockup_card(&i["lockupViewModel"])).collect();
    let cards = if include_videos {
        cards
    } else {
        let kept: Vec<Card> = cards.iter().filter(|c| !matches!(&c.target, Target::Song { track: t } if t.has_video())).cloned().collect();
        // Like Listen again's carousel: videos stay when nothing else would be left.
        if !kept.is_empty() || !speed_dial { kept } else { cards }
    };
    (!cards.is_empty()).then_some(Shelf { title, strapline: None, kind: ShelfKind::Cards { cards } })
}

/// A lockup view model as a card: its title, the metadata line beneath (and the artist
/// links in it), its thumbnails, and the page or song its tap command opens.
fn lockup_card(r: &Value) -> Option<Card> {
    let title = r["metadata"]["lockupMetadataViewModel"]["title"]["content"].as_str().filter(|t| !t.is_empty())?;
    let tap = &r["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"];
    if tap.is_null() {
        return None;
    }
    let parts: Vec<&Value> = arr(&r["metadata"]["lockupMetadataViewModel"]["metadata"]["contentMetadataViewModel"]["metadataRows"])
        .iter()
        .flat_map(|row| arr(&row["metadataParts"]))
        .collect();
    let subtitle = parts
        .iter()
        .filter_map(|p| p["text"]["content"].as_str())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" • ");
    let links: Vec<Link> = parts.iter().flat_map(|p| lockup_links(&p["text"])).collect();
    let thumbs = lockup_thumbs(r);
    let target = lockup_target(tap, title, &thumbs, &links, lockup_explicit(&r["metadata"]))?;
    let round = matches!(target, Target::Artist { .. });
    Some(Card { title: title.to_owned(), subtitle, thumbs, target, round, links })
}

/// The artists linked in a lockup's text ("A & B"), each named by the part of it their
/// command covers.
fn lockup_links(text: &Value) -> Vec<Link> {
    let Some(content) = text["content"].as_str() else { return Vec::new() };
    let runs = arr(&text["commandRuns"]);
    runs.iter()
        .filter_map(|run| {
            let be = &run["onTap"]["innertubeCommand"]["browseEndpoint"];
            let pt = be["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str();
            if !matches!(pt, Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL")) {
                return None;
            }
            // Without a usable range, a lone command is the whole text's.
            let name = run_text(content, run).or_else(|| (runs.len() == 1).then(|| content.to_owned()))?;
            Some(Link { name, id: be["browseId"].as_str().map(str::to_owned) })
        })
        .collect()
}

/// The part of `content` a command run covers. Its range counts UTF-16 code units.
fn run_text(content: &str, run: &Value) -> Option<String> {
    let at = |key: &str| run[key].as_u64().and_then(|n| usize::try_from(n).ok());
    let start = at("startIndex")?;
    let end = start.checked_add(at("length")?)?;
    let units: Vec<u16> = content.encode_utf16().collect();
    String::from_utf16(units.get(start..end)?).ok().filter(|name| !name.is_empty())
}

/// Whether a lockup's metadata carries the explicit badge, wherever in it that sits.
fn lockup_explicit(metadata: &Value) -> bool {
    match metadata {
        Value::String(s) => s == "MUSIC_EXPLICIT_BADGE",
        Value::Object(m) => m.values().any(lockup_explicit),
        Value::Array(a) => a.iter().any(lockup_explicit),
        _ => false,
    }
}

fn lockup_thumbs(r: &Value) -> Vec<Thumb> {
    let image = &r["contentImage"];
    let sources = image["thumbnailViewModel"]["image"]["sources"].as_array().or_else(|| {
        image["collectionThumbnailViewModel"]["primaryThumbnail"]["thumbnailViewModel"]["image"]["sources"].as_array()
    });
    sources
        .into_iter()
        .flatten()
        .filter_map(|t| {
            Some(Thumb {
                url: t["url"].as_str()?.to_owned(),
                width: t["width"].as_u64().unwrap_or(0) as u32,
                height: t["height"].as_u64().unwrap_or(0) as u32,
            })
        })
        .collect()
}

fn lockup_target(tap: &Value, title: &str, thumbs: &[Thumb], artists: &[Link], explicit: bool) -> Option<Target> {
    if let Some(id) = tap["watchEndpoint"]["videoId"].as_str().filter(|id| !id.is_empty()) {
        return Some(Target::Song {
            track: Track {
                id: id.to_owned(),
                title: title.to_owned(),
                artists: artists.to_vec(),
                album: None,
                duration: None,
                thumbs: thumbs.to_vec(),
                track_nr: None,
                plays: None,
                music_video: music_video(&[tap]),
                video: has_video(&[tap]),
                explicit,
                set_video_id: None,
            },
        });
    }
    if let Some(id) = tap["watchPlaylistEndpoint"]["playlistId"].as_str().filter(|id| !id.is_empty()) {
        return Some(Target::Playlist { id: id.to_owned() });
    }
    target(tap)
}

fn shelf(s: &Value, include_videos: bool) -> Option<Shelf> {
    let r = &s["musicCarouselShelfRenderer"];
    if r.is_null() {
        return None;
    }
    let h = &r["header"]["musicCarouselShelfBasicHeaderRenderer"];
    let title = text(&h["title"])?;
    let strapline = text(&h["strapline"]);
    // The speed dial opens Listen again from its More button, and sometimes from its title.
    // The title is translated, so the id is what tells it apart.
    let listen_again = |ep: &Value| ep["browseEndpoint"]["browseId"].as_str() == Some("FEmusic_listen_again");
    let speed_dial = page_type(&h["thumbnail"]["musicThumbnailRenderer"]["onTap"]) == Some("MUSIC_PAGE_TYPE_USER_CHANNEL")
        || listen_again(&h["moreContentButton"]["buttonRenderer"]["navigationEndpoint"])
        || listen_again(&h["title"]["runs"][0]["navigationEndpoint"]);
    // Music videos stay out of the feed while "Show music videos on Home" is off, which
    // empties a shelf of nothing but videos. Quick picks and Recommended songs hold song
    // rows that YouTube Music types as videos; they play as audio like any song, so only
    // the video cards are dropped.
    let raw = arr(&r["contents"]);
    let mut items: Vec<&Value> = raw.iter().filter(|i| include_videos || !is_video(i) || !i["musicResponsiveListItemRenderer"].is_null()).collect();
    if items.is_empty() && speed_dial {
        items = raw.iter().collect();
    }
    let kind = if items.iter().any(|i| !i["musicResponsiveListItemRenderer"].is_null()) {
        let tracks: Vec<Track> = items.iter().filter_map(|i| list_item(&i["musicResponsiveListItemRenderer"])).collect();
        let rows = r["numItemsPerColumn"].as_str().and_then(|n| n.parse().ok()).unwrap_or(4);
        ShelfKind::Songs { tracks, rows }
    } else {
        ShelfKind::Cards { cards: items.iter().filter_map(|i| two_row(&i["musicTwoRowItemRenderer"])).collect() }
    };
    let empty = match &kind {
        ShelfKind::Cards { cards } => cards.is_empty(),
        ShelfKind::Songs { tracks, .. } => tracks.is_empty(),
    };
    (!empty).then_some(Shelf { title, strapline, kind })
}

/// A square/round card (album, playlist, artist, or a song shown as a card).
fn two_row(r: &Value) -> Option<Card> {
    let title = text(&r["title"])?;
    let subtitle = text(&r["subtitle"]).unwrap_or_default();
    let thumbs = thumbs(&r["thumbnailRenderer"]["musicThumbnailRenderer"]);
    let nav = &r["navigationEndpoint"];
    let target = if let Some(video_id) = nav["watchEndpoint"]["videoId"].as_str() {
        Target::Song {
            track: Track {
                id: video_id.to_owned(),
                title: title.clone(),
                artists: artist_links(&r["subtitle"]),
                album: None,
                duration: None,
                thumbs: thumbs.clone(),
                track_nr: None,
                plays: None,
                music_video: music_video(&[nav]),
                video: has_video(&[nav]),
                explicit: explicit(&r["subtitleBadges"]),
                set_video_id: None,
            },
        }
    } else if let Some(playlist) = nav["watchPlaylistEndpoint"]["playlistId"].as_str() {
        Target::Playlist { id: playlist.to_owned() }
    } else {
        target(nav)?
    };
    let round = matches!(target, Target::Artist { .. });
    Some(Card { title, subtitle, thumbs, target, round, links: artist_links(&r["subtitle"]) })
}

/// What a browse endpoint opens.
fn target(nav: &Value) -> Option<Target> {
    let id = nav["browseEndpoint"]["browseId"].as_str()?.to_owned();
    Some(match page_type(nav)? {
        "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK" => Target::Album { id },
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" => Target::Artist { id },
        "MUSIC_PAGE_TYPE_LIBRARY_ARTIST" => Target::Artist { id: id.strip_prefix("MPLA").unwrap_or(&id).to_owned() },
        "MUSIC_PAGE_TYPE_PLAYLIST" => Target::Playlist { id: id.strip_prefix("VL").unwrap_or(&id).to_owned() },
        _ => return None,
    })
}

/// A list row that opens a page rather than playing (search results, chart artists).
fn list_card(r: &Value) -> Option<Card> {
    let target = target(&r["navigationEndpoint"])?;
    let col = |i: usize| &r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let title = text(col(0))?;
    let detail = col(1);
    let line: String = runs(detail).filter_map(|r| r["text"].as_str()).collect();
    let mut parts: Vec<&str> = line.split(" • ").filter(|p| !p.is_empty()).collect();
    // Search rows lead with the kind ("Artist • 239M monthly audience", "アーティスト • …"),
    // unlinked and in the language asked for; a card shows it already.
    let unlinked_first = runs(detail).next().is_some_and(|r| r["navigationEndpoint"].is_null());
    if matches!(target, Target::Artist { .. }) && parts.len() >= 2 && unlinked_first {
        parts.remove(0);
    }
    let subtitle = match &target {
        Target::Playlist { .. } => std::iter::once("Playlist").chain(parts.iter().copied().filter(|p| *p != "Playlist")).collect::<Vec<_>>().join(" • "),
        Target::Artist { .. } if parts.is_empty() => "Artist".into(),
        _ => parts.join(" • "),
    };
    let round = matches!(target, Target::Artist { .. });
    Some(Card { title, subtitle, thumbs: thumbs(&r["thumbnail"]["musicThumbnailRenderer"]), target, round, links: artist_links(detail) })
}

/// A song row (playlists, search, album tracks, Quick picks).
/// Music videos and other uploaded videos (not songs). Feeds drop them; playlists keep
/// what you put there.
fn is_video(item: &Value) -> bool {
    // Only where the item itself plays: a playlist card can hold its first video's type too.
    let (two, row) = (&item["musicTwoRowItemRenderer"], &item["musicResponsiveListItemRenderer"]);
    let own = [&two["navigationEndpoint"], &row["overlay"], &row["flexColumns"][0], &item["navigationEndpoint"]];
    has_video(&own)
}

/// A video of any kind (an official music video, a channel's upload), not a song.
fn has_video(parts: &[&Value]) -> bool {
    matches!(video_type(parts), Some("MUSIC_VIDEO_TYPE_OMV" | "MUSIC_VIDEO_TYPE_UGC" | "MUSIC_VIDEO_TYPE_OFFICIAL_SOURCE_MUSIC"))
}

/// The first `musicVideoType` under these parts of an item.
fn video_type<'a>(parts: &[&'a Value]) -> Option<&'a str> {
    fn find(v: &Value) -> Option<&str> {
        match v {
            Value::Object(m) => m.get("musicVideoType").and_then(Value::as_str).or_else(|| m.values().find_map(find)),
            Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    parts.iter().find_map(|p| find(p))
}

/// An official music video (the label's upload of a song with its video), not the song
/// itself, a user upload or a cover.
fn music_video(parts: &[&Value]) -> bool {
    video_type(parts) == Some("MUSIC_VIDEO_TYPE_OMV")
}

/// Marked explicit: an "E" among the item's badges (rows' `badges`, cards' `subtitleBadges`).
fn explicit(badges: &Value) -> bool {
    arr(badges).iter().any(|b| b["musicInlineBadgeRenderer"]["icon"]["iconType"] == "MUSIC_EXPLICIT_BADGE")
}

fn list_item(r: &Value) -> Option<Track> {
    let cols = arr(&r["flexColumns"]);
    let col = |i: usize| cols.get(i).map(|c| &c["musicResponsiveListItemFlexColumnRenderer"]["text"]);
    let title_col = col(0)?;
    let title = text(title_col)?;
    let id = r["playlistItemData"]["videoId"]
        .as_str()
        .or_else(|| runs(title_col).find_map(|run| run["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str()))?
        .to_owned();
    // Removing a song takes the row's own id: a playlist can hold the same song twice.
    let set_video_id = r["playlistItemData"]["playlistSetVideoId"]
        .as_str()
        .or_else(|| r["playlistSetVideoId"].as_str())
        .or_else(|| runs(title_col).find_map(|run| run["navigationEndpoint"]["watchEndpoint"]["playlistSetVideoId"].as_str()))
        .filter(|set| !set.is_empty())
        .map(str::to_owned);
    // The second column starts with the artists ("A & B", linked or not), then on
    // search rows " • Album • 3:22"; the rest hold plays, album and so on.
    let mut artists = Vec::new();
    let mut album = None;
    let mut duration = None;
    let mut plays = None;
    let mut in_artists = true;
    let parts = [&r["overlay"], &r["flexColumns"][0]];
    let (music_video, video) = (music_video(&parts), has_video(&parts));
    for c in 1..cols.len() {
        let column = arr(&col(c)?["runs"]);
        for (i, run) in column.iter().enumerate() {
            let name = run["text"].as_str().unwrap_or_default();
            let (kind, id) = (page_type(run), browse_id(run));
            if c == 1 && in_artists {
                match name.trim() {
                    "•" => in_artists = false,
                    _ if joins_names(column, i) => {}
                    "Song" | "Video" | "Episode" if i == 0 => {}
                    n if kind.is_none_or(|k| k == "MUSIC_PAGE_TYPE_ARTIST" || k == "MUSIC_PAGE_TYPE_USER_CHANNEL")
                        && !looks_like_duration(n)
                        && !ends_with_plays(n) =>
                    {
                        artists.push(Link { name: n.to_owned(), id: id.clone() })
                    }
                    _ => {}
                }
                if in_artists {
                    continue;
                }
            }
            match kind {
                Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL") => {
                    if let Some(known) = artists.iter_mut().find(|artist| artist.name == name && artist.id.is_none()) {
                        known.id = id;
                    } else if !artists.iter().any(|artist| artist.name == name && artist.id == id) {
                        artists.push(Link { name: name.to_owned(), id });
                    }
                }
                Some("MUSIC_PAGE_TYPE_ALBUM") => album = Some(Link { name: name.to_owned(), id }),
                // Search rows put the length in the text ("Artist • Album • 3:22").
                _ if duration.is_none() && looks_like_duration(name) => duration = parse_duration(name),
                _ if ends_with_plays(name) => plays = count(name),
                // In another language ("再生回数 966万 回"): an unlinked count in a column
                // of its own, or after the artists on a song's row (a video's is its views).
                // Not a date ("Dec 28, 2025", "2025/12/28"), which holds more than one number.
                None if plays.is_none() && id.is_none() && (c >= 2 || !video) => plays = lone_count(name),
                _ => {}
            }
        }
        in_artists = false;
    }
    // Playlist rows carry the length ("3:45") in a fixed column.
    if let Some(d) = r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]["runs"][0]["text"].as_str().and_then(parse_duration) {
        duration = Some(d);
    }
    let track_nr = text(&r["index"]).and_then(|n| n.parse().ok());
    Some(Track {
        id,
        title,
        artists,
        album,
        duration,
        thumbs: thumbs(&r["thumbnail"]["musicThumbnailRenderer"]),
        track_nr,
        plays,
        music_video,
        video,
        explicit: explicit(&r["badges"]),
        set_video_id,
    })
}

fn artist_links(v: &Value) -> Vec<Link> {
    runs(v)
        .filter(|run| matches!(page_type(run), Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL")))
        .map(|run| Link { name: run["text"].as_str().unwrap_or_default().to_owned(), id: browse_id(run) })
        .collect()
}

/// Names in a header strapline, linked when they are.
fn links(v: &Value) -> Vec<Link> {
    let all = arr(&v["runs"]);
    (0..all.len())
        .filter(|&i| !joins_names(all, i))
        .filter_map(|i| Some(Link { name: all[i]["text"].as_str()?.trim().to_owned(), id: browse_id(&all[i]) }))
        .collect()
}

/// The run at `i` goes between names rather than being one, in any language: unlinked, and
/// no letters or digits (",", "&", "•", "、"), or a word between two linked names ("und", "et", "및").
fn joins_names(all: &[Value], i: usize) -> bool {
    let linked = |j: usize| all.get(j).is_some_and(|r| !r["navigationEndpoint"].is_null());
    let text = all[i]["text"].as_str().unwrap_or_default();
    // Italian album credits can send the final name as plain text, after a padded "e".
    let italian = text.trim() == "e" && text.starts_with(char::is_whitespace) && text.ends_with(char::is_whitespace);
    !linked(i)
        && (!text.chars().any(char::is_alphanumeric)
            || i > 0 && (linked(i - 1) && linked(i + 1) || italian && i + 1 < all.len()))
}

fn ends_with_plays(s: &str) -> bool {
    s.strip_suffix("plays").is_some_and(|head| head.ends_with(char::is_whitespace))
}

fn is_bidi(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn looks_like_duration(s: &str) -> bool {
    s.contains(':') && s.split(':').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn parse_duration(s: &str) -> Option<u32> {
    s.split(':').try_fold(0u32, |acc, p| Some(acc * 60 + p.trim().parse::<u32>().ok()?))
}

/// "3.6B plays", "40.1M", "12K subscribers", and as other languages write them ("再生回数
/// 966万 回", "1,2 Mio. Aufrufe") → the number. A comma or dot before three digits groups
/// thousands, before fewer it's the decimal point. A fraction without a unit after it isn't
/// a count: `None`, rather than one off by the unit.
pub fn count(s: &str) -> Option<u64> {
    count_and_rest(s).map(|(n, _)| n)
}

/// [`count`], when `s` holds no other number: "2025年12月28日" and "28.12.2025" are dates.
fn lone_count(s: &str) -> Option<u64> {
    count_and_rest(s).filter(|(_, rest)| !rest.contains(|c: char| c.is_ascii_digit())).map(|(n, _)| n)
}

/// [`count`], and the text after its number.
fn count_and_rest(orig: &str) -> Option<(u64, &str)> {
    let start = orig.find(|c: char| c.is_ascii_digit())?;
    let (prefix, s) = orig.split_at(start);
    let (mut num, mut fraction, mut i) = (String::new(), false, 0);
    while let Some(c) = s[i..].chars().next() {
        let next = i + c.len_utf8();
        let digits_after = s[next..].bytes().take_while(|d| d.is_ascii_digit()).count();
        match c {
            '0'..='9' => num.push(c),
            ',' | '.' | '\u{a0}' | '\u{202f}' if !fraction && digits_after == 3 => {}
            ',' | '.' if !fraction && digits_after > 0 => {
                fraction = true;
                num.push('.');
            }
            _ => break,
        }
        i = next;
    }
    let unit = s[i..].trim_start_matches(|c: char| c.is_whitespace() || is_bidi(c));
    // Split on whitespace and bidi marks only so "mil." (1e6) stays distinct from "mil" (1e3).
    let mut words = unit.split(|c: char| c.is_whitespace() || is_bidi(c)).filter(|w| !w.is_empty());
    let raw_word = words.next().unwrap_or_default();
    let next_word = words.next();
    let word = raw_word.trim_end_matches(['.', '॰']);
    let mult = match unit.chars().next() {
        Some('万' | '萬' | '만') => 1e4,
        Some('億' | '亿' | '억') => 1e8,
        _ if raw_word == "mil." => 1e6,
        _ if raw_word == "t." => 1e3,
        _ => match word {
            // Spanish billions: "3,4 mil M".
            "mil" if next_word == Some("M") => 1e9,
            // Assamese billions: "3.7 শঃ কোঃ".
            "শঃ" if next_word == Some("কোঃ") => 1e9,
            // Indonesian billions: "1,2 M pemutaran" / "1,2 M x ditonton" (M = miliar).
            "M" if matches!(next_word, Some("pemutaran" | "ditonton" | "kali" | "x" | "pendengar" | "subscriber" | "audiens")) => 1e9,
            // Turkish thousands: "221 B dinlenme", "3,89 B", "Aylık kitle: 254 B" (B = bin).
            "B" if matches!(next_word, Some("dinlenme" | "görüntüleme" | "abone" | "izleyici")) || prefix.contains("kitle") || s[..i].contains(',') => 1e3,
            "K" | "k" | "Tsd" | "mil" | "mila" | "tys" | "тыс" | "тис" | "rb" | "Rb" | "tis" | "hilj" | "хил" | "хиљ" | "илј" | "tuh"
            | "χιλ" | "E" | "հզր" | "þ" | "ათ" | "м" | "миң" | "tūkst" | "мян" | "mijë" | "ming" | "N" | "ሺ" | "ألف" | "هزار" | "ہزار"
            | "हज़ार" | "हजार" | "ह" | "হাজাৰ" | "হা" | "હજાર" | "ਹਜ਼ਾਰ" | "ពាន់" | "ພັນ" | "พัน" | "ହ" => 1e3,
            "หมื่น" | "သောင်း" => 1e4,
            "lakh" | "लाख" | "লাখ" | "লা" | "લાખ" | "ಲಕ್ಷ" | "ലക്ഷം" | "ਲੱਖ" | "லட்சம்" | "లక్షలు" | "لاکھ" | "แสน" | "သိန်း" => 1e5,
            "M" | "m" | "Mio" | "mio" | "mi" | "Mln" | "mln" | "млн" | "jt" | "Jt" | "milj" | "mill" | "mn" | "Mn" | "мил" | "εκ" | "մլն"
            | "მლნ" | "сая" | "J" | "Tr" | "ሚ" | "مليون" | "میلیون" | "নিযুত" | "លាន" | "ລ້ານ" | "ล้าน" | "ନି" => 1e6,
            "crore" | "क" | "करोड" | "कोटी" | "কো" | "કરોડ" | "ಕೋಟಿ" | "കോടി" | "ਕਰੋੜ" | "கோடி" | "కోట్లు" | "کروڑ" | "ကုဋေ" | "ဋေ" => 1e7,
            "B" | "bn" | "Mrd" | "mrd" | "Md" | "md" | "bi" | "Mld" | "mld" | "млрд" | "mlr" | "Mlr" | "mjd" | "mlrd" | "mia" | "δισ" | "G"
            | "մլրդ" | "ma" | "მლრდ" | "млд" | "mljrd" | "милј" | "тэрбум" | "mM" | "Mr" | "T" | "ቢ" | "مليار" | "میلیارد" | "अ"
            | "અબજ" | "अब्ज" | "अरब" | "ਅਰਬ" | "ارب" | "ប៊ីលាន" | "ຕື້" | "พันล้าน" | "ବି" => 1e9,
            _ => {
                // Prefix units (Swahili "elfu 221", Sinhala "ද221ක්" / "මි55ක්" / "බි3.7ක්").
                let pre = prefix.trim_end_matches(|c: char| c.is_whitespace() || is_bidi(c));
                if pre.ends_with("elfu") || pre.ends_with('ද') {
                    1e3
                } else if pre.ends_with("මි") {
                    1e6
                } else if pre.ends_with("බි") {
                    1e9
                } else if fraction {
                    return None;
                } else {
                    1.0
                }
            }
        },
    };
    Some(((num.parse::<f64>().ok()? * mult).round() as u64, &s[i..]))
}

/// How many songs a playlist header's second subtitle says it has: "[views •] 39 songs
/// [• duration]". In English by the word, in another language by where it stands.
fn song_count(subtitle: &Value) -> Option<u64> {
    let parts: Vec<&str> = runs(subtitle).filter_map(|r| r["text"].as_str()).filter(|t| t.trim() != "•").collect();
    let part = parts
        .iter()
        .find(|t| ["song", "track", "episode", "video"].iter().any(|w| t.contains(w)))
        .or(parts.get(if parts.len() == 3 { 1 } else { 0 }))?;
    // Some languages put words first ("عدد الأغاني: 125").
    leading_int(&part[part.find(|c: char| c.is_ascii_digit())?..])
}

/// The whole number `s` starts with, its digits grouped by commas, dots or spaces as a
/// language writes them ("1,046", "1.046", "1 046"); `None` when it doesn't start with one.
fn leading_int(s: &str) -> Option<u64> {
    let mut digits = String::new();
    let mut chars = s.trim_start().chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if digits.is_empty() || !matches!(c, ',' | '.' | ' ' | '\u{a0}' | '\u{202f}') || !chars.peek().is_some_and(char::is_ascii_digit) {
            break;
        }
    }
    digits.parse().ok()
}

/// "2020", or with the mark some languages write after it ("2020年", "2020년").
fn is_year(s: &str) -> bool {
    s.get(..4).is_some_and(|y| y.bytes().all(|b| b.is_ascii_digit())) && matches!(&s[4..], "" | "年" | "년")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn runs(v: &Value) -> impl Iterator<Item = &Value> {
    arr(&v["runs"]).iter()
}

fn text(v: &Value) -> Option<String> {
    let s: String = runs(v).filter_map(|r| r["text"].as_str()).collect();
    (!s.is_empty()).then_some(s)
}

/// Like [`text`], for an artist's description: an address YouTube Music shortened for show
/// ("https://en.wikipedia.org/wiki/Justin_...") becomes the whole one its run links to.
fn description(v: &Value) -> Option<String> {
    let s: String = runs(v)
        .filter_map(|r| {
            let t = r["text"].as_str()?;
            let shortened = (t.starts_with("https://") || t.starts_with("http://")) && (t.ends_with("...") || t.ends_with('…'));
            let full = shortened.then(|| link_target(r)).flatten();
            Some(full.unwrap_or_else(|| t.to_owned()))
        })
        .collect();
    (!s.is_empty()).then_some(s)
}

/// The web address a run links to, out of YouTube's "leaving YouTube" redirect if it's
/// wrapped in one. Only http(s) addresses.
fn link_target(run: &Value) -> Option<String> {
    let mut url = url::Url::parse(run["navigationEndpoint"]["urlEndpoint"]["url"].as_str()?).ok()?;
    let youtube = url.host_str().is_some_and(|h| h == "youtube.com" || h.ends_with(".youtube.com"));
    if youtube && url.path() == "/redirect" {
        let q = url.query_pairs().find(|(k, _)| k == "q")?.1.into_owned();
        url = url::Url::parse(&q).ok()?;
    }
    matches!(url.scheme(), "http" | "https").then(|| url.into())
}

fn thumbs(r: &Value) -> Vec<Thumb> {
    arr(&r["thumbnail"]["thumbnails"])
        .iter()
        .filter_map(|t| {
            Some(Thumb {
                url: t["url"].as_str()?.to_owned(),
                width: t["width"].as_u64().unwrap_or(0) as u32,
                height: t["height"].as_u64().unwrap_or(0) as u32,
            })
        })
        .collect()
}

fn page_type(v: &Value) -> Option<&str> {
    let nav = if v["navigationEndpoint"].is_null() { v } else { &v["navigationEndpoint"] };
    nav["browseEndpoint"]["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]["pageType"].as_str()
}

fn browse_id(run: &Value) -> Option<String> {
    run["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs_value(parts: &[(&str, Option<&str>)]) -> Value {
        json!({
            "runs": parts.iter().map(|(text, page)| {
                let mut run = json!({ "text": text });
                if let Some(page) = page {
                    run["navigationEndpoint"] = json!({
                        "browseEndpoint": {
                            "browseId": format!("id-{text}"),
                            "browseEndpointContextSupportedConfigs": {
                                "browseEndpointContextMusicConfig": { "pageType": page }
                            }
                        }
                    });
                }
                run
            }).collect::<Vec<_>>()
        })
    }

    fn column(parts: &[(&str, Option<&str>)]) -> Value {
        json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": runs_value(parts) } })
    }

    #[test]
    fn reads_a_search_song_row() {
        let row = json!({
            "playlistItemData": {"videoId": "abc"},
            "flexColumns": [
                column(&[("Song", None)]),
                column(&[
                    ("A", Some("MUSIC_PAGE_TYPE_ARTIST")),
                    (" & ", None),
                    ("B", Some("MUSIC_PAGE_TYPE_ARTIST")),
                    (" • ", None),
                    ("Album", Some("MUSIC_PAGE_TYPE_ALBUM")),
                    (" • ", None),
                    ("3:22", None),
                ]),
                column(&[("40M plays", None)]),
            ],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://t", "width": 60, "height": 60}]}}},
        });
        let t = list_item(&row).unwrap();
        assert_eq!(t.id, "abc");
        assert_eq!(t.title, "Song");
        assert_eq!(t.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert_eq!(t.artists[0].id.as_deref(), Some("id-A"));
        assert_eq!(t.album.as_ref().map(|a| a.name.as_str()), Some("Album"));
        assert_eq!(t.duration, Some(202));
        assert_eq!(t.plays, Some(40_000_000));
        assert!(!t.video);
    }

    #[test]
    fn reads_an_album_page() {
        let h = json!({
            "musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "My Album"}]},
                "subtitle": {"runs": [{"text": "Album"}, {"text": " • "}, {"text": "Artist"}, {"text": " • "}, {"text": "2024"}]},
                "straplineTextOne": runs_value(&[("Artist", Some("MUSIC_PAGE_TYPE_ARTIST"))]),
                "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://art", "width": 544, "height": 544}]}}},
            }
        });
        let row = json!({
            "musicResponsiveListItemRenderer": {
                "playlistItemData": {"videoId": "v1"},
                "index": {"runs": [{"text": "1"}]},
                "flexColumns": [column(&[("Track One", None)]), column(&[("Artist", Some("MUSIC_PAGE_TYPE_ARTIST"))])],
                "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": "3:00"}]}}}],
            }
        });
        let v = json!({
            "contents": {"twoColumnBrowseResultsRenderer": {
                "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [h]}}}}],
                "secondaryContents": {"sectionListRenderer": {"contents": [{"musicShelfRenderer": {"contents": [row]}}]}},
            }}
        });
        let c = parse_album(&v, "MPRE1").unwrap();
        assert_eq!(c.kind, "album");
        assert_eq!(c.title, "My Album");
        assert_eq!(c.subtitle, "Album • Artist • 2024");
        assert_eq!(c.artists.len(), 1);
        assert_eq!(c.tracks.len(), 1);
        assert_eq!(c.tracks[0].id, "v1");
        assert_eq!(c.tracks[0].track_nr, Some(1));
        assert_eq!(c.tracks[0].duration, Some(180));
        assert_eq!(c.tracks[0].album.as_ref().map(|a| a.id.as_deref()), Some(Some("MPRE1")));
        assert_eq!(c.tracks[0].thumbs, c.thumbs);
    }

    #[test]
    fn reads_a_playlist_page_with_continuation() {
        let h = json!({
            "musicResponsiveHeaderRenderer": {
                "title": {"runs": [{"text": "My Playlist"}]},
                "facepile": {"avatarStackViewModel": {
                    "text": {"content": "Owner"},
                    "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"browseEndpoint": {"browseId": "UCowner"}}}}},
                }},
                "secondSubtitle": {"runs": [{"text": "2 songs"}, {"text": " • "}, {"text": "6 min"}]},
                "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://p", "width": 544, "height": 544}]}}},
            }
        });
        let row = |id: &str, title: &str| json!({"musicResponsiveListItemRenderer": {
            "playlistItemData": {"videoId": id, "playlistSetVideoId": format!("set-{id}")},
            "flexColumns": [column(&[(title, Some("MUSIC_PAGE_TYPE_ALBUM"))]), column(&[("Artist", Some("MUSIC_PAGE_TYPE_ARTIST"))])],
        }});
        let v = json!({
            "contents": {"twoColumnBrowseResultsRenderer": {
                "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [h]}}}}],
                "secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"contents": [
                    row("a", "One"),
                    {"musicResponsiveListItemRenderer": {"musicItemRendererDisplayPolicy": "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT", "flexColumns": []}},
                    {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "next"}}}},
                ]}}]}},
            }}
        });
        let (c, token, count) = parse_playlist(&v, "PL1").unwrap();
        assert_eq!(c.title, "My Playlist");
        assert_eq!(c.subtitle, "Owner");
        assert_eq!(c.artists[0].id.as_deref(), Some("UCowner"));
        assert_eq!(c.tracks.len(), 1);
        assert_eq!(c.tracks[0].set_video_id.as_deref(), Some("set-a"));
        assert_eq!(c.continuation.as_deref(), Some("next"));
        assert_eq!(token.as_deref(), Some("next"));
        assert_eq!(count, Some(2));
        assert!(!c.editable);
    }

    #[test]
    fn marks_an_owned_playlist_editable() {
        let h = json!({
            "musicEditablePlaylistDetailHeaderRenderer": {
                "playlistId": "PLmine",
                "header": {"musicResponsiveHeaderRenderer": {
                    "title": {"runs": [{"text": "My Playlist"}]},
                    "secondSubtitle": {"runs": [{"text": "1 song"}]},
                    "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": []}}},
                }},
                "editHeader": {"musicPlaylistEditHeaderRenderer": {"privacy": "PRIVATE"}},
            }
        });
        let v = json!({
            "contents": {"twoColumnBrowseResultsRenderer": {
                "tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [h]}}}}],
                "secondaryContents": {"sectionListRenderer": {"contents": [{"musicPlaylistShelfRenderer": {"contents": []}}]}},
            }}
        });
        let (c, _, _) = parse_playlist(&v, "PLmine").unwrap();
        assert_eq!(c.title, "My Playlist");
        assert!(c.editable);
    }

    #[test]
    fn reads_home_shelves_and_drops_podcasts() {
        let card = |title: &str| json!({"musicTwoRowItemRenderer": {
            "title": {"runs": [{"text": title}]},
            "subtitle": runs_value(&[("Artist", Some("MUSIC_PAGE_TYPE_ARTIST"))]),
            "navigationEndpoint": {"browseEndpoint": {
                "browseId": "MPRE1",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}},
            }},
            "thumbnailRenderer": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": []}}},
        }});
        let v = json!({
            "contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {
                "header": {"chipCloudRenderer": {"chips": [
                    {"chipCloudChipRenderer": {"text": {"runs": [{"text": "Podcasts"}]}, "navigationEndpoint": {"browseEndpoint": {"params": "pod"}}}},
                    {"chipCloudChipRenderer": {"text": {"runs": [{"text": "Chill"}]}, "isSelected": true, "onDeselectedCommand": {"browseEndpoint": {"params": "all"}}}},
                ]}},
                "contents": [
                    {"musicCarouselShelfRenderer": {
                        "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": "Listen again"}]}}},
                        "contents": [card("Album One")],
                    }},
                    {"musicGridCarouselShelfViewModel": {
                        "header": {"sectionHeaderViewModel": {"headline": {"content": "Quick picks"}}},
                        "contents": [{"lockupViewModel": {
                            "contentType": "LOCKUP_CONTENT_TYPE_ALBUM",
                            "contentImage": {"thumbnailViewModel": {"image": {"sources": [{"url": "https://l", "width": 100, "height": 100}]}}},
                            "metadata": {"lockupMetadataViewModel": {
                                "title": {"content": "Lockup Album"},
                                "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [{"text": {"content": "Artist"}}]}]}},
                            }},
                            "rendererContext": {"commandContext": {"onTap": {"innertubeCommand": {"watchEndpoint": {"videoId": "vid"}}}}},
                        }}],
                    }},
                ],
            }}}}]}}
        });
        let page = parse_home(&v);
        assert_eq!(page.chips.len(), 1);
        assert_eq!(page.chips[0].title, "Chill");
        assert_eq!(page.chips[0].params.as_deref(), Some("all"));
        assert!(page.chips[0].selected);
        assert_eq!(page.shelves.len(), 2);
        let ShelfKind::Cards { cards } = &page.shelves[0].kind else { panic!("cards expected") };
        assert_eq!(cards[0].title, "Album One");
        assert!(matches!(&cards[0].target, Target::Album { id } if id == "MPRE1"));
        let ShelfKind::Cards { cards } = &page.shelves[1].kind else { panic!("cards expected") };
        assert!(matches!(&cards[0].target, Target::Song { track } if track.id == "vid"));
    }

    #[test]
    fn reads_an_artist_page() {
        let carousel = |title: &str, card_title: &str, subtitle: &[(&str, Option<&str>)]| json!({"musicCarouselShelfRenderer": {
            "header": {"musicCarouselShelfBasicHeaderRenderer": {"title": {"runs": [{"text": title}]}}},
            "contents": [{"musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": card_title}]},
                "subtitle": runs_value(subtitle),
                "navigationEndpoint": {"browseEndpoint": {
                    "browseId": "MPRE2",
                    "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}},
                }},
                "thumbnailRenderer": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": []}}},
            }}],
        }});
        let v = json!({
            "header": {"musicImmersiveHeaderRenderer": {
                "title": {"runs": [{"text": "The Artist"}]},
                "subscriptionButton": {"subscribeButtonRenderer": {"subscriberCountText": {"runs": [{"text": "1.2M subscribers"}]}}},
                "description": {"runs": [{"text": "Bio"}]},
            }},
            "contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
                {"musicShelfRenderer": {
                    "title": {"runs": [{"text": "Top songs", "navigationEndpoint": {"browseEndpoint": {"browseId": "VLPLtop"}}}]},
                    "contents": [{"musicResponsiveListItemRenderer": {"playlistItemData": {"videoId": "s1"}, "flexColumns": [column(&[("Top Song", None)])]}}],
                }},
                carousel("Albums", "Record", &[("2020", None)]),
                carousel("Singles", "Tune", &[("Single • 2026", None)]),
            ]}}}}]}},
        });
        let page = parse_artist(&v, "UC1").unwrap();
        assert_eq!(page.name, "The Artist");
        assert_eq!(page.subscribers, Some(1_200_000));
        assert_eq!(page.description.as_deref(), Some("Bio"));
        assert_eq!(page.top[0].id, "s1");
        assert_eq!(page.top_playlist.as_deref(), Some("PLtop"));
        assert_eq!(page.albums[0].title, "Record");
        assert_eq!(page.albums[0].subtitle, "Album • 2020");
        assert_eq!(page.singles[0].title, "Tune");
        assert_eq!(page.singles[0].subtitle, "Single • 2026");
    }

    #[test]
    fn reads_library_songs_and_skips_the_shuffle_row() {
        let watch = json!({"watchEndpoint": {"videoId": "abc", "watchEndpointMusicSupportedConfigs": {"watchEndpointMusicConfig": {"musicVideoType": "MUSIC_VIDEO_TYPE_ATV"}}}});
        let browse = |id: &str, kind: &str| json!({"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": kind}}}});
        let col = |runs: Value| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": runs}}});
        let song = json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [
                col(json!([{"text": "Song", "navigationEndpoint": watch}])),
                col(json!([{"text": "Artist", "navigationEndpoint": browse("UC1", "MUSIC_PAGE_TYPE_ARTIST")}])),
                col(json!([{"text": "Album", "navigationEndpoint": browse("MPRE1", "MUSIC_PAGE_TYPE_ALBUM")}])),
            ],
            "fixedColumns": [{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": "3:45"}]}}}],
        }});
        let shuffle = json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [col(json!([{"text": "Shuffle all"}]))],
            "navigationEndpoint": {"watchPlaylistEndpoint": {"playlistId": "MLCT"}},
        }});
        let page = json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
            {"musicShelfRenderer": {"contents": [shuffle, song], "continuations": [{"nextContinuationData": {"continuation": "next-page"}}]}}
        ]}}}}]}}});
        let c = parse_library_songs(&page, LIBRARY_SONGS, "Liked songs");
        assert_eq!(c.id, LIBRARY_SONGS);
        assert_eq!(c.title, "Liked songs");
        assert_eq!(c.tracks.len(), 1);
        assert_eq!(c.tracks[0].id, "abc");
        assert_eq!(c.tracks[0].duration, Some(225));
        assert_eq!(c.continuation.as_deref(), Some("next-page"));
        let empty = json!({"contents": {"singleColumnBrowseResultsRenderer": {"tabs": [{"tabRenderer": {"content": {"sectionListRenderer": {"contents": [
            {"itemSectionRenderer": {"contents": [{"messageRenderer": {}}]}}
        ]}}}}]}}});
        assert!(parse_library_songs(&empty, LIBRARY_SONGS, "Liked songs").tracks.is_empty());
    }

    #[test]
    fn reads_like_status_from_player_overlays() {
        let next = json!({
            "currentVideoEndpoint": {"watchEndpoint": {"videoId": "abc"}},
            "playerOverlays": {"playerOverlayRenderer": {"videoActionBar": {"videoActionBarViewModel": {"buttons": [
                {"buttonViewModel": {"segmentedLikeDislikeButtonViewModel": {"likeButtonViewModel": {"likeButtonViewModel": {
                    "likeStatusEntityKey": "key1"
                }}}}}
            ]}}}},
            "frameworkUpdates": {"entityBatchUpdate": {"mutations": [
                {"payload": {"likeStatusEntity": {"key": "key1", "likeStatus": "LIKE"}}}
            ]}}
        });
        assert_eq!(parse_rating(&next, "abc"), Some(Rating::Like));
        assert_eq!(parse_rating(&next, "other"), None);

        let direct = json!({"playerOverlays": {"playerOverlayRenderer": {"actions": [
            {"likeButtonRenderer": {"target": {"videoId": "abc"}, "likeStatus": "DISLIKE"}}
        ]}}});
        assert_eq!(parse_rating(&direct, "abc"), Some(Rating::Dislike));

        let indifferent = json!({
            "currentVideoEndpoint": {"watchEndpoint": {"videoId": "abc"}},
            "playerOverlays": {"playerOverlayRenderer": {"videoActionBar": {"videoActionBarViewModel": {"buttons": [
                {"buttonViewModel": {"segmentedLikeDislikeButtonViewModel": {"likeButtonViewModel": {"likeButtonViewModel": {
                    "likeStatusEntity": {"likeStatus": "INDIFFERENT"}
                }}}}}
            ]}}}}
        });
        assert_eq!(parse_rating(&indifferent, "abc"), Some(Rating::Indifferent));
        assert_eq!(parse_rating(&json!({}), "abc"), None);
    }

    #[test]
    fn reads_saved_playlists_and_subscribed_artists() {
        let page = json!({"continuationContents": {"sectionListContinuation": {"contents": [{"gridRenderer": {"items": [
            {"musicTwoRowItemRenderer": {
                "title": {"runs": [{"text": "My Mix"}]},
                "subtitle": {"runs": [{"text": "Playlist"}]},
                "thumbnailRenderer": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://x", "width": 120, "height": 120}]}}},
                "navigationEndpoint": {"browseEndpoint": {"browseId": "VLPL123", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_PLAYLIST"}}}}
            }}
        ], "continuations": [{"nextContinuationData": {"continuation": "page2"}}]}}]}}});
        let sections = arr(&page["continuationContents"]["sectionListContinuation"]["contents"]);
        let cards = grid_cards(sections);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "My Mix");
        assert_eq!(cards[0].target, Target::Playlist { id: "PL123".into() });
        assert_eq!(sections.iter().find_map(|s| grid_next(&s["gridRenderer"])).as_deref(), Some("page2"));

        let row = json!({"musicResponsiveListItemRenderer": {
            "flexColumns": [
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "Artist"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": "1K subscribers"}]}}},
            ],
            "navigationEndpoint": {"browseEndpoint": {"browseId": "MPLAUC1", "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_LIBRARY_ARTIST"}}}}
        }});
        let cards = list_cards(&[row]);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].target, Target::Artist { id: "UC1".into() });
        assert!(cards[0].round);
    }

    #[test]
    fn reads_the_lyrics_tab() {
        let watch = json!({"contents": {"singleColumnMusicWatchNextResultsRenderer": {"tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [
            {"tabRenderer": {"endpoint": {"browseEndpoint": {"browseId": "MPTR1"}}}},
            {"tabRenderer": {"endpoint": {"browseEndpoint": {"browseId": "MPLY2"}}}},
        ]}}}}});
        assert_eq!(lyrics_tab_id(&watch), Some("MPLY2"));
        assert_eq!(lyrics_tab_id(&json!({})), None);
        let page = json!({"contents": {"sectionListRenderer": {"contents": [
            {"musicDescriptionShelfRenderer": {"description": {"runs": [{"text": "Line one\n"}, {"text": "Line two"}]}}},
        ]}}});
        assert_eq!(parse_lyrics(&page), "Line one\nLine two");
        assert!(parse_lyrics(&json!({})).is_empty());
    }

    #[test]
    fn reads_a_search_album_card() {
        let row = json!({
            "navigationEndpoint": {"browseEndpoint": {
                "browseId": "MPRE9",
                "browseEndpointContextSupportedConfigs": {"browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"}},
            }},
            "flexColumns": [
                column(&[("Album Name", None)]),
                column(&[("Artist", Some("MUSIC_PAGE_TYPE_ARTIST")), (" • 2021", None)]),
            ],
            "thumbnail": {"musicThumbnailRenderer": {"thumbnail": {"thumbnails": [{"url": "https://a", "width": 1, "height": 1}]}}},
        });
        let card = list_card(&row).unwrap();
        assert_eq!(card.title, "Album Name");
        assert_eq!(card.subtitle, "Artist • 2021");
        assert_eq!(card.links.len(), 1);
        assert!(!card.round);
        assert!(matches!(card.target, Target::Album { .. }));
    }

    #[test]
    fn counts_play_counts_in_many_languages() {
        assert_eq!(count("3.6B plays"), Some(3_600_000_000));
        assert_eq!(count("40.1M"), Some(40_100_000));
        assert_eq!(count("1,046 views"), Some(1046));
        assert_eq!(count("再生回数 966万 回"), Some(9_660_000));
        assert_eq!(count("1,2 Mio. Aufrufe"), Some(1_200_000));
        assert_eq!(count("12K subscribers"), Some(12_000));
        assert_eq!(count("2.5"), None);
        assert_eq!(lone_count("Dec 28, 2025"), None);
        assert_eq!(lone_count("966K"), Some(966_000));
    }

    #[test]
    fn reads_counts_from_playlist_headers() {
        let subtitle = |parts: &[&str]| runs_value(&parts.iter().map(|p| (*p, None)).collect::<Vec<_>>());
        assert_eq!(song_count(&subtitle(&["39 songs", " • ", "2 hr 10 min"])), Some(39));
        assert_eq!(song_count(&subtitle(&["1M views", " • ", "1,046 songs", " • ", "3 hr"])), Some(1046));
        assert_eq!(leading_int("1 046 songs"), Some(1046));
        assert_eq!(song_count(&runs_value(&[])), None);
    }

    #[test]
    #[ignore = "network"]
    fn live_smoke() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let h = rt.block_on(home("")).unwrap();
        println!("chips={} shelves={}", h.chips.len(), h.shelves.len());
        for s in h.shelves.iter().take(4) {
            println!("  shelf {:?} strapline={:?} kind={}", s.title, s.strapline, match &s.kind {
                ShelfKind::Cards { cards } => format!("cards({})", cards.len()),
                ShelfKind::Songs { tracks, rows } => format!("songs({} rows={})", tracks.len(), rows),
            });
        }
        let s = rt.block_on(search("never gonna give you up", "songs")).unwrap();
        println!("search tracks={} first={:?}", s.tracks.len(), s.tracks.first().map(|t| (t.title.clone(), t.id.clone(), t.duration)));
        let cards = rt.block_on(search("never gonna give you up", "albums")).unwrap();
        println!("search albums={} first={:?}", cards.cards.len(), cards.cards.first().map(|c| (c.title.clone(), c.subtitle.clone())));
        if let Some(t) = s.tracks.first() {
            println!("stream: {:?}", rt.block_on(crate::stream::stream(&t.id)).map(|v| (v["url"].as_str().is_some(), v["hls"].as_str().is_some())));
            if let Some(a) = t.album.as_ref().and_then(|a| a.id.as_deref()) {
                let c = rt.block_on(album(a));
                println!("album {a}: {:?}", c.map(|c| (c.title, c.tracks.len(), c.artists.len())));
            }
        }
    }

    #[test]
    fn a_shortened_wikipedia_address_is_made_whole() {
        let link = "https://www.youtube.com/redirect?event=channel_description&redir_token=abc&q=https%3A%2F%2Fen.wikipedia.org%2Fwiki%2FPrince_%28musician%29";
        let run = json!({"text": "https://en.wikipedia.org/wiki/Prince_...", "navigationEndpoint": {"urlEndpoint": {"url": link}}});
        assert_eq!(link_target(&run).as_deref(), Some("https://en.wikipedia.org/wiki/Prince_(musician)"));
        let desc = description(&json!({"runs": [
            {"text": "A singer. "},
            {"text": "https://en.wikipedia.org/wiki/Prince_...", "navigationEndpoint": {"urlEndpoint": {"url": link}}},
        ]}));
        assert_eq!(desc.as_deref(), Some("A singer. https://en.wikipedia.org/wiki/Prince_(musician)"));
        // A run without a usable link keeps the text it shows.
        let plain = description(&json!({"runs": [{"text": "https://example.com/..."}]}));
        assert_eq!(plain.as_deref(), Some("https://example.com/..."));
    }
}
