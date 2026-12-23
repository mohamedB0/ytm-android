package dev.ytmmobile.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.ArrowBack
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.ytmmobile.AppViewModel
import dev.ytmmobile.ArtistPage
import dev.ytmmobile.Card
import dev.ytmmobile.Collection
import dev.ytmmobile.DetailState
import dev.ytmmobile.PlaylistEditState

@Composable
fun DetailScreens(vm: AppViewModel) {
    val state by vm.detail.collectAsState()
    val collection = state.collection
    val artist = state.artist
    Box(Modifier.fillMaxSize()) {
        when {
            state.loading -> {
                LoadingBox()
                BackButton(vm::back, Modifier.align(Alignment.TopStart))
            }
            state.error != null -> {
                ErrorBox(state.error.orEmpty(), onRetry = vm::retryDetail)
                BackButton(vm::back, Modifier.align(Alignment.TopStart))
            }
            collection != null -> CollectionScreen(collection, state, vm)
            artist != null -> ArtistScreen(artist, vm)
            else -> LoadingBox()
        }
    }
}

@Composable
private fun BackButton(onBack: () -> Unit, modifier: Modifier = Modifier) {
    IconButton(onClick = onBack, modifier = modifier) {
        Icon(Icons.Rounded.ArrowBack, contentDescription = "Back")
    }
}

@Composable
private fun CollectionScreen(collection: Collection, state: DetailState, vm: AppViewModel) {
    val tracks = collection.tracks
    val isPlaylist = collection.kind == "playlist"
    val library by vm.library.collectAsState()
    val edit by vm.playlistEdit.collectAsState()
    val editState = if (edit.playlistId == collection.id) edit else PlaylistEditState(playlistId = collection.id)
    val canEdit = isPlaylist && collection.editable && library.signedIn
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
        item {
            DetailHeader(
                title = collection.title,
                subtitle = collection.subtitle.takeIf { it.isNotBlank() },
                onBack = vm::back,
                trailing = if (canEdit) {
                    {
                        PlaylistMenu(
                            enabled = !editState.busy,
                            onRename = { vm.openRenamePlaylist(collection.id) },
                            onDelete = { vm.openDeletePlaylist(collection.id) },
                        )
                    }
                } else {
                    null
                },
            )
        }
        item {
            Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Art(
                        url = collection.artwork(),
                        modifier = Modifier.size(132.dp),
                        shape = RoundedCornerShape(8.dp),
                        icon = if (isPlaylist) Icons.Rounded.QueueMusic else Icons.Rounded.Album,
                    )
                    Spacer(Modifier.width(16.dp))
                    Column(Modifier.weight(1f)) {
                        Text(
                            text = collection.title,
                            style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.Bold,
                            maxLines = 3,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.height(4.dp))
                        if (collection.artists.isNotEmpty()) {
                            ArtistLinks(collection.artists, vm::openArtist)
                        } else if (isPlaylist && collection.subtitle.isNotBlank()) {
                            Text(
                                text = collection.subtitle,
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Spacer(Modifier.height(4.dp))
                        val meta = buildList {
                            if (isPlaylist) add("Playlist")
                            add(formatTotal(collection))
                        }.joinToString(" · ")
                        Text(
                            text = meta,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                val description = collection.description
                if (!description.isNullOrBlank()) {
                    Spacer(Modifier.height(12.dp))
                    var expanded by rememberSaveable(collection.id) { mutableStateOf(false) }
                    Text(
                        text = description,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = if (expanded) Int.MAX_VALUE else 3,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.clickable { expanded = !expanded },
                    )
                }
                Spacer(Modifier.height(12.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Button(
                        onClick = { vm.playCollection(collection) },
                        enabled = tracks.isNotEmpty(),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("Play")
                    }
                    FilledTonalButton(
                        onClick = { vm.playCollection(collection, shuffle = true) },
                        enabled = tracks.isNotEmpty(),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.Shuffle, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("Shuffle")
                    }
                }
                val inlineError = editState.error
                val inlineNotice = editState.notice
                if (!editState.renameOpen && !editState.deleteOpen && !inlineError.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = inlineError,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error,
                    )
                } else if (!editState.renameOpen && !editState.deleteOpen && !inlineNotice.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = inlineNotice,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
                Spacer(Modifier.height(8.dp))
            }
        }
        itemsIndexed(tracks, key = { i, t -> "${t.id}-${t.setVideoId ?: i}" }) { i, track ->
            TrackRow(
                track = track,
                onClick = { vm.playTracks(tracks, i) },
                onAddToQueue = { vm.addToQueue(track) },
                onRemove = if (canEdit && track.setVideoId != null) {
                    { vm.removeFromPlaylist(collection.id, i, track) }
                } else {
                    null
                },
                removeEnabled = !editState.busy,
                removing = editState.busy && editState.removingIndex == i,
                index = i + 1,
            )
        }
        if (collection.continuation != null) {
            item { LoadMoreFooter(state, vm) }
        }
    }
    if (editState.renameOpen) {
        RenamePlaylistDialog(
            collection = collection,
            state = editState,
            onDismiss = vm::closePlaylistDialog,
            onRename = { title -> vm.renamePlaylist(collection.id, title) },
        )
    }
    if (editState.deleteOpen) {
        DeletePlaylistDialog(
            collection = collection,
            state = editState,
            onDismiss = vm::closePlaylistDialog,
            onDelete = { vm.deletePlaylist(collection.id) },
        )
    }
}

@Composable
private fun PlaylistMenu(enabled: Boolean, onRename: () -> Unit, onDelete: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }, enabled = enabled) {
            Icon(Icons.Rounded.MoreVert, contentDescription = "Playlist options")
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            DropdownMenuItem(
                text = { Text("Rename playlist") },
                leadingIcon = { Icon(Icons.Rounded.Edit, contentDescription = null) },
                enabled = enabled,
                onClick = {
                    open = false
                    onRename()
                },
            )
            DropdownMenuItem(
                text = { Text("Delete playlist", color = MaterialTheme.colorScheme.error) },
                leadingIcon = {
                    Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = MaterialTheme.colorScheme.error)
                },
                enabled = enabled,
                onClick = {
                    open = false
                    onDelete()
                },
            )
        }
    }
}

@Composable
private fun RenamePlaylistDialog(
    collection: Collection,
    state: PlaylistEditState,
    onDismiss: () -> Unit,
    onRename: (String) -> Unit,
) {
    var title by rememberSaveable(collection.id, collection.title) { mutableStateOf(collection.title) }
    AlertDialog(
        onDismissRequest = { if (!state.busy) onDismiss() },
        title = { Text("Rename playlist") },
        text = {
            Column(Modifier.fillMaxWidth()) {
                OutlinedTextField(
                    value = title,
                    onValueChange = { title = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("Playlist name") },
                    enabled = !state.busy,
                )
                if (!state.error.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = state.error,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
            }
        },
        confirmButton = {
            Button(
                onClick = { onRename(title) },
                enabled = title.isNotBlank() && !state.busy,
            ) {
                if (state.busy) {
                    CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(8.dp))
                }
                Text("Save")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss, enabled = !state.busy) { Text("Cancel") }
        },
    )
}

@Composable
private fun DeletePlaylistDialog(
    collection: Collection,
    state: PlaylistEditState,
    onDismiss: () -> Unit,
    onDelete: () -> Unit,
) {
    AlertDialog(
        onDismissRequest = { if (!state.busy) onDismiss() },
        title = { Text("Delete playlist?") },
        text = {
            Column(Modifier.fillMaxWidth()) {
                Text(
                    text = "\"${collection.title}\" will be permanently deleted from your YouTube Music library.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                if (!state.error.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = state.error,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
            }
        },
        confirmButton = {
            Button(
                onClick = onDelete,
                enabled = !state.busy,
                colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error),
            ) {
                if (state.busy) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 2.dp,
                        color = MaterialTheme.colorScheme.onError,
                    )
                    Spacer(Modifier.width(8.dp))
                }
                Text("Delete")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss, enabled = !state.busy) { Text("Cancel") }
        },
    )
}

@Composable
private fun LoadMoreFooter(state: DetailState, vm: AppViewModel) {
    val pageKey = state.collection?.tracks?.size ?: 0
    LaunchedEffect(pageKey, state.loadMoreFailed) {
        if (!state.loadMoreFailed && !state.loadingMore) vm.loadMore()
    }
    Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
        if (state.loadMoreFailed) {
            TextButton(onClick = vm::retryLoadMore) {
                Text("Couldn't load more · Try again")
            }
        } else {
            CircularProgressIndicator(
                modifier = Modifier.size(24.dp),
                strokeWidth = 2.dp,
                color = MaterialTheme.colorScheme.primary,
            )
        }
    }
}

@Composable
private fun ArtistScreen(page: ArtistPage, vm: AppViewModel) {
    val top = page.top.take(5)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
        item {
            Box {
                Art(
                    url = page.bannerUrl(),
                    modifier = Modifier.fillMaxWidth().height(180.dp),
                    shape = RectangleShape,
                    icon = Icons.Rounded.Person,
                )
                IconButton(
                    onClick = vm::back,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(4.dp)
                        .background(Color.Black.copy(alpha = 0.35f), CircleShape),
                ) {
                    Icon(Icons.Rounded.ArrowBack, contentDescription = "Back")
                }
            }
        }
        item {
            Column(Modifier.padding(horizontal = 16.dp)) {
                Spacer(Modifier.height(12.dp))
                Text(page.name, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                val subscribers = page.subscribers
                if (subscribers != null && subscribers > 0) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = "${formatCount(subscribers)} subscribers",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                val description = page.description
                if (!description.isNullOrBlank()) {
                    Spacer(Modifier.height(8.dp))
                    var expanded by rememberSaveable(page.id) { mutableStateOf(false) }
                    Text(
                        text = description,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = if (expanded) Int.MAX_VALUE else 3,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.clickable { expanded = !expanded },
                    )
                }
                if (page.top.isNotEmpty()) {
                    Spacer(Modifier.height(12.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Button(onClick = { vm.playArtistTop(page) }, modifier = Modifier.weight(1f)) {
                            Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                            Spacer(Modifier.width(8.dp))
                            Text("Play")
                        }
                        FilledTonalButton(onClick = { vm.playArtistTop(page, shuffle = true) }, modifier = Modifier.weight(1f)) {
                            Icon(Icons.Rounded.Shuffle, contentDescription = null)
                            Spacer(Modifier.width(8.dp))
                            Text("Shuffle")
                        }
                    }
                }
            }
        }
        if (top.isNotEmpty()) {
            item {
                val topPlaylist = page.topPlaylist
                SectionTitle(
                    title = "Top songs",
                    trailing = if (topPlaylist != null) {
                        {
                            TextButton(onClick = { vm.openPlaylist(topPlaylist) }) { Text("See all") }
                        }
                    } else {
                        null
                    },
                )
            }
            itemsIndexed(top) { i, track ->
                TrackRow(
                    track = track,
                    onClick = { vm.playTracks(page.top, i) },
                    onAddToQueue = { vm.addToQueue(track) },
                    index = i + 1,
                )
            }
        }
        section(page.albums, "Albums", vm)
        section(page.singles, "Singles", vm)
        section(page.playlists, "Playlists", vm)
        section(page.similar, "Similar artists", vm)
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.section(cards: List<Card>, title: String, vm: AppViewModel) {
    if (cards.isEmpty()) return
    item {
        CardRow(title, cards, onOpen = vm::open)
    }
}
