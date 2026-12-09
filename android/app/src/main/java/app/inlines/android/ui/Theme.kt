// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import app.inlines.android.AppSettings

/**
 * The colours of the Solo in Code apps (the same as SaveKey for iPhone and Android):
 * - the logo's slate #283438 as the dark background, ivory #fffff0 for text in dark mode and
 *   orange #f15a30 for icon tiles;
 * - light mode: light grey background with white rows;
 * - buttons and links in a blue accent; other colours are the iOS system colours.
 */
@Immutable
data class InLinesPalette(
    val background: Color,
    val row: Color,
    val text: Color,
    val secondaryText: Color,
    val tertiaryText: Color,
    val separator: Color,
    val fill: Color,
    /** Round buttons in the title bar. */
    val glass: Color,
    val iconTile: Color,
    val iconSymbol: Color,
    val accent: Color,
    val red: Color,
    val green: Color,
    val yellow: Color,
    val isDark: Boolean,
)

object InLinesColors {
    val Slate = Color(0xFF283438)
    val SlateRow = Color(0xFF334247)
    val Orange = Color(0xFFF15A30)
    val Ivory = Color(0xFFFFFFF0)

    val Light = InLinesPalette(
        background = Color(0xFFF2F2F7),
        row = Color.White,
        text = Color.Black,
        secondaryText = Color(0x993C3C43),
        tertiaryText = Color(0x4D3C3C43),
        separator = Color(0x4A3C3C43),
        fill = Color(0x1F767680),
        glass = Color.White,
        iconTile = Slate,
        iconSymbol = Orange,
        accent = Color(0xFF336BC7),
        red = Color(0xFFFF3B30),
        green = Color(0xFF34C759),
        yellow = Color(0xFFFF9500),
        isDark = false,
    )

    val Dark = InLinesPalette(
        background = Slate,
        row = SlateRow,
        text = Ivory,
        secondaryText = Color(0x99FFFFF0),
        tertiaryText = Color(0x4DFFFFF0),
        separator = Color(0x33FFFFFF),
        fill = Color(0x3D767680),
        glass = Color(0xFF3D4C52),
        iconTile = Orange,
        iconSymbol = Slate,
        accent = Color(0xFF669EF5),
        red = Color(0xFFFF453A),
        green = Color(0xFF30D158),
        yellow = Color(0xFFFF9F0A),
        isDark = true,
    )
}

/** Large bold list titles, 17 sp semibold bar titles and body text. */
private val InLinesTypography = Typography().let { base ->
    base.copy(
        headlineMedium = TextStyle(fontSize = 32.sp, lineHeight = 40.sp, fontWeight = FontWeight.Bold),
        titleLarge = TextStyle(fontSize = 17.sp, lineHeight = 22.sp, fontWeight = FontWeight.SemiBold),
        bodyLarge = base.bodyLarge.copy(fontSize = 17.sp),
    )
}

val LocalPalette = staticCompositionLocalOf { InLinesColors.Light }

/** The current colours: `IL.colors.row`, `IL.colors.accent`… */
object IL {
    val colors: InLinesPalette
        @Composable get() = LocalPalette.current
}

@Composable
fun InLinesTheme(dark: Boolean = appearanceIsDark(), content: @Composable () -> Unit) {
    val p = if (dark) InLinesColors.Dark else InLinesColors.Light
    // Material components (dialogs, menus, text fields, snackbars) use the same colours.
    val scheme = if (dark) {
        darkColorScheme(
            primary = p.accent, onPrimary = Color.White,
            secondary = p.accent, onSecondary = Color.White,
            background = p.background, onBackground = p.text,
            surface = p.row, onSurface = p.text,
            surfaceVariant = p.row, onSurfaceVariant = p.secondaryText,
            surfaceContainer = p.row, surfaceContainerHigh = p.row, surfaceContainerHighest = p.row,
            surfaceContainerLow = p.row, surfaceContainerLowest = p.row,
            inverseSurface = InLinesColors.Ivory, inverseOnSurface = InLinesColors.Slate, inversePrimary = Color(0xFF336BC7),
            error = p.red, outline = p.separator, outlineVariant = p.separator,
        )
    } else {
        lightColorScheme(
            primary = p.accent, onPrimary = Color.White,
            secondary = p.accent, onSecondary = Color.White,
            background = p.background, onBackground = p.text,
            surface = p.row, onSurface = p.text,
            surfaceVariant = p.row, onSurfaceVariant = p.secondaryText,
            surfaceContainer = p.row, surfaceContainerHigh = p.row, surfaceContainerHighest = p.row,
            surfaceContainerLow = p.row, surfaceContainerLowest = p.row,
            inverseSurface = InLinesColors.Slate, inverseOnSurface = Color.White, inversePrimary = Color(0xFF669EF5),
            error = p.red, outline = p.separator, outlineVariant = p.separator,
        )
    }
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme, typography = InLinesTypography, content = content)
    }
}

/** Dark or light, from Settings → Appearance (Automatic follows the phone). */
@Composable
fun appearanceIsDark(): Boolean = when (AppSettings.appearance) {
    AppSettings.Appearance.SYSTEM -> isSystemInDarkTheme()
    AppSettings.Appearance.LIGHT -> false
    AppSettings.Appearance.DARK -> true
}
