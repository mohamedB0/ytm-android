package dev.ytmmobile.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val YtmColors = darkColorScheme(
    primary = Color(0xFFFF4D4D),
    onPrimary = Color.White,
    primaryContainer = Color(0xFF4A1618),
    onPrimaryContainer = Color(0xFFFFDAD8),
    secondary = Color(0xFFFFB4AE),
    onSecondary = Color(0xFF5D1414),
    background = Color(0xFF0E0E10),
    onBackground = Color(0xFFEDEDEF),
    surface = Color(0xFF141416),
    onSurface = Color(0xFFEDEDEF),
    surfaceVariant = Color(0xFF1E1E22),
    onSurfaceVariant = Color(0xFFA9A9B2),
    surfaceContainer = Color(0xFF17171A),
    surfaceContainerHigh = Color(0xFF1E1E22),
    surfaceContainerHighest = Color(0xFF26262B),
    outline = Color(0xFF3A3A42),
    outlineVariant = Color(0xFF2A2A30),
    error = Color(0xFFFF6B6B),
    onError = Color(0xFF2A0808),
)

@Composable
fun YtmTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = YtmColors, content = content)
}
