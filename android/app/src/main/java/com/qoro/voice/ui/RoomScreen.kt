package com.qoro.voice.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.qoro.voice.audio.AudioProfile
import com.qoro.voice.ui.components.QrInviteDialog
import com.qoro.voice.ui.components.QoroAvatar
import com.qoro.voice.ui.components.QoroDivider
import com.qoro.voice.ui.components.QoroGroup
import com.qoro.voice.ui.components.QoroIconAction
import com.qoro.voice.ui.components.QoroNotice
import com.qoro.voice.ui.components.QoroSectionHeader
import com.qoro.voice.ui.components.SpeakingWaveGlyph
import com.qoro.voice.ui.components.VadMeterBar
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import com.qoro.voice.ui.theme.QoroText
import uniffi.qoro_core.ConnectionState
import uniffi.qoro_core.PeerInfo
import uniffi.qoro_core.TalkMode
import uniffi.qoro_core.TransportMode

@Composable
fun RoomScreen(
    state: QoroUiState,
    onOpenSettings: () -> Unit,
) {
    val context = LocalContext.current
    val haptic = LocalHapticFeedback.current
    var showProfiles by remember { mutableStateOf(false) }
    var showQr by remember { mutableStateOf(false) }
    var copiedCode by remember { mutableStateOf(false) }
    val localPeerVolumes = remember { mutableStateMapOf<UShort, Float>() }
    val localPeerMutes = remember { mutableStateMapOf<UShort, Boolean>() }

    val snapshot = state.roomSnapshot
    val roomCode = snapshot?.roomCode ?: "Bağlanıyor..."
    val peers = snapshot?.peers ?: emptyList()

    val (dotColor, telemetryLine) = when {
        state.connectionState == ConnectionState.RECONNECTING ->
            QoroColors.WarnPeach to "Yeniden bağlanıyor..."
        state.transportMode == TransportMode.UDP -> {
            val kbps = (state.stats.txKbps + state.stats.rxKbps).toInt()
            QoroColors.VoiceSage to "${state.stats.rttMs} ms · UDP 443 · ${kbps} kbps"
        }
        state.transportMode == TransportMode.TCP_FALLBACK ->
            QoroColors.WarnPeach to "${state.stats.rttMs} ms · TCP yedek mod"
        else ->
            QoroColors.AccentLavender to state.statusMessage
    }

    val routeIcon = when (state.activeProfile) {
        AudioProfile.WIRED_USB -> QoroIcons.Headphones
        AudioProfile.BT_LE_AUDIO, AudioProfile.BT_STEREO_GAMING, AudioProfile.BT_CLASSIC_HFP -> QoroIcons.Bluetooth
        else -> QoroIcons.Speaker
    }
    val routeTint = if (state.activeProfile.hasMonoWarning) QoroColors.WarnPeach else QoroColors.RouteTeal

    Column(modifier = Modifier.fillMaxSize()) {
        // Scrollable top workspace
        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // Room header + inline quiet telemetry (zero bordered telemetry box!)
            item {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = roomCode,
                            style = QoroText.RoomCode,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(7.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(dotColor),
                            )
                            Text(
                                text = telemetryLine,
                                style = QoroText.Metric,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }

                    Row(verticalAlignment = Alignment.CenterVertically) {
                        QoroIconAction(
                            icon = if (copiedCode) QoroIcons.Check else QoroIcons.Copy,
                            contentDescription = "Davet linkini kopyala",
                            tint = if (copiedCode) QoroColors.VoiceSage else QoroColors.TextSecondary,
                            onClick = {
                                val invite = QoroSessionHolder.currentInviteUri() ?: roomCode
                                runCatching {
                                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                    cm?.setPrimaryClip(ClipData.newPlainText("Qoro Davet", invite))
                                    copiedCode = true
                                }
                            },
                        )
                        QoroIconAction(
                            icon = QoroIcons.QrCode,
                            contentDescription = "QR davet kodu",
                            onClick = { showQr = true },
                        )
                        QoroIconAction(
                            icon = QoroIcons.Settings,
                            contentDescription = "Ses ayarları",
                            onClick = onOpenSettings,
                        )
                    }
                }
            }

            // Clean 1-row audio route selector (zero STEREO / MONO oval badge!)
            item {
                QoroGroup {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                showProfiles = true
                            }
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(36.dp)
                                .clip(CircleShape)
                                .background(
                                    if (state.activeProfile.hasMonoWarning) {
                                        QoroColors.WarnPeachSoft
                                    } else {
                                        QoroColors.SurfaceControl
                                    },
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = routeIcon,
                                contentDescription = null,
                                tint = routeTint,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            Text(
                                text = state.activeProfile.title,
                                style = QoroText.RowTitle,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                text = if (state.activeProfile.hasMonoWarning) {
                                    "16 kHz mono — oyun sesi etkilenebilir"
                                } else {
                                    "Stereo oyun sesi korunuyor"
                                },
                                style = QoroText.Caption,
                                color = if (state.activeProfile.hasMonoWarning) {
                                    QoroColors.WarnPeach
                                } else {
                                    QoroColors.TextSecondary
                                },
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Icon(
                            imageVector = QoroIcons.ChevronRight,
                            contentDescription = "Ses profilini değiştir",
                            tint = QoroColors.TextMuted,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            state.lastError?.let { err ->
                item { QoroNotice(message = err, isError = true) }
            }

            // Participants grouped inset list
            item {
                QoroSectionHeader("Katılımcılar · ${peers.size}")
            }

            if (peers.isEmpty()) {
                item {
                    QoroGroup {
                        Text(
                            text = "Arkadaşın davet koduyla katıldığında burada görünecek.",
                            style = QoroText.Caption,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 18.dp),
                        )
                    }
                }
            } else {
                item {
                    QoroGroup {
                        peers.forEachIndexed { index, peer ->
                            val isSelf = snapshot?.selfPeerId == peer.peerId
                            val vol = localPeerVolumes[peer.peerId] ?: peer.volumePercent.toFloat()
                            val localMuted = localPeerMutes[peer.peerId] ?: peer.localMuted
                            val speaking = if (isSelf) state.speaking && !state.selfMuted else peer.speaking && !peer.mutedBySelf
                            val effectiveMuted = if (isSelf) state.selfMuted else (localMuted || peer.mutedBySelf)

                            PeerGroupedRow(
                                peer = peer,
                                isSelf = isSelf,
                                speaking = speaking,
                                muted = effectiveMuted,
                                localMuted = localMuted,
                                volume = vol,
                                onVolumeChange = { newVol ->
                                    localPeerVolumes[peer.peerId] = newVol
                                    QoroSessionHolder.setPeerVolume(peer.peerId, newVol.toUInt())
                                },
                                onToggleMute = {
                                    val next = !localMuted
                                    localPeerMutes[peer.peerId] = next
                                    QoroSessionHolder.setPeerMuted(peer.peerId, next)
                                },
                            )

                            if (index < peers.lastIndex) {
                                QoroDivider(indentStart = 72.dp)
                            }
                        }
                    }
                }
            }

            item { Spacer(modifier = Modifier.height(12.dp)) }
        }

        // Minimalist Bottom Tactile Control Dock (FaceTime / Linear inspired)
        HorizontalDivider(thickness = 0.5.dp, color = QoroColors.Divider)

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(QoroColors.Canvas)
                .padding(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            VadMeterBar(
                rmsDb = state.rmsDb,
                thresholdDb = state.settings.vadThresholdDb,
                speaking = state.speaking,
                muted = state.selfMuted,
                showReadout = false,
                barHeight = 3.dp,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                // Quick audio route circular action (52dp)
                Box(
                    modifier = Modifier
                        .size(52.dp)
                        .clip(CircleShape)
                        .background(QoroColors.SurfaceGroup)
                        .clickable {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            showProfiles = true
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = routeIcon,
                        contentDescription = "Ses profili",
                        tint = routeTint,
                        modifier = Modifier.size(20.dp),
                    )
                }

                // Primary Mic / PTT capsule control (52dp)
                if (state.settings.talkMode == TalkMode.PUSH_TO_TALK) {
                    val active = state.pttPressed
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(52.dp)
                            .clip(RoundedCornerShape(26.dp))
                            .background(if (active) QoroColors.VoiceSage else QoroColors.SurfaceActive)
                            .pointerInput(Unit) {
                                detectTapGestures(
                                    onPress = {
                                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                        QoroSessionHolder.setPttActive(true)
                                        try {
                                            tryAwaitRelease()
                                        } finally {
                                            QoroSessionHolder.setPttActive(false)
                                        }
                                    },
                                )
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = QoroIcons.Mic,
                                contentDescription = null,
                                tint = if (active) QoroColors.Canvas else QoroColors.AccentLavender,
                                modifier = Modifier.size(19.dp),
                            )
                            Text(
                                text = if (active) "Konuşuyorsun" else "Basılı tut ve konuş",
                                color = if (active) QoroColors.Canvas else QoroColors.TextPrimary,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                } else {
                    val muted = state.selfMuted
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(52.dp)
                            .clip(RoundedCornerShape(26.dp))
                            .background(if (muted) QoroColors.DangerRoseSoft else QoroColors.SurfaceActive)
                            .clickable {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                QoroSessionHolder.toggleSelfMute()
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = if (muted) QoroIcons.MicOff else QoroIcons.Mic,
                                contentDescription = null,
                                tint = if (muted) QoroColors.DangerRose else QoroColors.VoiceSage,
                                modifier = Modifier.size(19.dp),
                            )
                            Text(
                                text = if (muted) "Mikrofon kapalı" else "Mikrofon açık",
                                color = if (muted) QoroColors.DangerRose else QoroColors.TextPrimary,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }

                // Soft rose circular Leave button (52dp)
                Box(
                    modifier = Modifier
                        .size(52.dp)
                        .clip(CircleShape)
                        .background(QoroColors.DangerRoseSoft)
                        .clickable {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            QoroSessionHolder.leaveRoom(context)
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = QoroIcons.LogOut,
                        contentDescription = "Odadan ayrıl",
                        tint = QoroColors.DangerRose,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }
    }

    if (showProfiles) {
        ProfileSheet(
            hardware = state.hardware,
            activeProfile = state.activeProfile,
            onSelect = { profile ->
                QoroSessionHolder.switchProfile(context, profile)
                showProfiles = false
            },
            onDismiss = { showProfiles = false },
        )
    }

    if (showQr) {
        val uri = QoroSessionHolder.currentInviteUri() ?: roomCode
        QrInviteDialog(
            roomCode = roomCode,
            inviteUri = uri,
            onDismiss = { showQr = false },
        )
    }
}

@Composable
private fun PeerGroupedRow(
    peer: PeerInfo,
    isSelf: Boolean,
    speaking: Boolean,
    muted: Boolean,
    localMuted: Boolean,
    volume: Float,
    onVolumeChange: (Float) -> Unit,
    onToggleMute: () -> Unit,
) {
    val statusText = when {
        muted -> "Sessiz"
        speaking -> "Konuşuyor"
        !isSelf -> "%${volume.toInt()}"
        else -> "Hazır"
    }
    val statusColor = when {
        muted -> QoroColors.DangerRose
        speaking -> QoroColors.VoiceSage
        else -> QoroColors.TextMuted
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            QoroAvatar(
                name = peer.displayName,
                seed = peer.peerId.toInt(),
                speaking = speaking,
                muted = muted,
            )

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    Text(
                        text = peer.displayName,
                        style = QoroText.RowTitle,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    if (isSelf) {
                        Text(
                            text = "sen",
                            style = QoroText.Caption,
                            color = QoroColors.TextMuted,
                        )
                    }
                }
                Text(
                    text = statusText,
                    style = if (!isSelf && !muted && !speaking) QoroText.Metric else QoroText.Caption,
                    color = statusColor,
                )
            }

            SpeakingWaveGlyph(active = speaking && !muted)

            if (!isSelf) {
                Spacer(modifier = Modifier.width(2.dp))
                QoroIconAction(
                    icon = if (localMuted) QoroIcons.VolumeX else QoroIcons.Volume2,
                    contentDescription = if (localMuted) "Sesi aç" else "Sesi kapat",
                    tint = if (localMuted) QoroColors.DangerRose else QoroColors.TextSecondary,
                    onClick = onToggleMute,
                )
            }
        }

        if (!isSelf) {
            val safeVolume = if (volume.isFinite()) volume.coerceIn(0f, 200f) else 100f
            Slider(
                value = safeVolume,
                onValueChange = onVolumeChange,
                valueRange = 0f..200f,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 52.dp),
                colors = SliderDefaults.colors(
                    thumbColor = QoroColors.AccentLavender,
                    activeTrackColor = QoroColors.AccentLavender,
                    inactiveTrackColor = QoroColors.SurfaceControl,
                ),
            )
        }
    }
}
