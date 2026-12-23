package dev.ytmmobile

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class Thumb(val url: String, val width: Int = 0, val height: Int = 0)

@Serializable
data class Link(val name: String, val id: String? = null)

@Serializable
data class Track(
    val id: String = "",
    val title: String = "",
    val artists: List<Link> = emptyList(),
    val album: Link? = null,
    val duration: Int? = null,
    val thumbs: List<Thumb> = emptyList(),
    @SerialName("track_nr") val trackNr: Int? = null,
    val plays: Long? = null,
    @SerialName("music_video") val musicVideo: Boolean = false,
    val video: Boolean = false,
    val explicit: Boolean = false,
    @SerialName("set_video_id") val setVideoId: String? = null,
) {
    fun artistLine(): String = artists.joinToString(", ") { it.name }
    fun artwork(): String? = thumbs.maxByOrNull { it.width.toLong() * it.height }?.url
}

@Serializable
sealed interface Target {
    @Serializable
    @SerialName("song")
    data class Song(val track: Track) : Target

    @Serializable
    @SerialName("album")
    data class Album(val id: String) : Target

    @Serializable
    @SerialName("playlist")
    data class Playlist(val id: String) : Target

    @Serializable
    @SerialName("artist")
    data class Artist(val id: String) : Target
}

@Serializable
data class Card(
    val title: String = "",
    val subtitle: String = "",
    val thumbs: List<Thumb> = emptyList(),
    val target: Target? = null,
    val round: Boolean = false,
    val links: List<Link> = emptyList(),
) {
    fun artwork(): String? = thumbs.maxByOrNull { it.width.toLong() * it.height }?.url
}

@Serializable
sealed interface ShelfKind {
    @Serializable
    @SerialName("cards")
    data class Cards(val cards: List<Card> = emptyList()) : ShelfKind

    @Serializable
    @SerialName("songs")
    data class Songs(val tracks: List<Track> = emptyList(), val rows: Int = 4) : ShelfKind
}

@Serializable
data class Shelf(
    val title: String = "",
    val strapline: String? = null,
    val kind: ShelfKind,
)

@Serializable
data class Chip(val title: String = "", val params: String? = null, val selected: Boolean = false)

@Serializable
data class HomePage(
    val chips: List<Chip> = emptyList(),
    val shelves: List<Shelf> = emptyList(),
)

@Serializable
data class Collection(
    val id: String = "",
    val kind: String = "",
    val title: String = "",
    val subtitle: String = "",
    val description: String? = null,
    val artists: List<Link> = emptyList(),
    val thumbs: List<Thumb> = emptyList(),
    val tracks: List<Track> = emptyList(),
    val continuation: String? = null,
    val editable: Boolean = false,
) {
    fun artwork(): String? = thumbs.maxByOrNull { it.width.toLong() * it.height }?.url
    fun totalSeconds(): Int = tracks.sumOf { it.duration ?: 0 }
}

@Serializable
data class SearchResult(
    val tracks: List<Track> = emptyList(),
    val cards: List<Card> = emptyList(),
    val continuation: String? = null,
)

@Serializable
data class ArtistPage(
    val id: String = "",
    val name: String = "",
    val description: String? = null,
    val banner: List<Thumb> = emptyList(),
    val subscribers: Long? = null,
    val top: List<Track> = emptyList(),
    @SerialName("top_playlist") val topPlaylist: String? = null,
    val albums: List<Card> = emptyList(),
    val singles: List<Card> = emptyList(),
    val playlists: List<Card> = emptyList(),
    val similar: List<Card> = emptyList(),
) {
    fun bannerUrl(): String? = banner.maxByOrNull { it.width.toLong() * it.height }?.url
}

@Serializable
data class PlaylistMore(
    val tracks: List<Track> = emptyList(),
    val continuation: String? = null,
)

@Serializable
data class Lyrics(val text: String = "")

@Serializable
data class SessionState(@SerialName("signed_in") val signedIn: Boolean = false)

@Serializable
data class Library(
    val playlists: List<Card> = emptyList(),
    val albums: List<Card> = emptyList(),
    val artists: List<Card> = emptyList(),
    @SerialName("playlists_failed") val playlistsFailed: Boolean = false,
    @SerialName("albums_failed") val albumsFailed: Boolean = false,
    @SerialName("artists_failed") val artistsFailed: Boolean = false,
)

@Serializable
data class Account(val name: String? = null, val photo: String? = null)

@Serializable
data class LikeState(val liked: Boolean = false)

@Serializable
data class PlaylistChange(@SerialName("playlist_id") val playlistId: String = "")

@Serializable
data class StreamResult(
    val url: String,
    @SerialName("userAgent") val userAgent: String = "",
    val hls: String? = null,
)

data class QueueEntry(
    val id: String = "",
    val title: String = "",
    val artist: String = "",
    val artworkUrl: String? = null,
)

data class PlayerUi(
    val connected: Boolean = false,
    val videoId: String = "",
    val title: String = "",
    val artist: String = "",
    val album: String? = null,
    val artworkUrl: String? = null,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val durationMs: Long = 0,
    val positionMs: Long = 0,
    val shuffle: Boolean = false,
    val repeatMode: Int = REPEAT_OFF,
    val queue: List<QueueEntry> = emptyList(),
    val index: Int = -1,
) {
    val hasItem: Boolean get() = videoId.isNotEmpty()

    companion object {
        const val REPEAT_OFF = 0
        const val REPEAT_ONE = 1
        const val REPEAT_ALL = 2
    }
}
