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
}
