//! Lightweight 80 Hz High-Pass + vocal clarity EQ for built-in phone microphones.

use std::f32::consts::PI;

use crate::codec::SAMPLE_RATE;

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn high_pass(freq_hz: f32, q: f32, fs: f32) -> Self {
        let w0 = 2.0 * PI * freq_hz / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: (-(1.0 + cos_w0)) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn peaking_eq(freq_hz: f32, q: f32, gain_db: f32, fs: f32) -> Self {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / fs;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Two-stage voice microphone clarity filter (80 Hz HPF + +2.5 dB @ 2.8 kHz presence boost).
pub struct MicEnhancer {
    enabled: bool,
    hpf: Biquad,
    presence: Biquad,
}

impl MicEnhancer {
    /// Creates a new `MicEnhancer` tuned for 48 kHz mono speech.
    pub fn new(enabled: bool) -> Self {
        let fs = SAMPLE_RATE as f32;
        Self {
            enabled,
            hpf: Biquad::high_pass(80.0, 0.707, fs),
            presence: Biquad::peaking_eq(2800.0, 1.1, 2.5, fs),
        }
    }

    /// Enables or disables the microphone clarity EQ.
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.enabled = enabled;
            self.hpf.reset();
            self.presence.reset();
        }
    }

    /// Applies the filter in-place; zero CPU when disabled.
    pub fn process_in_place(&mut self, pcm: &mut [f32]) {
        if !self.enabled {
            return;
        }
        for sample in pcm.iter_mut() {
            let hp = self.hpf.process_sample(*sample);
            *sample = self.presence.process_sample(hp).clamp(-1.0, 1.0);
        }
    }
}
