package dev.ytmmobile.ui

import android.net.Uri
import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewClient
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.rounded.AccountCircle
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import dev.ytmmobile.AppViewModel
import dev.ytmmobile.LibraryState

private const val SIGN_IN_URL =
    "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F"

// Google blocks embedded web views that identify themselves as Android WebView, so the
// sign-in window presents itself as desktop Chrome (the same browser the core imitates).
private const val DESKTOP_UA =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36"

@Composable
fun LibraryScreen(vm: AppViewModel) {
    val state by vm.library.collectAsState()
    var showSignIn by rememberSaveable { mutableStateOf(false) }
    if (showSignIn) {
        SignInDialog(
            onCancel = { showSignIn = false },
            onCookie = { cookie ->
                showSignIn = false
                vm.signIn(cookie)
            },
        )
    }
    if (!state.signedIn) {
        SignInPrompt(
            busy = state.signingIn,
            error = state.error,
            onSignIn = { showSignIn = true },
        )
        return
    }
    Column(Modifier.fillMaxSize()) {
        LibraryHeader(
            state = state,
            onRefresh = { vm.loadLibrary(force = true) },
            onSignOut = vm::signOut,
        )
        val lib = state.library
        when {
            lib == null && state.loading -> LoadingBox()
            lib == null && state.error != null -> ErrorBox(state.error.orEmpty(), onRetry = { vm.loadLibrary(force = true) })
            lib == null -> LoadingBox()
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 24.dp)) {
                item {
                    LikedSongsRow(onClick = { vm.openPlaylist("FEmusic_liked_videos") })
                }
                if (state.error != null) {
                    item {
                        Text(
                            text = state.error.orEmpty(),
                            color = MaterialTheme.colorScheme.error,
                            style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                        )
                    }
                }
                item { LibrarySection("Playlists", lib.playlists, lib.playlistsFailed, vm) }
                item { LibrarySection("Albums", lib.albums, lib.albumsFailed, vm) }
                item { LibrarySection("Artists", lib.artists, lib.artistsFailed, vm) }
                val empty = lib.playlists.isEmpty() && lib.albums.isEmpty() && lib.artists.isEmpty()
                if (empty && !lib.playlistsFailed && !lib.albumsFailed && !lib.artistsFailed) {
                    item {
                        Text(
                            text = "Nothing saved yet.",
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
private fun LibraryHeader(state: LibraryState, onRefresh: () -> Unit, onSignOut: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text("Library", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
            val name = state.account?.name
            if (!name.isNullOrBlank()) {
                Text(
                    text = name,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (state.loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(20.dp),
                strokeWidth = 2.dp,
                color = MaterialTheme.colorScheme.primary,
            )
            Spacer(Modifier.width(8.dp))
        }
        val account = state.account
        Art(
            url = account?.photo,
            modifier = Modifier.size(32.dp),
            shape = CircleShape,
            icon = Icons.Rounded.AccountCircle,
        )
        IconButton(onClick = onRefresh, enabled = !state.loading) {
            Icon(Icons.Rounded.Refresh, contentDescription = "Refresh library")
        }
        IconButton(onClick = onSignOut) {
            Icon(Icons.AutoMirrored.Rounded.Logout, contentDescription = "Sign out")
        }
    }
}

@Composable
private fun LikedSongsRow(onClick: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .size(56.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(MaterialTheme.colorScheme.primaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Rounded.Favorite,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onPrimaryContainer,
            )
        }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text("Liked songs", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            Text(
                text = "Songs saved to your library",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Icon(Icons.Rounded.ChevronRight, contentDescription = null)
    }
}

@Composable
private fun LibrarySection(title: String, cards: List<dev.ytmmobile.Card>, failed: Boolean, vm: AppViewModel) {
    if (cards.isNotEmpty()) {
        CardRow(title, cards, onOpen = vm::open)
    } else if (failed) {
        Text(
            text = "Couldn't load $title.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
        )
    }
}

@Composable
private fun SignInPrompt(busy: Boolean, error: String?, onSignIn: () -> Unit) {
    Column(
        modifier = Modifier.fillMaxSize().padding(32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        if (busy) {
            CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
            Spacer(Modifier.height(16.dp))
            Text(
                text = "Signing in…",
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        } else {
            Icon(
                imageVector = Icons.Rounded.AccountCircle,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(72.dp),
            )
            Spacer(Modifier.height(16.dp))
            Text(
                text = "Sign in to see your playlists, albums and liked songs.",
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
            if (error != null) {
                Spacer(Modifier.height(12.dp))
                Text(
                    text = error,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                    textAlign = TextAlign.Center,
                )
            }
            Spacer(Modifier.height(20.dp))
            Button(onClick = onSignIn) { Text("Sign in with Google") }
        }
    }
}

@Composable
private fun SignInDialog(onCancel: () -> Unit, onCookie: (String) -> Unit) {
    Dialog(
        onDismissRequest = onCancel,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    IconButton(onClick = onCancel) {
                        Icon(Icons.Rounded.Close, contentDescription = "Close")
                    }
                    Text(
                        text = "Sign in to YouTube Music",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                AndroidView(
                    factory = { context ->
                        val cookies = CookieManager.getInstance()
                        cookies.setAcceptCookie(true)
                        WebView(context).apply {
                            settings.javaScriptEnabled = true
                            settings.domStorageEnabled = true
                            settings.userAgentString = DESKTOP_UA
                            CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
                            webViewClient = object : WebViewClient() {
                                private var done = false
                                override fun onPageFinished(view: WebView, url: String) {
                                    if (done) return
                                    val host = runCatching { Uri.parse(url).host }.getOrNull() ?: return
                                    if (host != "music.youtube.com" && host != "www.youtube.com" && host != "youtube.com") return
                                    val cookie = CookieManager.getInstance().getCookie("https://music.youtube.com") ?: return
                                    val signedIn = cookie.split(';').any { part ->
                                        val kv = part.trim()
                                        kv.startsWith("SAPISID=") || kv.startsWith("__Secure-1PAPISID=")
                                    }
                                    if (signedIn) {
                                        done = true
                                        onCookie(cookie)
                                    }
                                }
                            }
                            loadUrl(SIGN_IN_URL)
                        }
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
    }
}
