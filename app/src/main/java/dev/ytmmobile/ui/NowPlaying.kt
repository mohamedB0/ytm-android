package dev.ytmmobile.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.ThumbUp
import androidx.compose.material.icons.rounded.ThumbUpOffAlt
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.ytmmobile.AppViewModel
import dev.ytmmobile.EditState
import dev.ytmmobile.LyricsState
import dev.ytmmobile.PlayerUi
import dev.ytmmobile.QueueEntry

@Composable
fun NowPlayingScreen(vm: AppViewModel, player: PlayerUi, onClose: () -> Unit) {
    val lyrics by vm.lyrics.collectAsState()
    val edit by vm.edit.collectAsState()
    val library by vm.library.collectAsState()
    val currentEdit = if (edit.videoId == player.videoId) edit else EditState(videoId = player.videoId)
    LaunchedEffect(player.videoId) {
        if (player.videoId.isNotBlank()) {
            vm.loadLyrics(player.videoId)
            vm.loadLike(player.videoId)
        }
    }
    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                IconButton(onClick = onClose) {
                    Icon(Icons.Rounded.KeyboardArrowDown, contentDescription = "Close")
                }
                Text(
                    text = "Now Playing",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.weight(1f),
                )
                // Balances the close button so the label stays centred.
                Spacer(Modifier.size(48.dp))
            }
            LazyColumn(
                Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(bottom = 16.dp),
            ) {
                item {
                    Box(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 28.dp, vertical = 12.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Art(
                            url = player.artworkUrl,
                            modifier = Modifier.sizeIn(maxWidth = 380.dp, maxHeight = 380.dp).aspectRatio(1f),
                            shape = RoundedCornerShape(12.dp),
                        )
                    }
                }
                item {
                    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp)) {
                        Text(
                            text = player.title.ifBlank { "Nothing playing" },
                            style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.Bold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (player.artist.isNotBlank()) {
                            Spacer(Modifier.height(4.dp))
                            Text(
                                text = player.artist,
                                style = MaterialTheme.typography.bodyLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        val album = player.album
                        if (!album.isNullOrBlank()) {
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = album,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Spacer(Modifier.height(12.dp))
                        PositionSlider(
                            positionMs = player.positionMs,
                            durationMs = player.durationMs,
                            onSeek = vm::seekTo,
                        )
                        Spacer(Modifier.height(4.dp))
                        PlayerControls(
                            player = player,
                            onShuffle = vm::toggleShuffle,
                            onPrevious = vm::previous,
                            onPlayPause = vm::togglePlay,
                            onNext = vm::next,
                            onRepeat = vm::cycleRepeat,
                        )
                        Spacer(Modifier.height(8.dp))
                        TrackActions(
                            edit = currentEdit,
                            onLike = vm::toggleLike,
                            onAddToPlaylist = vm::openAddToPlaylist,
                        )
                        if (!currentEdit.error.isNullOrBlank()) {
                            Spacer(Modifier.height(4.dp))
                            Text(
                                text = currentEdit.error,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.error,
                                modifier = Modifier.fillMaxWidth(),
                                textAlign = TextAlign.Center,
                            )
                        } else if (!currentEdit.notice.isNullOrBlank()) {
                            Spacer(Modifier.height(4.dp))
                            Text(
                                text = currentEdit.notice,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.fillMaxWidth(),
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                }
                if (player.videoId.isNotBlank()) {
                    item {
                        LyricsSection(state = lyrics, videoId = player.videoId, onRetry = vm::retryLyrics)
                    }
                }
                if (player.queue.size > 1) {
                    item {
                        Column(Modifier.padding(top = 12.dp)) {
                            SectionTitle("Queue", "${player.queue.size} tracks")
                        }
                    }
                    itemsIndexed(player.queue, key = { i, entry -> "$i-${entry.id}" }) { index, entry ->
                        QueueRow(
                            entry = entry,
                            current = index == player.index,
                            onPlay = { vm.playAt(index) },
                            onRemove = { vm.removeFromQueue(index) },
                        )
                    }
                }
            }
        }
    }
    if (edit.pickerOpen) {
        AddToPlaylistDialog(vm, edit, library)
    }
}

@Composable
private fun TrackActions(edit: EditState, onLike: () -> Unit, onAddToPlaylist: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OutlinedButton(onClick = onLike, enabled = !edit.likeBusy && !edit.ratingLoading) {
            if (edit.likeBusy || edit.ratingLoading) {
                CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
            } else {
                Icon(
                    imageVector = if (edit.liked) Icons.Rounded.ThumbUp else Icons.Rounded.ThumbUpOffAlt,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp),
                    tint = if (edit.liked) MaterialTheme.colorScheme.primary else LocalContentColor.current,
                )
            }
            Spacer(Modifier.width(8.dp))
            Text(if (edit.liked) "Liked" else "Like")
        }
        OutlinedButton(onClick = onAddToPlaylist, enabled = !edit.adding) {
            Icon(Icons.AutoMirrored.Rounded.PlaylistAdd, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(8.dp))
            Text("Add to playlist")
        }
    }
}

@Composable
private fun LyricsSection(state: LyricsState, videoId: String, onRetry: () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 12.dp)) {
        Text("Lyrics", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(8.dp))
        when {
            state.videoId != videoId || state.loading -> CircularProgressIndicator(
                modifier = Modifier.size(22.dp),
                strokeWidth = 2.dp,
                color = MaterialTheme.colorScheme.primary,
            )
            state.error != null -> Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = state.error,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = onRetry) { Text("Try again") }
            }
            state.text.isNullOrBlank() -> Text(
                text = "No lyrics for this song",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            else -> Text(
                text = state.text.orEmpty().trim(),
                style = MaterialTheme.typography.bodyLarge,
                lineHeight = 26.sp,
            )
        }
    }
}

@Composable
private fun PositionSlider(positionMs: Long, durationMs: Long, onSeek: (Long) -> Unit) {
    var dragging by remember { mutableStateOf(false) }
    var dragValue by remember { mutableFloatStateOf(0f) }
    val duration = durationMs.coerceAtLeast(1L)
    val shown = if (dragging) dragValue.toLong() else positionMs.coerceIn(0L, duration)
    Column {
        Slider(
            value = shown.toFloat(),
            onValueChange = { value ->
                dragging = true
                dragValue = value
            },
            onValueChangeFinished = {
                dragging = false
                onSeek(dragValue.toLong())
            },
            valueRange = 0f..duration.toFloat(),
            enabled = durationMs > 0,
            modifier = Modifier.fillMaxWidth(),
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(
                text = formatTime((shown / 1000).toInt()),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = formatTime((durationMs.coerceAtLeast(0L) / 1000).toInt()),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun PlayerControls(
    player: PlayerUi,
    onShuffle: () -> Unit,
    onPrevious: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    onRepeat: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = onShuffle) {
            Icon(
                imageVector = Icons.Rounded.Shuffle,
                contentDescription = "Shuffle",
                tint = if (player.shuffle) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        IconButton(onClick = onPrevious) {
            Icon(Icons.Rounded.SkipPrevious, contentDescription = "Previous", modifier = Modifier.size(32.dp))
        }
        FilledIconButton(onClick = onPlayPause, modifier = Modifier.size(64.dp)) {
            if (player.isBuffering) {
                CircularProgressIndicator(
                    modifier = Modifier.size(28.dp),
                    strokeWidth = 3.dp,
                    color = MaterialTheme.colorScheme.onPrimary,
                )
            } else {
                Icon(
                    imageVector = if (player.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = if (player.isPlaying) "Pause" else "Play",
                    modifier = Modifier.size(36.dp),
                )
            }
        }
        IconButton(onClick = onNext) {
            Icon(Icons.Rounded.SkipNext, contentDescription = "Next", modifier = Modifier.size(32.dp))
        }
        IconButton(onClick = onRepeat) {
            Icon(
                imageVector = if (player.repeatMode == PlayerUi.REPEAT_ONE) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                contentDescription = when (player.repeatMode) {
                    PlayerUi.REPEAT_ONE -> "Repeat one"
                    PlayerUi.REPEAT_ALL -> "Repeat all"
                    else -> "Repeat off"
                },
                tint = if (player.repeatMode == PlayerUi.REPEAT_OFF) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.primary,
            )
        }
    }
}

@Composable
private fun QueueRow(entry: QueueEntry, current: Boolean, onPlay: () -> Unit, onRemove: () -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onPlay)
            .padding(start = 16.dp, end = 8.dp, top = 4.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Art(entry.artworkUrl, Modifier.size(40.dp))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(
                text = entry.title.ifBlank { "Unknown title" },
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal,
                color = if (current) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (entry.artist.isNotBlank()) {
                Text(
                    text = entry.artist,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        IconButton(onClick = onRemove, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = Icons.Rounded.Close,
                contentDescription = "Remove from queue",
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}
