package io.seshreel.mobile.ui.theme

import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowInsetsControllerCompat
import io.seshreel.mobile.domain.ThemePreference

object SrColors {
    val Obsidian = Color(0xFF0B0D14)
    val SurfaceDark = Color(0xFF131622)
    val SurfaceHighDark = Color(0xFF1C2032)
    val BorderDark = Color(0xFF282E45)
    val TextDark = Color(0xFFF1F5F9)
    val MutedDark = Color(0xFF94A3B8)

    val LightBg = Color(0xFFF6F7FB)
    val SurfaceLight = Color(0xFFFFFFFF)
    val SurfaceHighLight = Color(0xFFEEF1F8)
    val BorderLight = Color(0xFFDCE1EE)
    val TextLight = Color(0xFF0F172A)
    val MutedLight = Color(0xFF64748B)

    val Indigo = Color(0xFF6D5DFC)
    val IndigoSoft = Color(0x286D5DFC)
    val Coral = Color(0xFFFF6B4A)
    val Success = Color(0xFF22C55E)
    val SuccessSoft = Color(0x2422C55E)
    val Warning = Color(0xFFF59E0B)
    val WarningSoft = Color(0x24F59E0B)
    val Error = Color(0xFFEF4444)
    val ErrorSoft = Color(0x24EF4444)
}

private val DarkPalette = darkColorScheme(
    primary = SrColors.Indigo,
    onPrimary = Color.White,
    secondary = SrColors.Coral,
    onSecondary = Color.White,
    background = SrColors.Obsidian,
    onBackground = SrColors.TextDark,
    surface = SrColors.SurfaceDark,
    onSurface = SrColors.TextDark,
    surfaceVariant = SrColors.SurfaceHighDark,
    onSurfaceVariant = SrColors.MutedDark,
    outline = SrColors.BorderDark,
    error = SrColors.Error,
    onError = Color.White
)

private val LightPalette = lightColorScheme(
    primary = SrColors.Indigo,
    onPrimary = Color.White,
    secondary = SrColors.Coral,
    onSecondary = Color.White,
    background = SrColors.LightBg,
    onBackground = SrColors.TextLight,
    surface = SrColors.SurfaceLight,
    onSurface = SrColors.TextLight,
    surfaceVariant = SrColors.SurfaceHighLight,
    onSurfaceVariant = SrColors.MutedLight,
    outline = SrColors.BorderLight,
    error = SrColors.Error,
    onError = Color.White
)

@Composable
fun SeshReelTheme(
    preference: ThemePreference,
    content: @Composable () -> Unit
) {
    val useDark = when (preference) {
        ThemePreference.Dark -> true
        ThemePreference.Light -> false
        ThemePreference.System -> isSystemInDarkTheme()
    }
    val scheme = if (useDark) DarkPalette else LightPalette
    val view = LocalView.current
    if (!view.isInEditMode) {
        androidx.compose.runtime.DisposableEffect(useDark) {
            val activity = view.context as? ComponentActivity
            if (activity != null) {
                val barStyle = if (useDark) {
                    SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                } else {
                    SystemBarStyle.light(
                        android.graphics.Color.TRANSPARENT,
                        android.graphics.Color.TRANSPARENT
                    )
                }
                activity.enableEdgeToEdge(statusBarStyle = barStyle, navigationBarStyle = barStyle)
                val controller = WindowInsetsControllerCompat(activity.window, view)
                controller.isAppearanceLightStatusBars = !useDark
                controller.isAppearanceLightNavigationBars = !useDark
            }
            onDispose {}
        }
    }
    MaterialTheme(
        colorScheme = scheme,
        content = content
    )
}
