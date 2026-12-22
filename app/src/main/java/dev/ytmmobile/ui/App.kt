package dev.ytmmobile.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.ytmmobile.AppViewModel
import dev.ytmmobile.PlayerUi
import dev.ytmmobile.Screen

@Composable
fun App(vm: AppViewModel = viewModel()) {
    YtmTheme {
        val stack by vm.stack.collectAsState()
        val player by vm.player.collectAsState()
        val top = stack.lastOrNull() ?: Screen.Home
        var nowPlaying by rememberSaveable { mutableStateOf(false) }

        BackHandler(enabled = nowPlaying) { nowPlaying = false }
        BackHandler(enabled = !nowPlaying && stack.size > 1) { vm.back() }

        Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background)) {
            Scaffold(
                containerColor = MaterialTheme.colorScheme.background,
                bottomBar = {
                    Column {
                        if (player.hasItem) {
                            MiniPlayer(
                                player = player,
                                onOpen = { nowPlaying = true },
                                onPlayPause = vm::togglePlay,
                                onNext = vm::next,
                            )
                        }
                        NavigationBar(containerColor = MaterialTheme.colorScheme.surface) {
                            NavigationBarItem(
                                selected = top == Screen.Home,
                                onClick = { vm.goRoot(Screen.Home) },
                                icon = { Icon(Icons.Rounded.Home, contentDescription = null) },
                                label = { Text("Home") },
                            )
                            NavigationBarItem(
                                selected = top == Screen.Search,
                                onClick = { vm.goRoot(Screen.Search) },
                                icon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                                label = { Text("Search") },
                            )
                            NavigationBarItem(
                                selected = top == Screen.Library,
                                onClick = { vm.goRoot(Screen.Library) },
                                icon = { Icon(Icons.Rounded.LibraryMusic, contentDescription = null) },
                                label = { Text("Library") },
                            )
                        }
                    }
                },
            ) { padding ->
                Box(Modifier.fillMaxSize().padding(padding)) {
                    when (top) {
                        Screen.Home -> HomeScreen(vm)
                        Screen.Search -> SearchScreen(vm)
                        Screen.Library -> LibraryScreen(vm)
                        is Screen.Album, is Screen.Playlist, is Screen.Artist -> DetailScreens(vm)
                    }
                }
            }
            if (nowPlaying) {
                NowPlayingScreen(vm, player, onClose = { nowPlaying = false })
            }
        }
    }
}

@Composable
private fun MiniPlayer(
    player: PlayerUi,
    onOpen: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
) {
    Surface(color = MaterialTheme.colorScheme.surfaceVariant) {
        Column(Modifier.fillMaxWidth().clickable(onClick = onOpen)) {
            val fraction = if (player.durationMs > 0) {
                (player.positionMs.toFloat() / player.durationMs).coerceIn(0f, 1f)
            } else {
                0f
            }
            ProgressLine(fraction)
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Art(player.artworkUrl, Modifier.size(44.dp))
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        text = player.title.ifBlank { "Unknown title" },
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (player.artist.isNotBlank()) {
                        Text(
                            text = player.artist,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                IconButton(onClick = onPlayPause) {
                    if (player.isBuffering) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(22.dp),
                            strokeWidth = 2.dp,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    } else {
                        Icon(
                            imageVector = if (player.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = if (player.isPlaying) "Pause" else "Play",
                        )
                    }
                }
                IconButton(onClick = onNext) {
                    Icon(Icons.Rounded.SkipNext, contentDescription = "Next")
                }
            }
        }
    }
}
