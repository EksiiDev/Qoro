package com.qoro.voice.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * Qoro v2 — Warm Dusk Pastel design tokens.
 * Derived from official Catppuccin Mocha palette (catppuccin/palette) and
 * Impeccable native craft guidelines (pbakaus/impeccable).
 * Zero neon saturation, zero continuous shaders/glows, WCAG AA/AAA verified.
 */
object QoroColors {
    // Warm dark canvas & tonal grouped surfaces (Catppuccin Mocha Crust / Mantle / Base)
    val Canvas = Color(0xFF11111B)
    val SurfaceGroup = Color(0xFF181825)
    val SurfaceControl = Color(0xFF1E1E2E)
    val SurfaceActive = Color(0xFF2A2B3D)
    val Divider = Color(0xFF27283A)

    // Warm, low-glare typography ink (Catppuccin Mocha Text / Subtext0 / Overlay1+)
    val TextPrimary = Color(0xFFCDD6F4)
    val TextSecondary = Color(0xFFA6ADC8)
    val TextMuted = Color(0xFF8B91AA)

    // Restrained pastel accents (10% interactive & semantic rule)
    val AccentLavender = Color(0xFFB4BEFE)
    val AccentLavenderSoft = Color(0xFF24263B)

    val VoiceSage = Color(0xFFA6E3A1)
    val VoiceSageSoft = Color(0xFF1D2B27)

    val RouteTeal = Color(0xFF94E2D5)

    val WarnPeach = Color(0xFFFAB387)
    val WarnPeachSoft = Color(0xFF2B2220)

    val DangerRose = Color(0xFFF38BA8)
    val DangerRoseSoft = Color(0xFF2B1E27)

    // Soft deterministic pastel pairs (container to ink) for participant avatars
    val AvatarPalette: List<Pair<Color, Color>> = listOf(
        Color(0xFF28273E) to Color(0xFFB4BEFE), // Lavender
        Color(0xFF1E2D2B) to Color(0xFF94E2D5), // Teal
        Color(0xFF30242E) to Color(0xFFF5C2E7), // Pink
        Color(0xFF302721) to Color(0xFFFAB387), // Peach
        Color(0xFF202939) to Color(0xFF89B4FA), // Blue
    )

    fun avatarColors(seed: Int): Pair<Color, Color> {
        val idx = ((seed % AvatarPalette.size) + AvatarPalette.size) % AvatarPalette.size
        return AvatarPalette[idx]
    }
}

object QoroText {
    val Wordmark = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 24.sp,
        lineHeight = 30.sp,
        letterSpacing = (-0.5).sp,
        color = QoroColors.TextPrimary,
    )

    val ScreenTitle = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 20.sp,
        lineHeight = 26.sp,
        letterSpacing = (-0.3).sp,
        color = QoroColors.TextPrimary,
    )

    val RoomCode = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.SemiBold,
        fontSize = 19.sp,
        lineHeight = 24.sp,
        letterSpacing = 1.0.sp,
        fontFeatureSettings = "tnum",
        color = QoroColors.TextPrimary,
    )

    val SectionLabel = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        color = QoroColors.TextSecondary,
    )

    val RowTitle = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Medium,
        fontSize = 15.sp,
        lineHeight = 20.sp,
        color = QoroColors.TextPrimary,
    )

    val Body = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
        color = QoroColors.TextPrimary,
    )

    val Caption = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 13.sp,
        lineHeight = 18.sp,
        color = QoroColors.TextSecondary,
    )

    val Metric = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Medium,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontFeatureSettings = "tnum",
        color = QoroColors.TextSecondary,
    )
}

private val QoroDarkColorScheme = darkColorScheme(
    primary = QoroColors.AccentLavender,
    onPrimary = QoroColors.Canvas,
    primaryContainer = QoroColors.AccentLavenderSoft,
    onPrimaryContainer = QoroColors.AccentLavender,
    secondary = QoroColors.VoiceSage,
    onSecondary = QoroColors.Canvas,
    secondaryContainer = QoroColors.VoiceSageSoft,
    onSecondaryContainer = QoroColors.VoiceSage,
    tertiary = QoroColors.RouteTeal,
    onTertiary = QoroColors.Canvas,
    background = QoroColors.Canvas,
    onBackground = QoroColors.TextPrimary,
    surface = QoroColors.SurfaceGroup,
    onSurface = QoroColors.TextPrimary,
    surfaceVariant = QoroColors.SurfaceControl,
    onSurfaceVariant = QoroColors.TextSecondary,
    outline = QoroColors.Divider,
    outlineVariant = QoroColors.Divider,
    error = QoroColors.DangerRose,
    onError = QoroColors.Canvas,
    errorContainer = QoroColors.DangerRoseSoft,
    onErrorContainer = QoroColors.DangerRose,
)

private val QoroTypography = Typography(
    titleLarge = QoroText.ScreenTitle,
    titleMedium = QoroText.RowTitle,
    titleSmall = QoroText.SectionLabel,
    bodyLarge = QoroText.RowTitle,
    bodyMedium = QoroText.Body,
    bodySmall = QoroText.Caption,
    labelMedium = QoroText.Metric,
)

@Composable
fun QoroTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = QoroDarkColorScheme,
        typography = QoroTypography,
        content = content,
    )
}
