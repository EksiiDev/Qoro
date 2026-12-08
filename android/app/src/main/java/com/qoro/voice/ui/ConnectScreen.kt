package com.qoro.voice.ui

import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.qoro.voice.audio.AudioProfile
import com.qoro.voice.ui.components.QoroDivider
import com.qoro.voice.ui.components.QoroFieldRow
import com.qoro.voice.ui.components.QoroGroup
import com.qoro.voice.ui.components.QoroIconAction
import com.qoro.voice.ui.components.QoroNotice
import com.qoro.voice.ui.components.QoroPrimaryButton
import com.qoro.voice.ui.components.QoroSegmentedControl
import com.qoro.voice.ui.components.QoroTonalButton
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import com.qoro.voice.ui.theme.QoroText
import uniffi.qoro_core.ConnectionState

@Composable
fun ConnectScreen(
    state: QoroUiState,
    onOpenSettings: () -> Unit,
    onRequestMicAndRetry: (() -> Unit) -> Unit = {},
) {
    val context = LocalContext.current
    var joinMode by rememberSaveable { mutableStateOf(state.roomCodeInput.isNotEmpty()) }

    // Switch to join tab automatically when an invite deep-link populates roomCodeInput
    LaunchedEffect(state.roomCodeInput) {
        if (state.roomCodeInput.isNotEmpty()) {
            joinMode = true
        }
    }

    val isConnecting = state.connectionState == ConnectionState.CONNECTING
    val recommended = state.hardware?.recommendedProfile ?: state.activeProfile
    val deviceLabel = state.hardware?.deviceLabel ?: "Dahili ses"
    val hwIcon = when (recommended) {
        AudioProfile.WIRED_USB -> QoroIcons.Headphones
        AudioProfile.BT_LE_AUDIO, AudioProfile.BT_STEREO_GAMING, AudioProfile.BT_CLASSIC_HFP -> QoroIcons.Bluetooth
        else -> QoroIcons.Speaker
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        // Minimal editorial top header — no icon-box badge around wordmark
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                ) {
                    Text("qoro", style = QoroText.Wordmark)
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(QoroColors.AccentLavender),
                    )
                }
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Icon(
                        imageVector = hwIcon,
                        contentDescription = null,
                        tint = QoroColors.RouteTeal,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = "$deviceLabel · ${recommended.title}",
                        style = QoroText.Caption,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            QoroIconAction(
                icon = QoroIcons.Settings,
                contentDescription = "Ses ayarları",
                onClick = onOpenSettings,
            )
        }

        // Calm segmented control
        QoroSegmentedControl(
            options = listOf("Oda Kur", "Odaya Katıl"),
            selectedIndex = if (joinMode) 1 else 0,
            onSelect = { joinMode = (it == 1) },
        )

        // Single clean grouped inset form (zero card-in-card borders)
        QoroGroup {
            QoroFieldRow(
                label = "Görünen ad",
                value = state.displayName,
                onValueChange = { QoroSessionHolder.updateDraftFields(displayName = it) },
                placeholder = "Oyuncu",
            )
            QoroDivider()

            QoroFieldRow(
                label = "Sunucu adresi",
                value = state.serverAddr,
                onValueChange = { QoroSessionHolder.updateDraftFields(serverAddr = it) },
                placeholder = "ses.ornek.com",
                keyboardType = KeyboardType.Uri,
            )
            QoroDivider()

            QoroFieldRow(
                label = "Erişim anahtarı",
                value = state.serverSecret,
                onValueChange = { QoroSessionHolder.updateDraftFields(serverSecret = it) },
                placeholder = "Sunucu gizli anahtarı",
                isSecret = true,
            )

            if (joinMode) {
                QoroDivider()
                QoroFieldRow(
                    label = "Oda kodu",
                    value = state.roomCodeInput,
                    onValueChange = { QoroSessionHolder.updateDraftFields(roomCodeInput = it.uppercase()) },
                    placeholder = "QORO-7X4K",
                    trailing = {
                        Row(
                            modifier = Modifier
                                .clip(CircleShape)
                                .clickable {
                                    val text = runCatching {
                                        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                        val clip = cm?.primaryClip
                                        if (clip != null && clip.itemCount > 0) {
                                            clip.getItemAt(0)?.coerceToText(context)?.toString()?.trim()
                                        } else {
                                            null
                                        }
                                    }.getOrNull()

                                    if (!text.isNullOrEmpty()) {
                                        if (text.startsWith("qoro://join?")) {
                                            QoroSessionHolder.applyInviteUri(text)
                                        } else {
                                            QoroSessionHolder.updateDraftFields(roomCodeInput = text.uppercase())
                                        }
                                    } else {
                                        QoroSessionHolder.reportError("Panoda kopyalanmış metin yok")
                                    }
                                }
                                .padding(horizontal = 6.dp, vertical = 2.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Icon(
                                imageVector = QoroIcons.Clipboard,
                                contentDescription = null,
                                tint = QoroColors.AccentLavender,
                                modifier = Modifier.size(13.dp),
                            )
                            Text(
                                text = "Yapıştır",
                                color = QoroColors.AccentLavender,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    },
                )
            }

            QoroDivider()
            QoroFieldRow(
                label = "Oda PIN (isteğe bağlı)",
                value = state.pinInput,
                onValueChange = { QoroSessionHolder.updateDraftFields(pinInput = it) },
                placeholder = "4-8 haneli şifre",
                isSecret = true,
                keyboardType = KeyboardType.NumberPassword,
            )
        }

        state.lastError?.let { err ->
            QoroNotice(message = err, isError = true)
        }

        if (isConnecting) {
            QoroNotice(message = state.statusMessage.ifBlank { "Sunucuya bağlanılıyor..." }, isError = false)
            QoroTonalButton(
                text = "Bağlantıyı İptal Et",
                modifier = Modifier.fillMaxWidth(),
                containerColor = QoroColors.DangerRoseSoft,
                contentColor = QoroColors.DangerRose,
                onClick = { QoroSessionHolder.cancelConnect(context) },
            )
        } else {
            QoroPrimaryButton(
                text = if (joinMode) "Odaya Katıl" else "Oda Kur ve Bağlan",
                icon = if (joinMode) QoroIcons.Users else QoroIcons.Plus,
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    val hasPerm = if (joinMode) {
                        QoroSessionHolder.joinRoom(context)
                    } else {
                        QoroSessionHolder.createRoom(context)
                    }
                    if (!hasPerm) {
                        onRequestMicAndRetry {
                            if (joinMode) {
                                QoroSessionHolder.joinRoom(context)
                            } else {
                                QoroSessionHolder.createRoom(context)
                            }
                        }
                    }
                },
            )
        }

        Spacer(modifier = Modifier.height(4.dp))

        Text(
            text = "ChaCha20-Poly1305 şifreli · Opus 48 kHz · UDP 443",
            style = QoroText.Caption.copy(fontSize = 12.sp, color = QoroColors.TextMuted),
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
