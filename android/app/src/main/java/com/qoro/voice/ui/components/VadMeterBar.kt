package com.qoro.voice.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroText

/**
 * Minimalist horizontal voice level line (zero glow, zero GPU shaders).
 * Silently driven by Rust engine RMS updates only while UI is visible.
 */
@Composable
fun VadMeterBar(
    rmsDb: Float,
    thresholdDb: Float,
    speaking: Boolean,
    muted: Boolean,
    modifier: Modifier = Modifier,
    showReadout: Boolean = false,
    barHeight: Dp = 4.dp,
) {
    val safeRms = if (rmsDb.isFinite()) rmsDb else -96f
    val safeThreshold = if (thresholdDb.isFinite()) thresholdDb else -42f
    val normLevel = ((safeRms + 72f) / 72f).coerceIn(0f, 1f)
    val normThreshold = ((safeThreshold + 72f) / 72f).coerceIn(0.04f, 0.96f)

    val fillColor = when {
        muted -> QoroColors.DangerRose.copy(alpha = 0.35f)
        speaking -> QoroColors.VoiceSage
        else -> QoroColors.AccentLavender.copy(alpha = 0.50f)
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (showReadout) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = if (muted) "Mikrofon kapalı" else "${safeRms.toInt()} dB",
                    style = QoroText.Metric,
                    color = if (speaking && !muted) QoroColors.VoiceSage else QoroColors.TextSecondary,
                )
                Text(
                    text = "Eşik ${safeThreshold.toInt()} dB",
                    style = QoroText.Metric,
                    color = QoroColors.TextMuted,
                )
            }
        }

        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(barHeight),
        ) {
            val radius = CornerRadius(size.height / 2f, size.height / 2f)
            drawRoundRect(
                color = QoroColors.SurfaceControl,
                size = size,
                cornerRadius = radius,
            )

            val fillWidth = (size.width * normLevel).coerceAtLeast(0f)
            if (fillWidth > 1f) {
                drawRoundRect(
                    color = fillColor,
                    size = Size(fillWidth, size.height),
                    cornerRadius = radius,
                )
            }

            // Quiet threshold marker tick
            val tickX = size.width * normThreshold
            drawLine(
                color = QoroColors.TextSecondary.copy(alpha = 0.7f),
                start = Offset(tickX, 0f),
                end = Offset(tickX, size.height),
                strokeWidth = 2.dp.toPx(),
            )
        }
    }
}
