package com.qoro.voice.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import com.qoro.voice.ui.theme.QoroText

/**
 * Clean tonal grouped container (no harsh borders, zero nested cards).
 */
@Composable
fun QoroGroup(
    modifier: Modifier = Modifier,
    containerColor: Color = QoroColors.SurfaceGroup,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        color = containerColor,
        content = { Column(modifier = Modifier.fillMaxWidth(), content = content) },
    )
}

@Composable
fun QoroDivider(indentStart: Dp = 16.dp) {
    HorizontalDivider(
        modifier = Modifier.padding(start = indentStart),
        thickness = 0.5.dp,
        color = QoroColors.Divider,
    )
}

@Composable
fun QoroSectionHeader(
    title: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text = title,
        style = QoroText.SectionLabel,
        modifier = modifier.padding(start = 4.dp, top = 6.dp, bottom = 6.dp),
    )
}

@Composable
fun QoroPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    containerColor: Color = QoroColors.AccentLavender,
    contentColor: Color = QoroColors.Canvas,
) {
    val haptic = LocalHapticFeedback.current
    Button(
        onClick = {
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            onClick()
        },
        enabled = enabled,
        modifier = modifier.height(52.dp),
        shape = RoundedCornerShape(14.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = containerColor,
            contentColor = contentColor,
            disabledContainerColor = QoroColors.SurfaceControl,
            disabledContentColor = QoroColors.TextMuted,
        ),
        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp, 0.dp),
    ) {
        if (icon != null) {
            Icon(imageVector = icon, contentDescription = null, modifier = Modifier.size(18.dp))
            Spacer(modifier = Modifier.width(8.dp))
        }
        Text(
            text = text,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun QoroTonalButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    containerColor: Color = QoroColors.SurfaceControl,
    contentColor: Color = QoroColors.TextPrimary,
) {
    val haptic = LocalHapticFeedback.current
    Button(
        onClick = {
            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            onClick()
        },
        modifier = modifier.height(48.dp),
        shape = RoundedCornerShape(14.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = containerColor,
            contentColor = contentColor,
        ),
        elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp, 0.dp),
    ) {
        if (icon != null) {
            Icon(imageVector = icon, contentDescription = null, modifier = Modifier.size(17.dp))
            Spacer(modifier = Modifier.width(8.dp))
        }
        Text(
            text = text,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun QoroIconAction(
    icon: ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = QoroColors.TextSecondary,
    containerColor: Color = Color.Transparent,
) {
    val haptic = LocalHapticFeedback.current
    Box(
        modifier = modifier
            .size(48.dp)
            .clip(CircleShape)
            .background(containerColor)
            .clickable {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onClick()
            },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
fun QoroSegmentedControl(
    options: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptic = LocalHapticFeedback.current
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(QoroColors.SurfaceGroup)
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        options.forEachIndexed { idx, label ->
            val selected = idx == selectedIndex
            Box(
                modifier = Modifier
                    .weight(1f)
                    .height(40.dp)
                    .clip(RoundedCornerShape(9.dp))
                    .background(if (selected) QoroColors.SurfaceActive else Color.Transparent)
                    .clickable {
                        if (!selected) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            onSelect(idx)
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    color = if (selected) QoroColors.TextPrimary else QoroColors.TextSecondary,
                    fontSize = 14.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/**
 * Clean grouped-form text input row — no stacked heavy outlined boxes.
 */
@Composable
fun QoroFieldRow(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    isSecret: Boolean = false,
    keyboardType: KeyboardType = KeyboardType.Text,
    trailing: (@Composable () -> Unit)? = null,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 60.dp)
            .padding(horizontal = 16.dp, vertical = 11.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = label,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
                color = QoroColors.TextSecondary,
            )
            if (trailing != null) {
                trailing()
            }
        }
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = QoroText.RowTitle.copy(color = QoroColors.TextPrimary),
            cursorBrush = SolidColor(QoroColors.AccentLavender),
            visualTransformation = if (isSecret) PasswordVisualTransformation() else VisualTransformation.None,
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
            modifier = Modifier.fillMaxWidth(),
            decorationBox = { innerTextField ->
                Box(modifier = Modifier.fillMaxWidth()) {
                    if (value.isEmpty()) {
                        Text(
                            text = placeholder,
                            style = QoroText.RowTitle.copy(
                                color = QoroColors.TextMuted,
                                fontWeight = FontWeight.Normal,
                            ),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    innerTextField()
                }
            },
        )
    }
}

/**
 * Subtle warm pastel participant avatar with optional calm sage ring while speaking.
 */
@Composable
fun QoroAvatar(
    name: String,
    seed: Int,
    speaking: Boolean,
    muted: Boolean,
    modifier: Modifier = Modifier,
) {
    val (bg, ink) = if (muted) {
        QoroColors.SurfaceControl to QoroColors.TextMuted
    } else {
        QoroColors.avatarColors(seed)
    }
    val initial = name.trim().firstOrNull()?.uppercaseChar()?.toString() ?: "?"

    Box(
        modifier = modifier
            .size(44.dp)
            .then(
                if (speaking && !muted) {
                    Modifier
                        .border(BorderStroke(2.dp, QoroColors.VoiceSage), CircleShape)
                        .padding(3.dp)
                } else {
                    Modifier.padding(2.dp)
                },
            )
            .clip(CircleShape)
            .background(bg),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = initial,
            color = ink,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

/**
 * Minimal 3-bar acoustic glyph replacing loud oval "KONUŞUYOR" pill badges.
 */
@Composable
fun SpeakingWaveGlyph(
    active: Boolean,
    modifier: Modifier = Modifier,
    color: Color = QoroColors.VoiceSage,
) {
    val barColor = if (active) color else QoroColors.TextMuted.copy(alpha = 0.35f)
    Row(
        modifier = modifier.height(14.dp),
        horizontalArrangement = Arrangement.spacedBy(2.5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(2.5.dp)
                .height(if (active) 7.dp else 3.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(barColor),
        )
        Box(
            modifier = Modifier
                .width(2.5.dp)
                .height(if (active) 13.dp else 3.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(barColor),
        )
        Box(
            modifier = Modifier
                .width(2.5.dp)
                .height(if (active) 9.dp else 3.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(barColor),
        )
    }
}

/**
 * Calm inline notice banner in soft pastel peach or rose (zero loud borders).
 */
@Composable
fun QoroNotice(
    message: String,
    isError: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val bg = if (isError) QoroColors.DangerRoseSoft else QoroColors.WarnPeachSoft
    val fg = if (isError) QoroColors.DangerRose else QoroColors.WarnPeach
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(bg)
            .padding(horizontal = 14.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(
            imageVector = if (isError) QoroIcons.ShieldAlert else QoroIcons.Info,
            contentDescription = null,
            tint = fg,
            modifier = Modifier.size(16.dp),
        )
        Text(
            text = message,
            color = fg,
            fontSize = 13.sp,
            lineHeight = 18.sp,
        )
    }
}

/**
 * Bespoke Qoro Squircle-Aperture Q brand mark (Warm Lavender open ring + Voice Sage acoustic tail).
 */
@Composable
fun QoroLogoMark(
    modifier: Modifier = Modifier,
    size: Dp = 26.dp,
) {
    Canvas(modifier = modifier.size(size)) {
        val s = this.size.minDimension / 64f
        val strokeWidth = 8.5f * s

        val ringPath = Path().apply {
            moveTo(34.5f * s, 50.5f * s)
            lineTo(24.5f * s, 50.5f * s)
            cubicTo(16.5f * s, 50.5f * s, 10f * s, 44f * s, 10f * s, 36f * s)
            lineTo(10f * s, 24.5f * s)
            cubicTo(10f * s, 16.5f * s, 16.5f * s, 10f * s, 24.5f * s, 10f * s)
            lineTo(36f * s, 10f * s)
            cubicTo(44f * s, 10f * s, 50.5f * s, 16.5f * s, 50.5f * s, 24.5f * s)
            lineTo(50.5f * s, 34.5f * s)
        }

        drawPath(
            path = ringPath,
            color = QoroColors.AccentLavender,
            style = Stroke(
                width = strokeWidth,
                cap = StrokeCap.Round,
                join = StrokeJoin.Round,
            ),
        )
        drawLine(
            color = QoroColors.VoiceSage,
            start = Offset(38.5f * s, 38.5f * s),
            end = Offset(52f * s, 52f * s),
            strokeWidth = strokeWidth,
            cap = StrokeCap.Round,
        )
    }
}
