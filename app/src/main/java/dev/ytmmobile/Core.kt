package dev.ytmmobile

/**
 * The Rust library. Every call blocks on the network and returns JSON, or `{"error": "…"}`
 * when something went wrong: never call these on the main thread.
 */
object Core {
    init {
        System.loadLibrary("ytmcore")
    }

    external fun home(params: String): String

    external fun search(query: String, filter: String): String

    external fun album(id: String): String

    external fun playlist(id: String): String

    external fun playlistMore(token: String): String

    external fun artist(id: String): String

    external fun stream(videoId: String): String

    external fun lyrics(videoId: String): String

    external fun setCookie(cookie: String): String

    external fun restoreCookie(cookie: String): String

    external fun signOut(): String

    external fun signedIn(): String

    external fun library(): String

    external fun account(): String

    external fun songRating(videoId: String): String

    external fun setLike(videoId: String, like: Boolean): String

    external fun addToPlaylist(playlistId: String, videoId: String): String

    external fun createPlaylist(title: String, videoId: String): String

    external fun removeFromPlaylist(playlistId: String, videoId: String, setVideoId: String): String

    external fun renamePlaylist(playlistId: String, title: String): String

    external fun deletePlaylist(playlistId: String): String
}
