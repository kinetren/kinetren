//! One user of LLVM at a time on a CPU adapter (found-defects 1187). Lavapipe and llvmpipe compile a pipeline, and a
//! shader's variant at its draw, with the process's one libLLVM: every device of such an adapter shares one screen.
//! On Mesa 23.2 with LLVM 15 (Ubuntu 22.04, the FFmpeg 9 container) the warm worker faulted inside LLVM's code
//! generation (`ilist<MachineInstr>::addNodeToList`, a jump to its own stack) while other threads of the process
//! compiled, drew or dropped devices of the same adapter. So on a CPU adapter every pipeline creation, a whole
//! engine's compile, the warm worker's draw and the drop of compiled pipelines pass this ONE gate of the process. It is
//! re-entrant on its thread (a compile creates its pipelines inside it). A card has no gate: its compiler is not
//! shared this way and Vulkan allows concurrent creation.
//!
//! Who holds it never waits for a frame (the warm worker waits for the frames first, then passes), and never takes a
//! lock a frame holds while it waits here (`runs`, `shapes`): a frame inside the gate would wait for it for ever.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;
use std::time::Instant;

struct State {
    owner: Option<ThreadId>,
    depth: usize,
}

static STATE: Mutex<State> = Mutex::new(State { owner: None, depth: 0 });
static FREE: Condvar = Condvar::new();
/// Tests: the gate stands on every adapter, so a card's machine runs its tests (t4551).
static EVERY_ADAPTER: AtomicBool = AtomicBool::new(false);
/// Threads waiting at the gate now, and the most ever inside at once (tests).
static WAITING: AtomicUsize = AtomicUsize::new(0);
static INSIDE: AtomicUsize = AtomicUsize::new(0);
static MOST_INSIDE: AtomicUsize = AtomicUsize::new(0);

/// Does an adapter of this type pass the gate? `KT_LLVM_GATE=0` takes it away: a measurement switch, for an A/B of the
/// container's stands (found-defects 1187), never a setting.
pub(crate) fn gated(t: wgpu::DeviceType) -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let off = *OFF.get_or_init(|| std::env::var("KT_LLVM_GATE").as_deref() == Ok("0"));
    !off && (t == wgpu::DeviceType::Cpu || EVERY_ADAPTER.load(Ordering::Relaxed))
}

/// Inside the gate until dropped; nothing on an adapter that has none.
pub(crate) struct Pass {
    entered: bool,
}

/// Pass the gate when `gated`; a wait for it is named in the trace (a lock, `llvm gate`).
pub(crate) fn pass(gated: bool, role: &'static str) -> Pass {
    if !gated {
        return Pass { entered: false };
    }
    let me = std::thread::current().id();
    let t0 = Instant::now();
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.owner == Some(me) {
        s.depth += 1;
        return Pass { entered: true };
    }
    if s.owner.is_some() {
        WAITING.fetch_add(1, Ordering::AcqRel);
        while s.owner.is_some() {
            s = FREE.wait(s).unwrap_or_else(|e| e.into_inner());
        }
        WAITING.fetch_sub(1, Ordering::AcqRel);
    }
    s.owner = Some(me);
    s.depth = 1;
    drop(s);
    let n = INSIDE.fetch_add(1, Ordering::AcqRel) + 1;
    MOST_INSIDE.fetch_max(n, Ordering::AcqRel);
    crate::holds::note_wait("llvm gate", kt_time::trace::gpu_wait::LOCK, Some(role), t0.elapsed());
    let pass = Pass { entered: true };
    if PARK_ARMED.load(Ordering::Acquire) && std::thread::current().name() == Some("pipeline-warm") {
        park_here();
    }
    pass
}

/// The seam of t4551: 0 idle, 1 armed, 2 a warm worker parked inside the gate, 3 released.
static PARK: Mutex<u8> = Mutex::new(0);
static PARK_ARMED: AtomicBool = AtomicBool::new(false);
static PARKED: Condvar = Condvar::new();

fn park_here() {
    let mut p = PARK.lock().unwrap_or_else(|e| e.into_inner());
    if *p != 1 {
        return;
    }
    PARK_ARMED.store(false, Ordering::Release);
    *p = 2;
    PARKED.notify_all();
    while *p == 2 {
        p = PARKED.wait(p).unwrap_or_else(|e| e.into_inner());
    }
}

/// Tests (t4551): the next warm worker to enter the gate parks inside it until [`release_for_tests`].
#[doc(hidden)]
pub fn park_warm_for_tests() {
    *PARK.lock().unwrap_or_else(|e| e.into_inner()) = 1;
    PARK_ARMED.store(true, Ordering::Release);
}

/// Tests: is a warm worker parked inside the gate now?
#[doc(hidden)]
pub fn parked_for_tests() -> bool {
    *PARK.lock().unwrap_or_else(|e| e.into_inner()) == 2
}

/// Tests: let the parked warm worker go on.
#[doc(hidden)]
pub fn release_for_tests() {
    PARK_ARMED.store(false, Ordering::Release);
    *PARK.lock().unwrap_or_else(|e| e.into_inner()) = 3;
    PARKED.notify_all();
}

impl Drop for Pass {
    fn drop(&mut self) {
        if !self.entered {
            return;
        }
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        s.depth -= 1;
        if s.depth == 0 {
            INSIDE.fetch_sub(1, Ordering::AcqRel);
            s.owner = None;
            FREE.notify_all();
        }
    }
}

/// Tests: the gate on every adapter from now (`true`), or on CPU adapters only.
#[doc(hidden)]
pub fn set_every_adapter_for_tests(on: bool) {
    EVERY_ADAPTER.store(on, Ordering::Relaxed);
}

/// Tests: (threads waiting at the gate now, the most ever inside it at once).
#[doc(hidden)]
pub fn counts_for_tests() -> (usize, usize) {
    (WAITING.load(Ordering::Acquire), MOST_INSIDE.load(Ordering::Acquire))
}
