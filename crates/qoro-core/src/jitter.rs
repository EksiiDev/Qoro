//! Per-peer adaptive jitter buffer with FEC recovery and PLC fallback.

use std::collections::BTreeMap;

/// Action returned when popping the next playback frame for a peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JitterPop {
    /// Decode the provided Opus packet normally.
    Decode(Vec<u8>),
    /// Packet is missing, but the next packet is present so try in-band FEC.
    DecodeFec(Vec<u8>),
    /// Packet is lost with no FEC available: run Opus PLC.
    Plc,
    /// Jitter buffer is still priming or peer is silent (DTX).
    Silence,
}

#[derive(Debug, Clone)]
struct QueuedPacket {
    payload: Vec<u8>,
    has_fec: bool,
}

/// Adaptive per-peer jitter buffer (20 ms to 80 ms target depth).
pub struct JitterBuffer {
    packets: BTreeMap<u32, QueuedPacket>,
    expected_seq: Option<u32>,
    primed: bool,
    consecutive_misses: usize,
    jitter_ms: f64,
    last_transit_ms: Option<i64>,
    target_frames: usize,
    max_target_frames: usize,
}

impl JitterBuffer {
    /// Creates an adaptive jitter buffer targeting between 1 (`20ms`) and `max_target_frames` (`4 = 80ms`).
    pub fn new(max_target_frames: usize) -> Self {
        Self {
            packets: BTreeMap::new(),
            expected_seq: None,
            primed: false,
            consecutive_misses: 0,
            jitter_ms: 0.0,
            last_transit_ms: None,
            target_frames: 1,
            max_target_frames: max_target_frames.clamp(2, 8),
        }
    }

    /// Inserts an incoming encrypted-verified packet and updates RFC 3550 jitter estimate.
    pub fn push(
        &mut self,
        seq_num: u32,
        send_ts_ms: u32,
        recv_ts_ms: u32,
        has_fec: bool,
        payload: Vec<u8>,
    ) {
        // RFC 3550 inter-arrival jitter estimator
        let transit = i64::from(recv_ts_ms) - i64::from(send_ts_ms);
        if let Some(prev) = self.last_transit_ms {
            let d = (transit - prev).abs() as f64;
            self.jitter_ms += (d - self.jitter_ms) / 16.0;
        }
        self.last_transit_ms = Some(transit);

        // Adapt target buffer depth between 1 and max_target_frames
        self.target_frames = if self.jitter_ms < 12.0 {
            1
        } else if self.jitter_ms < 28.0 {
            2
        } else if self.jitter_ms < 50.0 {
            3
        } else {
            self.max_target_frames
        };

        if let Some(expected) = self.expected_seq {
            // Drop packets that arrived after their playout slot
            if seq_num < expected && expected.saturating_sub(seq_num) < 10_000 {
                return;
            }
            // Handle huge sequence jump (e.g., sender restarted)
            if seq_num.saturating_sub(expected) > 500 {
                self.packets.clear();
                self.expected_seq = Some(seq_num);
                self.primed = false;
            }
        } else {
            self.expected_seq = Some(seq_num);
        }

        self.packets
            .insert(seq_num, QueuedPacket { payload, has_fec });

        // Prevent excessive latency accumulation by trimming stale head entries
        let cap = self.target_frames + 4;
        while self.packets.len() > cap {
            if let Some(&oldest_seq) = self.packets.keys().next() {
                self.packets.remove(&oldest_seq);
                self.expected_seq = Some(oldest_seq.saturating_add(1));
            } else {
                break;
            }
        }
    }

    /// Pops the next frame action (`Decode`, `DecodeFec`, `Plc`, or `Silence`).
    pub fn pop_next(&mut self) -> JitterPop {
        if self.packets.is_empty() && !self.primed {
            return JitterPop::Silence;
        }

        if !self.primed {
            if self.packets.len() < self.target_frames {
                return JitterPop::Silence;
            }
            if let Some(&first_seq) = self.packets.keys().next() {
                self.expected_seq = Some(first_seq);
            }
            self.primed = true;
            self.consecutive_misses = 0;
        }

        let seq = match self.expected_seq {
            Some(s) => s,
            None => return JitterPop::Silence,
        };

        if let Some(pkt) = self.packets.remove(&seq) {
            self.expected_seq = Some(seq.wrapping_add(1));
            self.consecutive_misses = 0;
            return JitterPop::Decode(pkt.payload);
        }

        // Current frame missing: if nothing else is queued and we already missed 3 frames,
        // sender likely entered DTX silence -> return to unprimed Silence (0% PLC noise).
        if self.packets.is_empty() {
            self.consecutive_misses += 1;
            if self.consecutive_misses > 2 {
                self.primed = false;
                self.expected_seq = None;
                return JitterPop::Silence;
            }
            self.expected_seq = Some(seq.wrapping_add(1));
            return JitterPop::Plc;
        }

        // Future packet is already buffered: check if next packet holds in-band FEC!
        let next_seq = seq.wrapping_add(1);
        self.expected_seq = Some(next_seq);
        self.consecutive_misses = 0;
        if let Some(next_pkt) = self.packets.get(&next_seq) {
            if next_pkt.has_fec && !next_pkt.payload.is_empty() {
                return JitterPop::DecodeFec(next_pkt.payload.clone());
            }
        }
        JitterPop::Plc
    }

    /// Current estimated network jitter in milliseconds.
    pub fn jitter_ms(&self) -> f64 {
        self.jitter_ms
    }

    /// Resets buffer state.
    pub fn clear(&mut self) {
        self.packets.clear();
        self.expected_seq = None;
        self.primed = false;
        self.consecutive_misses = 0;
    }
}
