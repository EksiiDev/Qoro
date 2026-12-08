import AVFoundation
import Foundation

/// Inspects `AVAudioSession` routes, recommends the best non-muddying profile,
/// remembers per-device user overrides, and coordinates live AudioUnit re-routing.
final class AudioProfileAdvisor {
    private let defaults = UserDefaults.standard

    func inspectHardware() -> HardwareInspection {
        let session = AVAudioSession.sharedInstance()
        let outputs = session.currentRoute.outputs
        let inputs = session.availableInputs ?? []

        let wiredOut = outputs.first {
            $0.portType == .headphones || $0.portType == .usbAudio || $0.portType == .headsetMic
        }
        let wiredIn = inputs.first {
            $0.portType == .headsetMic || $0.portType == .usbAudio
        }
        let btA2dpOut = outputs.first {
            $0.portType == .bluetoothA2DP || $0.portType == .bluetoothLE || $0.portType == .bluetoothHFP
        }
        let btHfpIn = inputs.first {
            $0.portType == .bluetoothHFP
        }

        let hasAirpodsHd = checkBluetoothHighQualitySupported(inputs: inputs)
        let hasWired = wiredOut != nil || wiredIn != nil
        let hasBt = btA2dpOut != nil || btHfpIn != nil

        let deviceKey: String
        let deviceLabel: String
        let recommended: AudioProfile

        if hasWired {
            let name = wiredOut?.portName ?? wiredIn?.portName ?? "Kablolu / USB-C"
            deviceKey = "wired:\(name)"
            deviceLabel = name
            recommended = .wiredUsb
        } else if hasBt {
            let name = btA2dpOut?.portName ?? btHfpIn?.portName ?? "Bluetooth Kulaklik"
            if hasAirpodsHd {
                deviceKey = "bthd:\(name)"
                deviceLabel = "\(name) (HD Mic Destekli)"
                recommended = .btAirpodsHd
            } else {
                deviceKey = "bt:\(name)"
                deviceLabel = name
                recommended = .btStereoGaming
            }
        } else {
            deviceKey = "speaker"
            deviceLabel = "iPhone Hoparloru"
            recommended = .speakerSafeGame
        }

        let options: [AudioProfileOption] = [
            AudioProfileOption(
                profile: .wiredUsb,
                supported: hasWired,
                recommended: recommended == .wiredUsb,
                detail: hasWired ? "Kablolu / USB-C hazir" : "Kablolu kulaklik bagli degil"
            ),
            AudioProfileOption(
                profile: .btAirpodsHd,
                supported: hasAirpodsHd,
                recommended: recommended == .btAirpodsHd,
                detail: hasAirpodsHd ? "iOS 26+ Yuksek Kalite BT Mic destekli" : "iOS 26+ ve destekli AirPods gerektirir"
            ),
            AudioProfileOption(
                profile: .btStereoGaming,
                supported: hasBt,
                recommended: recommended == .btStereoGaming,
                detail: hasBt ? "A2DP Stereo oyun sesi + iPhone mic (en dusuk gecikme)" : "Bluetooth kulaklik bagli degil"
            ),
            AudioProfileOption(
                profile: .speakerSafeGame,
                supported: true,
                recommended: recommended == .speakerSafeGame,
                detail: "RemoteIO stereo hoparlor + Rust yazilimsal AEC"
            ),
            AudioProfileOption(
                profile: .speakerOsAec,
                supported: true,
                recommended: false,
                detail: "VoiceProcessingIO sistem AEC (min ducking)"
            ),
            AudioProfileOption(
                profile: .btClassicHfp,
                supported: btHfpIn != nil,
                recommended: false,
                detail: btHfpIn != nil ? "Kulaklik mikrofonu (oyun sesi 16kHz mono olur)" : "BT HFP kulaklik bagli degil"
            ),
        ]

        return HardwareInspection(
            deviceKey: deviceKey,
            deviceLabel: deviceLabel,
            recommendedProfile: recommended,
            options: options
        )
    }

    func resolveInitialProfile(inspection: HardwareInspection) -> AudioProfile {
        let key = "qoro.profile.\(inspection.deviceKey)"
        if let raw = defaults.string(forKey: key),
           let saved = AudioProfile(rawValue: raw),
           inspection.options.contains(where: { $0.profile == saved && $0.supported }) {
            return saved
        }
        return inspection.recommendedProfile
    }

    func savePreference(deviceKey: String, profile: AudioProfile) {
        defaults.set(profile.rawValue, forKey: "qoro.profile.\(deviceKey)")
    }

    private func checkBluetoothHighQualitySupported(inputs: [AVAudioSessionPortDescription]) -> Bool {
        #if compiler(>=6.2)
        if #available(iOS 26.0, *) {
            for port in inputs where port.portType == .bluetoothHFP {
                if let ext = port.bluetoothMicrophoneExtension,
                   ext.highQualityRecording.isSupported {
                    return true
                }
            }
        }
        #else
        _ = inputs
        #endif
        return false
    }
}
