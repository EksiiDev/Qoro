//! Per-peer Opus decode, mute bypass, gain scaling (0-200%), and tanh soft-limiter mixer.

use std::collections::HashMap;

use crate::codec::{RustyOpusDecoder, VoiceDecoder};
use crate::cues::{CueKind, CueSynthesizer};
use crate::jitter::{JitterBuffer, JitterPop};

struct PeerAudioChannel {
    decoder: RustyOpusDecoder,
    jitter: JitterBuffer,
    gain: f32,
    muted: bool,
    decode_buf: Vec<f32>,
}

impl PeerAudioChannel {
    fn new(max_frame_samples: usize) -> Option<Self> {
        let decoder = RustyOpusDecoder::new().ok()?;
        Some(Self {
            decoder,
            jitter: JitterBuffer::new(4),
            gain: 1.0,
            muted: false,
            decode_buf: vec![0.0; max_frame_samples],
        })
    }
}

/// Mixes all active unmuted remote peers plus procedural audio cues into 48 kHz mono PCM.
pub struct RoomMixer {
    peers: HashMap<u16, PeerAudioChannel>,
    cues: CueSynthesizer,
    max_frame_samples: usize,
    avg_jitter_ms: f32,
}

impl RoomMixer {
    /// Creates a new room mixer with `max_frame_samples` (e.g., 1920 for 40 ms max frame).
    pub fn new(max_frame_samples: usize, cues_enabled: bool) -> Self {
        Self {
            peers: HashMap::new(),
            cues: CueSynthesizer::new(cues_enabled),
            max_frame_samples,
            avg_jitter_ms: 0.0,
        }
    }

    /// Registers a peer channel.
    pub fn add_peer(&mut self, peer_id: u16) {
        self.peers.entry(peer_id).or_insert_with(|| {
            PeerAudioChannel::new(self.max_frame_samples).expect("opus decoder")
        });
    }

    /// Removes a peer channel when they leave the room.
    pub fn remove_peer(&mut self, peer_id: u16) {
        self.peers.remove(&peer_id);
    }

    /// Clears all remote peer state (e.g. on room leave).
    pub fn clear_peers(&mut self) {
        self.peers.clear();
    }

    /// Sets per-peer output volume (`0.0..=2.0`, i.e., 0% to 200%).
    pub fn set_peer_volume(&mut self, peer_id: u16, gain: f32) {
        let clamped = gain.clamp(0.0, 2.0);
        let entry = self.peers.entry(peer_id).or_insert_with(|| {
            PeerAudioChannel::new(self.max_frame_samples).expect("opus decoder")
        });
        entry.gain = clamped;
    }

    /// Mutes/unmutes a specific peer; muted peers skip Opus decode completely (0% CPU).
    pub fn set_peer_muted(&mut self, peer_id: u16, muted: bool) {
        let entry = self.peers.entry(peer_id).or_insert_with(|| {
            PeerAudioChannel::new(self.max_frame_samples).expect("opus decoder")
        });
        entry.muted = muted;
        if muted {
            entry.jitter.clear();
        }
    }

    /// Toggles procedural cue playback.
    pub fn set_cues_enabled(&mut self, enabled: bool) {
        self.cues.set_enabled(enabled);
    }

    /// Triggers an audio cue if enabled.
    pub fn trigger_cue(&mut self, kind: CueKind) {
        self.cues.trigger(kind);
    }

    /// Pushes a verified remote Opus packet into the peer's jitter buffer.
    /// Returns immediately if the peer is locally muted (0% decode CPU).
    pub fn push_remote_packet(
        &mut self,
        peer_id: u16,
        seq_num: u32,
        send_ts_ms: u32,
        recv_ts_ms: u32,
        has_fec: bool,
        payload: Vec<u8>,
    ) {
        let ch = self.peers.entry(peer_id).or_insert_with(|| {
            PeerAudioChannel::new(self.max_frame_samples).expect("opus decoder")
        });
        if ch.muted {
            return;
        }
        ch.jitter
            .push(seq_num, send_ts_ms, recv_ts_ms, has_fec, payload);
    }

    /// Renders `frame_samples` of mixed audio into `out_f32` in `[-1.0, 1.0]`.
    pub fn render_frame(&mut self, frame_samples: usize, out_f32: &mut [f32]) {
        let len = frame_samples.min(out_f32.len());
        out_f32[..len].fill(0.0);

        let mut jitter_sum = 0.0f64;
        let mut jitter_count = 0usize;

        for ch in self.peers.values_mut() {
            jitter_sum += ch.jitter.jitter_ms();
            jitter_count += 1;

            if ch.muted || ch.gain <= 0.0001 {
                // Drain buffer without decoding to keep sequence state current while saving 100% CPU
                let _ = ch.jitter.pop_next();
                continue;
            }

            if ch.decode_buf.len() < len {
                ch.decode_buf.resize(len, 0.0);
            }

            let decoded_ok = match ch.jitter.pop_next() {
                JitterPop::Silence => false,
                JitterPop::Decode(pkt) => ch
                    .decoder
                    .decode(&pkt, len, &mut ch.decode_buf[..len])
                    .is_ok(),
                JitterPop::DecodeFec(next_pkt) => ch
                    .decoder
                    .decode_fec(&next_pkt, len, &mut ch.decode_buf[..len])
                    .is_ok(),
                JitterPop::Plc => ch
                    .decoder
                    .decode_plc(len, &mut ch.decode_buf[..len])
                    .is_ok(),
            };

            if decoded_ok {
                let g = ch.gain;
                for (dst, &src) in out_f32[..len].iter_mut().zip(ch.decode_buf[..len].iter()) {
                    *dst += src * g;
                }
            }
        }

        if jitter_count > 0 {
            self.avg_jitter_ms = (jitter_sum / jitter_count as f64) as f32;
        }

        self.cues.mix_into(&mut out_f32[..len]);

        // Smooth soft-limiter preventing digital clipping when multiple peers are at 200% gain
        for s in &mut out_f32[..len] {
            *s = soft_limit(*s);
        }
    }

    /// Average estimated network jitter across active peers in milliseconds.
    pub fn avg_jitter_ms(&self) -> f32 {
        self.avg_jitter_ms
    }
}

/// Smooth soft-limiter preserving transparency below 0.85 while clamping cleanly within `[-1.0, 1.0]`.
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    let abs = x.abs();
    if abs <= 0.85 {
        x
    } else {
        let sign = x.signum();
        let excess = abs - 0.85;
        sign * (0.85 + 0.15 * (excess / 0.15).tanh())
    }
}
