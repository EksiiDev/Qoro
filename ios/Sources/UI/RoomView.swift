import SwiftUI
import UIKit

struct RoomView: View {
    @ObservedObject var vm: QoroViewModel
    let onOpenSettings: () -> Void

    @State private var showProfiles = false
    @State private var showQr = false
    @State private var copiedCode = false
    @State private var localVolumes: [UInt16: Double] = [:]
    @State private var localMutes: [UInt16: Bool] = [:]

    private var roomCode: String {
        vm.roomSnapshot?.roomCode ?? "Bağlanıyor..."
    }

    private var peers: [PeerInfo] {
        vm.roomSnapshot?.peers ?? []
    }

    private var telemetryDotColor: Color {
        if vm.connectionState == .reconnecting { return QoroColors.warnPeach }
        switch vm.transportMode {
        case .udp: return QoroColors.voiceSage
        case .tcpFallback: return QoroColors.warnPeach
        default: return QoroColors.accentLavender
        }
    }

    private var telemetryLine: String {
        if vm.connectionState == .reconnecting {
            return "Yeniden bağlanıyor..."
        }
        switch vm.transportMode {
        case .udp:
            let kbps = Int(vm.stats.txKbps + vm.stats.rxKbps)
            return "\(vm.stats.rttMs) ms · UDP 443 · \(kbps) kbps"
        case .tcpFallback:
            return "\(vm.stats.rttMs) ms · TCP yedek mod"
        default:
            return vm.statusMessage
        }
    }

    private var routeIcon: String {
        switch vm.activeProfile {
        case .wiredUsb: return "headphones"
        case .btAirpodsHd, .btStereoGaming, .btClassicHfp: return "airpodspro"
        case .speakerSafeGame, .speakerOsAec: return "speaker.wave.2"
        }
    }

    private var routeTint: Color {
        vm.activeProfile.hasMonoWarning ? QoroColors.warnPeach : QoroColors.routeTeal
    }

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    // Header + inline quiet telemetry (zero telemetry card / pill)
                    HStack(alignment: .center) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(roomCode)
                                .font(.title3.weight(.semibold).monospaced())
                                .tracking(1.0)
                                .foregroundColor(QoroColors.textPrimary)
                                .lineLimit(1)

                            HStack(spacing: 7) {
                                Circle()
                                    .fill(telemetryDotColor)
                                    .frame(width: 7, height: 7)
                                Text(telemetryLine)
                                    .font(.caption.monospacedDigit())
                                    .foregroundColor(QoroColors.textSecondary)
                                    .lineLimit(1)
                            }
                        }

                        Spacer()

                        HStack(spacing: 2) {
                            Button {
                                QoroHaptics.trigger(.light)
                                UIPasteboard.general.string = vm.currentInviteUri() ?? roomCode
                                copiedCode = true
                            } label: {
                                Image(systemName: copiedCode ? "checkmark" : "doc.on.doc")
                                    .font(.subheadline)
                                    .foregroundColor(copiedCode ? QoroColors.voiceSage : QoroColors.textSecondary)
                                    .frame(width: 44, height: 44)
                            }
                            .accessibilityLabel("Davet linkini kopyala")

                            Button {
                                QoroHaptics.trigger(.light)
                                showQr = true
                            } label: {
                                Image(systemName: "qrcode")
                                    .font(.subheadline)
                                    .foregroundColor(QoroColors.textSecondary)
                                    .frame(width: 44, height: 44)
                            }
                            .accessibilityLabel("QR davet kodu")

                            Button {
                                QoroHaptics.trigger(.light)
                                onOpenSettings()
                            } label: {
                                Image(systemName: "gearshape")
                                    .font(.subheadline)
                                    .foregroundColor(QoroColors.textSecondary)
                                    .frame(width: 44, height: 44)
                            }
                            .accessibilityLabel("Ses ayarları")
                        }
                    }
                    .padding(.top, 8)

                    // Flat 1-row audio route switcher (zero STEREO / MONO pill badge)
                    Button {
                        QoroHaptics.trigger(.light)
                        showProfiles = true
                    } label: {
                        QoroGroup {
                            HStack(spacing: 12) {
                                ZStack {
                                    Circle()
                                        .fill(
                                            vm.activeProfile.hasMonoWarning
                                                ? QoroColors.warnPeachSoft
                                                : QoroColors.surfaceControl
                                        )
                                        .frame(width: 36, height: 36)
                                    Image(systemName: routeIcon)
                                        .font(.subheadline)
                                        .foregroundColor(routeTint)
                                }

                                VStack(alignment: .leading, spacing: 2) {
                                    Text(vm.activeProfile.title)
                                        .font(.subheadline.weight(.medium))
                                        .foregroundColor(QoroColors.textPrimary)
                                        .lineLimit(1)
                                    Text(
                                        vm.activeProfile.hasMonoWarning
                                            ? "16 kHz mono — oyun sesi etkilenebilir"
                                            : "Stereo oyun sesi korunuyor"
                                    )
                                    .font(.footnote)
                                    .foregroundColor(
                                        vm.activeProfile.hasMonoWarning
                                            ? QoroColors.warnPeach
                                            : QoroColors.textSecondary
                                    )
                                    .lineLimit(1)
                                }

                                Spacer()

                                Image(systemName: "chevron.right")
                                    .font(.caption.weight(.semibold))
                                    .foregroundColor(QoroColors.textMuted)
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 13)
                        }
                    }
                    .buttonStyle(.plain)

                    if let err = vm.lastError {
                        QoroNotice(message: err, isError: true)
                    }

                    QoroSectionHeader(title: "Katılımcılar · \(peers.count)")

                    if peers.isEmpty {
                        QoroGroup {
                            Text("Arkadaşın davet koduyla katıldığında burada görünecek.")
                                .font(.footnote)
                                .foregroundColor(QoroColors.textSecondary)
                                .padding(.horizontal, 16)
                                .padding(.vertical, 18)
                        }
                    } else {
                        QoroGroup {
                            ForEach(Array(peers.enumerated()), id: \.element.peerId) { index, peer in
                                let isSelf = vm.roomSnapshot?.selfPeerId == peer.peerId
                                let localMuted = localMutes[peer.peerId] ?? peer.localMuted
                                let speaking = isSelf ? (vm.speaking && !vm.selfMuted) : (peer.speaking && !peer.mutedBySelf)
                                let effectiveMuted = isSelf ? vm.selfMuted : (localMuted || peer.mutedBySelf)
                                let vol = localVolumes[peer.peerId] ?? Double(peer.volumePercent)

                                peerRow(
                                    peer: peer,
                                    isSelf: isSelf,
                                    speaking: speaking,
                                    muted: effectiveMuted,
                                    localMuted: localMuted,
                                    volume: vol
                                )

                                if index < peers.count - 1 {
                                    QoroDivider(indent: 72)
                                }
                            }
                        }
                    }
                }
                .padding(.horizontal, 20)
                .padding(.bottom, 16)
            }

            // Minimalist bottom ergonomic control dock
            Rectangle()
                .fill(QoroColors.divider)
                .frame(height: 0.5)

            VStack(spacing: 12) {
                VadMeterBar(
                    rmsDb: vm.rmsDb,
                    thresholdDb: vm.settings.vadThresholdDb,
                    speaking: vm.speaking,
                    muted: vm.selfMuted,
                    showReadout: false,
                    barHeight: 3
                )

                HStack(spacing: 12) {
                    // Quick audio route circular action (52pt)
                    Button {
                        QoroHaptics.trigger(.light)
                        showProfiles = true
                    } label: {
                        Image(systemName: routeIcon)
                            .font(.body)
                            .foregroundColor(routeTint)
                            .frame(width: 52, height: 52)
                            .background(QoroColors.surfaceGroup)
                            .clipShape(Circle())
                    }
                    .accessibilityLabel("Ses profilini değiştir")

                    // Primary Mic / Hold-to-Talk capsule button
                    if vm.settings.talkMode == .pushToTalk {
                        let active = vm.pttPressed
                        HStack(spacing: 8) {
                            Image(systemName: "mic.fill")
                                .font(.subheadline)
                                .foregroundColor(active ? QoroColors.canvas : QoroColors.accentLavender)
                            Text(active ? "Konuşuyorsun" : "Basılı tut ve konuş")
                                .font(.subheadline.weight(.semibold))
                                .foregroundColor(active ? QoroColors.canvas : QoroColors.textPrimary)
                        }
                        .frame(maxWidth: .infinity, minHeight: 52)
                        .background(active ? QoroColors.voiceSage : QoroColors.surfaceActive)
                        .clipShape(Capsule())
                        .gesture(
                            DragGesture(minimumDistance: 0)
                                .onChanged { _ in
                                    if !vm.pttPressed {
                                        QoroHaptics.trigger(.medium)
                                        vm.setPttActive(true)
                                    }
                                }
                                .onEnded { _ in
                                    vm.setPttActive(false)
                                }
                        )
                    } else {
                        let muted = vm.selfMuted
                        Button {
                            QoroHaptics.trigger(.light)
                            vm.toggleSelfMute()
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: muted ? "mic.slash.fill" : "mic.fill")
                                    .font(.subheadline)
                                    .foregroundColor(muted ? QoroColors.dangerRose : QoroColors.voiceSage)
                                Text(muted ? "Mikrofon kapalı" : "Mikrofon açık")
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundColor(muted ? QoroColors.dangerRose : QoroColors.textPrimary)
                            }
                            .frame(maxWidth: .infinity, minHeight: 52)
                            .background(muted ? QoroColors.dangerRoseSoft : QoroColors.surfaceActive)
                            .clipShape(Capsule())
                        }
                    }

                    // Soft rose Leave circular button (52pt)
                    Button {
                        QoroHaptics.trigger(.medium)
                        vm.leaveRoom()
                    } label: {
                        Image(systemName: "phone.down.fill")
                            .font(.body)
                            .foregroundColor(QoroColors.dangerRose)
                            .frame(width: 52, height: 52)
                            .background(QoroColors.dangerRoseSoft)
                            .clipShape(Circle())
                    }
                    .accessibilityLabel("Odadan ayrıl")
                }
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 12)
            .background(QoroColors.canvas)
        }
        .background(QoroColors.canvas)
        .sheet(isPresented: $showProfiles) {
            ProfilePickerView(vm: vm)
        }
        .sheet(isPresented: $showQr) {
            QrInviteSheet(
                roomCode: roomCode,
                inviteUri: vm.currentInviteUri() ?? roomCode
            )
        }
    }

    @ViewBuilder
    private func peerRow(
        peer: PeerInfo,
        isSelf: Bool,
        speaking: Bool,
        muted: Bool,
        localMuted: Bool,
        volume: Double
    ) -> some View {
        let statusText: String = {
            if muted { return "Sessiz" }
            if speaking { return "Konuşuyor" }
            if !isSelf { return "%\(Int(volume))" }
            return "Hazır"
        }()

        let statusColor: Color = {
            if muted { return QoroColors.dangerRose }
            if speaking { return QoroColors.voiceSage }
            return QoroColors.textMuted
        }()

        VStack(spacing: 6) {
            HStack(spacing: 12) {
                QoroAvatar(
                    name: peer.displayName,
                    seed: Int(peer.peerId),
                    speaking: speaking,
                    muted: muted
                )

                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 5) {
                        Text(peer.displayName)
                            .font(.subheadline.weight(.medium))
                            .foregroundColor(QoroColors.textPrimary)
                            .lineLimit(1)
                        if isSelf {
                            Text("sen")
                                .font(.footnote)
                                .foregroundColor(QoroColors.textMuted)
                        }
                    }
                    Text(statusText)
                        .font(.caption.monospacedDigit())
                        .foregroundColor(statusColor)
                }

                Spacer()

                SpeakingWaveGlyph(active: speaking && !muted)

                if !isSelf {
                    Button {
                        QoroHaptics.trigger(.light)
                        let next = !localMuted
                        localMutes[peer.peerId] = next
                        vm.setPeerMuted(peerId: peer.peerId, muted: next)
                    } label: {
                        Image(systemName: localMuted ? "speaker.slash.fill" : "speaker.wave.2.fill")
                            .font(.subheadline)
                            .foregroundColor(localMuted ? QoroColors.dangerRose : QoroColors.textSecondary)
                            .frame(width: 44, height: 44)
                    }
                    .accessibilityLabel(localMuted ? "Sesi aç" : "Sesi kapat")
                }
            }

            if !isSelf {
                Slider(
                    value: Binding(
                        get: { localVolumes[peer.peerId] ?? Double(peer.volumePercent) },
                        set: { newVal in
                            localVolumes[peer.peerId] = newVal
                            vm.setPeerVolume(peerId: peer.peerId, percent: UInt32(newVal))
                        }
                    ),
                    in: 0...200,
                    step: 5
                )
                .tint(QoroColors.accentLavender)
                .padding(.leading, 52)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }
}
