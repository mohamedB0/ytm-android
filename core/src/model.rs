//! The app's data model: YouTube Music pages read in `parse.rs`, serialized to JSON
//! for the Android side by `lib.rs`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thumb {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub name: String,
    /// Browse id (artist channel / album) when the name is clickable.
    pub id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: Vec<Link>,
    pub album: Option<Link>,
    /// Seconds; unknown for some home-feed items until playback reports it.
    pub duration: Option<u32>,
    pub thumbs: Vec<Thumb>,
    pub track_nr: Option<u16>,
    /// Play count, as YouTube Music shows it on artist pages and in search.
    pub plays: Option<u64>,
    /// An official music video, not the song itself.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub music_video: bool,
    /// A video of any kind (an official music video or another upload).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub video: bool,
    /// Marked explicit (the "E" badge).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub explicit: bool,
    /// The row's own id in a playlist, which removing it needs (a song can appear twice).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_video_id: Option<String>,
}

impl Track {
    pub fn has_video(&self) -> bool {
        self.video || self.music_video
    }
}

/// What a card or song row opens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Target {
    Song { track: Track },
    Album { id: String },
    Playlist { id: String },
    Artist { id: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub title: String,
    pub subtitle: String,
    pub thumbs: Vec<Thumb>,
    pub target: Target,
    /// Artists are shown as circles.
    pub round: bool,
    /// Artists named in the subtitle; clicking one opens their page.
    pub links: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ShelfKind {
    /// Square/round cards in one horizontal row.
    Cards { cards: Vec<Card> },
    /// Song rows laid out in columns of `rows` (Quick picks).
    Songs { tracks: Vec<Track>, rows: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shelf {
    pub title: String,
    /// Small line above the title ("Listen again").
    pub strapline: Option<String>,
    pub kind: ShelfKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chip {
    pub title: String,
    /// Browse params selecting this mood; `None` clears the filter.
    pub params: Option<String>,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HomePage {
    pub chips: Vec<Chip>,
    pub shelves: Vec<Shelf>,
}

/// An album or playlist page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub id: String,
    /// "album" or "playlist".
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub description: Option<String>,
    pub artists: Vec<Link>,
    pub thumbs: Vec<Thumb>,
    pub tracks: Vec<Track>,
    /// Token for the next page of songs; `None` on the last page.
    pub continuation: Option<String>,
    /// A playlist of the signed-in account's own, which it can rename, delete and edit.
    pub editable: bool,
}

/// A search's answer: songs for the songs/videos filters, cards for the rest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchResult {
    pub tracks: Vec<Track>,
    pub cards: Vec<Card>,
    pub continuation: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistPage {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub banner: Vec<Thumb>,
    pub subscribers: Option<u64>,
    pub top: Vec<Track>,
    /// The playlist of the artist's top songs (Play all).
    pub top_playlist: Option<String>,
    pub albums: Vec<Card>,
    pub singles: Vec<Card>,
    pub playlists: Vec<Card>,
    pub similar: Vec<Card>,
}

/// The next page of a playlist's songs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistMore {
    pub tracks: Vec<Track>,
    pub continuation: Option<String>,
}

/// The signed-in account's library: saved playlists and albums, and subscribed artists.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub playlists: Vec<Card>,
    pub albums: Vec<Card>,
    pub artists: Vec<Card>,
    pub playlists_failed: bool,
    pub albums_failed: bool,
    pub artists_failed: bool,
}

/// The signed-in account's name and photo.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub name: Option<String>,
    pub photo: Option<String>,
}

/// A song's lyrics as YouTube Music shows them; `text` is empty when it has none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lyrics {
    pub text: String,
}

/// Whether the signed-in account likes a song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LikeState {
    pub liked: bool,
}

/// The playlist a song was added to (or that was created for it).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistChange {
    pub playlist_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_and_shelves_use_a_lowercase_type_tag() {
        let album = serde_json::to_value(Target::Album { id: "MPRE1".into() }).unwrap();
        assert_eq!(album, serde_json::json!({"type": "album", "id": "MPRE1"}));
        let cards = ShelfKind::Cards { cards: Vec::new() };
        assert_eq!(serde_json::to_value(cards).unwrap(), serde_json::json!({"type": "cards", "cards": []}));
        let songs = ShelfKind::Songs { tracks: Vec::new(), rows: 4 };
        assert_eq!(serde_json::to_value(songs).unwrap(), serde_json::json!({"type": "songs", "tracks": [], "rows": 4}));
    }

    #[test]
    fn false_track_flags_are_left_out() {
        let track = Track { id: "abc".into(), title: "Song".into(), ..Default::default() };
        let v = serde_json::to_value(&track).unwrap();
        assert!(v.get("music_video").is_none() && v.get("video").is_none() && v.get("explicit").is_none());
        assert_eq!(v["id"], "abc");
    }
}
