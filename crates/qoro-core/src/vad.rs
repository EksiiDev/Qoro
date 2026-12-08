//! Ultra-low-CPU RMS pre-gated VAD + optional RNNoise gate controlling Opus DTX.

use crate::denoise::NoiseSuppressor;

/// Pre-gate floor in dBFS. Below this level during silence, RNNoise & Opus use 0% CPU.
pub const SILENT_PRE_GATE_DB: f32 = -55.0;

/// Talk transmission mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TalkMode {
    VoiceActivity,
    PushToTalk,
}

/// Output decision from [`VadProcessor::process_frame`].
#[derive(Debug, Clone, Copy)]
pub struct VadDecision {
    pub active: bool,
    pub rms_db: f32,
    pub speech_prob: f32,
    pub ran_denoise: bool,
}

/// Combines cheap RMS pre-gating, optional RNNoise denoising, hangover smoothing, and PTT.
pub struct VadProcessor {
    denoiser: NoiseSuppressor,
    hangover_remaining_ms: u32,
    was_silent: bool,
}

impl VadProcessor {
    /// Creates a new VAD processor.
    pub fn new() -> Self {
        Self {
            denoiser: NoiseSuppressor::new(),
            hangover_remaining_ms: 0,
            was_silent: true,
        }
    }

    /// Evaluates whether a frame should be encoded and optionally denoises `pcm` in-place.
    #[allow(clippy::too_many_arguments)]
    pub fn process_frame(
        &mut self,
        pcm: &mut [f32],
        frame_ms: u32,
        talk_mode: TalkMode,
        ptt_active: bool,
        vad_threshold_db: f32,
        vad_hangover_ms: u32,
        noise_suppression_enabled: bool,
    ) -> VadDecision {
        let rms_db = compute_rms_db(pcm);

        if talk_mode == TalkMode::PushToTalk {
            if !ptt_active {
                self.hangover_remaining_ms = 0;
                self.was_silent = true;
                return VadDecision {
                    active: false,
                    rms_db,
                    speech_prob: 0.0,
                    ran_denoise: false,
                };
            }
            let speech_prob = if noise_suppression_enabled && rms_db >= SILENT_PRE_GATE_DB {
                self.denoiser.process_in_place(pcm)
            } else {
                1.0
            };
            self.was_silent = false;
            return VadDecision {
                active: true,
                rms_db,
                speech_prob,
                ran_denoise: noise_suppression_enabled && rms_db >= SILENT_PRE_GATE_DB,
            };
        }

        // Fast zero-CPU silent pre-gate: when input is below -55 dBFS and hangover expired,
        // skip both RNNoise and Opus completely.
        if rms_db < SILENT_PRE_GATE_DB && self.hangover_remaining_ms == 0 {
            if !self.was_silent {
                self.was_silent = true;
            }
            return VadDecision {
                active: false,
                rms_db,
                speech_prob: 0.0,
                ran_denoise: false,
            };
        }

        let mut speech_prob = 1.0;
        let mut ran_denoise = false;
        if noise_suppression_enabled {
            if self.was_silent {
                self.denoiser.reset();
            }
            speech_prob = self.denoiser.process_in_place(pcm);
            ran_denoise = true;
        }

        let effective_rms = if ran_denoise {
            compute_rms_db(pcm).max(rms_db - 6.0)
        } else {
            rms_db
        };

        let triggered = if noise_suppression_enabled {
            (effective_rms >= vad_threshold_db && speech_prob >= 0.40)
                || (effective_rms >= vad_threshold_db + 10.0 && speech_prob >= 0.18)
        } else {
            effective_rms >= vad_threshold_db
        };

        if triggered {
            self.hangover_remaining_ms = vad_hangover_ms;
            self.was_silent = false;
            VadDecision {
                active: true,
                rms_db,
                speech_prob,
                ran_denoise,
            }
        } else if self.hangover_remaining_ms > 0 {
            self.hangover_remaining_ms = self.hangover_remaining_ms.saturating_sub(frame_ms);
            self.was_silent = false;
            VadDecision {
                active: true,
                rms_db,
                speech_prob,
                ran_denoise,
            }
        } else {
            self.was_silent = true;
            VadDecision {
                active: false,
                rms_db,
                speech_prob,
                ran_denoise,
            }
        }
    }
}

impl Default for VadProcessor {
    fn default() -> Self {
        Self::new()
    }
}

/// Computes root-mean-square amplitude in decibels relative to full scale (`[-96.0, 0.0]`).
#[inline]
pub fn compute_rms_db(pcm: &[f32]) -> f32 {
    if pcm.is_empty() {
        return -96.0;
    }
    let sum_sq: f32 = pcm.iter().map(|&x| x * x).sum();
    let rms = (sum_sq / pcm.len() as f32).sqrt();
    if rms <= 1e-5 {
        -96.0
    } else {
        (20.0 * rms.log10()).clamp(-96.0, 0.0)
    }
}
