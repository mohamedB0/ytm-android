package dev.ytmmobile

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/** YouTube Music pages from the Rust core, decoded into [Models]. */
object Backend {
    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        coerceInputValues = true
    }

    class BackendException(message: String) : Exception(message)

    fun decode(raw: String): String {
        val element = try {
            json.parseToJsonElement(raw)
        } catch (e: Exception) {
            throw BackendException("Unexpected answer from YouTube Music")
        }
        val error = (element as? JsonObject)?.get("error")?.let { runCatching { it.jsonPrimitive }.getOrNull() }
        if (error is JsonPrimitive) throw BackendException(error.contentOrNull ?: "Something went wrong")
        return raw
    }

    private fun <T> decode(raw: String, deserializer: DeserializationStrategy<T>): T {
        val text = decode(raw)
        return try {
            json.decodeFromString(deserializer, text)
        } catch (e: Exception) {
            throw BackendException("Couldn't read YouTube Music's answer")
        }
    }

    private suspend fun <T> call(block: () -> String, deserializer: DeserializationStrategy<T>): T =
        withContext(Dispatchers.IO) { decode(block(), deserializer) }

    suspend fun home(params: String = ""): HomePage =
        call({ Core.home(params) }, HomePage.serializer())

    suspend fun search(query: String, filter: String = "songs"): SearchResult =
        call({ Core.search(query, filter) }, SearchResult.serializer())

    suspend fun album(id: String): Collection =
        call({ Core.album(id) }, Collection.serializer())

    suspend fun playlist(id: String): Collection =
        call({ Core.playlist(id) }, Collection.serializer())

    suspend fun playlistMore(token: String): PlaylistMore =
        call({ Core.playlistMore(token) }, PlaylistMore.serializer())

    suspend fun artist(id: String): ArtistPage =
        call({ Core.artist(id) }, ArtistPage.serializer())

    suspend fun lyrics(videoId: String): Lyrics =
        call({ Core.lyrics(videoId) }, Lyrics.serializer())

    suspend fun setCookie(cookie: String): SessionState =
        call({ Core.setCookie(cookie) }, SessionState.serializer())

    suspend fun restoreCookie(cookie: String): SessionState =
        call({ Core.restoreCookie(cookie) }, SessionState.serializer())

    suspend fun signOut(): SessionState =
        call({ Core.signOut() }, SessionState.serializer())

    suspend fun signedIn(): SessionState =
        call({ Core.signedIn() }, SessionState.serializer())

    suspend fun library(): Library =
        call({ Core.library() }, Library.serializer())

    suspend fun account(): Account =
        call({ Core.account() }, Account.serializer())

    suspend fun songRating(videoId: String): LikeState =
        call({ Core.songRating(videoId) }, LikeState.serializer())

    suspend fun setLike(videoId: String, like: Boolean): LikeState =
        call({ Core.setLike(videoId, like) }, LikeState.serializer())

    suspend fun addToPlaylist(playlistId: String, videoId: String): PlaylistChange =
        call({ Core.addToPlaylist(playlistId, videoId) }, PlaylistChange.serializer())

    suspend fun createPlaylist(title: String, videoId: String): PlaylistChange =
        call({ Core.createPlaylist(title, videoId) }, PlaylistChange.serializer())

    suspend fun removeFromPlaylist(playlistId: String, videoId: String, setVideoId: String): PlaylistChange =
        call({ Core.removeFromPlaylist(playlistId, videoId, setVideoId) }, PlaylistChange.serializer())

    suspend fun renamePlaylist(playlistId: String, title: String): PlaylistChange =
        call({ Core.renamePlaylist(playlistId, title) }, PlaylistChange.serializer())

    suspend fun deletePlaylist(playlistId: String): PlaylistChange =
        call({ Core.deletePlaylist(playlistId) }, PlaylistChange.serializer())

    suspend fun stream(videoId: String): StreamResult =
        withContext(Dispatchers.IO) { streamBlocking(videoId) }

    /** Blocking variant for ExoPlayer's loading thread. */
    fun streamBlocking(videoId: String): StreamResult =
        decode(Core.stream(videoId), StreamResult.serializer())
}
