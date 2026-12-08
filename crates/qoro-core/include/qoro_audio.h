#ifndef QORO_AUDIO_H
#define QORO_AUDIO_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * Push 48 kHz mono capture PCM samples from the native audio input callback
 * into Qoro's lock-free ring buffer. Never allocates or blocks.
 */
void qoro_push_capture_pcm(uint64_t handle, const int16_t* samples, size_t len);

/**
 * Pull 48 kHz mono playback PCM samples from Qoro's lock-free ring buffer
 * into the native audio output buffer. Zero-fills on underrun; never allocates or blocks.
 */
void qoro_pull_playback_pcm(uint64_t handle, int16_t* out_samples, size_t len);

#ifdef __cplusplus
}
#endif

#endif
