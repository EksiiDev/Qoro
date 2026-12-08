package com.qoro.voice.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/**
 * Official Lucide 24x24 stroke vector icons (MIT, extracted from lucide-icons/lucide).
 */
object QoroIcons {
    private fun lucideIcon(name: String, vararg paths: String): ImageVector {
        val builder = ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        )
        for (d in paths) {
            val nodes = runCatching { addPathNodes(d) }.getOrElse { emptyList() }
            if (nodes.isNotEmpty()) {
                builder.addPath(
                    pathData = nodes,
                    stroke = SolidColor(Color.Black),
                    strokeLineWidth = 2f,
                    strokeLineCap = StrokeCap.Round,
                    strokeLineJoin = StrokeJoin.Round,
                )
            }
        }
        return builder.build()
    }

    val Mic: ImageVector by lazy { lucideIcon("mic", "M 12 19 v 3", "M 19 10 v 2 a 7 7 0 0 1 -14 0 v -2", "M 12 2 h 0 a 3 3 0 0 1 3 3 v 7 a 3 3 0 0 1 -3 3 h 0 a 3 3 0 0 1 -3 -3 v -7 a 3 3 0 0 1 3 -3 z") }
    val MicOff: ImageVector by lazy { lucideIcon("mic-off", "M 12 19 v 3", "M 15 9.34 V 5 a 3 3 0 0 0 -5.68 -1.33", "M 16.95 16.95 A 7 7 0 0 1 5 12 v -2", "M 18.89 13.23 A 7 7 0 0 0 19 12 v -2", "m 2 2 l 20 20", "M 9 9 v 3 a 3 3 0 0 0 5.12 2.12") }
    val Headphones: ImageVector by lazy { lucideIcon("headphones", "M 3 14 h 3 a 2 2 0 0 1 2 2 v 3 a 2 2 0 0 1 -2 2 H 5 a 2 2 0 0 1 -2 -2 v -7 a 9 9 0 0 1 18 0 v 7 a 2 2 0 0 1 -2 2 h -1 a 2 2 0 0 1 -2 -2 v -3 a 2 2 0 0 1 2 -2 h 3") }
    val Bluetooth: ImageVector by lazy { lucideIcon("bluetooth", "m 7 7 l 10 10 l -5 5 V 2 l 5 5 L 7 17") }
    val Volume2: ImageVector by lazy { lucideIcon("volume-2", "M 11 4.702 a 0.705 0.705 0 0 0 -1.203 -0.498 L 6.413 7.587 A 1.4 1.4 0 0 1 5.416 8 H 3 a 1 1 0 0 0 -1 1 v 6 a 1 1 0 0 0 1 1 h 2.416 a 1.4 1.4 0 0 1 0.997 0.413 l 3.383 3.384 A 0.705 0.705 0 0 0 11 19.298 z", "M 16 9 a 5 5 0 0 1 0 6", "M 19.364 18.364 a 9 9 0 0 0 0 -12.728") }
    val VolumeX: ImageVector by lazy { lucideIcon("volume-x", "M 11 4.702 a 0.7 0.7 0 0 0 -1.203 -0.498 L 6.413 7.587 A 1.4 1.4 0 0 1 5.416 8 H 3 a 1 1 0 0 0 -1 1 v 6 a 1 1 0 0 0 1 1 h 2.416 a 1.4 1.4 0 0 1 0.997 0.413 l 3.383 3.384 A 0.7 0.7 0 0 0 11 19.298 z", "m 16.5 14.5 l 5 -5", "m 16.5 9.5 l 5 5") }
    val Radio: ImageVector by lazy { lucideIcon("radio", "M 16.247 7.761 a 6 6 0 0 1 0 8.478", "M 19.075 4.933 a 10 10 0 0 1 0 14.134", "M 4.925 19.067 a 10 10 0 0 1 0 -14.134", "M 7.753 16.239 a 6 6 0 0 1 0 -8.478", "M 10 12 a 2 2 0 1 0 4 0 a 2 2 0 1 0 -4 0") }
    val Settings: ImageVector by lazy { lucideIcon("settings", "M 9.671 4.136 a 2.34 2.34 0 0 1 4.659 0 a 2.34 2.34 0 0 0 3.319 1.915 a 2.34 2.34 0 0 1 2.33 4.033 a 2.34 2.34 0 0 0 0 3.831 a 2.34 2.34 0 0 1 -2.33 4.033 a 2.34 2.34 0 0 0 -3.319 1.915 a 2.34 2.34 0 0 1 -4.659 0 a 2.34 2.34 0 0 0 -3.32 -1.915 a 2.34 2.34 0 0 1 -2.33 -4.033 a 2.34 2.34 0 0 0 0 -3.831 A 2.34 2.34 0 0 1 6.35 6.051 a 2.34 2.34 0 0 0 3.319 -1.915", "M 9 12 a 3 3 0 1 0 6 0 a 3 3 0 1 0 -6 0") }
    val Copy: ImageVector by lazy { lucideIcon("copy", "M 10 8 h 10 a 2 2 0 0 1 2 2 v 10 a 2 2 0 0 1 -2 2 h -10 a 2 2 0 0 1 -2 -2 v -10 a 2 2 0 0 1 2 -2 z", "M 4 16 c -1.1 0 -2 -0.9 -2 -2 V 4 c 0 -1.1 0.9 -2 2 -2 h 10 c 1.1 0 2 0.9 2 2") }
    val QrCode: ImageVector by lazy { lucideIcon("qr-code", "M 4 3 h 3 a 1 1 0 0 1 1 1 v 3 a 1 1 0 0 1 -1 1 h -3 a 1 1 0 0 1 -1 -1 v -3 a 1 1 0 0 1 1 -1 z", "M 17 3 h 3 a 1 1 0 0 1 1 1 v 3 a 1 1 0 0 1 -1 1 h -3 a 1 1 0 0 1 -1 -1 v -3 a 1 1 0 0 1 1 -1 z", "M 4 16 h 3 a 1 1 0 0 1 1 1 v 3 a 1 1 0 0 1 -1 1 h -3 a 1 1 0 0 1 -1 -1 v -3 a 1 1 0 0 1 1 -1 z", "M 21 16 h -3 a 2 2 0 0 0 -2 2 v 3", "M 21 21 v 0.01", "M 12 7 v 3 a 2 2 0 0 1 -2 2 H 7", "M 3 12 h 0.01", "M 12 3 h 0.01", "M 12 16 v 0.01", "M 16 12 h 1", "M 21 12 v 0.01", "M 12 21 v -1") }
    val ShieldCheck: ImageVector by lazy { lucideIcon("shield-check", "M 20 13 c 0 5 -3.5 7.5 -7.66 8.95 a 1 1 0 0 1 -0.67 -0.01 C 7.5 20.5 4 18 4 13 V 6 a 1 1 0 0 1 1 -1 c 2 0 4.5 -1.2 6.24 -2.72 a 1.17 1.17 0 0 1 1.52 0 C 14.51 3.81 17 5 19 5 a 1 1 0 0 1 1 1 z", "m 9 12 l 2 2 l 4 -4") }
    val ShieldAlert: ImageVector by lazy { lucideIcon("shield-exclamation-point", "M 20 13 c 0 5 -3.5 7.5 -7.66 8.95 a 1 1 0 0 1 -0.67 -0.01 C 7.5 20.5 4 18 4 13 V 6 a 1 1 0 0 1 1 -1 c 2 0 4.5 -1.2 6.24 -2.72 a 1.17 1.17 0 0 1 1.52 0 C 14.51 3.81 17 5 19 5 a 1 1 0 0 1 1 1 z", "M 12 8 v 4", "M 12 16 h 0.01") }
    val Wifi: ImageVector by lazy { lucideIcon("wifi", "M 12 20 h 0.01", "M 2 8.82 a 15 15 0 0 1 20 0", "M 5 12.859 a 10 10 0 0 1 14 0", "M 8.5 16.429 a 5 5 0 0 1 7 0") }
    val LogOut: ImageVector by lazy { lucideIcon("log-out", "m 16 17 l 5 -5 l -5 -5", "M 21 12 H 9", "M 9 21 H 5 a 2 2 0 0 1 -2 -2 V 5 a 2 2 0 0 1 2 -2 h 4") }
    val Users: ImageVector by lazy { lucideIcon("users", "M 16 21 v -2 a 4 4 0 0 0 -4 -4 H 6 a 4 4 0 0 0 -4 4 v 2", "M 16 3.128 a 4 4 0 0 1 0 7.744", "M 22 21 v -2 a 4 4 0 0 0 -3 -3.87", "M 5 7 a 4 4 0 1 0 8 0 a 4 4 0 1 0 -8 0") }
    val SlidersHorizontal: ImageVector by lazy { lucideIcon("sliders-horizontal", "M 10 5 H 3", "M 12 19 H 3", "M 14 3 v 4", "M 16 17 v 4", "M 21 12 h -9", "M 21 19 h -5", "M 21 5 h -7", "M 8 10 v 4", "M 8 12 H 3") }
    val Zap: ImageVector by lazy { lucideIcon("zap", "M 15.914 4 a 1.5 1.5 0 0 0 -2.474 -1.561 l -9 9 A 1.5 1.5 0 0 0 5.5 14 h 4.002 a 0.5 0.5 0 0 1 0.471 0.666 L 8.086 20 a 1.5 1.5 0 0 0 2.475 1.56 l 9 -9 A 1.5 1.5 0 0 0 18.5 10 h -3.997 a 0.5 0.5 0 0 1 -0.472 -0.667 z") }
    val Check: ImageVector by lazy { lucideIcon("check", "M 20 6 L 9 17 l -5 -5") }
    val ChevronRight: ImageVector by lazy { lucideIcon("chevron-right", "m 9 18 l 6 -6 l -6 -6") }
    val Plus: ImageVector by lazy { lucideIcon("plus", "M 5 12 h 14", "M 12 5 v 14") }
    val ArrowLeft: ImageVector by lazy { lucideIcon("arrow-left", "m 12 19 l -7 -7 l 7 -7", "M 19 12 H 5") }
    val BatteryCharging: ImageVector by lazy { lucideIcon("battery-charging", "m 11 7 l -3 5 h 4 l -3 5", "M 14.856 6 H 16 a 2 2 0 0 1 2 2 v 8 a 2 2 0 0 1 -2 2 h -2.935", "M 22 14 v -4", "M 5.14 18 H 4 a 2 2 0 0 1 -2 -2 V 8 a 2 2 0 0 1 2 -2 h 2.936") }
    val Share2: ImageVector by lazy { lucideIcon("share-2", "M 15 5 a 3 3 0 1 0 6 0 a 3 3 0 1 0 -6 0", "M 3 12 a 3 3 0 1 0 6 0 a 3 3 0 1 0 -6 0", "M 15 19 a 3 3 0 1 0 6 0 a 3 3 0 1 0 -6 0", "M 8.59 13.51 L 15.42 17.49", "M 15.41 6.51 L 8.59 10.49") }
    val Clipboard: ImageVector by lazy { lucideIcon("clipboard", "M 9 2 h 6 a 1 1 0 0 1 1 1 v 2 a 1 1 0 0 1 -1 1 h -6 a 1 1 0 0 1 -1 -1 v -2 a 1 1 0 0 1 1 -1 z", "M 16 4 h 2 a 2 2 0 0 1 2 2 v 14 a 2 2 0 0 1 -2 2 H 6 a 2 2 0 0 1 -2 -2 V 6 a 2 2 0 0 1 2 -2 h 2") }
    val Smartphone: ImageVector by lazy { lucideIcon("smartphone", "M 8 2 h 8 a 2 2 0 0 1 2 2 v 16 a 2 2 0 0 1 -2 2 h -8 a 2 2 0 0 1 -2 -2 v -16 a 2 2 0 0 1 2 -2 z", "M 12 18 h 0.01") }
    val Speaker: ImageVector by lazy { lucideIcon("speaker", "M 6 2 h 12 a 2 2 0 0 1 2 2 v 16 a 2 2 0 0 1 -2 2 h -12 a 2 2 0 0 1 -2 -2 v -16 a 2 2 0 0 1 2 -2 z", "M 12 6 h 0.01", "M 8 14 a 4 4 0 1 0 8 0 a 4 4 0 1 0 -8 0", "M 12 14 h 0.01") }
    val Info: ImageVector by lazy { lucideIcon("info", "M 2 12 a 10 10 0 1 0 20 0 a 10 10 0 1 0 -20 0", "M 12 16 v -4", "M 12 8 h 0.01") }
    val LogoMark: ImageVector by lazy { lucideIcon("qoro-mark", "M 13 19 H 9 C 5.69 19 3 16.31 3 13 V 9 C 3 5.69 5.69 3 9 3 H 13 C 16.31 3 19 5.69 19 9 V 13", "M 14.8 14.8 L 20 20") }
}
