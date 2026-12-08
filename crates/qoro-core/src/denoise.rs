//! Pure-Rust RNNoise 48 kHz noise suppression (`nnnoiseless`) with proper s16-scale mapping.

use nnnoiseless::DenoiseState;

use crate::codec::TEN_MS_SAMPLES;

/// Wraps `nnnoiseless::DenoiseState` and handles `[-1.0, 1.0]` <-> `[-32768.0, 32767.0]` scaling.
pub struct NoiseSuppressor {
    state: Box<DenoiseState<'static>>,
    in_buf: [f32; TEN_MS_SAMPLES],
    out_buf: [f32; TEN_MS_SAMPLES],
}

impl NoiseSuppressor {
    /// Creates a new RNNoise denoiser for 48 kHz mono audio.
    pub fn new() -> Self {
        Self {
            state: DenoiseState::new(),
            in_buf: [0.0; TEN_MS_SAMPLES],
            out_buf: [0.0; TEN_MS_SAMPLES],
        }
    }

    /// Resets RNN internal state after extended silence.
    pub fn reset(&mut self) {
        self.state = DenoiseState::new();
    }

    /// Processes a normalized `[-1.0, 1.0]` frame (multiple of 480 samples) in-place,
    /// returning the maximum RNNoise speech probability in `[0.0, 1.0]`.
    pub fn process_in_place(&mut self, pcm: &mut [f32]) -> f32 {
        let mut max_prob = 0.0f32;
        for chunk in pcm.as_chunks_mut::<TEN_MS_SAMPLES>().0 {
            for (dst, &src) in self.in_buf.iter_mut().zip(chunk.iter()) {
                *dst = (src * 32768.0).clamp(-32768.0, 32767.0);
            }
            let prob = self.state.process_frame(&mut self.out_buf, &self.in_buf);
            if prob > max_prob {
                max_prob = prob;
            }
            for (dst, &src) in chunk.iter_mut().zip(self.out_buf.iter()) {
                *dst = (src / 32768.0).clamp(-1.0, 1.0);
            }
        }
        max_prob
    }
}

impl Default for NoiseSuppressor {
    fn default() -> Self {
        Self::new()
    }
}
