package com.qoro.voice.ui.components

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.qoro.voice.ui.theme.QoroColors
import com.qoro.voice.ui.theme.QoroIcons
import com.qoro.voice.ui.theme.QoroText

@Composable
fun QrInviteDialog(
    roomCode: String,
    inviteUri: String,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    var copied by remember { mutableStateOf(false) }
    val qrBitmap = remember(inviteUri) { generateQrBitmap(inviteUri, 384) }

    Dialog(onDismissRequest = onDismiss) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            color = QoroColors.SurfaceGroup,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 22.dp, vertical = 22.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text("Oda daveti", style = QoroText.Caption)
                Text(roomCode, style = QoroText.RoomCode)

                if (qrBitmap != null) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(16.dp))
                            .background(Color(0xFFF4F4F9))
                            .padding(14.dp),
                    ) {
                        Image(
                            bitmap = qrBitmap,
                            contentDescription = "Qoro oda davet QR kodu",
                            filterQuality = FilterQuality.None,
                            modifier = Modifier.size(192.dp),
                        )
                    }
                }

                Text(
                    text = "Arkadaşın bu kodu okutarak sunucu adresi, anahtar ve oda kodunu tek adımda alabilir.",
                    style = QoroText.Caption,
                    textAlign = TextAlign.Center,
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    QoroPrimaryButton(
                        text = if (copied) "Kopyalandı" else "Kopyala",
                        icon = if (copied) QoroIcons.Check else QoroIcons.Copy,
                        modifier = Modifier.weight(1f),
                        onClick = {
                            runCatching {
                                val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                                cm?.setPrimaryClip(ClipData.newPlainText("Qoro Davet", inviteUri))
                                copied = true
                            }
                        },
                    )
                    QoroTonalButton(
                        text = "Paylaş",
                        icon = QoroIcons.Share2,
                        modifier = Modifier.weight(1f),
                        onClick = {
                            runCatching {
                                val share = Intent(Intent.ACTION_SEND).apply {
                                    type = "text/plain"
                                    putExtra(Intent.EXTRA_TEXT, inviteUri)
                                }
                                context.startActivity(Intent.createChooser(share, "Qoro Daveti Paylaş"))
                            }
                        },
                    )
                }

                TextButton(onClick = onDismiss) {
                    Text("Kapat", color = QoroColors.TextSecondary)
                }
            }
        }
    }
}

private fun generateQrBitmap(content: String, sizePx: Int): ImageBitmap? {
    return try {
        val hints = mapOf(EncodeHintType.MARGIN to 1)
        val matrix = QRCodeWriter().encode(content, BarcodeFormat.QR_CODE, sizePx, sizePx, hints)
        val bmp = android.graphics.Bitmap.createBitmap(sizePx, sizePx, android.graphics.Bitmap.Config.ARGB_8888)
        for (x in 0 until sizePx) {
            for (y in 0 until sizePx) {
                bmp.setPixel(x, y, if (matrix.get(x, y)) 0xFF11111B.toInt() else 0xFFF4F4F9.toInt())
            }
        }
        bmp.asImageBitmap()
    } catch (_: Throwable) {
        null
    }
}
