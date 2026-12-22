package dev.ytmmobile

import android.app.Application
import android.content.ComponentName
import android.net.Uri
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
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

sealed interface Screen {
    data object Home : Screen
    data object Search : Screen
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

    private val detailCache = mutableMapOf<Screen, DetailState>()
    private var homeJob: Job? = null
    private var searchJob: Job? = null
    private var detailJob: Job? = null
    private var moreJob: Job? = null

    private var controller: MediaController? = null
    private var controllerFuture: ListenableFuture<MediaController>? = null

    private val playerListener = object : Player.Listener {
        override fun onEvents(player: Player, events: Player.Events) {
            sync()
        }
    }

    init {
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
