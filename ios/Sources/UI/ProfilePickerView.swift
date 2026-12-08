import SwiftUI

struct ProfilePickerView: View {
    @ObservedObject var vm: QoroViewModel
    @Environment(\.dismiss) private var dismiss

    private var options: [AudioProfileOption] {
        vm.hardware?.options ?? AudioProfile.allCases.map {
            AudioProfileOption(
                profile: $0,
                supported: true,
                recommended: $0 == vm.activeProfile,
                detail: $0.summary
            )
        }
    }

    var body: some View {
        NavigationView {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Text(vm.hardware?.deviceLabel ?? "Donanım algılanıyor")
                        .font(.footnote)
                        .foregroundColor(QoroColors.textSecondary)
                        .padding(.leading, 4)

                    // Native grouped inset audio route picker (zero oval pills)
                    QoroGroup {
                        ForEach(Array(options.enumerated()), id: \.element.id) { index, opt in
                            let selected = opt.profile == vm.activeProfile

                            Button {
                                guard opt.supported else { return }
                                QoroHaptics.trigger(.light)
                                vm.switchProfile(opt.profile)
                                dismiss()
                            } label: {
                                HStack(spacing: 12) {
                                    ZStack {
                                        Circle()
                                            .fill(QoroColors.surfaceControl)
                                            .frame(width: 34, height: 34)
                                        Image(systemName: iconFor(opt.profile))
                                            .font(.footnote)
                                            .foregroundColor(iconTint(opt: opt, selected: selected))
                                    }

                                    VStack(alignment: .leading, spacing: 3) {
                                        HStack(spacing: 6) {
                                            Text(opt.profile.title)
                                                .font(.subheadline.weight(.medium))
                                                .foregroundColor(
                                                    opt.supported ? QoroColors.textPrimary : QoroColors.textMuted
                                                )
                                                .lineLimit(1)
                                            if opt.recommended {
                                                Text("· Önerilen")
                                                    .font(.caption.weight(.medium))
                                                    .foregroundColor(QoroColors.accentLavender)
                                            }
                                        }
                                        Text(opt.detail)
                                            .font(.footnote)
                                            .foregroundColor(
                                                opt.profile.hasMonoWarning && opt.supported
                                                    ? QoroColors.warnPeach
                                                    : QoroColors.textSecondary
                                            )
                                            .multilineTextAlignment(.leading)
                                    }

                                    Spacer(minLength: 8)

                                    if selected {
                                        Image(systemName: "checkmark")
                                            .font(.subheadline.weight(.semibold))
                                            .foregroundColor(QoroColors.accentLavender)
                                    }
                                }
                                .padding(.horizontal, 16)
                                .padding(.vertical, 14)
                                .background(selected ? QoroColors.accentLavenderSoft : Color.clear)
                            }
                            .buttonStyle(.plain)
                            .disabled(!opt.supported)

                            if index < options.count - 1 {
                                QoroDivider(indent: 62)
                            }
                        }
                    }

                    if vm.activeProfile.hasMonoWarning {
                        QoroNotice(
                            message: "Bu profil oyun sesini 16 kHz mono yapabilir. Stereo ses için AirPods HD veya BT Stereo Oyun Modu önerilir.",
                            isError: false
                        )
                    }
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 14)
            }
            .background(QoroColors.canvas.ignoresSafeArea())
            .navigationTitle("Ses yönlendirme")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Kapat") { dismiss() }
                        .foregroundColor(QoroColors.textSecondary)
                }
            }
        }
    }

    private func iconFor(_ profile: AudioProfile) -> String {
        switch profile {
        case .wiredUsb: return "headphones"
        case .btAirpodsHd, .btStereoGaming, .btClassicHfp: return "airpodspro"
        case .speakerSafeGame, .speakerOsAec: return "speaker.wave.2"
        }
    }

    private func iconTint(opt: AudioProfileOption, selected: Bool) -> Color {
        if !opt.supported { return QoroColors.textMuted }
        if selected { return QoroColors.accentLavender }
        if opt.profile.hasMonoWarning { return QoroColors.warnPeach }
        return QoroColors.routeTeal
    }
}
