package dev.ytmmobile

import android.app.Application
import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.webkit.CookieManager
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

sealed interface Screen {
    data object Home : Screen
    data object Search : Screen
    data object Library : Screen
    data class Album(val id: String) : Screen
    data class Playlist(val id: String) : Screen
    data class Artist(val id: String) : Screen
}

data class HomeState(
    val loading: Boolean = false,
    val refreshing: Boolean = false,
    val page: HomePage? = null,
    val error: String? = null,
)

data class SearchState(
    val query: String = "",
    val filter: String = "songs",
    val loading: Boolean = false,
    val result: SearchResult? = null,
    val error: String? = null,
)

data class DetailState(
    val screen: Screen? = null,
    val loading: Boolean = false,
    val error: String? = null,
    val collection: Collection? = null,
    val artist: ArtistPage? = null,
    val loadingMore: Boolean = false,
    val loadMoreFailed: Boolean = false,
)

data class LyricsState(
    val videoId: String = "",
    val loading: Boolean = false,
    val text: String? = null,
    val error: String? = null,
)

data class LibraryState(
    val signedIn: Boolean = false,
    val signingIn: Boolean = false,
    val loading: Boolean = false,
    val library: Library? = null,
    val account: Account? = null,
    val error: String? = null,
)

data class EditState(
    val videoId: String = "",
    val liked: Boolean = false,
    val ratingLoading: Boolean = false,
    val likeBusy: Boolean = false,
    val pickerOpen: Boolean = false,
    val adding: Boolean = false,
    val error: String? = null,
    val addError: String? = null,
    val notice: String? = null,
)

data class PlaylistEditState(
    val playlistId: String = "",
    val busy: Boolean = false,
    val removingIndex: Int? = null,
    val renameOpen: Boolean = false,
    val deleteOpen: Boolean = false,
    val error: String? = null,
    val notice: String? = null,
)

/** Holds the screens' state, the back stack, and the connection to the playback service. */
@UnstableApi
class AppViewModel(app: Application) : AndroidViewModel(app) {
    private val _stack = MutableStateFlow<List<Screen>>(listOf(Screen.Home))
    val stack: StateFlow<List<Screen>> = _stack.asStateFlow()

    private val _home = MutableStateFlow(HomeState())
    val home: StateFlow<HomeState> = _home.asStateFlow()

    private val _search = MutableStateFlow(SearchState())
    val searchState: StateFlow<SearchState> = _search.asStateFlow()

    private val _detail = MutableStateFlow(DetailState())
    val detail: StateFlow<DetailState> = _detail.asStateFlow()

    private val _player = MutableStateFlow(PlayerUi())
    val player: StateFlow<PlayerUi> = _player.asStateFlow()

    private val _lyrics = MutableStateFlow(LyricsState())
    val lyrics: StateFlow<LyricsState> = _lyrics.asStateFlow()

    private val _library = MutableStateFlow(LibraryState())
    val library: StateFlow<LibraryState> = _library.asStateFlow()

    private val _edit = MutableStateFlow(EditState())
    val edit: StateFlow<EditState> = _edit.asStateFlow()

    private val _playlistEdit = MutableStateFlow(PlaylistEditState())
    val playlistEdit: StateFlow<PlaylistEditState> = _playlistEdit.asStateFlow()

    private val prefs = app.getSharedPreferences("ytm_session", Context.MODE_PRIVATE)
    private val detailCache = mutableMapOf<Screen, DetailState>()
    private val lyricsCache = mutableMapOf<String, String>()
    private var homeJob: Job? = null
    private var searchJob: Job? = null
    private var detailJob: Job? = null
    private var moreJob: Job? = null
    private var lyricsJob: Job? = null
    private var libraryJob: Job? = null
    private var likeJob: Job? = null
    private var addJob: Job? = null
    private var playlistJob: Job? = null

    private var controller: MediaController? = null
    private var controllerFuture: ListenableFuture<MediaController>? = null

    private val playerListener = object : Player.Listener {
        override fun onEvents(player: Player, events: Player.Events) {
            sync()
        }
    }

    init {
        restoreSession()
        loadHome()
        connect()
        viewModelScope.launch {
            while (isActive) {
                val c = controller
                if (c != null) {
                    val p = _player.value
                    val position = c.currentPosition.coerceAtLeast(0)
                    val duration = c.duration.coerceAtLeast(0)
                    if (p.positionMs != position || p.durationMs != duration) {
                        _player.value = p.copy(positionMs = position, durationMs = duration)
                    }
                }
                delay(500)
            }
        }
    }

    private fun connect() {
        val app = getApplication<Application>()
        val token = SessionToken(app, ComponentName(app, PlaybackService::class.java))
        val future = MediaController.Builder(app, token).buildAsync()
        controllerFuture = future
        future.addListener({
            if (future.isCancelled) return@addListener
            val c = try {
                future.get()
            } catch (e: Exception) {
                return@addListener
            }
            controller = c
            c.addListener(playerListener)
            sync()
        }, ContextCompat.getMainExecutor(app))
    }

    // ---------------------------------------------------------------- home

    fun loadHome(params: String = "") {
        homeJob?.cancel()
        _home.update { it.copy(loading = it.page == null, refreshing = it.page != null, error = null) }
        homeJob = viewModelScope.launch {
            try {
                val page = Backend.home(params)
                _home.value = HomeState(page = page)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _home.update { it.copy(loading = false, refreshing = false, error = e.message ?: "Couldn't load Home") }
            }
        }
    }

    fun selectChip(chip: Chip) {
        if (_home.value.loading || _home.value.refreshing) return
        loadHome(chip.params.orEmpty())
    }

    fun refreshHome() {
        val params = _home.value.page?.chips?.firstOrNull { it.selected }?.params.orEmpty()
        loadHome(params)
    }

    // -------------------------------------------------------------- search

    fun search(query: String, filter: String = _search.value.filter) {
        val q = query.trim()
        if (q.isEmpty()) return
        searchJob?.cancel()
        _search.update { it.copy(query = q, filter = filter, loading = true, error = null) }
        searchJob = viewModelScope.launch {
            try {
                val result = Backend.search(q, filter)
                _search.update { if (it.query == q && it.filter == filter) it.copy(result = result, loading = false) else it }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _search.update {
                    if (it.query == q && it.filter == filter) it.copy(loading = false, error = e.message ?: "Search failed") else it
                }
            }
        }
    }

    fun setSearchFilter(filter: String) {
        if (_search.value.filter == filter) return
        _search.update { it.copy(filter = filter) }
        val current = _search.value
        if (current.query.isNotEmpty()) search(current.query, filter)
    }

    // ----------------------------------------------------------- navigation

    fun goRoot(screen: Screen) {
        val current = _stack.value
        if (current.size == 1 && current.first() == screen) return
        _stack.value = listOf(screen)
        if (screen == Screen.Home && _home.value.page == null && !_home.value.loading) loadHome()
        if (screen == Screen.Library) loadLibrary()
    }

    fun open(target: Target?) {
        when (target) {
            is Target.Song -> playTracks(listOf(target.track), 0)
            is Target.Album -> pushDetail(Screen.Album(target.id))
            is Target.Playlist -> pushDetail(Screen.Playlist(target.id))
            is Target.Artist -> pushDetail(Screen.Artist(target.id))
            null -> {}
        }
    }

    fun openAlbum(id: String) = pushDetail(Screen.Album(id))

    fun openPlaylist(id: String) = pushDetail(Screen.Playlist(id))

    fun openArtist(id: String) = pushDetail(Screen.Artist(id))

    private fun pushDetail(screen: Screen) {
        _stack.update { it + screen }
        loadDetail(screen)
    }

    fun back() {
        val current = _stack.value
        if (current.size <= 1) return
        val next = current.dropLast(1)
        _stack.value = next
        val top = next.last()
        if (top is Screen.Album || top is Screen.Playlist || top is Screen.Artist) {
            val cached = detailCache[top]
            if (cached != null && cached.error == null) {
                _detail.value = cached
            } else {
                detailCache.remove(top)
                loadDetail(top)
            }
        }
    }

    private fun loadDetail(screen: Screen) {
        val cached = detailCache[screen]
        if (cached != null && cached.error == null) {
            _detail.value = cached
            return
        }
        detailJob?.cancel()
        moreJob?.cancel()
        _detail.value = DetailState(screen = screen, loading = true)
        detailJob = viewModelScope.launch {
            try {
                val loaded = when (screen) {
                    is Screen.Album -> DetailState(screen = screen, collection = Backend.album(screen.id))
                    is Screen.Playlist -> DetailState(screen = screen, collection = Backend.playlist(screen.id))
                    is Screen.Artist -> DetailState(screen = screen, artist = Backend.artist(screen.id))
                    else -> return@launch
                }
                detailCache[screen] = loaded
                if (_detail.value.screen == screen) _detail.value = loaded
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (_detail.value.screen == screen) {
                    _detail.value = DetailState(screen = screen, error = e.message ?: "Couldn't load this page")
                }
            }
        }
    }

    fun retryDetail() {
        val screen = _detail.value.screen ?: return
        detailCache.remove(screen)
        loadDetail(screen)
    }

    fun loadMore() {
        val state = _detail.value
        val screen = state.screen
        val collection = state.collection ?: return
        val token = collection.continuation ?: return
        if (screen !is Screen.Playlist || state.loadingMore || state.loading || state.loadMoreFailed) return
        _detail.value = state.copy(loadingMore = true)
        moreJob?.cancel()
        moreJob = viewModelScope.launch {
            try {
                val more = Backend.playlistMore(token)
                val cur = _detail.value
                if (cur.screen != screen) return@launch
                val base = cur.collection ?: return@launch
                val merged = base.copy(tracks = base.tracks + more.tracks, continuation = more.continuation)
                val next = cur.copy(collection = merged, loadingMore = false, loadMoreFailed = false)
                detailCache[screen] = next
                _detail.value = next
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                val cur = _detail.value
                if (cur.screen == screen) _detail.value = cur.copy(loadingMore = false, loadMoreFailed = true)
            }
        }
    }

    fun retryLoadMore() {
        _detail.update { if (it.loadMoreFailed) it.copy(loadMoreFailed = false) else it }
        loadMore()
    }

    // -------------------------------------------------------------- library

    private fun restoreSession() {
        val cookie = prefs.getString("cookie", null)?.takeIf { it.isNotBlank() } ?: return
        viewModelScope.launch {
            val ok = withContext(Dispatchers.IO) { runCatching { Backend.restoreCookie(cookie) }.isSuccess }
            if (ok) {
                _library.update { it.copy(signedIn = true) }
                loadAccount()
                loadHome()
            }
        }
    }

    fun signIn(cookie: String) {
        if (_library.value.signingIn) return
        _library.update { it.copy(signingIn = true, error = null) }
        viewModelScope.launch {
            try {
                Backend.setCookie(cookie)
                prefs.edit().putString("cookie", cookie).apply()
                _library.update { it.copy(signedIn = true, signingIn = false, library = null, error = null) }
                loadAccount()
                loadLibrary(force = true)
                loadHome()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _library.update { it.copy(signingIn = false, error = e.message ?: "Couldn't sign in") }
            }
        }
    }

    fun signOut() {
        libraryJob?.cancel()
        likeJob?.cancel()
        addJob?.cancel()
        playlistJob?.cancel()
        _edit.value = EditState()
        _playlistEdit.value = PlaylistEditState()
        viewModelScope.launch {
            withContext(Dispatchers.IO) { runCatching { Backend.signOut() } }
            prefs.edit().remove("cookie").apply()
            runCatching {
                CookieManager.getInstance().removeAllCookies(null)
                CookieManager.getInstance().flush()
            }
            detailCache.clear()
            _library.value = LibraryState()
            loadHome()
        }
    }

    private fun loadAccount() {
        viewModelScope.launch {
            try {
                val account = Backend.account()
                _library.update { it.copy(account = account) }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
            }
        }
    }

    fun loadLibrary(force: Boolean = false) {
        val state = _library.value
        if (!state.signedIn) return
        if (!force && (state.library != null || state.loading)) return
        libraryJob?.cancel()
        _library.update { it.copy(loading = true, error = null) }
        libraryJob = viewModelScope.launch {
            try {
                val lib = Backend.library()
                _library.update { it.copy(loading = false, library = lib, error = null) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _library.update { it.copy(loading = false, error = e.message ?: "Couldn't load your library") }
            }
        }
    }

    // ------------------------------------------------------------ edits

    private fun invalidatePlaylist(id: String) {
        val screen = Screen.Playlist(id)
        detailCache.remove(screen)
        if (_detail.value.screen == screen) loadDetail(screen)
    }

    private fun updateCachedCollection(screen: Screen, transform: (Collection) -> Collection) {
        detailCache[screen]?.let { cached ->
            val collection = cached.collection
            if (collection != null) detailCache[screen] = cached.copy(collection = transform(collection))
        }
        val current = _detail.value
        val collection = current.collection
        if (current.screen == screen && collection != null) {
            _detail.value = current.copy(collection = transform(collection))
        }
    }

    fun loadLike(videoId: String) {
        likeJob?.cancel()
        if (videoId.isBlank()) {
            _edit.value = EditState()
            return
        }
        if (!_library.value.signedIn) {
            _edit.value = EditState(videoId = videoId)
            return
        }
        _edit.value = EditState(videoId = videoId, ratingLoading = true)
        likeJob = viewModelScope.launch {
            try {
                val rating = Backend.songRating(videoId)
                _edit.update {
                    if (it.videoId == videoId && !it.likeBusy) it.copy(liked = rating.liked, ratingLoading = false)
                    else if (it.videoId == videoId) it.copy(ratingLoading = false)
                    else it
                }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                _edit.update { if (it.videoId == videoId) it.copy(ratingLoading = false) else it }
            }
        }
    }

    fun toggleLike() {
        val videoId = _player.value.videoId
        if (videoId.isBlank()) return
        if (!_library.value.signedIn) {
            _edit.update { it.copy(videoId = videoId, error = "Sign in from the Library tab to like songs.") }
            return
        }
        val state = _edit.value
        if (state.likeBusy || state.ratingLoading) return
        val liked = state.videoId == videoId && state.liked
        val target = !liked
        likeJob?.cancel()
        _edit.update { it.copy(videoId = videoId, liked = liked, likeBusy = true, error = null, notice = null) }
        likeJob = viewModelScope.launch {
            try {
                val result = Backend.setLike(videoId, target)
                _edit.update {
                    if (it.videoId == videoId) {
                        it.copy(
                            liked = result.liked,
                            likeBusy = false,
                            notice = if (result.liked) "Added to Liked songs" else "Removed from Liked songs",
                        )
                    } else {
                        it
                    }
                }
                invalidatePlaylist("FEmusic_liked_videos")
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _edit.update {
                    if (it.videoId == videoId) it.copy(likeBusy = false, error = e.message ?: "Couldn't update the like")
                    else it
                }
            }
        }
    }

    fun openAddToPlaylist() {
        val videoId = _player.value.videoId
        if (videoId.isBlank()) return
        if (!_library.value.signedIn) {
            _edit.update { it.copy(videoId = videoId, error = "Sign in from the Library tab to add songs to playlists.") }
            return
        }
        _edit.update { it.copy(videoId = videoId, pickerOpen = true, error = null, notice = null, addError = null) }
        loadLibrary()
    }

    fun closeAddToPlaylist() {
        if (_edit.value.adding) return
        _edit.update { it.copy(pickerOpen = false, addError = null) }
    }

    fun addCurrentToPlaylist(playlistId: String, title: String) {
        val videoId = _player.value.videoId
        if (videoId.isBlank() || _edit.value.adding) return
        if (!_library.value.signedIn) {
            _edit.update { it.copy(pickerOpen = false, error = "Sign in from the Library tab to edit playlists.") }
            return
        }
        _edit.update { it.copy(adding = true, addError = null) }
        addJob?.cancel()
        addJob = viewModelScope.launch {
            try {
                Backend.addToPlaylist(playlistId, videoId)
                _edit.update { it.copy(adding = false, pickerOpen = false, notice = "Added to \"$title\"") }
                invalidatePlaylist(playlistId)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _edit.update { it.copy(adding = false, addError = e.message ?: "Couldn't add to the playlist") }
            }
        }
    }

    fun createPlaylistForCurrent(title: String) {
        val videoId = _player.value.videoId
        if (videoId.isBlank() || _edit.value.adding) return
        val name = title.trim()
        if (name.isEmpty()) {
            _edit.update { it.copy(addError = "Name the playlist first") }
            return
        }
        if (!_library.value.signedIn) {
            _edit.update { it.copy(pickerOpen = false, error = "Sign in from the Library tab to edit playlists.") }
            return
        }
        _edit.update { it.copy(adding = true, addError = null) }
        addJob?.cancel()
        addJob = viewModelScope.launch {
            try {
                Backend.createPlaylist(name, videoId)
                _edit.update { it.copy(adding = false, pickerOpen = false, notice = "Created \"$name\" and added the song") }
                loadLibrary(force = true)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _edit.update { it.copy(adding = false, addError = e.message ?: "Couldn't create the playlist") }
            }
        }
    }

    fun openRenamePlaylist(playlistId: String) {
        if (!_library.value.signedIn) {
            _playlistEdit.value = PlaylistEditState(playlistId = playlistId, error = "Sign in from the Library tab to edit playlists.")
            return
        }
        if (_playlistEdit.value.busy) return
        _playlistEdit.value = PlaylistEditState(playlistId = playlistId, renameOpen = true)
    }

    fun openDeletePlaylist(playlistId: String) {
        if (!_library.value.signedIn) {
            _playlistEdit.value = PlaylistEditState(playlistId = playlistId, error = "Sign in from the Library tab to edit playlists.")
            return
        }
        if (_playlistEdit.value.busy) return
        _playlistEdit.value = PlaylistEditState(playlistId = playlistId, deleteOpen = true)
    }

    fun closePlaylistDialog() {
        if (_playlistEdit.value.busy) return
        _playlistEdit.update { it.copy(renameOpen = false, deleteOpen = false, error = null) }
    }

    fun renamePlaylist(playlistId: String, title: String) {
        val name = title.trim()
        if (_playlistEdit.value.busy) return
        if (name.isEmpty()) {
            _playlistEdit.update { it.copy(playlistId = playlistId, error = "Name the playlist first") }
            return
        }
        if (!_library.value.signedIn) {
            _playlistEdit.value = PlaylistEditState(playlistId = playlistId, error = "Sign in from the Library tab to edit playlists.")
            return
        }
        playlistJob?.cancel()
        _playlistEdit.update { it.copy(playlistId = playlistId, busy = true, error = null, notice = null) }
        playlistJob = viewModelScope.launch {
            try {
                Backend.renamePlaylist(playlistId, name)
                updateCachedCollection(Screen.Playlist(playlistId)) { it.copy(title = name) }
                _library.update { state ->
                    val lib = state.library ?: return@update state
                    val playlists = lib.playlists.map { card ->
                        if ((card.target as? Target.Playlist)?.id == playlistId) card.copy(title = name) else card
                    }
                    state.copy(library = lib.copy(playlists = playlists))
                }
                _playlistEdit.update {
                    if (it.playlistId == playlistId) it.copy(busy = false, renameOpen = false, notice = "Playlist renamed")
                    else it
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _playlistEdit.update {
                    if (it.playlistId == playlistId) it.copy(busy = false, error = e.message ?: "Couldn't rename the playlist")
                    else it
                }
            }
        }
    }

    fun deletePlaylist(playlistId: String) {
        if (_playlistEdit.value.busy) return
        if (!_library.value.signedIn) {
            _playlistEdit.value = PlaylistEditState(playlistId = playlistId, error = "Sign in from the Library tab to edit playlists.")
            return
        }
        playlistJob?.cancel()
        _playlistEdit.update { it.copy(playlistId = playlistId, busy = true, error = null, notice = null) }
        playlistJob = viewModelScope.launch {
            try {
                Backend.deletePlaylist(playlistId)
                val screen = Screen.Playlist(playlistId)
                detailCache.remove(screen)
                _playlistEdit.value = PlaylistEditState()
                if (_stack.value.lastOrNull() == screen) back()
                _library.update { state ->
                    val lib = state.library ?: return@update state
                    val playlists = lib.playlists.filterNot { (it.target as? Target.Playlist)?.id == playlistId }
                    state.copy(library = lib.copy(playlists = playlists))
                }
                loadLibrary(force = true)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _playlistEdit.update {
                    if (it.playlistId == playlistId) it.copy(busy = false, error = e.message ?: "Couldn't delete the playlist")
                    else it
                }
            }
        }
    }

    fun removeFromPlaylist(playlistId: String, index: Int, track: Track) {
        if (_playlistEdit.value.busy) return
        if (!_library.value.signedIn) {
            _playlistEdit.value = PlaylistEditState(playlistId = playlistId, error = "Sign in from the Library tab to edit playlists.")
            return
        }
        val setVideoId = track.setVideoId
        if (setVideoId.isNullOrBlank() || track.id.isBlank()) {
            _playlistEdit.value = PlaylistEditState(playlistId = playlistId, error = "This song can't be removed from the playlist.")
            return
        }
        playlistJob?.cancel()
        _playlistEdit.value = PlaylistEditState(playlistId = playlistId, busy = true, removingIndex = index)
        playlistJob = viewModelScope.launch {
            try {
                Backend.removeFromPlaylist(playlistId, track.id, setVideoId)
                updateCachedCollection(Screen.Playlist(playlistId)) { collection ->
                    collection.copy(tracks = collection.tracks.filterNot { it.setVideoId == setVideoId })
                }
                val title = track.title.ifBlank { "song" }
                _playlistEdit.update {
                    if (it.playlistId == playlistId) it.copy(busy = false, removingIndex = null, notice = "Removed \"$title\"")
                    else it
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _playlistEdit.update {
                    if (it.playlistId == playlistId) it.copy(busy = false, removingIndex = null, error = e.message ?: "Couldn't remove the song")
                    else it
                }
            }
        }
    }

    // --------------------------------------------------------------- lyrics

    fun loadLyrics(videoId: String, force: Boolean = false) {
        if (videoId.isBlank()) return
        if (!force && _lyrics.value.videoId == videoId && _lyrics.value.loading) return
        if (!force) {
            val cached = lyricsCache[videoId]
            if (cached != null) {
                lyricsJob?.cancel()
                _lyrics.value = LyricsState(videoId = videoId, text = cached)
                return
            }
        }
        lyricsJob?.cancel()
        _lyrics.value = LyricsState(videoId = videoId, loading = true)
        lyricsJob = viewModelScope.launch {
            try {
                val result = Backend.lyrics(videoId)
                lyricsCache[videoId] = result.text
                _lyrics.update { if (it.videoId == videoId) LyricsState(videoId = videoId, text = result.text) else it }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _lyrics.update {
                    if (it.videoId == videoId) LyricsState(videoId = videoId, error = e.message ?: "Couldn't load lyrics") else it
                }
            }
        }
    }

    fun retryLyrics() {
        val videoId = _lyrics.value.videoId
        if (videoId.isNotBlank()) loadLyrics(videoId, force = true)
    }

    // ------------------------------------------------------------- playback

    private fun mediaItem(track: Track): MediaItem {
        val metadata = MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(track.artistLine().ifEmpty { null })
            .setAlbumTitle(track.album?.name)
            .setArtworkUri(track.artwork()?.let(Uri::parse))
            .build()
        return MediaItem.Builder()
            .setMediaId(track.id)
            .setUri("ytm://${track.id}")
            .setMediaMetadata(metadata)
            .build()
    }

    private fun startQueue(tracks: List<Track>, shuffle: Boolean) {
        val c = controller ?: return
        val playable = tracks.filter { it.id.isNotBlank() }
        if (playable.isEmpty()) return
        c.setMediaItems(playable.map(::mediaItem))
        c.shuffleModeEnabled = shuffle
        c.prepare()
        c.play()
        sync()
    }

    fun playTrack(track: Track) = playTracks(listOf(track), 0)

    fun playTracks(tracks: List<Track>, startIndex: Int = 0) {
        val c = controller ?: return
        val playable = tracks.filter { it.id.isNotBlank() }
        if (playable.isEmpty()) return
        c.setMediaItems(playable.map(::mediaItem), startIndex.coerceIn(0, playable.lastIndex), 0L)
        c.prepare()
        c.play()
        sync()
    }

    fun playCollection(collection: Collection, shuffle: Boolean = false) = startQueue(collection.tracks, shuffle)

    fun startShuffle(tracks: List<Track>) = startQueue(tracks, true)

    fun playArtistTop(page: ArtistPage, shuffle: Boolean = false) {
        if (page.top.isNotEmpty()) {
            startQueue(page.top, shuffle)
        } else {
            page.topPlaylist?.let(::openPlaylist)
        }
    }

    fun playAt(index: Int) {
        val c = controller ?: return
        if (index !in 0 until c.mediaItemCount) return
        c.seekTo(index, 0L)
        c.play()
        sync()
    }

    fun addToQueue(track: Track) {
        val c = controller ?: return
        if (track.id.isBlank()) return
        c.addMediaItem(mediaItem(track))
        sync()
    }

    fun playNext(track: Track) {
        val c = controller ?: return
        if (track.id.isBlank()) return
        if (c.mediaItemCount == 0) {
            playTracks(listOf(track), 0)
            return
        }
        val at = (c.currentMediaItemIndex + 1).coerceIn(0, c.mediaItemCount)
        c.addMediaItem(at, mediaItem(track))
        sync()
    }

    fun removeFromQueue(index: Int) {
        val c = controller ?: return
        if (index in 0 until c.mediaItemCount) {
            c.removeMediaItem(index)
            sync()
        }
    }

    fun togglePlay() {
        val c = controller ?: return
        if (c.mediaItemCount == 0) return
        if (c.playbackState == Player.STATE_IDLE) c.prepare()
        if (c.isPlaying) c.pause() else c.play()
    }

    fun next() {
        val c = controller ?: return
        if (c.hasNextMediaItem()) c.seekToNextMediaItem()
    }

    fun previous() {
        val c = controller ?: return
        if (c.currentPosition > 3_000) c.seekTo(0L) else c.seekToPreviousMediaItem()
        sync()
    }

    fun seekTo(positionMs: Long) {
        controller?.seekTo(positionMs.coerceAtLeast(0))
        sync()
    }

    fun toggleShuffle() {
        val c = controller ?: return
        c.shuffleModeEnabled = !c.shuffleModeEnabled
        sync()
    }

    fun cycleRepeat() {
        val c = controller ?: return
        c.repeatMode = when (c.repeatMode) {
            Player.REPEAT_MODE_OFF -> Player.REPEAT_MODE_ALL
            Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE
            else -> Player.REPEAT_MODE_OFF
        }
        sync()
    }

    private fun sync() {
        val c = controller ?: return
        val timeline = c.currentTimeline
        val index = c.currentMediaItemIndex
        val window = Timeline.Window()
        val queue = ArrayList<QueueEntry>(timeline.windowCount)
        var item: MediaItem? = null
        for (i in 0 until timeline.windowCount) {
            timeline.getWindow(i, window)
            val mi = window.mediaItem
            if (i == index) item = mi
            val m = mi.mediaMetadata
            queue += QueueEntry(
                id = mi.mediaId,
                title = m.title?.toString().orEmpty(),
                artist = m.artist?.toString().orEmpty(),
                artworkUrl = m.artworkUri?.toString(),
            )
        }
        val md = item?.mediaMetadata
        _player.value = PlayerUi(
            connected = true,
            videoId = item?.mediaId.orEmpty(),
            title = md?.title?.toString().orEmpty(),
            artist = md?.artist?.toString().orEmpty(),
            album = md?.albumTitle?.toString(),
            artworkUrl = md?.artworkUri?.toString(),
            isPlaying = c.isPlaying,
            isBuffering = c.playbackState == Player.STATE_BUFFERING,
            durationMs = c.duration.coerceAtLeast(0),
            positionMs = c.currentPosition.coerceAtLeast(0),
            shuffle = c.shuffleModeEnabled,
            repeatMode = c.repeatMode,
            queue = queue,
            index = index,
        )
    }

    override fun onCleared() {
        controller?.removeListener(playerListener)
        controllerFuture?.let { MediaController.releaseFuture(it) }
        controller = null
        controllerFuture = null
        super.onCleared()
    }
}
