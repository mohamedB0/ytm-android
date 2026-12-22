package dev.ytmmobile

import android.widget.Toast
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.util.concurrent.Executors

/** Plays in the background, with the system's notification and lock screen controls. */
@UnstableApi
class PlaybackService : MediaSessionService() {
    private var session: MediaSession? = null
    private val resolver = Executors.newSingleThreadExecutor()
    @Volatile
    private var destroyed = false

    override fun onCreate() {
        super.onCreate()
        val streams = Streams()
        val player = ExoPlayer.Builder(this)
            .setMediaSourceFactory(DefaultMediaSourceFactory(this).setDataSourceFactory(YtmDataSource.Factory(streams)))
            .setAudioAttributes(
                AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),
                true,
            )
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        // The HLS fallback lists video too: don't download it.
        player.trackSelectionParameters = player.trackSelectionParameters.buildUpon()
            .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, true).build()
        player.addListener(object : Player.Listener {
            override fun onPlayerError(error: PlaybackException) {
                val item = player.currentMediaItem ?: return
                if (item.localConfiguration?.uri?.scheme == "ytm") {
                    val mediaId = item.mediaId
                    val at = player.currentPosition.coerceAtLeast(0)
                    resolver.execute resolve@{
                        val hls = try {
                            streams.resolve(mediaId).hls
                        } catch (e: Exception) {
                            null
                        }
                        mainExecutor.execute fallback@{
                            if (destroyed) return@fallback
                            val current = player.currentMediaItem
                            if (current == null || current.mediaId != mediaId) return@fallback
                            if (current.localConfiguration?.uri?.scheme != "ytm") return@fallback
                            if (!hls.isNullOrEmpty()) {
                                player.setMediaItem(
                                    current.buildUpon()
                                        .setUri("ytm-hls://$mediaId")
                                        .setMimeType(MimeTypes.APPLICATION_M3U8)
                                        .build(),
                                    at,
                                )
                                player.prepare()
                                player.play()
                            } else {
                                toast("Playback failed: ${error.errorCodeName}")
                            }
                        }
                    }
                    return
                }
                toast("Playback failed: ${error.errorCodeName}")
            }
        })
        session = MediaSession.Builder(this, player)
            .setCallback(object : MediaSession.Callback {
                // Items already carry their `ytm://` address; the data source resolves it lazily.
                override fun onAddMediaItems(
                    mediaSession: MediaSession,
                    controller: MediaSession.ControllerInfo,
                    mediaItems: MutableList<MediaItem>,
                ): ListenableFuture<MutableList<MediaItem>> = Futures.immediateFuture(mediaItems)
            })
            .build()
    }

    private fun toast(text: String) {
        mainExecutor.execute { Toast.makeText(this, text, Toast.LENGTH_LONG).show() }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onDestroy() {
        destroyed = true
        resolver.shutdownNow()
        session?.run {
            player.release()
            release()
        }
        session = null
        super.onDestroy()
    }
}
