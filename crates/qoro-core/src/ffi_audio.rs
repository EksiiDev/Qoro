//! Lock-free SPSC ring-buffer slots and C-ABI audio entrypoints for Oboe & CoreAudio.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use ringbuf::traits::{Consumer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::error::CoreError;

const MAX_AUDIO_SLOTS: usize = 8;
const MAX_FFI_FRAMES: usize = 48_000; // 1 second safety ceiling at 48 kHz
const CAPTURE_RING_CAPACITY: usize = 24_000; // 500 ms at 48 kHz mono
const PLAYBACK_RING_CAPACITY: usize = 12_000; // 250 ms at 48 kHz mono

static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);
static SLOTS: OnceLock<Vec<AudioSlot>> = OnceLock::new();

struct AudioSlot {
    epoch: AtomicU64,
    active: AtomicBool,
    capture_prod: Mutex<Option<HeapProd<i16>>>,
    playback_cons: Mutex<Option<HeapCons<i16>>>,
}

impl AudioSlot {
    fn new() -> Self {
        Self {
            epoch: AtomicU64::new(0),
            active: AtomicBool::new(false),
            capture_prod: Mutex::new(None),
            playback_cons: Mutex::new(None),
        }
    }
}

fn slots() -> &'static [AudioSlot] {
    SLOTS.get_or_init(|| (0..MAX_AUDIO_SLOTS).map(|_| AudioSlot::new()).collect())
}

/// Worker-side endpoints owned by the `QoroEngine` audio thread.
pub struct EngineAudioBridge {
    pub handle: u64,
    slot_idx: usize,
    pub capture_cons: HeapCons<i16>,
    pub playback_prod: HeapProd<i16>,
}

impl EngineAudioBridge {
    /// Allocates a static slot and returns the worker endpoints + C-ABI `handle`.
    pub fn allocate() -> Result<Self, CoreError> {
        let all = slots();
        for (idx, slot) in all.iter().enumerate() {
            if !slot.active.swap(true, Ordering::AcqRel) {
                let cap_rb = HeapRb::<i16>::new(CAPTURE_RING_CAPACITY);
                let (cap_prod, cap_cons) = cap_rb.split();

                let play_rb = HeapRb::<i16>::new(PLAYBACK_RING_CAPACITY);
                let (play_prod, play_cons) = play_rb.split();

                *slot.capture_prod.lock().unwrap_or_else(|e| e.into_inner()) = Some(cap_prod);
                *slot.playback_cons.lock().unwrap_or_else(|e| e.into_inner()) = Some(play_cons);

                let epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
                slot.epoch.store(epoch, Ordering::Release);
                let handle = (epoch << 8) | (idx as u64);

                return Ok(Self {
                    handle,
                    slot_idx: idx,
                    capture_cons: cap_cons,
                    playback_prod: play_prod,
                });
            }
        }
        Err(CoreError::SlotExhausted)
    }

    /// Re-initializes ring buffers cleanly (called when frame size changes).
    pub fn reset_rings(&mut self) {
        let slot = &slots()[self.slot_idx];
        let cap_rb = HeapRb::<i16>::new(CAPTURE_RING_CAPACITY);
        let (cap_prod, cap_cons) = cap_rb.split();
        let play_rb = HeapRb::<i16>::new(PLAYBACK_RING_CAPACITY);
        let (play_prod, play_cons) = play_rb.split();

        if let Ok(mut guard) = slot.capture_prod.lock() {
            *guard = Some(cap_prod);
        }
        if let Ok(mut guard) = slot.playback_cons.lock() {
            *guard = Some(play_cons);
        }
        self.capture_cons = cap_cons;
        self.playback_prod = play_prod;
    }
}

impl Drop for EngineAudioBridge {
    fn drop(&mut self) {
        let slot = &slots()[self.slot_idx];
        slot.active.store(false, Ordering::Release);
        slot.epoch.store(0, Ordering::Release);
        if let Ok(mut g) = slot.capture_prod.lock() {
            *g = None;
        }
        if let Ok(mut g) = slot.playback_cons.lock() {
            *g = None;
        }
    }
}

/// Pushes 48 kHz mono capture PCM samples from the native audio input callback.
///
/// # Safety
/// `samples` must point to at least `len` readable `i16` elements (or `len == 0`).
#[no_mangle]
pub unsafe extern "C" fn qoro_push_capture_pcm(handle: u64, samples: *const i16, len: usize) {
    if handle == 0 || samples.is_null() || len == 0 || len > MAX_FFI_FRAMES {
        return;
    }
    let idx = (handle & 0xFF) as usize;
    let epoch = handle >> 8;
    let all = slots();
    let Some(slot) = all.get(idx) else {
        return;
    };
    if !slot.active.load(Ordering::Acquire) || slot.epoch.load(Ordering::Acquire) != epoch {
        return;
    }
    if let Ok(mut guard) = slot.capture_prod.try_lock() {
        if let Some(prod) = guard.as_mut() {
            let slice = std::slice::from_raw_parts(samples, len);
            let _ = prod.push_slice(slice);
        }
    }
}

/// Pulls 48 kHz mono playback PCM samples into the native audio output buffer.
///
/// # Safety
/// `out_samples` must point to at least `len` writable `i16` elements (or `len == 0`).
#[no_mangle]
pub unsafe extern "C" fn qoro_pull_playback_pcm(handle: u64, out_samples: *mut i16, len: usize) {
    if out_samples.is_null() || len == 0 || len > MAX_FFI_FRAMES {
        return;
    }
    let out = std::slice::from_raw_parts_mut(out_samples, len);
    if handle == 0 {
        out.fill(0);
        return;
    }
    let idx = (handle & 0xFF) as usize;
    let epoch = handle >> 8;
    let all = slots();
    let Some(slot) = all.get(idx) else {
        out.fill(0);
        return;
    };
    if !slot.active.load(Ordering::Acquire) || slot.epoch.load(Ordering::Acquire) != epoch {
        out.fill(0);
        return;
    }
    if let Ok(mut guard) = slot.playback_cons.try_lock() {
        if let Some(cons) = guard.as_mut() {
            let read = cons.pop_slice(out);
            if read < len {
                out[read..].fill(0);
            }
            return;
        }
    }
    out.fill(0);
}
