import SwiftUI
import UIKit

struct ConnectView: View {
    @ObservedObject var vm: QoroViewModel
    let onOpenSettings: () -> Void
    @State private var joinMode = false

    private var recommendedProfile: AudioProfile {
        vm.hardware?.recommendedProfile ?? vm.activeProfile
    }

    private var hardwareIcon: String {
        switch recommendedProfile {
        case .wiredUsb: return "headphones"
        case .btAirpodsHd, .btStereoGaming, .btClassicHfp: return "airpodspro"
        case .speakerSafeGame, .speakerOsAec: return "speaker.wave.2"
        }
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                // Editorial top header — clean wordmark, no boxed icon tile
                HStack(alignment: .center) {
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 7) {
                            Text("qoro")
                                .font(.title2.weight(.semibold))
                                .tracking(-0.4)
                                .foregroundColor(QoroColors.textPrimary)
                            Circle()
                                .fill(QoroColors.accentLavender)
                                .frame(width: 6, height: 6)
                        }

                        HStack(spacing: 6) {
                            Image(systemName: hardwareIcon)
                                .font(.caption)
                                .foregroundColor(QoroColors.routeTeal)
                            Text("\(vm.hardware?.deviceLabel ?? "Dahili ses") · \(recommendedProfile.title)")
                                .font(.footnote)
                                .foregroundColor(QoroColors.textSecondary)
                                .lineLimit(1)
                        }
                    }

                    Spacer()

                    Button {
                        QoroHaptics.trigger(.light)
                        onOpenSettings()
                    } label: {
                        Image(systemName: "gearshape")
                            .font(.body)
                            .foregroundColor(QoroColors.textSecondary)
                            .frame(width: 44, height: 44)
                            .contentShape(Circle())
                    }
                    .accessibilityLabel("Ses ayarları")
                }

                // Native iOS segmented picker (Impeccable ios.md platform controls)
                Picker("Bağlantı modu", selection: $joinMode) {
                    Text("Oda Kur").tag(false)
                    Text("Odaya Katıl").tag(true)
                }
                .pickerStyle(.segmented)

                // Single clean grouped inset form
                QoroGroup {
                    QoroFieldRow(
                        label: "Görünen ad",
                        text: $vm.displayName,
                        placeholder: "Oyuncu"
                    )
                    QoroDivider()

                    QoroFieldRow(
                        label: "Sunucu adresi",
                        text: $vm.serverAddr,
                        placeholder: "ses.ornek.com",
                        keyboard: .URL
                    )
                    QoroDivider()

                    QoroFieldRow(
                        label: "Erişim anahtarı",
                        text: $vm.serverSecret,
                        placeholder: "Sunucu gizli anahtarı",
                        isSecret: true
                    )

                    if joinMode {
                        QoroDivider()
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text("Oda kodu")
                                    .font(.caption.weight(.medium))
                                    .foregroundColor(QoroColors.textSecondary)
                                Spacer()
                                Button {
                                    QoroHaptics.trigger(.light)
                                    if let clip = UIPasteboard.general.string?.trimmingCharacters(in: .whitespacesAndNewlines),
                                       !clip.isEmpty {
                                        if clip.hasPrefix("qoro://join?"), let url = URL(string: clip) {
                                            vm.applyInviteUri(url)
                                        } else {
                                            vm.roomCodeInput = clip.uppercased()
                                        }
                                    } else {
                                        vm.lastError = "Panoda kopyalanmış metin yok"
                                    }
                                } label: {
                                    HStack(spacing: 4) {
                                        Image(systemName: "doc.on.clipboard")
                                            .font(.caption2)
                                        Text("Yapıştır")
                                            .font(.caption.weight(.medium))
                                    }
                                    .foregroundColor(QoroColors.accentLavender)
                                }
                            }

                            TextField(
                                "",
                                text: $vm.roomCodeInput,
                                prompt: Text("QORO-7X4K").foregroundColor(QoroColors.textMuted)
                            )
                            .font(.subheadline.weight(.medium).monospaced())
                            .foregroundColor(QoroColors.textPrimary)
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled()
                        }
                        .frame(maxWidth: .infinity, minHeight: 58, alignment: .leading)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                    }

                    QoroDivider()
                    QoroFieldRow(
                        label: "Oda PIN (isteğe bağlı)",
                        text: $vm.pinInput,
                        placeholder: "4-8 haneli şifre",
                        isSecret: true,
                        keyboard: .numberPad
                    )
                }

                if let err = vm.lastError {
                    QoroNotice(message: err, isError: true)
                }

                if vm.connectionState == .connecting {
                    QoroNotice(
                        message: vm.statusMessage.isEmpty ? "Sunucuya bağlanılıyor..." : vm.statusMessage,
                        isError: false
                    )

                    Button {
                        QoroHaptics.trigger(.light)
                        vm.cancelConnect()
                    } label: {
                        Text("Bağlantıyı İptal Et")
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(QoroColors.dangerRose)
                            .frame(maxWidth: .infinity, minHeight: 48)
                            .background(QoroColors.dangerRoseSoft)
                            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    }
                } else {
                    Button {
                        QoroHaptics.trigger(.medium)
                        if joinMode {
                            vm.joinRoom()
                        } else {
                            vm.createRoom()
                        }
                    } label: {
                        Label(
                            joinMode ? "Odaya Katıl" : "Oda Kur ve Bağlan",
                            systemImage: joinMode ? "person.2" : "plus"
                        )
                        .font(.subheadline.weight(.semibold))
                        .foregroundColor(QoroColors.canvas)
                        .frame(maxWidth: .infinity, minHeight: 52)
                        .background(QoroColors.accentLavender)
                        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    }
                }

                Text("ChaCha20-Poly1305 şifreli · Opus 48 kHz · UDP 443")
                    .font(.caption)
                    .foregroundColor(QoroColors.textMuted)
                    .frame(maxWidth: .infinity, alignment: .center)
                    .padding(.top, 4)
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 16)
        }
        .background(QoroColors.canvas)
        .onAppear {
            if !vm.roomCodeInput.isEmpty {
                joinMode = true
            }
        }
        .onChange(of: vm.roomCodeInput) { newValue in
            if !newValue.isEmpty {
                joinMode = true
            }
        }
    }
}
