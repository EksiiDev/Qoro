import SwiftUI

struct AudioSettingsView: View {
    @ObservedObject var vm: QoroViewModel
    let onBack: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                // Header with native back button
                HStack(spacing: 8) {
                    Button {
                        QoroHaptics.trigger(.light)
                        onBack()
                    } label: {
                        Image(systemName: "chevron.left")
                            .font(.body.weight(.semibold))
                            .foregroundColor(QoroColors.textSecondary)
                            .frame(width: 44, height: 44)
                    }
                    .accessibilityLabel("Geri")

                    Text("Ses ve sistem")
                        .font(.title3.weight(.semibold))
                        .foregroundColor(QoroColors.textPrimary)

                    Spacer()
                }

                // Group 1: Talk Mode & Microphone
                QoroSectionHeader(title: "Konuşma ve mikrofon")
                QoroGroup {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Konuşma yöntemi")
                            .font(.subheadline.weight(.medium))
                            .foregroundColor(QoroColors.textPrimary)

                        Picker(
                            "Konuşma yöntemi",
                            selection: Binding(
                                get: { vm.settings.talkMode },
                                set: { next in
                                    var updated = vm.settings
                                    updated.talkMode = next
                                    vm.updateAudioSettings(updated)
                                }
                            )
                        ) {
                            Text("Sesle algıla").tag(TalkMode.voiceActivity)
                            Text("Bas-konuş").tag(TalkMode.pushToTalk)
                        }
                        .pickerStyle(.segmented)
                    }
                    .padding(16)

                    if vm.settings.talkMode == .voiceActivity {
                        QoroDivider()
                        VStack(alignment: .leading, spacing: 10) {
                            VadMeterBar(
                                rmsDb: vm.rmsDb,
                                thresholdDb: vm.settings.vadThresholdDb,
                                speaking: vm.speaking,
                                muted: vm.selfMuted,
                                showReadout: true,
                                barHeight: 5
                            )

                            Slider(
                                value: Binding(
                                    get: { Double(vm.settings.vadThresholdDb) },
                                    set: { val in
                                        var updated = vm.settings
                                        updated.vadThresholdDb = Float(val)
                                        vm.updateAudioSettings(updated)
                                    }
                                ),
                                in: -70...0,
                                step: 1
                            )
                            .tint(QoroColors.accentLavender)
                        }
                        .padding(16)
                    }

                    QoroDivider()
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Paket süresi")
                            .font(.subheadline.weight(.medium))
                            .foregroundColor(QoroColors.textPrimary)

                        Picker(
                            "Paket süresi",
                            selection: Binding(
                                get: { vm.settings.frameDuration },
                                set: { next in
                                    var updated = vm.settings
                                    updated.frameDuration = next
                                    vm.updateAudioSettings(updated)
                                }
                            )
                        ) {
                            Text("20 ms").tag(FrameDuration.ms20)
                            Text("40 ms").tag(FrameDuration.ms40)
                        }
                        .pickerStyle(.segmented)

                        Text("20 ms en düşük gecikmeyi, 40 ms daha düşük pil tüketimini hedefler.")
                            .font(.footnote)
                            .foregroundColor(QoroColors.textSecondary)
                    }
                    .padding(16)
                }

                // Group 2: Audio Processing
                QoroSectionHeader(title: "Ses işleme")
                QoroGroup {
                    settingsToggle(
                        title: "Gürültü bastırma (RNNoise)",
                        subtitle: "Sessizlikte otomatik uyur, pil harcamaz",
                        isOn: Binding(
                            get: { vm.settings.noiseSuppressionEnabled },
                            set: { val in
                                var updated = vm.settings
                                updated.noiseSuppressionEnabled = val
                                vm.updateAudioSettings(updated)
                            }
                        )
                    )
                    QoroDivider()
                    settingsToggle(
                        title: "Sesli durum ipuçları",
                        subtitle: "Katılma, ayrılma ve bas-konuş tık sesi",
                        isOn: Binding(
                            get: { vm.settings.audioCuesEnabled },
                            set: { val in
                                var updated = vm.settings
                                updated.audioCuesEnabled = val
                                vm.updateAudioSettings(updated)
                            }
                        )
                    )
                    QoroDivider()
                    settingsToggle(
                        title: "Yazılımsal yankı engelleme",
                        subtitle: "Hoparlör profilinde oyun sesini bozmadan yankıyı azaltır",
                        isOn: Binding(
                            get: { vm.settings.softwareAecEnabled },
                            set: { val in
                                var updated = vm.settings
                                updated.softwareAecEnabled = val
                                vm.updateAudioSettings(updated)
                            }
                        )
                    )
                }
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 12)
        }
        .background(QoroColors.canvas)
    }

    @ViewBuilder
    private func settingsToggle(title: String, subtitle: String, isOn: Binding<Bool>) -> some View {
        Toggle(isOn: isOn) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.subheadline.weight(.medium))
                    .foregroundColor(QoroColors.textPrimary)
                Text(subtitle)
                    .font(.footnote)
                    .foregroundColor(QoroColors.textSecondary)
            }
        }
        .tint(QoroColors.accentLavender)
        .padding(.horizontal, 16)
        .padding(.vertical, 13)
    }
}
