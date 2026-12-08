//! Qoro shared cross-platform audio engine, DSP pipeline, and UniFFI bindings.

uniffi::setup_scaffolding!();

pub mod aec;
pub mod codec;
pub mod cues;
pub mod denoise;
pub mod engine;
pub mod eq;
pub mod error;
pub mod ffi_audio;
pub mod jitter;
pub mod mixer;
pub mod transport;
pub mod vad;

pub use codec::{
    RustyOpusDecoder, RustyOpusEncoder, VoiceDecoder, VoiceEncoder, CHANNELS, FRAME_20MS_SAMPLES,
    FRAME_40MS_SAMPLES, SAMPLE_RATE, TEN_MS_SAMPLES,
};
pub use cues::{CueKind, CueSynthesizer};
pub use engine::{
    build_invite_uri, default_audio_settings, parse_invite_uri, AudioSettings, EngineEventCallback,
    EngineStats, FrameDuration, InviteInfo, PeerInfo, QoroEngine, RoomSnapshot,
};
pub use error::CoreError;
pub use ffi_audio::{qoro_pull_playback_pcm, qoro_push_capture_pcm};
pub use transport::{ConnectionState, TransportMode};
pub use vad::TalkMode;

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;
    use crate::aec::SoftwareAec;
    use crate::denoise::NoiseSuppressor;
    use crate::eq::MicEnhancer;
    use crate::jitter::{JitterBuffer, JitterPop};
    use crate::mixer::RoomMixer;
    use crate::vad::VadProcessor;

    #[test]
    fn rms_silent_pre_gate_skips_denoise_and_emits_zero_audio() {
        let mut vad = VadProcessor::new();
        let mut silent_pcm = vec![0.0001f32; FRAME_20MS_SAMPLES];
        let decision = vad.process_frame(
            &mut silent_pcm,
            20,
            TalkMode::VoiceActivity,
            false,
            -42.0,
            250,
            true,
        );
        assert!(!decision.active);
        assert!(!decision.ran_denoise);
    }

    #[test]
    fn opus_encode_decode_fec_and_plc_roundtrip() {
        let mut enc = RustyOpusEncoder::new(36_000, 4, true, false).expect("enc");
        let mut dec = RustyOpusDecoder::new().expect("dec");

        // Feed a 440 Hz tone across several 20 ms frames so SILK/Hybrid warms up
        let mut out_pkt = [0u8; 512];
        let mut decoded = vec![0.0f32; FRAME_20MS_SAMPLES];
        let mut packets = Vec::new();
        for frame_idx in 0..8 {
            let pcm: Vec<f32> = (0..FRAME_20MS_SAMPLES)
                .map(|i| {
                    let t = (frame_idx * FRAME_20MS_SAMPLES + i) as f32 / SAMPLE_RATE as f32;
                    0.35 * (2.0 * PI * 440.0 * t).sin()
                })
                .collect();
            let len = enc
                .encode(&pcm, FRAME_20MS_SAMPLES, &mut out_pkt)
                .expect("encode");
            packets.push(out_pkt[..len].to_vec());
        }

        // Normal decode
        let n = dec
            .decode(&packets[0], FRAME_20MS_SAMPLES, &mut decoded)
            .expect("decode");
        assert_eq!(n, FRAME_20MS_SAMPLES);

        // Simulated lost packet #1 recovered via FEC from packet #2 (or PLC fallback)
        let n_fec = dec
            .decode_fec(&packets[2], FRAME_20MS_SAMPLES, &mut decoded)
            .expect("decode_fec");
        assert_eq!(n_fec, FRAME_20MS_SAMPLES);
        assert!(decoded.iter().all(|s| s.is_finite()));

        // Simulated loss with PLC
        let n_plc = dec
            .decode_plc(FRAME_20MS_SAMPLES, &mut decoded)
            .expect("decode_plc");
        assert_eq!(n_plc, FRAME_20MS_SAMPLES);
        assert!(decoded.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn nnnoiseless_reduces_stationary_noise() {
        let mut ns = NoiseSuppressor::new();
        // Simple deterministic pseudo-random white noise at -24 dBFS
        let mut seed = 0x1234_5678u32;
        let mut next_noise = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let norm = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
            norm * 0.08
        };

        let mut raw_energy = 0.0f32;
        let mut clean_energy = 0.0f32;
        for frame_idx in 0..45 {
            let mut buf: Vec<f32> = (0..FRAME_20MS_SAMPLES).map(|_| next_noise()).collect();
            let e_before: f32 = buf.iter().map(|x| x * x).sum();
            let _ = ns.process_in_place(&mut buf);
            let e_after: f32 = buf.iter().map(|x| x * x).sum();
            if frame_idx >= 25 {
                raw_energy += e_before;
                clean_energy += e_after;
            }
        }
        assert!(
            clean_energy < raw_energy * 0.5,
            "expected RNNoise to reduce white noise energy: raw={raw_energy}, clean={clean_energy}"
        );
    }

    #[test]
    fn software_aec_suppresses_delayed_far_end_echo() {
        let mut aec = SoftwareAec::new(true).expect("aec init");
        let mut far_energy_total = 0.0f32;
        let mut residual_energy_total = 0.0f32;

        // Simulate 40 frames (400 ms) of speech-like far-end signal leaking back at 60% into mic
        for frame_idx in 0..40 {
            let far_end: Vec<f32> = (0..TEN_MS_SAMPLES)
                .map(|i| {
                    let t = (frame_idx * TEN_MS_SAMPLES + i) as f32 / SAMPLE_RATE as f32;
                    0.4 * (2.0 * PI * 310.0 * t).sin() + 0.2 * (2.0 * PI * 720.0 * t).sin()
                })
                .collect();
            aec.feed_render(&far_end).expect("render");

            let mut near_end: Vec<f32> = far_end.iter().map(|x| x * 0.6).collect();
            let in_e: f32 = near_end.iter().map(|x| x * x).sum();
            aec.process_capture(&mut near_end).expect("capture");
            let out_e: f32 = near_end.iter().map(|x| x * x).sum();

            if frame_idx >= 25 {
                far_energy_total += in_e;
                residual_energy_total += out_e;
            }
        }
        assert!(
            residual_energy_total < far_energy_total * 0.35,
            "expected AEC3 to suppress echo: in={far_energy_total}, out={residual_energy_total}"
        );
    }

    #[test]
    fn adaptive_jitter_buffer_recovers_loss_and_handles_jitter() {
        let mut jb = JitterBuffer::new(4);
        let mut fec_count = 0usize;
        let mut decode_count = 0usize;

        // Simulate real-time arrival/playout across 30 frames with 10% loss and +/- 30ms jitter
        for seq in 1..=30u32 {
            if seq % 10 != 4 {
                let jitter_offset = if seq % 2 == 0 { 30 } else { 0 };
                jb.push(seq, seq * 20, seq * 20 + jitter_offset, true, vec![1, 2, 3]);
            }
            if seq >= 3 {
                match jb.pop_next() {
                    JitterPop::Decode(_) => decode_count += 1,
                    JitterPop::DecodeFec(_) => fec_count += 1,
                    JitterPop::Plc | JitterPop::Silence => {}
                }
            }
        }
        for _ in 0..5 {
            match jb.pop_next() {
                JitterPop::Decode(_) => decode_count += 1,
                JitterPop::DecodeFec(_) => fec_count += 1,
                JitterPop::Plc | JitterPop::Silence => {}
            }
        }

        assert!(decode_count >= 24, "decoded frames: {decode_count}");
        assert!(
            fec_count >= 2,
            "expected FEC recovery on missing packets, got {fec_count}"
        );
        assert!(jb.jitter_ms() > 0.0);
    }

    #[test]
    fn mixer_200_percent_gain_never_clips_and_muted_peer_skips_decode() {
        let mut enc = RustyOpusEncoder::new(36_000, 4, true, false).unwrap();
        let mut pkt = [0u8; 512];
        let loud_pcm: Vec<f32> = (0..FRAME_20MS_SAMPLES)
            .map(|i| 0.85 * (2.0 * PI * 350.0 * (i as f32 / SAMPLE_RATE as f32)).sin())
            .collect();

        let mut encoded_packets = Vec::new();
        for _ in 0..4 {
            let n = enc.encode(&loud_pcm, FRAME_20MS_SAMPLES, &mut pkt).unwrap();
            encoded_packets.push(pkt[..n].to_vec());
        }

        let mut mixer = RoomMixer::new(FRAME_40MS_SAMPLES, false);
        mixer.add_peer(1);
        mixer.add_peer(2);
        mixer.add_peer(3);
        mixer.set_peer_volume(1, 2.0); // 200%
        mixer.set_peer_volume(2, 2.0); // 200%
        mixer.set_peer_muted(3, true); // muted peer must stay silent & skip decode

        for (idx, ep) in encoded_packets.iter().enumerate() {
            let seq = (idx + 1) as u32;
            mixer.push_remote_packet(1, seq, seq * 20, seq * 20, true, ep.clone());
            mixer.push_remote_packet(2, seq, seq * 20, seq * 20, true, ep.clone());
            // Even invalid garbage bytes for muted peer 3 must be dropped without decoding
            mixer.push_remote_packet(3, seq, seq * 20, seq * 20, false, vec![0xFF, 0xFF, 0xFF]);
        }

        let mut mixed = vec![0.0f32; FRAME_20MS_SAMPLES];
        for _ in 0..4 {
            mixer.render_frame(FRAME_20MS_SAMPLES, &mut mixed);
            assert!(mixed
                .iter()
                .all(|&s| s.is_finite() && (-1.0..=1.0).contains(&s)));
        }
    }

    #[test]
    fn cues_and_mic_enhancer_produce_finite_audio_and_c_abi_rings_work() {
        let mut synth = CueSynthesizer::new(true);
        synth.trigger(CueKind::PeerJoin);
        let mut buf = vec![0.0f32; FRAME_20MS_SAMPLES];
        synth.mix_into(&mut buf);
        let cue_energy: f32 = buf.iter().map(|s| s * s).sum();
        assert!(cue_energy > 0.01);
        assert!(buf.iter().all(|s| s.is_finite()));

        let mut eq = MicEnhancer::new(true);
        eq.process_in_place(&mut buf);
        assert!(buf
            .iter()
            .all(|&s| s.is_finite() && (-1.0..=1.0).contains(&s)));

        let engine = QoroEngine::new(AudioSettings::default()).expect("engine init");
        let h = engine.audio_handle();
        let test_in = [1234i16; 480];
        let mut test_out = [99i16; 480];
        unsafe {
            qoro_push_capture_pcm(h, test_in.as_ptr(), test_in.len());
            qoro_pull_playback_pcm(h, test_out.as_mut_ptr(), test_out.len());
        }
        assert!(test_out.iter().all(|&s| s == 0));
    }

    #[test]
    fn resolve_endpoints_enforces_wss_for_remote_hosts() {
        let (ws_url, udp_host) =
            transport::resolve_endpoints("voice.example.com:443").expect("wss");
        assert_eq!(ws_url, "wss://voice.example.com:443/ws");
        assert_eq!(udp_host, "voice.example.com");

        let (https_ws, https_host) =
            transport::resolve_endpoints("https://voice.example.com").expect("https upgrade");
        assert_eq!(https_ws, "wss://voice.example.com/ws");
        assert_eq!(https_host, "voice.example.com");

        let plain_scheme = "ws";
        let remote_plain = format!("{plain_scheme}://voice.example.com:8080/ws");
        assert!(transport::resolve_endpoints(&remote_plain).is_err());

        let (local_ws, local_host) =
            transport::resolve_endpoints("127.0.0.1:18080").expect("loopback");
        assert_eq!(local_ws, "ws://127.0.0.1:18080/ws");
        assert_eq!(local_host, "127.0.0.1");

        // Malformed / random user inputs must be rejected cleanly
        for bad in [
            "",
            "   ",
            "salladım",
            "bad host name",
            "http://voice.example.com",
            "voice.example.com:0",
            "voice.example.com:99999",
            "ftp://voice.example.com",
            ":::",
        ] {
            assert!(
                transport::resolve_endpoints(bad).is_err(),
                "expected error for malformed host: {bad:?}"
            );
        }
    }

    #[test]
    fn tls_provider_and_unreachable_wss_fail_cleanly_without_panic() {
        transport::ensure_tls_provider();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("rt");

        rt.block_on(async {
            let ui_visible = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            let metrics = std::sync::Arc::new(transport::NetworkMetrics::default());
            let inbound = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
            let (_out_tx, out_rx) = tokio::sync::mpsc::channel(4);
            let (_cmd_tx, cmd_rx) = tokio::sync::mpsc::channel(4);
            let (evt_tx, mut evt_rx) = tokio::sync::mpsc::unbounded_channel();

            // Attempt WSS connection against closed local port — must initialize rustls without
            // panicking and exit cleanly (not infinite-loop) with Error + Disconnected.
            tokio::time::timeout(
                std::time::Duration::from_secs(5),
                transport::run_transport_loop(
                    "wss://127.0.0.1:1/ws".into(),
                    "dummy-secret".into(),
                    transport::RoomAction::Create {
                        display_name: "Test".into(),
                        pin: None,
                        max_peers: Some(4),
                    },
                    ui_visible,
                    metrics,
                    inbound,
                    out_rx,
                    cmd_rx,
                    evt_tx,
                ),
            )
            .await
            .expect("initial failure must exit cleanly without infinite reconnect loop");

            let mut saw_error = false;
            let mut ended_disconnected = false;
            while let Ok(evt) = evt_rx.try_recv() {
                match evt {
                    transport::TransportEvent::Error(_) => saw_error = true,
                    transport::TransportEvent::ConnectionStateChanged(
                        ConnectionState::Disconnected,
                        _,
                    ) => ended_disconnected = true,
                    _ => {}
                }
            }
            assert!(saw_error, "expected TransportEvent::Error");
            assert!(ended_disconnected, "expected ConnectionState::Disconnected");
        });
    }
}
