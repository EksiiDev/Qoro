//! UniFFI control surface and audio worker orchestration for `QoroEngine`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use qoro_protocol::{InviteUri, MAX_PAYLOAD_SIZE};
use ringbuf::traits::{Consumer, Observer, Producer};
use tokio::sync::mpsc;

use crate::aec::SoftwareAec;
use crate::codec::{RustyOpusEncoder, VoiceEncoder, FRAME_20MS_SAMPLES, FRAME_40MS_SAMPLES};
use crate::cues::CueKind;
use crate::eq::MicEnhancer;
use crate::error::CoreError;
use crate::ffi_audio::EngineAudioBridge;
use crate::mixer::RoomMixer;
use crate::transport::{
    ensure_tls_provider, run_transport_loop, ConnectionState, InboundAudioPacket, NetworkMetrics,
    OutboundAudioPacket, RoomAction, TransportCommand, TransportEvent, TransportMode,
};
use crate::vad::{TalkMode, VadProcessor};

/// Opus packetization interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FrameDuration {
    /// 20 ms frames (50 pkt/s while talking — lowest latency).
    Ms20,
    /// 40 ms frames (25 pkt/s while talking — coolest modem/battery).
    Ms40,
}

impl FrameDuration {
    /// Number of 48 kHz mono samples per frame.
    pub fn samples(self) -> usize {
        match self {
            Self::Ms20 => FRAME_20MS_SAMPLES,
            Self::Ms40 => FRAME_40MS_SAMPLES,
        }
    }

    /// Frame length in milliseconds.
    pub fn millis(self) -> u32 {
        match self {
            Self::Ms20 => 20,
            Self::Ms40 => 40,
        }
    }
}

/// Runtime-tunable audio processing and Opus settings.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AudioSettings {
    pub bitrate_kbps: u32,
    pub complexity: u8,
    pub frame_duration: FrameDuration,
    pub talk_mode: TalkMode,
    pub vad_threshold_db: f32,
    pub vad_hangover_ms: u32,
    pub dtx_enabled: bool,
    pub fec_enabled: bool,
    pub noise_suppression_enabled: bool,
    pub software_aec_enabled: bool,
    pub mic_enhancer_enabled: bool,
    pub audio_cues_enabled: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            bitrate_kbps: 36,
            complexity: 4,
            frame_duration: FrameDuration::Ms20,
            talk_mode: TalkMode::VoiceActivity,
            vad_threshold_db: -42.0,
            vad_hangover_ms: 250,
            dtx_enabled: true,
            fec_enabled: true,
            noise_suppression_enabled: true,
            software_aec_enabled: false,
            mic_enhancer_enabled: false,
            audio_cues_enabled: true,
        }
    }
}

/// Participant metadata exposed to native Kotlin/Swift UI.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PeerInfo {
    pub peer_id: u16,
    pub display_name: String,
    pub muted_by_self: bool,
    pub speaking: bool,
    pub local_muted: bool,
    pub volume_percent: u32,
}

/// Snapshot of the current room and its participants.
#[derive(Debug, Clone, uniffi::Record)]
pub struct RoomSnapshot {
    pub room_code: String,
    pub self_peer_id: u16,
    pub peers: Vec<PeerInfo>,
}

/// Live network telemetry exposed to UI when visible.
#[derive(Debug, Clone, uniffi::Record)]
pub struct EngineStats {
    pub rtt_ms: u32,
    pub jitter_ms: u32,
    pub tx_kbps: f32,
    pub rx_kbps: f32,
    pub transport: TransportMode,
}

/// Parsed `qoro://join?...` invitation parameters.
#[derive(Debug, Clone, uniffi::Record)]
pub struct InviteInfo {
    pub host: String,
    pub secret: String,
    pub room: String,
    pub pin: Option<String>,
}

/// Callback implemented by Kotlin / Swift UI to receive engine updates.
#[uniffi::export(callback_interface)]
pub trait EngineEventCallback: Send + Sync {
    fn on_connection_state(&self, state: ConnectionState, message: String);
    fn on_room_updated(&self, snapshot: RoomSnapshot);
    fn on_transport_changed(&self, mode: TransportMode);
    fn on_audio_meter(&self, rms_db: f32, speaking: bool);
    fn on_stats(&self, stats: EngineStats);
    fn on_error(&self, message: String);
}

#[derive(Default)]
struct PeerLocalPrefs {
    local_muted: bool,
    volume_percent: u32,
}

enum EngineAudioCmd {
    UpdateSettings(AudioSettings),
    SetPeerVolume(u16, f32),
    SetPeerMuted(u16, bool),
    TriggerCue(CueKind),
    AddPeer(u16),
    RemovePeer(u16),
    ClearPeers,
    Shutdown,
}

struct SharedEngineState {
    settings: Mutex<AudioSettings>,
    ui_visible: Arc<AtomicBool>,
    self_muted: Arc<AtomicBool>,
    ptt_active: Arc<AtomicBool>,
    is_speaking: Arc<AtomicBool>,
    peer_prefs: Mutex<HashMap<u16, PeerLocalPrefs>>,
    room_code: Mutex<String>,
    self_peer_id: Mutex<u16>,
    peers: Mutex<HashMap<u16, PeerInfo>>,
    transport_mode: Mutex<TransportMode>,
    network_metrics: Arc<NetworkMetrics>,
}

/// Main Qoro engine controlling the real-time audio worker and network transport.
#[derive(uniffi::Object)]
pub struct QoroEngine {
    audio_handle: u64,
    shared: Arc<SharedEngineState>,
    callback: Arc<Mutex<Option<Arc<dyn EngineEventCallback>>>>,
    audio_cmd_tx: mpsc::UnboundedSender<EngineAudioCmd>,
    outbound_audio_tx: Arc<Mutex<Option<mpsc::Sender<OutboundAudioPacket>>>>,
    inbound_audio_queue: Arc<Mutex<Vec<InboundAudioPacket>>>,
    transport_cmd_tx: Mutex<Option<mpsc::Sender<TransportCommand>>>,
    session_gen: Arc<AtomicU64>,
    runtime: tokio::runtime::Runtime,
    audio_thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

#[uniffi::export]
impl QoroEngine {
    /// Creates a new engine instance and allocates its lock-free C-ABI audio bridge.
    #[uniffi::constructor]
    pub fn new(settings: AudioSettings) -> Result<Self, CoreError> {
        ensure_tls_provider();

        let encoder = RustyOpusEncoder::new(
            (settings.bitrate_kbps.clamp(12, 96) * 1000) as i32,
            i32::from(settings.complexity.min(10)),
            settings.fec_enabled,
            settings.dtx_enabled,
        )?;

        let bridge = EngineAudioBridge::allocate()?;
        let audio_handle = bridge.handle;

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("qoro-net")
            .enable_all()
            .build()
            .map_err(|e| CoreError::Network(format!("tokio init failed: {e}")))?;

        let shared = Arc::new(SharedEngineState {
            settings: Mutex::new(settings.clone()),
            ui_visible: Arc::new(AtomicBool::new(true)),
            self_muted: Arc::new(AtomicBool::new(false)),
            ptt_active: Arc::new(AtomicBool::new(false)),
            is_speaking: Arc::new(AtomicBool::new(false)),
            peer_prefs: Mutex::new(HashMap::new()),
            room_code: Mutex::new(String::new()),
            self_peer_id: Mutex::new(0),
            peers: Mutex::new(HashMap::new()),
            transport_mode: Mutex::new(TransportMode::Disconnected),
            network_metrics: Arc::new(NetworkMetrics::default()),
        });

        let callback: Arc<Mutex<Option<Arc<dyn EngineEventCallback>>>> = Arc::new(Mutex::new(None));
        let (audio_cmd_tx, audio_cmd_rx) = mpsc::unbounded_channel();
        let outbound_audio_tx: Arc<Mutex<Option<mpsc::Sender<OutboundAudioPacket>>>> =
            Arc::new(Mutex::new(None));
        let inbound_audio_queue = Arc::new(Mutex::new(Vec::with_capacity(64)));

        let thread_handle = spawn_audio_worker(
            bridge,
            encoder,
            settings,
            Arc::clone(&shared),
            Arc::clone(&callback),
            audio_cmd_rx,
            Arc::clone(&outbound_audio_tx),
            Arc::clone(&inbound_audio_queue),
        )?;

        Ok(Self {
            audio_handle,
            shared,
            callback,
            audio_cmd_tx,
            outbound_audio_tx,
            inbound_audio_queue,
            transport_cmd_tx: Mutex::new(None),
            session_gen: Arc::new(AtomicU64::new(0)),
            runtime,
            audio_thread: Mutex::new(Some(thread_handle)),
        })
    }

    /// Registers the UI callback listener (Kotlin / Swift).
    pub fn set_event_callback(&self, cb: Box<dyn EngineEventCallback>) {
        let arc_cb: Arc<dyn EngineEventCallback> = Arc::from(cb);
        if let Ok(mut guard) = self.callback.lock() {
            *guard = Some(arc_cb);
        }
    }

    /// Returns the opaque handle passed to C-ABI `qoro_push_capture_pcm` / `qoro_pull_playback_pcm`.
    pub fn audio_handle(&self) -> u64 {
        self.audio_handle
    }

    /// Connects to a Qoro server and creates a new room.
    pub fn create_room(
        &self,
        server_addr: String,
        server_secret: String,
        display_name: String,
        pin: Option<String>,
        max_peers: Option<u8>,
    ) -> Result<(), CoreError> {
        self.start_session(
            server_addr,
            server_secret,
            RoomAction::Create {
                display_name,
                pin,
                max_peers,
            },
        )
    }

    /// Connects to a Qoro server and joins an existing room.
    pub fn join_room(
        &self,
        server_addr: String,
        server_secret: String,
        room_code: String,
        pin: Option<String>,
        display_name: String,
    ) -> Result<(), CoreError> {
        self.start_session(
            server_addr,
            server_secret,
            RoomAction::Join {
                room_code,
                pin,
                display_name,
            },
        )
    }

    /// Disconnects gracefully from the active room and server.
    pub fn leave_room(&self) {
        self.session_gen.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut tx_guard) = self.transport_cmd_tx.lock() {
            if let Some(tx) = tx_guard.take() {
                let _ = tx.try_send(TransportCommand::Disconnect);
            }
        }
        if let Ok(mut out_guard) = self.outbound_audio_tx.lock() {
            *out_guard = None;
        }
        if let Ok(mut peers) = self.shared.peers.lock_or_clear(&self.shared) {
            peers.clear();
        }
        let _ = self.audio_cmd_tx.send(EngineAudioCmd::ClearPeers);
    }

    /// Updates audio processing and Opus settings dynamically without dropping the room.
    pub fn update_settings(&self, settings: AudioSettings) {
        if let Ok(mut s) = self.shared.settings.lock() {
            *s = settings.clone();
        }
        let _ = self
            .audio_cmd_tx
            .send(EngineAudioCmd::UpdateSettings(settings));
    }

    /// Notifies the engine whether UI is currently visible.
    /// When `false` (game in foreground), meter/stats UI emission stops completely (0% UI CPU).
    pub fn set_ui_visible(&self, visible: bool) {
        self.shared.ui_visible.store(visible, Ordering::Relaxed);
    }

    /// Mutes or unmutes local microphone capture.
    pub fn set_self_muted(&self, muted: bool) {
        let prev = self.shared.self_muted.swap(muted, Ordering::SeqCst);
        if prev != muted {
            let _ = self.audio_cmd_tx.send(EngineAudioCmd::TriggerCue(if muted {
                CueKind::Mute
            } else {
                CueKind::Unmute
            }));
            let speaking = if muted {
                self.shared.is_speaking.store(false, Ordering::Relaxed);
                false
            } else {
                self.shared.is_speaking.load(Ordering::Relaxed)
            };
            self.send_transport_state(muted, speaking);
        }
    }

    /// Updates Push-to-Talk active state.
    pub fn set_ptt_active(&self, active: bool) {
        let prev = self.shared.ptt_active.swap(active, Ordering::SeqCst);
        if prev != active && active && !self.shared.self_muted.load(Ordering::Relaxed) {
            let _ = self
                .audio_cmd_tx
                .send(EngineAudioCmd::TriggerCue(CueKind::PttOn));
        }
    }

    /// Sets per-participant playback volume (`0..=200` percent).
    pub fn set_peer_volume(&self, peer_id: u16, volume_percent: u32) {
        let clamped = volume_percent.min(200);
        if let Ok(mut prefs) = self.shared.peer_prefs.lock() {
            let entry = prefs.entry(peer_id).or_insert(PeerLocalPrefs {
                local_muted: false,
                volume_percent: 100,
            });
            entry.volume_percent = clamped;
        }
        if let Ok(mut peers) = self.shared.peers.lock() {
            if let Some(p) = peers.get_mut(&peer_id) {
                p.volume_percent = clamped;
            }
        }
        let gain = clamped as f32 / 100.0;
        let _ = self
            .audio_cmd_tx
            .send(EngineAudioCmd::SetPeerVolume(peer_id, gain));
        self.emit_room_snapshot();
    }

    /// Locally mutes/unmutes a participant (skips Opus decode for that peer -> 0% CPU).
    pub fn set_peer_muted(&self, peer_id: u16, muted: bool) {
        if let Ok(mut prefs) = self.shared.peer_prefs.lock() {
            let entry = prefs.entry(peer_id).or_insert(PeerLocalPrefs {
                local_muted: false,
                volume_percent: 100,
            });
            entry.local_muted = muted;
        }
        if let Ok(mut peers) = self.shared.peers.lock() {
            if let Some(p) = peers.get_mut(&peer_id) {
                p.local_muted = muted;
            }
        }
        let _ = self
            .audio_cmd_tx
            .send(EngineAudioCmd::SetPeerMuted(peer_id, muted));
        self.emit_room_snapshot();
    }
}

impl QoroEngine {
    fn start_session(
        &self,
        server_addr: String,
        server_secret: String,
        action: RoomAction,
    ) -> Result<(), CoreError> {
        self.leave_room();
        let my_gen = self.session_gen.fetch_add(1, Ordering::SeqCst) + 1;

        let (out_tx, out_rx) = mpsc::channel::<OutboundAudioPacket>(32);
        let (cmd_tx, cmd_rx) = mpsc::channel::<TransportCommand>(32);
        let (evt_tx, mut evt_rx) = mpsc::unbounded_channel::<TransportEvent>();

        if let Ok(mut guard) = self.outbound_audio_tx.lock() {
            *guard = Some(out_tx);
        }
        if let Ok(mut guard) = self.transport_cmd_tx.lock() {
            *guard = Some(cmd_tx);
        }

        let shared = Arc::clone(&self.shared);
        let callback = Arc::clone(&self.callback);
        let audio_cmd_tx = self.audio_cmd_tx.clone();
        let ui_visible = Arc::clone(&self.shared.ui_visible);
        let metrics = Arc::clone(&self.shared.network_metrics);
        let inbound = Arc::clone(&self.inbound_audio_queue);
        let session_gen = Arc::clone(&self.session_gen);

        self.runtime.spawn(async move {
            run_transport_loop(
                server_addr,
                server_secret,
                action,
                ui_visible,
                metrics,
                inbound,
                out_rx,
                cmd_rx,
                evt_tx,
            )
            .await;
        });

        self.runtime.spawn(async move {
            while let Some(evt) = evt_rx.recv().await {
                if session_gen.load(Ordering::SeqCst) != my_gen {
                    break;
                }
                dispatch_transport_event(evt, &shared, &callback, &audio_cmd_tx);
            }
        });

        Ok(())
    }

    fn send_transport_state(&self, muted: bool, speaking: bool) {
        if let Ok(guard) = self.transport_cmd_tx.lock() {
            if let Some(tx) = guard.as_ref() {
                let _ = tx.try_send(TransportCommand::UpdateSelfState { muted, speaking });
            }
        }
    }

    fn emit_room_snapshot(&self) {
        emit_snapshot(&self.shared, &self.callback);
    }
}

impl Drop for QoroEngine {
    fn drop(&mut self) {
        self.leave_room();
        let _ = self.audio_cmd_tx.send(EngineAudioCmd::Shutdown);
        if let Ok(mut guard) = self.audio_thread.lock() {
            if let Some(jh) = guard.take() {
                let _ = jh.join();
            }
        }
    }
}

trait ClearHelper {
    fn lock_or_clear(
        &self,
        shared: &SharedEngineState,
    ) -> Result<std::sync::MutexGuard<'_, HashMap<u16, PeerInfo>>, ()>;
}

impl ClearHelper for Mutex<HashMap<u16, PeerInfo>> {
    fn lock_or_clear(
        &self,
        shared: &SharedEngineState,
    ) -> Result<std::sync::MutexGuard<'_, HashMap<u16, PeerInfo>>, ()> {
        if let Ok(mut rc) = shared.room_code.lock() {
            rc.clear();
        }
        if let Ok(mut id) = shared.self_peer_id.lock() {
            *id = 0;
        }
        self.lock().map_err(|_| ())
    }
}

fn dispatch_transport_event(
    evt: TransportEvent,
    shared: &Arc<SharedEngineState>,
    callback: &Arc<Mutex<Option<Arc<dyn EngineEventCallback>>>>,
    audio_cmd_tx: &mpsc::UnboundedSender<EngineAudioCmd>,
) {
    match evt {
        TransportEvent::ConnectionStateChanged(st, msg) => {
            if let Ok(guard) = callback.lock() {
                if let Some(cb) = guard.as_ref() {
                    cb.on_connection_state(st, msg);
                }
            }
        }
        TransportEvent::TransportModeChanged(mode) => {
            if let Ok(mut guard) = shared.transport_mode.lock() {
                *guard = mode;
            }
            if let Ok(guard) = callback.lock() {
                if let Some(cb) = guard.as_ref() {
                    cb.on_transport_changed(mode);
                }
            }
        }
        TransportEvent::RoomJoined {
            room_code,
            self_peer_id,
            peers,
        } => {
            if let Ok(mut rc) = shared.room_code.lock() {
                *rc = room_code;
            }
            if let Ok(mut id) = shared.self_peer_id.lock() {
                *id = self_peer_id;
            }
            let _ = audio_cmd_tx.send(EngineAudioCmd::ClearPeers);
            if let Ok(mut map) = shared.peers.lock() {
                map.clear();
                let prefs = shared.peer_prefs.lock().ok();
                for p in peers {
                    let (local_muted, volume_percent) = prefs
                        .as_ref()
                        .and_then(|pr| pr.get(&p.peer_id))
                        .map(|pr| (pr.local_muted, pr.volume_percent))
                        .unwrap_or((false, 100));
                    map.insert(
                        p.peer_id,
                        PeerInfo {
                            peer_id: p.peer_id,
                            display_name: p.display_name,
                            muted_by_self: p.muted,
                            speaking: p.speaking,
                            local_muted,
                            volume_percent,
                        },
                    );
                    if p.peer_id != self_peer_id {
                        let _ = audio_cmd_tx.send(EngineAudioCmd::AddPeer(p.peer_id));
                        let _ =
                            audio_cmd_tx.send(EngineAudioCmd::SetPeerMuted(p.peer_id, local_muted));
                        let _ = audio_cmd_tx.send(EngineAudioCmd::SetPeerVolume(
                            p.peer_id,
                            volume_percent as f32 / 100.0,
                        ));
                    }
                }
            }
            emit_snapshot(shared, callback);
        }
        TransportEvent::PeerJoined(p) => {
            if let Ok(mut map) = shared.peers.lock() {
                let prefs = shared.peer_prefs.lock().ok();
                let (local_muted, volume_percent) = prefs
                    .as_ref()
                    .and_then(|pr| pr.get(&p.peer_id))
                    .map(|pr| (pr.local_muted, pr.volume_percent))
                    .unwrap_or((false, 100));
                map.insert(
                    p.peer_id,
                    PeerInfo {
                        peer_id: p.peer_id,
                        display_name: p.display_name,
                        muted_by_self: p.muted,
                        speaking: p.speaking,
                        local_muted,
                        volume_percent,
                    },
                );
                let _ = audio_cmd_tx.send(EngineAudioCmd::AddPeer(p.peer_id));
                let _ = audio_cmd_tx.send(EngineAudioCmd::SetPeerMuted(p.peer_id, local_muted));
                let _ = audio_cmd_tx.send(EngineAudioCmd::SetPeerVolume(
                    p.peer_id,
                    volume_percent as f32 / 100.0,
                ));
            }
            emit_snapshot(shared, callback);
        }
        TransportEvent::PeerLeft(pid) => {
            if let Ok(mut map) = shared.peers.lock() {
                map.remove(&pid);
            }
            let _ = audio_cmd_tx.send(EngineAudioCmd::RemovePeer(pid));
            emit_snapshot(shared, callback);
        }
        TransportEvent::PeerStateChanged {
            peer_id,
            muted,
            speaking,
        } => {
            if let Ok(mut map) = shared.peers.lock() {
                if let Some(p) = map.get_mut(&peer_id) {
                    p.muted_by_self = muted;
                    p.speaking = speaking;
                }
            }
            emit_snapshot(shared, callback);
        }
        TransportEvent::AudioCue(cue) => {
            let _ = audio_cmd_tx.send(EngineAudioCmd::TriggerCue(cue));
        }
        TransportEvent::Error(msg) => {
            if let Ok(guard) = callback.lock() {
                if let Some(cb) = guard.as_ref() {
                    cb.on_error(msg);
                }
            }
        }
    }
}

fn emit_snapshot(
    shared: &Arc<SharedEngineState>,
    callback: &Arc<Mutex<Option<Arc<dyn EngineEventCallback>>>>,
) {
    let room_code = shared
        .room_code
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let self_peer_id = shared.self_peer_id.lock().map(|g| *g).unwrap_or(0);
    let mut peers: Vec<PeerInfo> = shared
        .peers
        .lock()
        .map(|g| g.values().cloned().collect())
        .unwrap_or_default();
    peers.sort_by_key(|p| p.peer_id);

    let snap = RoomSnapshot {
        room_code,
        self_peer_id,
        peers,
    };
    if let Ok(guard) = callback.lock() {
        if let Some(cb) = guard.as_ref() {
            cb.on_room_updated(snap);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_audio_worker(
    mut bridge: EngineAudioBridge,
    mut encoder: RustyOpusEncoder,
    mut settings: AudioSettings,
    shared: Arc<SharedEngineState>,
    callback: Arc<Mutex<Option<Arc<dyn EngineEventCallback>>>>,
    mut cmd_rx: mpsc::UnboundedReceiver<EngineAudioCmd>,
    outbound_tx_slot: Arc<Mutex<Option<mpsc::Sender<OutboundAudioPacket>>>>,
    inbound_queue: Arc<Mutex<Vec<InboundAudioPacket>>>,
) -> Result<std::thread::JoinHandle<()>, CoreError> {
    std::thread::Builder::new()
        .name("qoro-dsp".to_string())
        .spawn(move || {
            let mut vad = VadProcessor::new();
            let mut aec = SoftwareAec::new(settings.software_aec_enabled).unwrap_or_else(|e| {
                tracing::warn!("software AEC init fallback: {e}");
                SoftwareAec::disabled()
            });
            let mut enhancer = MicEnhancer::new(settings.mic_enhancer_enabled);
            let mut mixer = RoomMixer::new(FRAME_40MS_SAMPLES, settings.audio_cues_enabled);

            let mut cap_i16 = vec![0i16; FRAME_40MS_SAMPLES];
            let mut cap_f32 = vec![0.0f32; FRAME_40MS_SAMPLES];
            let mut play_f32 = vec![0.0f32; FRAME_40MS_SAMPLES];
            let mut play_i16 = vec![0i16; FRAME_40MS_SAMPLES];
            let mut opus_out = [0u8; MAX_PAYLOAD_SIZE];

            let start = Instant::now();
            let mut last_meter_emit = Instant::now();
            let mut last_stats_emit = Instant::now();
            let mut was_speaking = false;

            loop {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        EngineAudioCmd::UpdateSettings(new_s) => {
                            encoder.set_bitrate((new_s.bitrate_kbps * 1000) as i32);
                            encoder.set_complexity(i32::from(new_s.complexity));
                            encoder.set_fec(new_s.fec_enabled);
                            encoder.set_dtx(new_s.dtx_enabled);
                            let _ = aec.set_enabled(new_s.software_aec_enabled);
                            enhancer.set_enabled(new_s.mic_enhancer_enabled);
                            mixer.set_cues_enabled(new_s.audio_cues_enabled);
                            settings = new_s;
                        }
                        EngineAudioCmd::SetPeerVolume(pid, gain) => {
                            mixer.set_peer_volume(pid, gain);
                        }
                        EngineAudioCmd::SetPeerMuted(pid, m) => {
                            mixer.set_peer_muted(pid, m);
                        }
                        EngineAudioCmd::TriggerCue(cue) => mixer.trigger_cue(cue),
                        EngineAudioCmd::AddPeer(pid) => mixer.add_peer(pid),
                        EngineAudioCmd::RemovePeer(pid) => mixer.remove_peer(pid),
                        EngineAudioCmd::ClearPeers => {
                            mixer.clear_peers();
                            bridge.reset_rings();
                        }
                        EngineAudioCmd::Shutdown => return,
                    }
                }

                // Drain inbound encrypted-verified Opus frames into per-peer jitter buffers
                if let Ok(mut q) = inbound_queue.lock() {
                    for pkt in q.drain(..) {
                        mixer.push_remote_packet(
                            pkt.sender_peer_id,
                            pkt.seq_num,
                            pkt.send_ts_ms,
                            pkt.recv_ts_ms,
                            pkt.has_fec,
                            pkt.opus_payload,
                        );
                    }
                }

                let frame_samples = settings.frame_duration.samples();
                let frame_ms = settings.frame_duration.millis();

                // Process playback when playback ring has room (keep ~2 frames buffered)
                if bridge.playback_prod.vacant_len() >= frame_samples {
                    mixer.render_frame(frame_samples, &mut play_f32[..frame_samples]);
                    if settings.software_aec_enabled {
                        let _ = aec.feed_render(&play_f32[..frame_samples]);
                    }
                    for (dst, &src) in play_i16[..frame_samples]
                        .iter_mut()
                        .zip(play_f32[..frame_samples].iter())
                    {
                        *dst = (src * 32767.0).clamp(-32768.0, 32767.0) as i16;
                    }
                    let _ = bridge.playback_prod.push_slice(&play_i16[..frame_samples]);
                }

                // Process capture whenever at least one full Opus frame is ready
                while bridge.capture_cons.occupied_len() >= frame_samples {
                    let read = bridge.capture_cons.pop_slice(&mut cap_i16[..frame_samples]);
                    if read < frame_samples {
                        break;
                    }

                    let self_muted = shared.self_muted.load(Ordering::Relaxed);
                    if self_muted {
                        if was_speaking {
                            was_speaking = false;
                            shared.is_speaking.store(false, Ordering::Relaxed);
                        }
                        continue;
                    }

                    for (dst, &src) in cap_f32[..frame_samples]
                        .iter_mut()
                        .zip(cap_i16[..frame_samples].iter())
                    {
                        *dst = f32::from(src) / 32768.0;
                    }

                    if settings.software_aec_enabled {
                        let _ = aec.process_capture(&mut cap_f32[..frame_samples]);
                    }
                    if settings.mic_enhancer_enabled {
                        enhancer.process_in_place(&mut cap_f32[..frame_samples]);
                    }

                    let ptt_active = shared.ptt_active.load(Ordering::Relaxed);
                    let decision = vad.process_frame(
                        &mut cap_f32[..frame_samples],
                        frame_ms,
                        settings.talk_mode,
                        ptt_active,
                        settings.vad_threshold_db,
                        settings.vad_hangover_ms,
                        settings.noise_suppression_enabled,
                    );

                    shared.is_speaking.store(decision.active, Ordering::Relaxed);
                    was_speaking = decision.active;

                    // Emit dB meter ONLY when UI is visible (0% UI CPU during gaming!)
                    if shared.ui_visible.load(Ordering::Relaxed)
                        && last_meter_emit.elapsed() >= Duration::from_millis(66)
                    {
                        last_meter_emit = Instant::now();
                        if let Ok(guard) = callback.lock() {
                            if let Some(cb) = guard.as_ref() {
                                cb.on_audio_meter(decision.rms_db, decision.active);
                            }
                        }
                    }

                    if decision.active || !settings.dtx_enabled {
                        if let Ok(encoded_len) =
                            encoder.encode(&cap_f32[..frame_samples], frame_samples, &mut opus_out)
                        {
                            // With DTX enabled, rusty-opus outputs 1-byte TOC frames for silence
                            let is_dtx_only = settings.dtx_enabled && encoded_len <= 1;
                            if !is_dtx_only {
                                if let Ok(tx_guard) = outbound_tx_slot.lock() {
                                    if let Some(tx) = tx_guard.as_ref() {
                                        let _ = tx.try_send(OutboundAudioPacket {
                                            opus_payload: opus_out[..encoded_len].to_vec(),
                                            has_fec: settings.fec_enabled,
                                            is_ptt: settings.talk_mode == TalkMode::PushToTalk,
                                            is_speaking: decision.active,
                                            timestamp_ms: start.elapsed().as_millis() as u32,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }

                // Emit network telemetry at 1 Hz ONLY when UI is visible
                if shared.ui_visible.load(Ordering::Relaxed)
                    && last_stats_emit.elapsed() >= Duration::from_secs(1)
                {
                    let elapsed = last_stats_emit.elapsed().as_secs_f32().max(0.001);
                    last_stats_emit = Instant::now();
                    let tx_bytes = shared
                        .network_metrics
                        .tx_bytes_accum
                        .swap(0, Ordering::Relaxed);
                    let rx_bytes = shared
                        .network_metrics
                        .rx_bytes_accum
                        .swap(0, Ordering::Relaxed);
                    let rtt_ms = shared.network_metrics.rtt_ms.load(Ordering::Relaxed);
                    let transport = shared
                        .transport_mode
                        .lock()
                        .map(|g| *g)
                        .unwrap_or(TransportMode::Disconnected);
                    if let Ok(guard) = callback.lock() {
                        if let Some(cb) = guard.as_ref() {
                            cb.on_stats(EngineStats {
                                rtt_ms,
                                jitter_ms: mixer.avg_jitter_ms().round() as u32,
                                tx_kbps: (tx_bytes as f32 * 8.0 / 1000.0) / elapsed,
                                rx_kbps: (rx_bytes as f32 * 8.0 / 1000.0) / elapsed,
                                transport,
                            });
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(5));
            }
        })
        .map_err(|e| CoreError::Network(format!("spawn qoro-dsp worker failed: {e}")))
}

/// Parses a `qoro://join?...` invitation link for mobile UI.
#[uniffi::export]
pub fn parse_invite_uri(uri: String) -> Result<InviteInfo, CoreError> {
    let parsed = InviteUri::parse(&uri).map_err(|e| CoreError::InvalidConfig(e.to_string()))?;
    Ok(InviteInfo {
        host: parsed.host,
        secret: parsed.secret,
        room: parsed.room,
        pin: parsed.pin,
    })
}

/// Builds a `qoro://join?...` invitation link for QR/clipboard sharing.
#[uniffi::export]
pub fn build_invite_uri(host: String, secret: String, room: String, pin: Option<String>) -> String {
    InviteUri {
        host,
        secret,
        room,
        pin,
    }
    .to_uri()
}

/// Returns recommended ultra-light default audio settings (48 kHz, 36 kbps, DTX + RNNoise).
#[uniffi::export]
pub fn default_audio_settings() -> AudioSettings {
    AudioSettings::default()
}
