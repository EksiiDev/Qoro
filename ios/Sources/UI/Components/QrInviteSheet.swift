import CoreImage
import CoreImage.CIFilterBuiltins
import SwiftUI
import UIKit

struct QrInviteSheet: View {
    let roomCode: String
    let inviteUri: String
    @Environment(\.dismiss) private var dismiss
    @State private var copied = false

    private static let context = CIContext()

    var body: some View {
        NavigationView {
            ZStack {
                QoroColors.canvas.ignoresSafeArea()

                VStack(spacing: 18) {
                    Text(roomCode)
                        .font(.title3.weight(.semibold).monospaced())
                        .tracking(1.2)
                        .foregroundColor(QoroColors.textPrimary)

                    if let qrImage = generateQrImage(from: inviteUri) {
                        Image(uiImage: qrImage)
                            .interpolation(.none)
                            .resizable()
                            .scaledToFit()
                            .frame(width: 196, height: 196)
                            .padding(14)
                            .background(Color(hex: 0xF4F4F9))
                            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }

                    Text("Arkadaşın bu kodu okutarak sunucu adresi, anahtar ve oda kodunu tek adımda alabilir.")
                        .font(.footnote)
                        .foregroundColor(QoroColors.textSecondary)
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 24)

                    HStack(spacing: 10) {
                        Button {
                            QoroHaptics.trigger(.light)
                            UIPasteboard.general.string = inviteUri
                            copied = true
                        } label: {
                            Label(copied ? "Kopyalandı" : "Kopyala", systemImage: copied ? "checkmark" : "doc.on.doc")
                                .font(.subheadline.weight(.semibold))
                                .foregroundColor(QoroColors.canvas)
                                .frame(maxWidth: .infinity, minHeight: 48)
                                .background(QoroColors.accentLavender)
                                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }

                        ShareLink(item: inviteUri) {
                            Label("Paylaş", systemImage: "square.and.arrow.up")
                                .font(.subheadline.weight(.medium))
                                .foregroundColor(QoroColors.textPrimary)
                                .frame(maxWidth: .infinity, minHeight: 48)
                                .background(QoroColors.surfaceControl)
                                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                    }
                    .padding(.horizontal, 20)

                    Spacer()
                }
                .padding(.top, 22)
            }
            .navigationTitle("Oda daveti")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Kapat") { dismiss() }
                        .foregroundColor(QoroColors.textSecondary)
                }
            }
        }
    }

    private func generateQrImage(from string: String) -> UIImage? {
        guard !string.isEmpty else { return nil }
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(string.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let scaled = output.transformed(by: CGAffineTransform(scaleX: 8, y: 8))
        guard let cgImage = Self.context.createCGImage(scaled, from: scaled.extent) else { return nil }
        return UIImage(cgImage: cgImage)
    }
}
