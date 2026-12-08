import AVFoundation
import Foundation
import SwiftUI

@MainActor
final class QoroViewModel: ObservableObject {
    @Published var serverAddr: String = ""
    @Published var serverSecret: String = ""
    @Published var displayName: String = "Oyuncu"
    @Published var roomCodeInput: String = ""
    @Published var pinInput: String = ""

    @Published var connectionState: ConnectionState = .disconnected
    @Published var statusMessage: String = "Hazır"
    @Published var transportMode: TransportMode = .disconnected
    @Published var roomSnapshot: RoomSnapshot?
    @Published var stats = EngineStats(rttMs: 0, jitterMs: 0, txKbps: 0, rxKbps: 0, transport: .disconnected)
    @Published var rmsDb: Float = -96
    @Published var speaking: Bool = false
    @Published var selfMuted: Bool = false
    @Published var pttPressed: Bool = false

    @Published var settings: AudioSettings = defaultAudioSettings()
    @Published var activeProfile: AudioProfile = .speakerSafeGame
    @Published var hardware: HardwareInspection?
    @Published var lastError: String?

    private var engine: QoroEngine?
    private let advisor = AudioProfileAdvisor()
    private let audioController = CoreAudioController()
    private var audioStarted: Bool = false
    private var lastAppliedDeviceKey: String?
    private var activeServerHost: String = ""
    private var activeServerSecret: String = ""
    private var activePin: String?

    init() {
        self.serverAddr = UserDefaults.standard.string(forKey: "qoro.host") ?? ""
        let keychainSecret = QoroKeychain.loadSecret()
        if keychainSecret.isEmpty,
           let legacySecret = UserDefaults.standard.string(forKey: "qoro.secret"),
           !legacySecret.isEmpty {
            QoroKeychain.saveSecret(legacySecret)
            UserDefaults.standard.removeObject(forKey: "qoro.secret")
            self.serverSecret = legacySecret
        } else {
            UserDefaults.standard.removeObject(forKey: "qoro.secret")
            self.serverSecret = keychainSecret
        }
        self.displayName = UserDefaults.standard.string(forKey: "qoro.name") ?? "Oyuncu"
        self.hardware = advisor.inspectHardware()

        audioController.onRouteChanged = { [weak self] in
            Task { @MainActor [weak self] in
                self?.handleHardwareRouteChanged()
            }
        }
    }

    func refreshHardware() {
        hardware = advisor.inspectHardware()
    }

    func applyInviteUri(_ url: URL) {
        do {
            let info = try parseInviteUri(uri: url.absoluteString)
            serverAddr = info.host
            serverSecret = info.secret
            roomCodeInput = info.room
            pinInput = info.pin ?? ""
            lastError = nil
        } catch {
            lastError = "Davet linki geçersiz: \(error.localizedDescription)"
        }
    }

    func currentInviteUri() -> String? {
        guard let code = roomSnapshot?.roomCode, !code.isEmpty, !activeServerHost.isEmpty else {
            return nil
        }
        return buildInviteUri(
            host: activeServerHost,
            secret: activeServerSecret,
            room: code,
            pin: activePin
        )
    }

    func createRoom() {
        connect(create: true)
    }

    func joinRoom() {
        connect(create: false)
    }

    private func connect(create: Bool) {
        let host = serverAddr.trimmingCharacters(in: .whitespacesAndNewlines)
        let secret = serverSecret.trimmingCharacters(in: .whitespacesAndNewlines)
        let name = displayName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            ? "Oyuncu"
            : displayName.trimmingCharacters(in: .whitespacesAndNewlines)
        let pin = pinInput.trimmingCharacters(in: .whitespacesAndNewlines)
        let optPin: String? = pin.isEmpty ? nil : pin
        let code = roomCodeInput.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()

        guard !host.isEmpty, !secret.isEmpty else {
            lastError = "Sunucu adresi ve erişim anahtarı gerekli"
            return
        }
        if !create && code.isEmpty {
            lastError = "Katılmak için oda kodu girin"
            return
        }

        UserDefaults.standard.set(host, forKey: "qoro.host")
        UserDefaults.standard.set(name, forKey: "qoro.name")
        QoroKeychain.saveSecret(secret)

        AVAudioSession.sharedInstance().requestRecordPermission { [weak self] granted in
            DispatchQueue.main.async {
                guard let self else { return }
                guard granted else {
                    self.lastError = "Mikrofon izni verilmedi. Ayarlardan Qoro için mikrofon iznini açın."
                    return
                }
                self.startEngineAndConnect(
                    host: host,
                    secret: secret,
                    name: name,
                    code: code,
                    pin: optPin,
                    create: create
                )
            }
        }
    }

    private func startEngineAndConnect(
        host: String,
        secret: String,
        name: String,
        code: String,
        pin: String?,
        create: Bool
    ) {
        do {
            let inspection = advisor.inspectHardware()
            let chosenProfile = advisor.resolveInitialProfile(inspection: inspection)
            let synced = applyProfileFlags(settings, profile: chosenProfile)

            let eng = try ensureEngine(settings: synced)
            activeServerHost = host
            activeServerSecret = secret
            activePin = pin
            hardware = inspection
            activeProfile = chosenProfile
            settings = synced
            connectionState = .connecting
            statusMessage = "Sunucuya bağlanılıyor..."
            lastError = nil

            eng.updateSettings(settings: synced)

            if create {
                try eng.createRoom(
                    serverAddr: host,
                    serverSecret: secret,
                    displayName: name,
                    pin: pin,
                    maxPeers: 8
                )
            } else {
                try eng.joinRoom(
                    serverAddr: host,
                    serverSecret: secret,
                    roomCode: code,
                    pin: pin,
                    displayName: name
                )
            }
        } catch {
            stopAudioCleanly()
            connectionState = .disconnected
            transportMode = .disconnected
            roomSnapshot = nil
            lastError = error.localizedDescription
        }
    }

    func cancelConnect() {
        leaveRoom(status: "Bağlantı iptal edildi")
    }

    func leaveRoom(status: String = "Odadan çıkıldı") {
        engine?.leaveRoom()
        stopAudioCleanly()
        connectionState = .disconnected
        transportMode = .disconnected
        statusMessage = status
        roomSnapshot = nil
        selfMuted = false
        pttPressed = false
        speaking = false
    }

    fileprivate func handleConnectionStateChanged(_ state: ConnectionState, message: String) {
        connectionState = state
        statusMessage = message
        switch state {
        case .connected:
            startAudioIfNeeded()
        case .disconnected:
            stopAudioCleanly()
            roomSnapshot = nil
        case .connecting, .reconnecting:
            break
        }
    }

    private func startAudioIfNeeded() {
        guard !audioStarted, let eng = engine else { return }
        let inspection = hardware ?? advisor.inspectHardware()
        do {
            try audioController.start(engineHandle: eng.audioHandle(), profile: activeProfile)
            audioStarted = true
            lastAppliedDeviceKey = inspection.deviceKey
        } catch {
            lastError = "Ses akışı başlatılamadı: \(error.localizedDescription)"
        }
    }

    private func stopAudioCleanly() {
        audioStarted = false
        lastAppliedDeviceKey = nil
        audioController.stop()
    }

    func switchProfile(_ profile: AudioProfile) {
        let inspection = advisor.inspectHardware()
        let synced = applyProfileFlags(settings, profile: profile)
        hardware = inspection
        activeProfile = profile
        settings = synced
        advisor.savePreference(deviceKey: inspection.deviceKey, profile: profile)

        if let eng = engine {
            eng.updateSettings(settings: synced)
            if audioStarted {
                do {
                    try audioController.start(engineHandle: eng.audioHandle(), profile: profile)
                    lastAppliedDeviceKey = inspection.deviceKey
                } catch {
                    lastError = "Ses profili uygulanamadı: \(error.localizedDescription)"
                }
            }
        }
    }

    func updateAudioSettings(_ updated: AudioSettings) {
        settings = updated
        engine?.updateSettings(settings: updated)
    }

    func toggleSelfMute() {
        selfMuted.toggle()
        engine?.setSelfMuted(muted: selfMuted)
    }

    func setPttActive(_ active: Bool) {
        if pttPressed != active {
            pttPressed = active
            engine?.setPttActive(active: active)
        }
    }

    func setPeerVolume(peerId: UInt16, percent: UInt32) {
        engine?.setPeerVolume(peerId: peerId, volumePercent: percent)
    }

    func setPeerMuted(peerId: UInt16, muted: Bool) {
        engine?.setPeerMuted(peerId: peerId, muted: muted)
    }

    func setUiVisible(_ visible: Bool) {
        engine?.setUiVisible(visible: visible)
    }

    private func handleHardwareRouteChanged() {
        let inspection = advisor.inspectHardware()
        hardware = inspection
        guard audioStarted, let eng = engine else { return }
        guard inspection.deviceKey != lastAppliedDeviceKey else { return }
        let preferred = advisor.resolveInitialProfile(inspection: inspection)
        let synced = applyProfileFlags(settings, profile: preferred)
        activeProfile = preferred
        settings = synced
        eng.updateSettings(settings: synced)
        do {
            try audioController.start(engineHandle: eng.audioHandle(), profile: preferred)
            lastAppliedDeviceKey = inspection.deviceKey
        } catch {
            lastError = "Ses rotası güncellenemedi: \(error.localizedDescription)"
        }
    }

    private func applyProfileFlags(_ base: AudioSettings, profile: AudioProfile) -> AudioSettings {
        var copy = base
        copy.softwareAecEnabled = (profile == .speakerSafeGame)
        copy.micEnhancerEnabled = (profile == .btStereoGaming)
        return copy
    }

    private func ensureEngine(settings: AudioSettings) throws -> QoroEngine {
        if let eng = engine { return eng }
        let eng = try QoroEngine(settings: settings)
        let proxy = EngineCallbackProxy(viewModel: self)
        eng.setEventCallback(cb: proxy)
        self.engine = eng
        return eng
    }
}

private final class EngineCallbackProxy: EngineEventCallback, @unchecked Sendable {
    private weak var viewModel: QoroViewModel?

    init(viewModel: QoroViewModel) {
        self.viewModel = viewModel
    }

    func onConnectionState(state: ConnectionState, message: String) {
        Task { @MainActor [weak viewModel] in
            viewModel?.handleConnectionStateChanged(state, message: message)
        }
    }

    func onRoomUpdated(snapshot: RoomSnapshot) {
        Task { @MainActor [weak viewModel] in
            viewModel?.roomSnapshot = snapshot
        }
    }

    func onTransportChanged(mode: TransportMode) {
        Task { @MainActor [weak viewModel] in
            viewModel?.transportMode = mode
        }
    }

    func onAudioMeter(rmsDb: Float, speaking: Bool) {
        let safeRms = rmsDb.isFinite ? rmsDb : -96
        Task { @MainActor [weak viewModel] in
            viewModel?.rmsDb = safeRms
            viewModel?.speaking = speaking
        }
    }

    func onStats(stats: EngineStats) {
        Task { @MainActor [weak viewModel] in
            viewModel?.stats = stats
        }
    }

    func onError(message: String) {
        Task { @MainActor [weak viewModel] in
            viewModel?.lastError = message
        }
    }
}
