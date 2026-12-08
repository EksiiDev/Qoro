//! Zero-asset procedural sine-wave audio cue synthesizer.

use std::collections::VecDeque;
use std::f32::consts::PI;

use crate::codec::SAMPLE_RATE;

/// Short non-intrusive audio feedback cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueKind {
    PeerJoin,
    PeerLeave,
    Mute,
    Unmute,
    PttOn,
    Reconnected,
}

/// Synthesizes soft short chimes directly into playback frames without audio files.
pub struct CueSynthesizer {
    enabled: bool,
    queue: VecDeque<f32>,
}

impl CueSynthesizer {
    /// Creates a new synthesizer.
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            queue: VecDeque::with_capacity(4800),
        }
    }

    /// Toggles audio cue playback.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.queue.clear();
        }
    }

    /// Enqueues a subtle procedural tone sequence for `kind`.
    pub fn trigger(&mut self, kind: CueKind) {
        if !self.enabled {
            return;
        }
        // Prevent unbounded buildup during rapid toggling
        if self.queue.len() > 9600 {
            self.queue.clear();
        }
        match kind {
            CueKind::PeerJoin => {
                self.push_tone(660.0, 45, 0.10);
                self.push_tone(880.0, 55, 0.10);
            }
            CueKind::PeerLeave => {
                self.push_tone(660.0, 45, 0.09);
                self.push_tone(440.0, 55, 0.09);
            }
            CueKind::Mute => self.push_tone(420.0, 40, 0.11),
            CueKind::Unmute => self.push_tone(720.0, 40, 0.11),
            CueKind::PttOn => self.push_tone(920.0, 22, 0.07),
            CueKind::Reconnected => {
                self.push_tone(587.33, 40, 0.10);
                self.push_tone(880.0, 65, 0.10);
            }
        }
    }

    /// Adds pending cue samples into `out_mix` in-place.
    pub fn mix_into(&mut self, out_mix: &mut [f32]) {
        if self.queue.is_empty() {
            return;
        }
        for sample in out_mix.iter_mut() {
            if let Some(cue_sample) = self.queue.pop_front() {
                *sample += cue_sample;
            } else {
                break;
            }
        }
    }

    fn push_tone(&mut self, freq_hz: f32, duration_ms: usize, peak_amp: f32) {
        let total_samples = (SAMPLE_RATE as usize * duration_ms) / 1000;
        let fade_samples = (total_samples / 5).max(1);
        for i in 0..total_samples {
            let env = if i < fade_samples {
                i as f32 / fade_samples as f32
            } else if i + fade_samples > total_samples {
                (total_samples - i) as f32 / fade_samples as f32
            } else {
                1.0
            };
            let t = i as f32 / SAMPLE_RATE as f32;
            let s = (2.0 * PI * freq_hz * t).sin() * peak_amp * env;
            self.queue.push_back(s);
        }
    }
}
