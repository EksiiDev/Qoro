//! Pure-Rust software Acoustic Echo Canceller (`aec3`) for Speaker Safe-Game Mode.
//!
//! Only initialized and invoked when `software_aec_enabled == true`. In headphone
//! modes this module is completely bypassed (0% CPU).

use std::collections::VecDeque;

use aec3::nodes::audio::AudioFormat;
use aec3::pipelines::linear::{self, LinearPipeline};

use crate::codec::{SAMPLE_RATE, TEN_MS_SAMPLES};
use crate::error::CoreError;

/// Wraps WebRTC AEC3 (`aec3::pipelines::linear::LinearPipeline`) at 48 kHz mono.
pub struct SoftwareAec {
    enabled: bool,
    pipeline: Option<LinearPipeline>,
    render_pending: VecDeque<f32>,
    tmp_in: [f32; TEN_MS_SAMPLES],
    tmp_out: [f32; TEN_MS_SAMPLES],
}

impl SoftwareAec {
    /// Creates a disabled software AEC instance that cannot fail.
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            pipeline: None,
            render_pending: VecDeque::with_capacity(TEN_MS_SAMPLES * 4),
            tmp_in: [0.0; TEN_MS_SAMPLES],
            tmp_out: [0.0; TEN_MS_SAMPLES],
        }
    }

    /// Creates a new software AEC instance.
    pub fn new(enabled: bool) -> Result<Self, CoreError> {
        let mut s = Self::disabled();
        s.set_enabled(enabled)?;
        Ok(s)
    }

    /// Enables or disables software AEC, releasing state when disabled.
    pub fn set_enabled(&mut self, enabled: bool) -> Result<(), CoreError> {
        if self.enabled == enabled {
            return Ok(());
        }
        self.enabled = enabled;
        self.render_pending.clear();
        if enabled {
            let format = AudioFormat::ten_ms(SAMPLE_RATE as u32, 1);
            let pipeline = linear::builder(format, format)
                .initial_delay_ms(60)
                .enable_high_pass_filter(true)
                .enable_noise_suppression(false)
                .enable_gain_controller2(false)
                .enable_post_filter(false)
                .build()
                .map_err(|e| CoreError::Aec(format!("failed to build AEC3 pipeline: {e}")))?;
            self.pipeline = Some(pipeline);
        } else {
            self.pipeline = None;
        }
        Ok(())
    }

    /// Feeds far-end playback audio sent to the speaker so AEC can model the room echo path.
    pub fn feed_render(&mut self, render_f32: &[f32]) -> Result<(), CoreError> {
        if !self.enabled {
            return Ok(());
        }
        let Some(pipeline) = self.pipeline.as_mut() else {
            return Ok(());
        };
        self.render_pending.extend(render_f32.iter().copied());
        while self.render_pending.len() >= TEN_MS_SAMPLES {
            for dst in &mut self.tmp_in {
                *dst = self.render_pending.pop_front().unwrap_or(0.0);
            }
            pipeline
                .handle_render_frame(&self.tmp_in)
                .map_err(|e| CoreError::Aec(format!("render error: {e}")))?;
        }
        Ok(())
    }

    /// Strips estimated far-end speaker echo from near-end capture audio in-place.
    /// `capture_f32` must be a multiple of 480 samples (10 ms at 48 kHz).
    pub fn process_capture(&mut self, capture_f32: &mut [f32]) -> Result<(), CoreError> {
        if !self.enabled {
            return Ok(());
        }
        let Some(pipeline) = self.pipeline.as_mut() else {
            return Ok(());
        };
        for chunk in capture_f32.as_chunks_mut::<TEN_MS_SAMPLES>().0 {
            // Ensure render queue stays synchronized even if playback paused
            if self.render_pending.len() >= TEN_MS_SAMPLES {
                for dst in &mut self.tmp_in {
                    *dst = self.render_pending.pop_front().unwrap_or(0.0);
                }
                let _ = pipeline.handle_render_frame(&self.tmp_in);
            }
            match pipeline.process_capture_frame(chunk, &mut self.tmp_out) {
                Ok(true) => chunk.copy_from_slice(&self.tmp_out),
                Ok(false) => {
                    // Initial frame prime: keep quiet briefly rather than leaking raw echo
                    chunk.fill(0.0);
                }
                Err(e) => return Err(CoreError::Aec(format!("capture error: {e}"))),
            }
        }
        Ok(())
    }
}
