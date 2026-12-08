//! Opus 48 kHz mono encoder/decoder trait and pure-Rust `rusty-opus` implementation.

use rusty_opus::{Application, OpusDecoder, OpusEncoder, SignalType};

use crate::error::CoreError;

/// Native hardware sample rate across Android (AAudio/Oboe) and iOS (CoreAudio).
pub const SAMPLE_RATE: i32 = 48_000;

/// Qoro captures and decodes mono voice streams at 48 kHz.
pub const CHANNELS: usize = 1;

/// 10 ms frame size in samples at 48 kHz mono (used by RNNoise & AEC3).
pub const TEN_MS_SAMPLES: usize = 480;

/// 20 ms frame size in samples at 48 kHz mono.
pub const FRAME_20MS_SAMPLES: usize = 960;

/// 40 ms frame size in samples at 48 kHz mono.
pub const FRAME_40MS_SAMPLES: usize = 1920;

/// Encoder abstraction so `rusty-opus` can be swapped or benchmarked cleanly.
pub trait VoiceEncoder: Send {
    fn encode(
        &mut self,
        pcm_f32: &[f32],
        frame_samples: usize,
        out: &mut [u8],
    ) -> Result<usize, CoreError>;
    fn set_bitrate(&mut self, bitrate_bps: i32);
    fn set_complexity(&mut self, complexity: i32);
    fn set_fec(&mut self, enabled: bool);
    fn set_dtx(&mut self, enabled: bool);
}

/// Decoder abstraction supporting normal decode, in-band FEC, and PLC.
pub trait VoiceDecoder: Send {
    fn decode(
        &mut self,
        packet: &[u8],
        frame_samples: usize,
        out_f32: &mut [f32],
    ) -> Result<usize, CoreError>;
    fn decode_plc(&mut self, frame_samples: usize, out_f32: &mut [f32])
        -> Result<usize, CoreError>;
    fn decode_fec(
        &mut self,
        next_packet: &[u8],
        frame_samples: usize,
        out_f32: &mut [f32],
    ) -> Result<usize, CoreError>;
}

/// Pure-Rust ARM NEON-accelerated Opus encoder backed by `rusty-opus`.
pub struct RustyOpusEncoder {
    inner: OpusEncoder,
}

impl RustyOpusEncoder {
    /// Creates a 48 kHz mono VoIP encoder tuned for low CPU and clear speech.
    pub fn new(
        bitrate_bps: i32,
        complexity: i32,
        fec_enabled: bool,
        dtx_enabled: bool,
    ) -> Result<Self, CoreError> {
        let mut inner = OpusEncoder::new(SAMPLE_RATE, CHANNELS, Application::Voip)
            .map_err(|e| CoreError::Codec(format!("{e:?}")))?;
        inner.bitrate_bps = bitrate_bps.clamp(12_000, 96_000);
        inner.complexity = complexity.clamp(0, 10);
        inner.use_cbr = false;
        inner.use_inband_fec = fec_enabled;
        inner.use_dtx = dtx_enabled;
        inner.packet_loss_perc = 5;
        inner.signal_type = Some(SignalType::Voice);
        inner.lsb_depth = 16;
        Ok(Self { inner })
    }
}

impl VoiceEncoder for RustyOpusEncoder {
    fn encode(
        &mut self,
        pcm_f32: &[f32],
        frame_samples: usize,
        out: &mut [u8],
    ) -> Result<usize, CoreError> {
        self.inner
            .encode(pcm_f32, frame_samples, out)
            .map_err(|e| CoreError::Codec(format!("{e:?}")))
    }

    fn set_bitrate(&mut self, bitrate_bps: i32) {
        self.inner.bitrate_bps = bitrate_bps.clamp(12_000, 96_000);
    }

    fn set_complexity(&mut self, complexity: i32) {
        self.inner.complexity = complexity.clamp(0, 10);
    }

    fn set_fec(&mut self, enabled: bool) {
        self.inner.use_inband_fec = enabled;
    }

    fn set_dtx(&mut self, enabled: bool) {
        self.inner.use_dtx = enabled;
    }
}

/// Pure-Rust ARM NEON-accelerated Opus decoder backed by `rusty-opus`.
pub struct RustyOpusDecoder {
    inner: OpusDecoder,
}

impl RustyOpusDecoder {
    /// Creates a 48 kHz mono Opus decoder.
    pub fn new() -> Result<Self, CoreError> {
        let inner = OpusDecoder::new(SAMPLE_RATE, CHANNELS)
            .map_err(|e| CoreError::Codec(format!("{e:?}")))?;
        Ok(Self { inner })
    }
}

impl VoiceDecoder for RustyOpusDecoder {
    fn decode(
        &mut self,
        packet: &[u8],
        frame_samples: usize,
        out_f32: &mut [f32],
    ) -> Result<usize, CoreError> {
        self.inner
            .decode(packet, frame_samples, out_f32)
            .map_err(|e| CoreError::Codec(format!("{e:?}")))
    }

    fn decode_plc(
        &mut self,
        frame_samples: usize,
        out_f32: &mut [f32],
    ) -> Result<usize, CoreError> {
        self.inner
            .decode(&[], frame_samples, out_f32)
            .map_err(|e| CoreError::Codec(format!("{e:?}")))
    }

    fn decode_fec(
        &mut self,
        next_packet: &[u8],
        frame_samples: usize,
        out_f32: &mut [f32],
    ) -> Result<usize, CoreError> {
        self.inner
            .decode_fec(next_packet, frame_samples, out_f32)
            .map_err(|e| CoreError::Codec(format!("{e:?}")))
    }
}
