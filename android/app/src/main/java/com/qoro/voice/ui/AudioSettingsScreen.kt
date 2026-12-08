package com.qoro.voice.ui

import android.provider.Settings
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.qoro.voice.audio.BatteryOptimizationHelper
import com.qoro.voice.ui.components.QoroDivider
import com.qoro.voice.ui.components.QoroGroup
import com.qoro.voice.ui.components.QoroIconAction
import com.qoro.voice.ui.components.QoroNotice
import com.qoro.voice.ui.components.QoroSectionHeader
import com.qoro.voice.ui.components.QoroSegmentedControl
import com.qoro.voice.ui.components.VadMeterBar
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import com.qoro.voice.ui.theme.QoroText
import uniffi.qoro_core.FrameDuration
import uniffi.qoro_core.TalkMode

@Composable
fun AudioSettingsScreen(
    state: QoroUiState,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val s = state.settings

    var batteryOk by remember { mutableStateOf(BatteryOptimizationHelper.isIgnoringBatteryOptimizations(context)) }
    var settingsNotice by remember { mutableStateOf<String?>(null) }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                batteryOk = BatteryOptimizationHelper.isIgnoringBatteryOptimizations(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Native top bar
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            QoroIconAction(
                icon = QoroIcons.ArrowLeft,
                contentDescription = "Geri",
                onClick = onBack,
            )
            Text("Ses ve sistem", style = QoroText.ScreenTitle)
        }

        settingsNotice?.let { msg ->
            QoroNotice(message = msg, isError = false)
        }

        // Group 1: Microphone & Talk Mode
        QoroSectionHeader("Konuşma ve mikrofon")
        QoroGroup {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("Konuşma yöntemi", style = QoroText.RowTitle)
                QoroSegmentedControl(
                    options = listOf("Sesle algıla", "Bas-konuş"),
                    selectedIndex = if (s.talkMode == TalkMode.VOICE_ACTIVITY) 0 else 1,
                    onSelect = { idx ->
                        val next = if (idx == 0) TalkMode.VOICE_ACTIVITY else TalkMode.PUSH_TO_TALK
                        QoroSessionHolder.updateAudioSettings(s.copy(talkMode = next))
                    },
                )
            }

            if (s.talkMode == TalkMode.VOICE_ACTIVITY) {
                QoroDivider()
                val safeThreshold = if (s.vadThresholdDb.isFinite()) s.vadThresholdDb.coerceIn(-70f, 0f) else -42f
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    VadMeterBar(
                        rmsDb = state.rmsDb,
                        thresholdDb = safeThreshold,
                        speaking = state.speaking,
                        muted = state.selfMuted,
                        showReadout = true,
                        barHeight = 5.dp,
                    )
                    Slider(
                        value = safeThreshold,
                        onValueChange = {
                            QoroSessionHolder.updateAudioSettings(s.copy(vadThresholdDb = it.coerceIn(-70f, 0f)))
                        },
                        valueRange = -70f..0f,
                        colors = SliderDefaults.colors(
                            thumbColor = QoroColors.AccentLavender,
                            activeTrackColor = QoroColors.AccentLavender,
                            inactiveTrackColor = QoroColors.SurfaceControl,
                        ),
                    )
                }
            }

            QoroDivider()
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Paket süresi", style = QoroText.RowTitle)
                QoroSegmentedControl(
                    options = listOf("20 ms", "40 ms"),
                    selectedIndex = if (s.frameDuration == FrameDuration.MS20) 0 else 1,
                    onSelect = { idx ->
                        val next = if (idx == 0) FrameDuration.MS20 else FrameDuration.MS40
                        QoroSessionHolder.updateAudioSettings(s.copy(frameDuration = next))
                    },
                )
                Text(
                    text = "20 ms en düşük gecikmeyi, 40 ms daha düşük pil tüketimini hedefler.",
                    style = QoroText.Caption,
                )
            }
        }

        // Group 2: Audio DSP
        QoroSectionHeader("Ses işleme")
        QoroGroup {
            SettingsToggleRow(
                title = "Gürültü bastırma (RNNoise)",
                subtitle = "Sessizlikte otomatik uyur, pil harcamaz",
                checked = s.noiseSuppressionEnabled,
                onCheckedChange = {
                    QoroSessionHolder.updateAudioSettings(s.copy(noiseSuppressionEnabled = it))
                },
            )
            QoroDivider()
            SettingsToggleRow(
                title = "Sesli durum ipuçları",
                subtitle = "Katılma, ayrılma ve bas-konuş tık sesi",
                checked = s.audioCuesEnabled,
                onCheckedChange = {
                    QoroSessionHolder.updateAudioSettings(s.copy(audioCuesEnabled = it))
                },
            )
            QoroDivider()
            SettingsToggleRow(
                title = "Yazılımsal yankı engelleme",
                subtitle = "Hoparlör profilinde oyun sesini bozmadan yankıyı azaltır",
                checked = s.softwareAecEnabled,
                onCheckedChange = {
                    QoroSessionHolder.updateAudioSettings(s.copy(softwareAecEnabled = it))
                },
            )
        }

        // Group 3: In-game overlay & Battery
        QoroSectionHeader("Oyun içi ve pil")
        QoroGroup {
            SettingsToggleRow(
                title = "Yüzer bas-konuş düğmesi",
                subtitle = "Oyun ekranının üzerinde sürüklenebilir mini mikrofon",
                checked = state.floatingPttEnabled,
                onCheckedChange = { enable ->
                    val canOverlay = runCatching { Settings.canDrawOverlays(context) }.getOrDefault(false)
                    if (enable && !canOverlay) {
                        val opened = BatteryOptimizationHelper.openOverlayPermissionSettings(context)
                        settingsNotice = if (opened) {
                            "Yüzer düğme için 'Diğer uygulamaların üzerinde göster' iznini açıp geri dönün."
                        } else {
                            "Bu cihazda yüzer pencere izni ayarları açılamadı."
                        }
                    } else {
                        settingsNotice = null
                        QoroSessionHolder.setFloatingPttEnabled(context, enable)
                    }
                },
            )
            QoroDivider()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = !batteryOk) {
                        val opened = BatteryOptimizationHelper.openBatteryOptimizationSettings(context)
                        if (!opened) {
                            settingsNotice = "Pil optimizasyonu ayarları bu cihazda açılamadı; telefon ayarlarından Qoro için pil kısıtlamasını kapatabilirsiniz."
                        } else {
                            settingsNotice = null
                        }
                    }
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text("Arka plan pil koruması", style = QoroText.RowTitle)
                    Text(
                        text = if (batteryOk) {
                            "Kısıtlama kapalı — uzun oyunlarda bağlantı kesilmez"
                        } else {
                            "Uzun oyun oturumlarında kesintisiz ses için kısıtlamayı kaldır"
                        },
                        style = QoroText.Caption,
                        color = if (batteryOk) QoroColors.VoiceSage else QoroColors.WarnPeach,
                    )
                }
                if (!batteryOk) {
                    Icon(
                        imageVector = QoroIcons.ChevronRight,
                        contentDescription = null,
                        tint = QoroColors.TextMuted,
                        modifier = Modifier.size(18.dp),
                    )
                } else {
                    Icon(
                        imageVector = QoroIcons.Check,
                        contentDescription = "Hazır",
                        tint = QoroColors.VoiceSage,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(16.dp))
    }
}

@Composable
private fun SettingsToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onCheckedChange(!checked) }
            .padding(horizontal = 16.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(title, style = QoroText.RowTitle)
            Text(subtitle, style = QoroText.Caption)
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = QoroColors.Canvas,
                checkedTrackColor = QoroColors.AccentLavender,
                uncheckedThumbColor = QoroColors.TextSecondary,
                uncheckedTrackColor = QoroColors.SurfaceControl,
                uncheckedBorderColor = QoroColors.Divider,
            ),
        )
    }
}
