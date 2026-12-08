#include <jni.h>
#include <oboe/Oboe.h>
#include <android/log.h>
#include <atomic>
#include <cstdint>
#include <cstring>
#include <memory>
#include <mutex>

#include "qoro_audio.h"

#define LOG_TAG "QoroOboe"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

namespace {

enum class ProfileMode : int32_t {
    WiredUsb = 0,
    BtLeAudio = 1,
    BtStereoGaming = 2,
    SpeakerSafeGame = 3,
    SpeakerOsAec = 4,
    BtClassicHfp = 5,
};

class CaptureCallback : public oboe::AudioStreamDataCallback {
public:
    explicit CaptureCallback(std::atomic<uint64_t>* handleRef) : handleRef_(handleRef) {}

    oboe::DataCallbackResult onAudioReady(
        oboe::AudioStream* /*stream*/,
        void* audioData,
        int32_t numFrames) override {
        const uint64_t h = handleRef_->load(std::memory_order_acquire);
        if (h != 0 && numFrames > 0) {
            qoro_push_capture_pcm(h, static_cast<const int16_t*>(audioData), static_cast<size_t>(numFrames));
        }
        return oboe::DataCallbackResult::Continue;
    }

private:
    std::atomic<uint64_t>* handleRef_;
};

class PlaybackCallback : public oboe::AudioStreamDataCallback {
public:
    explicit PlaybackCallback(std::atomic<uint64_t>* handleRef) : handleRef_(handleRef) {}

    oboe::DataCallbackResult onAudioReady(
        oboe::AudioStream* /*stream*/,
        void* audioData,
        int32_t numFrames) override {
        const uint64_t h = handleRef_->load(std::memory_order_acquire);
        auto* out = static_cast<int16_t*>(audioData);
        if (h != 0 && numFrames > 0) {
            qoro_pull_playback_pcm(h, out, static_cast<size_t>(numFrames));
        } else if (numFrames > 0) {
            std::memset(out, 0, static_cast<size_t>(numFrames) * sizeof(int16_t));
        }
        return oboe::DataCallbackResult::Continue;
    }

private:
    std::atomic<uint64_t>* handleRef_;
};

class QoroOboeController {
public:
    bool start(uint64_t engineHandle, ProfileMode mode, int32_t inputDeviceId, int32_t outputDeviceId) {
        std::lock_guard<std::mutex> lock(mu_);
        stopLocked();

        engineHandle_.store(engineHandle, std::memory_order_release);

        oboe::Usage usage = oboe::Usage::Game;
        oboe::InputPreset preset = oboe::InputPreset::VoiceRecognition;
        oboe::ContentType content = oboe::ContentType::Speech;

        switch (mode) {
            case ProfileMode::WiredUsb:
                usage = oboe::Usage::Game;
                preset = oboe::InputPreset::VoiceRecognition;
                break;
            case ProfileMode::BtLeAudio:
                usage = oboe::Usage::VoiceCommunication;
                preset = oboe::InputPreset::VoiceCommunication;
                break;
            case ProfileMode::BtStereoGaming:
                usage = oboe::Usage::Game;
                preset = oboe::InputPreset::VoiceRecognition;
                break;
            case ProfileMode::SpeakerSafeGame:
                usage = oboe::Usage::Game;
                preset = oboe::InputPreset::VoiceRecognition;
                break;
            case ProfileMode::SpeakerOsAec:
            case ProfileMode::BtClassicHfp:
                usage = oboe::Usage::VoiceCommunication;
                preset = oboe::InputPreset::VoiceCommunication;
                break;
        }

        playbackCb_ = std::make_unique<PlaybackCallback>(&engineHandle_);
        captureCb_ = std::make_unique<CaptureCallback>(&engineHandle_);

        oboe::AudioStreamBuilder outBuilder;
        outBuilder.setDirection(oboe::Direction::Output)
            ->setPerformanceMode(oboe::PerformanceMode::LowLatency)
            ->setSharingMode(oboe::SharingMode::Shared)
            ->setSampleRate(48000)
            ->setChannelCount(oboe::ChannelCount::Mono)
            ->setFormat(oboe::AudioFormat::I16)
            ->setUsage(usage)
            ->setContentType(content)
            ->setFramesPerDataCallback(480)
            ->setDataCallback(playbackCb_.get());

        if (outputDeviceId > 0) {
            outBuilder.setDeviceId(outputDeviceId);
        }

        oboe::Result outRes = outBuilder.openStream(outStream_);
        if (outRes != oboe::Result::OK) {
            LOGE("Failed to open Oboe output stream: %s", oboe::convertToText(outRes));
            stopLocked();
            return false;
        }

        oboe::AudioStreamBuilder inBuilder;
        inBuilder.setDirection(oboe::Direction::Input)
            ->setPerformanceMode(oboe::PerformanceMode::LowLatency)
            ->setSharingMode(oboe::SharingMode::Shared)
            ->setSampleRate(48000)
            ->setChannelCount(oboe::ChannelCount::Mono)
            ->setFormat(oboe::AudioFormat::I16)
            ->setInputPreset(preset)
            ->setFramesPerDataCallback(480)
            ->setDataCallback(captureCb_.get());

        if (inputDeviceId > 0) {
            inBuilder.setDeviceId(inputDeviceId);
        }

        oboe::Result inRes = inBuilder.openStream(inStream_);
        if (inRes != oboe::Result::OK) {
            LOGE("Failed to open Oboe input stream: %s", oboe::convertToText(inRes));
            stopLocked();
            return false;
        }

        outStream_->setBufferSizeInFrames(outStream_->getFramesPerBurst() * 2);

        if (outStream_->requestStart() != oboe::Result::OK ||
            inStream_->requestStart() != oboe::Result::OK) {
            LOGE("Failed to start Oboe streams");
            stopLocked();
            return false;
        }

        LOGI("Started Oboe 48kHz streams (mode=%d, inDev=%d, outDev=%d)",
             static_cast<int>(mode), inputDeviceId, outputDeviceId);
        return true;
    }

    void stop() {
        std::lock_guard<std::mutex> lock(mu_);
        stopLocked();
    }

private:
    void stopLocked() {
        engineHandle_.store(0, std::memory_order_release);
        if (inStream_) {
            inStream_->stop();
            inStream_->close();
            inStream_.reset();
        }
        if (outStream_) {
            outStream_->stop();
            outStream_->close();
            outStream_.reset();
        }
        captureCb_.reset();
        playbackCb_.reset();
    }

    std::mutex mu_;
    std::atomic<uint64_t> engineHandle_{0};
    std::shared_ptr<oboe::AudioStream> inStream_;
    std::shared_ptr<oboe::AudioStream> outStream_;
    std::unique_ptr<CaptureCallback> captureCb_;
    std::unique_ptr<PlaybackCallback> playbackCb_;
};

QoroOboeController& controller() {
    static QoroOboeController instance;
    return instance;
}

}  // namespace

extern "C" {

JNIEXPORT jboolean JNICALL
Java_com_qoro_voice_audio_OboeNativeBridge_nativeStart(
    JNIEnv* /*env*/,
    jobject /*thiz*/,
    jlong engineHandle,
    jint profileId,
    jint inputDeviceId,
    jint outputDeviceId) {
    if (profileId < 0 || profileId > 5) {
        return JNI_FALSE;
    }
    return controller().start(
        static_cast<uint64_t>(engineHandle),
        static_cast<ProfileMode>(profileId),
        static_cast<int32_t>(inputDeviceId),
        static_cast<int32_t>(outputDeviceId)
    ) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT void JNICALL
Java_com_qoro_voice_audio_OboeNativeBridge_nativeStop(
    JNIEnv* /*env*/,
    jobject /*thiz*/) {
    controller().stop();
}

}
