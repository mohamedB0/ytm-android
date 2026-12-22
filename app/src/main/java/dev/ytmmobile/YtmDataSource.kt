package dev.ytmmobile

import android.net.Uri
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.TransferListener
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap

/** Stream addresses looked up in the Rust core and kept while they last. */
class Streams {
    private val cache = ConcurrentHashMap<String, StreamResult>()

    fun resolve(videoId: String): StreamResult {
        cache[videoId]?.let { return it }
        if (cache.size > 64) cache.clear()
        return cache.computeIfAbsent(videoId) { Backend.streamBlocking(it) }
    }
}

/**
 * Turns the app's `ytm://<videoId>` media items into playable addresses when ExoPlayer opens
 * them, and plays YouTube's HLS fallback through `ytm-hls://<videoId>`. Requests carry the
 * User-Agent the stream was looked up with.
 */
@UnstableApi
class YtmDataSource(private val streams: Streams) : DataSource {
    private val listeners = mutableListOf<TransferListener>()
    private var upstream: DataSource? = null
    private var uri: Uri? = null

    override fun addTransferListener(transferListener: TransferListener) {
        listeners += transferListener
    }

    override fun open(dataSpec: DataSpec): Long {
        val scheme = dataSpec.uri.scheme
        var userAgent = ""
        val spec = if (scheme == "ytm" || scheme == "ytm-hls") {
            val videoId = dataSpec.uri.schemeSpecificPart
            val stream = try {
                streams.resolve(videoId)
            } catch (e: Exception) {
                throw IOException(e.message ?: "Couldn't load the stream", e)
            }
            val url = if (scheme == "ytm-hls") stream.hls else stream.url
            if (url.isNullOrEmpty()) throw IOException("No playable stream for $videoId")
            userAgent = stream.userAgent
            dataSpec.buildUpon().setUri(Uri.parse(url)).build()
        } else {
            dataSpec
        }
        val factory = DefaultHttpDataSource.Factory()
            .setConnectTimeoutMs(15_000)
            .setReadTimeoutMs(20_000)
            .setAllowCrossProtocolRedirects(true)
        if (userAgent.isNotEmpty()) factory.setUserAgent(userAgent)
        val source = factory.createDataSource()
        for (listener in listeners) source.addTransferListener(listener)
        upstream = source
        uri = spec.uri
        return source.open(spec)
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int =
        upstream?.read(buffer, offset, length) ?: throw IOException("Stream not open")

    override fun getUri(): Uri? = uri

    override fun getResponseHeaders(): Map<String, List<String>> = upstream?.responseHeaders ?: emptyMap()

    override fun close() {
        val source = upstream
        upstream = null
        uri = null
        source?.close()
    }

    class Factory(private val streams: Streams) : DataSource.Factory {
        override fun createDataSource(): DataSource = YtmDataSource(streams)
    }
}
