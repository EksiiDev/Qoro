package com.qoro.voice.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.qoro.voice.audio.AudioProfile
import com.qoro.voice.audio.AudioProfileOption
import com.qoro.voice.audio.HardwareInspection
import com.qoro.voice.ui.components.QoroDivider
import com.qoro.voice.ui.components.QoroGroup
import com.qoro.voice.ui.components.QoroNotice
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import com.qoro.voice.ui.theme.QoroText

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ProfileSheet(
    hardware: HardwareInspection?,
    activeProfile: AudioProfile,
    onSelect: (AudioProfile) -> Unit,
    onDismiss: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    val options = hardware?.options ?: AudioProfile.entries.map {
        AudioProfileOption(it, supported = true, recommended = (it == activeProfile), detail = it.summary)
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = QoroColors.Canvas,
        scrimColor = Color(0xA607070D),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text("Ses yönlendirme", style = QoroText.ScreenTitle)
                Text(
                    text = hardware?.deviceLabel ?: "Donanım algılanıyor",
                    style = QoroText.Caption,
                )
            }

            // Native grouped inset route picker — zero oval pill spam
            QoroGroup {
                options.forEachIndexed { index, opt ->
                    val selected = opt.profile == activeProfile
                    val rowBg = if (selected) QoroColors.AccentLavenderSoft else Color.Transparent
                    val icon = when (opt.profile) {
                        AudioProfile.WIRED_USB -> QoroIcons.Headphones
                        AudioProfile.BT_LE_AUDIO,
                        AudioProfile.BT_STEREO_GAMING,
                        AudioProfile.BT_CLASSIC_HFP -> QoroIcons.Bluetooth
                        else -> QoroIcons.Speaker
                    }
                    val iconTint = when {
                        !opt.supported -> QoroColors.TextMuted
                        selected -> QoroColors.AccentLavender
                        opt.profile.hasMonoWarning -> QoroColors.WarnPeach
                        else -> QoroColors.RouteTeal
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(rowBg)
                            .clickable(enabled = opt.supported) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                onSelect(opt.profile)
                            }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(CircleShape)
                                .background(QoroColors.SurfaceControl),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = icon,
                                contentDescription = null,
                                tint = iconTint,
                                modifier = Modifier.size(17.dp),
                            )
                        }

                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = opt.profile.title,
                                    style = QoroText.RowTitle,
                                    color = if (opt.supported) QoroColors.TextPrimary else QoroColors.TextMuted,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f, fill = false),
                                )
                                if (opt.recommended) {
                                    Text(
                                        text = "· Önerilen",
                                        color = QoroColors.AccentLavender,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.Medium,
                                    )
                                }
                            }
                            Text(
                                text = opt.detail,
                                style = QoroText.Caption,
                                color = if (opt.profile.hasMonoWarning && opt.supported) {
                                    QoroColors.WarnPeach
                                } else {
                                    QoroColors.TextSecondary
                                },
                            )
                        }

                        if (selected) {
                            Icon(
                                imageVector = QoroIcons.Check,
                                contentDescription = "Seçili",
                                tint = QoroColors.AccentLavender,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }

                    if (index < options.lastIndex) {
                        QoroDivider(indentStart = 62.dp)
                    }
                }
            }

            if (activeProfile.hasMonoWarning) {
                QoroNotice(
                    message = "Bu profil oyun sesini 16 kHz mono yapabilir. Stereo ses için BT LE Audio veya BT Stereo Oyun Modu önerilir.",
                    isError = false,
                )
            }

            Spacer(modifier = Modifier.height(4.dp))
        }
    }
}
