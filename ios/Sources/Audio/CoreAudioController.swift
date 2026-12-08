import AVFoundation
import AudioToolbox
import Foundation
import qoro_coreFFI

/// Low-level 48 kHz mono CoreAudio (`RemoteIO` / `VoiceProcessingIO`) controller.
/// Calls C-ABI `qoro_push_capture_pcm` / `qoro_pull_playback_pcm` inside real-time
/// audio render callbacks with zero Swift ARC allocations.
final class CoreAudioController {
    private static let maxCaptureFrames = 4096

    private let lock = NSLock()
    private var audioUnit: AudioComponentInstance?
    private var engineHandle: UInt64 = 0
    private var activeProfile: AudioProfile = .speakerSafeGame
    private let captureScratch: UnsafeMutablePointer<Int16>
    private var routeObserver: NSObjectProtocol?
    private var interruptionObserver: NSObjectProtocol?
    var onRouteChanged: (() -> Void)?

    init() {
        captureScratch = UnsafeMutablePointer<Int16>.allocate(capacity: Self.maxCaptureFrames)
        captureScratch.initialize(repeating: 0, count: Self.maxCaptureFrames)

        let nc = NotificationCenter.default
        routeObserver = nc.addObserver(
            forName: AVAudioSession.routeChangeNotification,
            object: AVAudioSession.sharedInstance(),
            queue: .main
        ) { [weak self] note in
            // Only react to genuine hardware plug/unplug events — ignore .categoryChange / .override
            // emitted by our own AVAudioSession.setCategory() calls to prevent re-entrancy loops.
            guard let info = note.userInfo,
                  let rawReason = info[AVAudioSessionRouteChangeReasonKey] as? UInt,
                  let reason = AVAudioSession.RouteChangeReason(rawValue: rawReason) else {
                return
            }
            if reason == .newDeviceAvailable || reason == .oldDeviceUnavailable {
                self?.onRouteChanged?()
            }
        }
        interruptionObserver = nc.addObserver(
            forName: AVAudioSession.interruptionNotification,
            object: AVAudioSession.sharedInstance(),
            queue: .main
        ) { [weak self] note in
            self?.handleInterruption(note)
        }
    }

    deinit {
        stop()
        if let obs = routeObserver { NotificationCenter.default.removeObserver(obs) }
        if let obs = interruptionObserver { NotificationCenter.default.removeObserver(obs) }
        captureScratch.deinitialize(count: Self.maxCaptureFrames)
        captureScratch.deallocate()
    }

    func start(engineHandle: UInt64, profile: AudioProfile) throws {
        lock.lock()
        defer { lock.unlock() }

        stopLocked()
        self.activeProfile = profile

        try configureAudioSession(profile: profile)
        try setupAudioUnit(profile: profile)

        // Publish handle right before starting audio callbacks
        self.engineHandle = engineHandle

        if let unit = audioUnit {
            let status = AudioOutputUnitStart(unit)
            guard status == noErr else {
                stopLocked()
                throw NSError(domain: "QoroCoreAudio", code: Int(status))
            }
        }
    }

    func stop() {
        lock.lock()
        defer { lock.unlock() }
        stopLocked()
    }

    private func stopLocked() {
        // Zero handle first so any in-flight callback immediately stops pushing/pulling PCM
        engineHandle = 0
        if let unit = audioUnit {
            AudioOutputUnitStop(unit)
            AudioUnitUninitialize(unit)
            AudioComponentInstanceDispose(unit)
            audioUnit = nil
        }
    }

    private func configureAudioSession(profile: AudioProfile) throws {
        let session = AVAudioSession.sharedInstance()
        try? session.setPreferredSampleRate(48_000)
        try? session.setPreferredIOBufferDuration(0.020)

        var mode: AVAudioSession.Mode = .default
        var options: AVAudioSession.CategoryOptions = [.mixWithOthers]
        var preferBuiltInMic = false

        switch profile {
        case .wiredUsb:
            mode = .default
            options = [.mixWithOthers]
        case .btAirpodsHd:
            mode = .default
            #if compiler(>=6.2)
            if #available(iOS 26.0, *) {
                options = [.allowBluetoothHFP, .bluetoothHighQualityRecording, .allowBluetoothA2DP, .mixWithOthers]
            } else {
                options = [.allowBluetoothA2DP, .mixWithOthers]
                preferBuiltInMic = true
            }
            #else
            options = [.allowBluetoothA2DP, .mixWithOthers]
            preferBuiltInMic = true
            #endif
        case .btStereoGaming:
            mode = .default
            options = [.allowBluetoothA2DP, .mixWithOthers]
            preferBuiltInMic = true
        case .speakerSafeGame:
            mode = .default
            options = [.defaultToSpeaker, .mixWithOthers]
            preferBuiltInMic = true
        case .speakerOsAec:
            mode = .voiceChat
            options = [.defaultToSpeaker, .mixWithOthers]
        case .btClassicHfp:
            mode = .voiceChat
            options = [.allowBluetooth, .mixWithOthers]
        }

        do {
            try session.setCategory(.playAndRecord, mode: mode, options: options)
        } catch {
            // Graceful fallback if an iOS 26+ option is rejected by the active headset/route
            preferBuiltInMic = true
            try session.setCategory(.playAndRecord, mode: .default, options: [.allowBluetoothA2DP, .defaultToSpeaker, .mixWithOthers])
        }

        if preferBuiltInMic,
           let builtInMic = session.availableInputs?.first(where: { $0.portType == .builtInMic }) {
            try? session.setPreferredInput(builtInMic)
        } else {
            try? session.setPreferredInput(nil)
        }

        try session.setActive(true, options: .notifyOthersOnDeactivation)
    }

    private func setupAudioUnit(profile: AudioProfile) throws {
        let useVoiceProcessing = (profile == .speakerOsAec || profile == .btClassicHfp)
        var desc = AudioComponentDescription(
            componentType: kAudioUnitType_Output,
            componentSubType: useVoiceProcessing ? kAudioUnitSubType_VoiceProcessingIO : kAudioUnitSubType_RemoteIO,
            componentManufacturer: kAudioUnitManufacturer_Apple,
            componentFlags: 0,
            componentFlagsMask: 0
        )

        guard let comp = AudioComponentFindNext(nil, &desc) else {
            throw NSError(domain: "QoroCoreAudio", code: -1)
        }

        var unit: AudioComponentInstance?
        let newStatus = AudioComponentInstanceNew(comp, &unit)
        guard newStatus == noErr, let unit else {
            throw NSError(domain: "QoroCoreAudio", code: Int(newStatus))
        }
        self.audioUnit = unit

        var enableIO: UInt32 = 1
        var status = AudioUnitSetProperty(unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Input, 1, &enableIO, 4)
        guard status == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(status))
        }
        status = AudioUnitSetProperty(unit, kAudioOutputUnitProperty_EnableIO, kAudioUnitScope_Output, 0, &enableIO, 4)
        guard status == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(status))
        }

        var asbd = AudioStreamBasicDescription(
            mSampleRate: 48_000.0,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 2,
            mFramesPerPacket: 1,
            mBytesPerFrame: 2,
            mChannelsPerFrame: 1,
            mBitsPerChannel: 16,
            mReserved: 0
        )

        status = AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 1, &asbd, UInt32(MemoryLayout<AudioStreamBasicDescription>.size))
        guard status == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(status))
        }
        status = AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &asbd, UInt32(MemoryLayout<AudioStreamBasicDescription>.size))
        guard status == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(status))
        }

        if useVoiceProcessing {
            if #available(iOS 17.0, *) {
                var ducking = AUVoiceIOOtherAudioDuckingConfiguration(
                    mEnableAdvancedDucking: false,
                    mDuckingLevel: .min
                )
                AudioUnitSetProperty(
                    unit,
                    kAUVoiceIOProperty_OtherAudioDuckingConfiguration,
                    kAudioUnitScope_Global,
                    0,
                    &ducking,
                    UInt32(MemoryLayout<AUVoiceIOOtherAudioDuckingConfiguration>.size)
                )
            }
        }

        let selfPtr = Unmanaged.passUnretained(self).toOpaque()

        var inputCb = AURenderCallbackStruct(
            inputProc: qoroInputCallback,
            inputProcRefCon: selfPtr
        )
        status = AudioUnitSetProperty(
            unit,
            kAudioOutputUnitProperty_SetInputCallback,
            kAudioUnitScope_Global,
            0,
            &inputCb,
            UInt32(MemoryLayout<AURenderCallbackStruct>.size)
        )
        guard status == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(status))
        }

        var renderCb = AURenderCallbackStruct(
            inputProc: qoroRenderCallback,
            inputProcRefCon: selfPtr
        )
        status = AudioUnitSetProperty(
            unit,
            kAudioUnitProperty_SetRenderCallback,
            kAudioUnitScope_Input,
            0,
            &renderCb,
            UInt32(MemoryLayout<AURenderCallbackStruct>.size)
        )
        guard status == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(status))
        }

        let initStatus = AudioUnitInitialize(unit)
        guard initStatus == noErr else {
            stopLocked()
            throw NSError(domain: "QoroCoreAudio", code: Int(initStatus))
        }
    }

    private func handleInterruption(_ notification: Notification) {
        guard let info = notification.userInfo,
              let rawType = info[AVAudioSessionInterruptionTypeKey] as? UInt,
              let type = AVAudioSession.InterruptionType(rawValue: rawType) else {
            return
        }
        if type == .ended {
            lock.lock()
            let handle = engineHandle
            let profile = activeProfile
            lock.unlock()
            if handle != 0 {
                try? start(engineHandle: handle, profile: profile)
            }
        }
    }

    fileprivate func handleInput(
        ioActionFlags: UnsafeMutablePointer<AudioUnitRenderActionFlags>,
        inTimeStamp: UnsafePointer<AudioTimeStamp>,
        inBusNumber: UInt32,
        inNumberFrames: UInt32
    ) -> OSStatus {
        guard let unit = audioUnit, engineHandle != 0 else { return noErr }
        let frames = Int(inNumberFrames)
        if frames <= 0 || frames > Self.maxCaptureFrames {
            return noErr
        }

        let handle = engineHandle
        var abl = AudioBufferList(
            mNumberBuffers: 1,
            mBuffers: AudioBuffer(
                mNumberChannels: 1,
                mDataByteSize: UInt32(frames * MemoryLayout<Int16>.size),
                mData: UnsafeMutableRawPointer(captureScratch)
            )
        )
        let status = AudioUnitRender(unit, ioActionFlags, inTimeStamp, inBusNumber, inNumberFrames, &abl)
        if status == noErr {
            qoro_push_capture_pcm(handle, captureScratch, frames)
        }
        return status
    }

    fileprivate func handleOutput(
        inNumberFrames: UInt32,
        ioData: UnsafeMutablePointer<AudioBufferList>?
    ) -> OSStatus {
        guard let ioData else { return noErr }
        let abl = UnsafeMutableAudioBufferListPointer(ioData)
        guard let first = abl.first, let rawData = first.mData else {
            return noErr
        }
        let maxBufferFrames = Int(first.mDataByteSize) / MemoryLayout<Int16>.size
        let frames = min(Int(inNumberFrames), maxBufferFrames)
        guard frames > 0 else { return noErr }

        let ptr = rawData.assumingMemoryBound(to: Int16.self)
        let handle = engineHandle
        if handle != 0 {
            qoro_pull_playback_pcm(handle, ptr, frames)
        } else {
            ptr.initialize(repeating: 0, count: frames)
        }
        return noErr
    }
}

private func qoroInputCallback(
    inRefCon: UnsafeMutableRawPointer,
    ioActionFlags: UnsafeMutablePointer<AudioUnitRenderActionFlags>,
    inTimeStamp: UnsafePointer<AudioTimeStamp>,
    inBusNumber: UInt32,
    inNumberFrames: UInt32,
    ioData: UnsafeMutablePointer<AudioBufferList>?
) -> OSStatus {
    let controller = Unmanaged<CoreAudioController>.fromOpaque(inRefCon).takeUnretainedValue()
    return controller.handleInput(
        ioActionFlags: ioActionFlags,
        inTimeStamp: inTimeStamp,
        inBusNumber: inBusNumber,
        inNumberFrames: inNumberFrames
    )
}

private func qoroRenderCallback(
    inRefCon: UnsafeMutableRawPointer,
    ioActionFlags: UnsafeMutablePointer<AudioUnitRenderActionFlags>,
    inTimeStamp: UnsafePointer<AudioTimeStamp>,
    inBusNumber: UInt32,
    inNumberFrames: UInt32,
    ioData: UnsafeMutablePointer<AudioBufferList>?
) -> OSStatus {
    let controller = Unmanaged<CoreAudioController>.fromOpaque(inRefCon).takeUnretainedValue()
    return controller.handleOutput(inNumberFrames: inNumberFrames, ioData: ioData)
}
