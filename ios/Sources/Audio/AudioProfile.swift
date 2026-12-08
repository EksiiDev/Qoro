import Foundation

enum AudioProfile: String, CaseIterable, Identifiable {
    case wiredUsb
    case btAirpodsHd
    case btStereoGaming
    case speakerSafeGame
    case speakerOsAec
    case btClassicHfp

    var id: String { rawValue }

    var title: String {
        switch self {
        case .wiredUsb: return "Kablolu / USB-C / Lightning"
        case .btAirpodsHd: return "AirPods HD Mic + Stereo (iOS 26+)"
        case .btStereoGaming: return "BT Stereo Oyun Modu"
        case .speakerSafeGame: return "Hoparlor Saf Oyun Sesi"
        case .speakerOsAec: return "Hoparlor Maks. Yanki Engelleyici"
        case .btClassicHfp: return "BT Klasik Kulaklik Mic (HFP)"
        }
    }

    var summary: String {
        switch self {
        case .wiredUsb:
            return "48kHz Stereo Oyun + Kulaklik Mic • %0 Camurlasma • %0 Yanki"
        case .btAirpodsHd:
            return "Yuksek Kalite Kulaklik Mic + Stereo • Ek gecikme olabilir"
        case .btStereoGaming:
            return "A2DP Stereo Oyun + iPhone Mic (+EQ) • %0 Camurlasma"
        case .speakerSafeGame:
            return "Stereo Hoparlor (%0 Camurlasma) + Rust Yazilimsal AEC"
        case .speakerOsAec:
            return "VoiceProcessingIO OS AEC • Yuksek seste oyun sesini etkileyebilir"
        case .btClassicHfp:
            return "Kulaklik Mic • Uyari: Oyun sesi 16kHz MONO olur"
        }
    }

    var hasMonoWarning: Bool {
        self == .btClassicHfp || self == .speakerOsAec
    }
}

struct AudioProfileOption: Identifiable {
    let profile: AudioProfile
    let supported: Bool
    let recommended: Bool
    let detail: String

    var id: String { profile.rawValue }
}

struct HardwareInspection {
    let deviceKey: String
    let deviceLabel: String
    let recommendedProfile: AudioProfile
    let options: [AudioProfileOption]
}
