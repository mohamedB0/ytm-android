package dev.ytmmobile.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.ytmmobile.AppViewModel
import dev.ytmmobile.Shelf
import dev.ytmmobile.ShelfKind
import dev.ytmmobile.Track

@Composable
fun HomeScreen(vm: AppViewModel) {
    val state by vm.home.collectAsState()
    val page = state.page
    when {
        page == null && state.error != null -> ErrorBox(state.error.orEmpty(), onRetry = vm::refreshHome)
        page == null -> LoadingBox()
        else -> Column(Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Home",
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f),
                )
                if (state.refreshing) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(20.dp),
                        strokeWidth = 2.dp,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    Spacer(Modifier.width(12.dp))
                }
                IconButton(onClick = vm::refreshHome, enabled = !state.loading && !state.refreshing) {
                    Icon(
                        imageVector = Icons.Rounded.Refresh,
                        contentDescription = "Refresh",
                        tint = if (state.refreshing) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
            if (page.chips.isNotEmpty()) {
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(page.chips) { chip ->
                        FilterChip(
                            selected = chip.selected,
                            onClick = { vm.selectChip(chip) },
                            label = { Text(chip.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                            enabled = !state.loading && !state.refreshing,
                        )
                    }
                }
            }
            if (state.error != null) {
                Text(
                    text = state.error.orEmpty(),
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                )
            }
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 4.dp, bottom = 24.dp)) {
                itemsIndexed(page.shelves) { _, shelf -> ShelfView(shelf, vm) }
                if (page.shelves.isEmpty() && !state.refreshing) {
                    item {
                        Text(
                            text = "Nothing here yet.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ShelfView(shelf: Shelf, vm: AppViewModel) {
    when (val kind = shelf.kind) {
        is ShelfKind.Cards -> CardRow(shelf.title, kind.cards, onOpen = vm::open, strapline = shelf.strapline)
        is ShelfKind.Songs -> SongsShelf(shelf.title, shelf.strapline, kind.tracks, kind.rows, vm)
    }
}

@Composable
private fun SongsShelf(title: String, strapline: String?, tracks: List<Track>, rows: Int, vm: AppViewModel) {
    if (tracks.isEmpty()) return
    val rowCount = rows.coerceIn(1, 8)
    val columns = tracks.chunked(rowCount)
    SectionTitle(
        title = title,
        strapline = strapline,
        trailing = {
            IconButton(onClick = { vm.playTracks(tracks, 0) }) {
                Icon(Icons.Rounded.PlayArrow, contentDescription = "Play")
            }
            IconButton(onClick = { vm.startShuffle(tracks) }) {
                Icon(Icons.Rounded.Shuffle, contentDescription = "Shuffle")
            }
        },
    )
    LazyRow(
        contentPadding = PaddingValues(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        itemsIndexed(columns) { colIndex, column ->
            Column(Modifier.width(250.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                column.forEachIndexed { rowIndex, track ->
                    val index = colIndex * rowCount + rowIndex
                    CompactTrackRow(
                        track = track,
                        onClick = { vm.playTracks(tracks, index) },
                        onAddToQueue = { vm.addToQueue(track) },
                    )
                }
            }
        }
    }
    Spacer(Modifier.height(12.dp))
}
