//! Live Windows/Desktop WASAPI voice client powered by `cpal` + `qoro-core`.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use clap::Args;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use qoro_core::{
    qoro_pull_playback_pcm, qoro_push_capture_pcm, AudioSettings, ConnectionState,
    EngineEventCallback, EngineStats, QoroEngine, RoomSnapshot, TalkMode, TransportMode,
};

#[derive(Debug, Args)]
pub struct JoinArgs {
    /// Server host or WebSocket URL (e.g., voice.example.com:443 or ws://127.0.0.1:18080/ws)
    #[arg(long)]
    pub server: String,

    /// Server shared secret (QORO_SERVER_SECRET)
    #[arg(long)]
    pub secret: String,

    /// Display name inside the room
    #[arg(long, default_value = "PC-Player")]
    pub name: String,

    /// Create a new room instead of joining
    #[arg(long, default_value_t = false)]
    pub create: bool,

    /// Room code to join (ignored when --create is set)
    #[arg(long)]
    pub room: Option<String>,

    /// Optional room PIN
    #[arg(long)]
    pub pin: Option<String>,

    /// Use Push-to-Talk mode instead of VAD
    #[arg(long, default_value_t = false)]
    pub ptt: bool,

    /// Disable RNNoise noise suppression
    #[arg(long, default_value_t = false)]
    pub no_rnnoise: bool,
}

struct CliCallback;

impl EngineEventCallback for CliCallback {
    fn on_connection_state(&self, state: ConnectionState, message: String) {
        println!("[STATE] {state:?}: {message}");
    }

    fn on_room_updated(&self, snapshot: RoomSnapshot) {
        let names: Vec<String> = snapshot
            .peers
            .iter()
            .map(|p| format!("{}#{} ({}%)", p.display_name, p.peer_id, p.volume_percent))
            .collect();
        println!(
            "[ROOM {}] you=#{} peers=[{}]",
            snapshot.room_code,
            snapshot.self_peer_id,
            names.join(", ")
        );
    }

    fn on_transport_changed(&self, mode: TransportMode) {
        println!("[TRANSPORT] {mode:?}");
    }

    fn on_audio_meter(&self, _rms_db: f32, _speaking: bool) {}

    fn on_stats(&self, stats: EngineStats) {
        println!(
            "[STATS] rtt={}ms jitter={}ms tx={:.1}kbps rx={:.1}kbps mode={:?}",
            stats.rtt_ms, stats.jitter_ms, stats.tx_kbps, stats.rx_kbps, stats.transport
        );
    }

    fn on_error(&self, message: String) {
        eprintln!("[ERROR] {message}");
    }
}

pub fn run_live(args: JoinArgs) -> anyhow::Result<()> {
    let mut settings = AudioSettings::default();
    if args.ptt {
        settings.talk_mode = TalkMode::PushToTalk;
    }
    if args.no_rnnoise {
        settings.noise_suppression_enabled = false;
    }

    let engine = Arc::new(QoroEngine::new(settings)?);
    engine.set_event_callback(Box::new(CliCallback));
    let handle = engine.audio_handle();

    let host = cpal::default_host();
    let in_dev = host
        .default_input_device()
        .ok_or_else(|| anyhow::anyhow!("no default input microphone device"))?;
    let out_dev = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("no default output audio device"))?;

    let in_supported = in_dev.default_input_config()?;
    let out_supported = out_dev.default_output_config()?;

    let in_rate = in_supported.sample_rate().0;
    let in_ch = in_supported.channels() as usize;
    let in_cfg: StreamConfig = in_supported.clone().into();

    let out_rate = out_supported.sample_rate().0;
    let out_ch = out_supported.channels() as usize;
    let out_cfg: StreamConfig = out_supported.clone().into();

    println!(
        "Audio I/O: in={} ({}Hz {}ch) | out={} ({}Hz {}ch)",
        in_dev.name().unwrap_or_default(),
        in_rate,
        in_ch,
        out_dev.name().unwrap_or_default(),
        out_rate,
        out_ch,
    );

    let err_fn = |err| eprintln!("[AUDIO STREAM ERROR] {err}");

    let in_stream = match in_supported.sample_format() {
        SampleFormat::F32 => in_dev.build_input_stream(
            &in_cfg,
            move |data: &[f32], _| push_resampled_f32(handle, data, in_ch, in_rate),
            err_fn,
            None,
        )?,
        SampleFormat::I16 => in_dev.build_input_stream(
            &in_cfg,
            move |data: &[i16], _| {
                let floats: Vec<f32> = data.iter().map(|&s| f32::from(s) / 32768.0).collect();
                push_resampled_f32(handle, &floats, in_ch, in_rate);
            },
            err_fn,
            None,
        )?,
        other => anyhow::bail!("unsupported input sample format: {other:?}"),
    };

    let out_stream = match out_supported.sample_format() {
        SampleFormat::F32 => out_dev.build_output_stream(
            &out_cfg,
            move |data: &mut [f32], _| pull_resampled_f32(handle, data, out_ch, out_rate),
            err_fn,
            None,
        )?,
        SampleFormat::I16 => out_dev.build_output_stream(
            &out_cfg,
            move |data: &mut [i16], _| {
                let mut tmp = vec![0.0f32; data.len()];
                pull_resampled_f32(handle, &mut tmp, out_ch, out_rate);
                for (dst, &src) in data.iter_mut().zip(tmp.iter()) {
                    *dst = (src * 32767.0).clamp(-32768.0, 32767.0) as i16;
                }
            },
            err_fn,
            None,
        )?,
        other => anyhow::bail!("unsupported output sample format: {other:?}"),
    };

    in_stream.play()?;
    out_stream.play()?;

    if args.create {
        engine.create_room(args.server, args.secret, args.name, args.pin, Some(8))?;
    } else {
        let code = args
            .room
            .ok_or_else(|| anyhow::anyhow!("--room <code> is required unless --create is set"))?;
        engine.join_room(args.server, args.secret, code, args.pin, args.name)?;
    }

    println!("Commands: [m] toggle mute | [p] toggle PTT | [q] quit");
    let muted = Arc::new(AtomicBool::new(false));
    let ptt_on = Arc::new(AtomicBool::new(false));
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(cmd) = line else { break };
        match cmd.trim() {
            "m" => {
                let next = !muted.load(Ordering::Relaxed);
                muted.store(next, Ordering::Relaxed);
                engine.set_self_muted(next);
                println!("Self muted = {next}");
            }
            "p" => {
                let next = !ptt_on.load(Ordering::Relaxed);
                ptt_on.store(next, Ordering::Relaxed);
                engine.set_ptt_active(next);
                println!("PTT active = {next}");
            }
            "q" => break,
            _ => {}
        }
    }

    engine.leave_room();
    Ok(())
}

fn push_resampled_f32(handle: u64, interleaved: &[f32], channels: usize, src_rate: u32) {
    let frames = interleaved.len() / channels.max(1);
    if frames == 0 {
        return;
    }
    let mut mono = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut sum = 0.0f32;
        for c in 0..channels {
            sum += interleaved[f * channels + c];
        }
        mono.push(sum / channels as f32);
    }

    let pcm_48k: Vec<i16> = if src_rate == 48_000 {
        mono.iter()
            .map(|&s| (s * 32767.0).clamp(-32768.0, 32767.0) as i16)
            .collect()
    } else {
        let out_len = ((frames as u64 * 48_000) / u64::from(src_rate.max(1))) as usize;
        (0..out_len.max(1))
            .map(|i| {
                let pos = (i as f64) * (frames as f64) / (out_len.max(1) as f64);
                let idx = (pos as usize).min(frames - 1);
                let next = (idx + 1).min(frames - 1);
                let frac = (pos - idx as f64) as f32;
                let s = mono[idx] * (1.0 - frac) + mono[next] * frac;
                (s * 32767.0).clamp(-32768.0, 32767.0) as i16
            })
            .collect()
    };

    unsafe {
        qoro_push_capture_pcm(handle, pcm_48k.as_ptr(), pcm_48k.len());
    }
}

fn pull_resampled_f32(handle: u64, out_interleaved: &mut [f32], channels: usize, dst_rate: u32) {
    let ch = channels.max(1);
    let out_frames = out_interleaved.len() / ch;
    if out_frames == 0 {
        return;
    }

    let needed_48k = if dst_rate == 48_000 {
        out_frames
    } else {
        (((out_frames as u64 * 48_000) / u64::from(dst_rate.max(1))) as usize).max(1)
    };

    let mut pcm_48k = vec![0i16; needed_48k];
    unsafe {
        qoro_pull_playback_pcm(handle, pcm_48k.as_mut_ptr(), pcm_48k.len());
    }

    for f in 0..out_frames {
        let sample_f32 = if dst_rate == 48_000 {
            f32::from(pcm_48k[f]) / 32768.0
        } else {
            let pos = (f as f64) * (needed_48k as f64) / (out_frames as f64);
            let idx = (pos as usize).min(needed_48k - 1);
            f32::from(pcm_48k[idx]) / 32768.0
        };
        for c in 0..ch {
            out_interleaved[f * ch + c] = sample_f32;
        }
    }
}
