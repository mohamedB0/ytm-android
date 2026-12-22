package dev.ytmmobile.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import dev.ytmmobile.AppViewModel

private val Filters = listOf(
    "songs" to "Songs",
    "albums" to "Albums",
    "artists" to "Artists",
    "playlists" to "Playlists",
    "videos" to "Videos",
)

@Composable
fun SearchScreen(vm: AppViewModel) {
    val state by vm.searchState.collectAsState()
    var text by rememberSaveable { mutableStateOf("") }
    val focusManager = LocalFocusManager.current
    val result = state.result
    Column(Modifier.fillMaxSize()) {
        OutlinedTextField(
            value = text,
            onValueChange = { text = it },
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            placeholder = { Text("Songs, albums, artists…") },
            singleLine = true,
            shape = RoundedCornerShape(28.dp),
            leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
            trailingIcon = {
                if (text.isNotEmpty()) {
                    IconButton(onClick = { text = "" }) {
                        Icon(Icons.Rounded.Close, contentDescription = "Clear")
                    }
                }
            },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = {
                focusManager.clearFocus()
                vm.search(text)
            }),
        )
        val filters = remember { Filters }
        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            items(filters) { (key, label) ->
                FilterChip(
                    selected = state.filter == key,
                    onClick = { vm.setSearchFilter(key) },
                    label = { Text(label) },
                    enabled = state.query.isNotEmpty() && !state.loading,
                )
            }
        }
        when {
            state.loading -> LoadingBox()
            state.error != null -> ErrorBox(state.error.orEmpty(), onRetry = { vm.search(state.query, state.filter) })
            state.query.isEmpty() || result == null -> SearchHint("Search YouTube Music")
            result.tracks.isEmpty() && result.cards.isEmpty() -> SearchHint("No results for \"${state.query}\"")
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(top = 8.dp, bottom = 24.dp)) {
                if (result.tracks.isNotEmpty()) {
                    item { SectionTitle(if (state.filter == "videos") "Videos" else "Songs") }
                    itemsIndexed(result.tracks) { index, track ->
                        TrackRow(
                            track = track,
                            onClick = { vm.playTracks(result.tracks, index) },
                            onAddToQueue = { vm.addToQueue(track) },
                        )
                    }
                }
                if (result.cards.isNotEmpty()) {
                    item { CardRow("More results", result.cards, onOpen = vm::open) }
                }
            }
        }
    }
}

@Composable
private fun SearchHint(text: String) {
    Box(Modifier.fillMaxSize().padding(32.dp), contentAlignment = Alignment.Center) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyLarge,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
    }
}
