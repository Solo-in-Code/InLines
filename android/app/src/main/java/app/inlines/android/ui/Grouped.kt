// SPDX-License-Identifier: GPL-3.0-or-later
package app.inlines.android.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Inset grouped lists with rounded sections, as in SaveKey.

private val Corner = 26.dp
private val SideMargin = 16.dp

/** Large bold screen title ("Vaults"). */
@Composable
fun LargeTitle(text: String, trailing: @Composable RowScope.() -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(start = SideMargin + 18.dp, end = SideMargin, top = 12.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text, fontSize = 32.sp, lineHeight = 40.sp, fontWeight = FontWeight.Bold, color = IL.colors.text,
            maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
        )
        trailing()
    }
}

/** A round button for the title bar (back, add…). */
@Composable
fun GlassButton(icon: ImageVector, contentDescription: String, onClick: () -> Unit) {
    val c = IL.colors
    Box(
        Modifier
            .padding(horizontal = 4.dp)
            .size(44.dp)
            .shadow(if (c.isDark) 0.dp else 3.dp, CircleShape)
            .clip(CircleShape)
            .background(c.glass)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = contentDescription, tint = c.text, modifier = Modifier.size(26.dp))
    }
}

/** Bold title above a section. */
@Composable
fun SectionHeader(text: String) {
    Text(
        text,
        fontSize = 17.sp,
        fontWeight = FontWeight.SemiBold,
        color = IL.colors.text.copy(alpha = 0.85f),
        modifier = Modifier.padding(start = SideMargin + 18.dp, end = SideMargin + 18.dp, top = 26.dp, bottom = 8.dp),
    )
}

/** Small grey note under a section. */
@Composable
fun SectionFooter(text: String) {
    Text(
        text,
        fontSize = 15.sp,
        color = IL.colors.secondaryText,
        modifier = Modifier.padding(start = SideMargin + 18.dp, end = SideMargin + 18.dp, top = 8.dp),
    )
}

/** A red message under a section. */
@Composable
fun SectionError(text: String) {
    Text(
        text,
        fontSize = 15.sp,
        color = IL.colors.red,
        modifier = Modifier.padding(start = SideMargin + 18.dp, end = SideMargin + 18.dp, top = 8.dp),
    )
}

/**
 * One row of a rounded section. [index] and [count] give the rounded corners at the top and
 * bottom of the section and the thin separator between rows.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun GroupedRow(
    index: Int,
    count: Int,
    onClick: (() -> Unit)? = null,
    onLongClick: (() -> Unit)? = null,
    dividerStart: Dp = 18.dp,
    content: @Composable RowScope.() -> Unit,
) {
    val c = IL.colors
    val top = if (index == 0) Corner else 0.dp
    val bottom = if (index == count - 1) Corner else 0.dp
    var m = Modifier
        .padding(horizontal = SideMargin)
        .fillMaxWidth()
        .clip(RoundedCornerShape(topStart = top, topEnd = top, bottomStart = bottom, bottomEnd = bottom))
        .background(c.row)
    if (onClick != null || onLongClick != null) {
        m = m.combinedClickable(onClick = onClick ?: {}, onLongClick = onLongClick)
    }
    Column(m) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 56.dp)
                .padding(start = 18.dp, end = 14.dp, top = if (index == 0) 12.dp else 10.dp, bottom = if (index == count - 1) 12.dp else 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            content = content,
        )
        if (index < count - 1) {
            HorizontalDivider(Modifier.padding(start = dividerStart, end = 18.dp), thickness = 0.5.dp, color = c.separator)
        }
    }
}

/** The grey ">" at the end of a row that opens another screen. */
@Composable
fun Chevron() {
    Icon(
        Icons.AutoMirrored.Filled.KeyboardArrowRight,
        contentDescription = null,
        tint = IL.colors.tertiaryText,
        modifier = Modifier.size(24.dp),
    )
}

/** A rounded tile with a symbol, like the app icon (slate and orange). */
@Composable
fun IconTile(icon: ImageVector) {
    val c = IL.colors
    Box(
        Modifier.size(34.dp).clip(RoundedCornerShape(9.dp)).background(c.iconTile),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = null, tint = c.iconSymbol, modifier = Modifier.size(20.dp))
    }
    Spacer(Modifier.size(14.dp))
}

/** Title with an optional grey line under it, filling the row. */
@Composable
fun RowScope.TitleText(title: String, subtitle: String? = null, monospaceSubtitle: Boolean = false, extra: @Composable () -> Unit = {}) {
    val c = IL.colors
    Column(Modifier.weight(1f).padding(vertical = 2.dp)) {
        Text(title, fontSize = 17.sp, color = c.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
        if (subtitle != null) {
            Text(
                subtitle, fontSize = 13.sp, color = c.secondaryText,
                fontFamily = if (monospaceSubtitle) FontFamily.Monospace else null,
            )
        }
        extra()
    }
}

/** A label above a value (read-only), as in SaveKey's entry screen. */
@Composable
fun ValueRow(label: String, value: String, index: Int, count: Int, monospace: Boolean = false) {
    val c = IL.colors
    GroupedRow(index, count) {
        Column(Modifier.weight(1f).padding(vertical = 2.dp)) {
            Text(label, fontSize = 12.sp, color = c.secondaryText)
            Text(
                value, fontSize = if (monospace) 14.sp else 17.sp, color = c.text,
                fontFamily = if (monospace) FontFamily.Monospace else null,
            )
        }
    }
}

/** A label with a value on the right (Version 0.1.0). */
@Composable
fun DetailRow(label: String, value: String, index: Int, count: Int, onClick: (() -> Unit)? = null) {
    val c = IL.colors
    GroupedRow(index, count, onClick = onClick) {
        Text(label, fontSize = 17.sp, color = c.text, modifier = Modifier.weight(1f))
        Text(value, fontSize = 17.sp, color = c.secondaryText)
        if (onClick != null) Chevron()
    }
}

/** A row with a label and a green switch. */
@Composable
fun SwitchRow(
    label: String,
    checked: Boolean,
    index: Int,
    count: Int,
    subtitle: String? = null,
    enabled: Boolean = true,
    onChange: (Boolean) -> Unit,
) {
    val c = IL.colors
    GroupedRow(index, count, onClick = if (enabled) ({ onChange(!checked) }) else null) {
        Column(Modifier.weight(1f).padding(vertical = 2.dp)) {
            Text(label, fontSize = 17.sp, color = if (enabled) c.text else c.tertiaryText)
            if (subtitle != null) Text(subtitle, fontSize = 13.sp, color = c.secondaryText)
        }
        Spacer(Modifier.size(8.dp))
        GreenSwitch(checked, enabled, onChange)
    }
}

@Composable
fun GreenSwitch(checked: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    val c = IL.colors
    Switch(
        checked = checked,
        onCheckedChange = onChange,
        enabled = enabled,
        colors = SwitchDefaults.colors(
            checkedTrackColor = c.green, checkedThumbColor = Color.White, checkedBorderColor = c.green,
            uncheckedTrackColor = c.fill, uncheckedThumbColor = Color.White, uncheckedBorderColor = Color.Transparent,
        ),
    )
}

/** A button as a row: accent-coloured text (red for destructive actions), optional icon. */
@Composable
fun ActionRow(label: String, index: Int, count: Int, icon: ImageVector? = null, destructive: Boolean = false, onClick: () -> Unit) {
    val c = IL.colors
    val tint = if (destructive) c.red else c.accent
    GroupedRow(index, count, onClick = onClick) {
        if (icon != null) {
            Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
            Spacer(Modifier.size(12.dp))
        }
        Text(label, fontSize = 17.sp, color = tint, modifier = Modifier.weight(1f))
    }
}

/** A row with the current choice; tapping it opens the list of choices. */
@Composable
fun <T> PickerRow(label: String, index: Int, count: Int, options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    val c = IL.colors
    var open by remember { mutableStateOf(false) }
    Box {
        GroupedRow(index, count, onClick = { open = true }) {
            Text(label, fontSize = 17.sp, color = c.text, modifier = Modifier.weight(1f))
            Text(options.firstOrNull { it.first == selected }?.second.orEmpty(), fontSize = 17.sp, color = c.secondaryText)
            Chevron()
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for ((value, text) in options) {
                DropdownMenuItem(
                    text = { Text(text) },
                    trailingIcon = { if (value == selected) Icon(Icons.Filled.Check, contentDescription = null, modifier = Modifier.size(20.dp)) },
                    onClick = {
                        open = false
                        onSelect(value)
                    },
                )
            }
        }
    }
}

/** A borderless text field for grouped rows; placeholder in grey. */
@Composable
fun RowScope.FormField(value: String, onChange: (String) -> Unit, placeholder: String) {
    val c = IL.colors
    BasicTextField(
        value = value,
        onValueChange = onChange,
        singleLine = true,
        textStyle = TextStyle(fontSize = 17.sp, color = c.text),
        cursorBrush = SolidColor(c.accent),
        keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words),
        modifier = Modifier.weight(1f).padding(vertical = 6.dp),
        decorationBox = { inner ->
            Box(contentAlignment = Alignment.CenterStart) {
                if (value.isEmpty()) Text(placeholder, fontSize = 17.sp, color = c.tertiaryText)
                inner()
            }
        },
    )
}

/** Coloured dot for a device's state. */
@Composable
fun StatusDot(color: Color) {
    Box(Modifier.size(10.dp).clip(CircleShape).background(color))
    Spacer(Modifier.size(12.dp))
}
