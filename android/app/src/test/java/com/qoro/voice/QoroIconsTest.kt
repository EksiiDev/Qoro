package com.qoro.voice

import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import org.junit.Assert.assertTrue
import org.junit.Test

class QoroIconsTest {
    @Test
    fun allLucideIconsParseCleanlyWithoutThrowing() {
        val icons = listOf(
            QoroIcons.Mic,
            QoroIcons.MicOff,
            QoroIcons.Headphones,
            QoroIcons.Bluetooth,
            QoroIcons.Volume2,
            QoroIcons.VolumeX,
            QoroIcons.Radio,
            QoroIcons.Settings,
            QoroIcons.Copy,
            QoroIcons.QrCode,
            QoroIcons.ShieldCheck,
            QoroIcons.ShieldAlert,
            QoroIcons.Wifi,
            QoroIcons.LogOut,
            QoroIcons.Users,
            QoroIcons.SlidersHorizontal,
            QoroIcons.Zap,
            QoroIcons.Check,
            QoroIcons.ChevronRight,
            QoroIcons.Plus,
            QoroIcons.ArrowLeft,
            QoroIcons.BatteryCharging,
            QoroIcons.Share2,
            QoroIcons.Clipboard,
            QoroIcons.Smartphone,
            QoroIcons.Speaker,
            QoroIcons.Info,
            QoroIcons.LogoMark,
        )
        assertTrue("Expected 28 icons", icons.size == 28)
        for (icon in icons) {
            assertTrue("Icon ${icon.name} had empty vector root", icon.root.size > 0)
        }
    }

    @Test
    fun avatarPaletteHandlesEdgeCaseSeeds() {
        for (seed in listOf(Int.MIN_VALUE, -999, -1, 0, 1, 42, Int.MAX_VALUE)) {
            val pair = QoroColors.avatarColors(seed)
            assertTrue(pair.first != pair.second)
        }
    }
}
