//! The structured trace (structured-telemetry; the owner, kkt-26.11.09: "у тебя телеметрия должна
//! быть такая, чтобы всё было ок а не возня в ASCII логи которые вообще мало что говорят"): typed
//! records of what the program did and why, read by a tool (`kt-cli trace`), never by eye.
//!
//! The rules, each with its test:
//! - **A record is a fixed typed layout** ([`Rec`], 64 bytes): the event, the time since the process
//!   started in nanoseconds, a duration for a span, an `id`, a `cause` and three numbers whose meaning
//!   the event defines ([`Ev`]). Names (an effect, a pass, a kernel) are interned: a record carries a
//!   32-bit hash, the string goes into the file once ([`name`]).
//! - **Ids join cause and effect across threads.** A frame's id rides with every request it makes:
//!   the thread sets its cause ([`with_cause`]) and every record it makes carries it; a decode
//!   request names its key ([`key_id`]), and the worker's records name the same key.
//! - **Recording never waits** (t2143). A record is stored into a lock-free ring: no lock, no
//!   allocation (after a thread's first record, which names the thread), no system call but one
//!   wake of the writer per burst of activity. A full ring drops the record and counts it; the
//!   writer says how many it lost. The audio CALLBACK records nothing (invariant 6); the render
//!   thread may.
//! - **At rest nothing wakes** (t2142). The writer parks when a drain found nothing; the first record
//!   after that unparks it; while records come it drains every [`BATCH`].
//! - **Bounded on disk** (t2141). Segments of [`Config::segment_bytes`] under one directory; past
//!   [`Config::budget_bytes`] the oldest segment of any run is deleted. Each segment repeats the
//!   names, threads, machine and run records, so it reads alone.
//! - Off until [`install`]: a test binary that installs nothing pays one relaxed load per record site.

use std::cell::{Cell, UnsafeCell};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const MAGIC: &[u8; 8] = b"KTTRACE1";
pub const FORMAT: u32 = 1;
/// The file extension of a segment.
pub const EXT: &str = "ktt";
/// While records come the writer drains this often.
pub const BATCH: Duration = Duration::from_millis(25);
const RING: usize = 1 << 16;

/// What a record is about. Append only: the numbers are in files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u16)]
pub enum Ev {
    /// The preview asked for a frame. `id` frame, `a` tick, `b` the frame it replaced (0 none),
    /// `aux` [`ask`] flags.
    FrameAsk = 1,
    /// A frame was not composed or its picture was thrown away. `id` frame, `aux` [`drop`] reason.
    FrameDrop = 2,
    /// A frame's plan was built (a span). `id` frame, `a` the executor's kept-composite key (0 none),
    /// `b` layers missing in the cache, `c` route ([`route`]), `aux` layers.
    FramePlan = 3,
    /// What a frame waits for. `id` frame, `aux` [`wait`] kind, `a`/`b`/`c` by kind, `dur` when timed.
    FrameWait = 4,
    /// The executor ran a frame (a span). `id` frame, `a` kept key, `b` pipelines drawn cold,
    /// `aux` [`exec`] flags.
    FrameExec = 5,
    /// A frame came out of the compose thread. `id` frame, `a` tick, `dur` from its ask,
    /// `aux` 1 complete / 0 incomplete.
    FrameDone = 6,
    /// The UI took a frame. `id` frame, `a` tick, `aux` [`show`] flags.
    FrameShow = 7,
    /// The preview's "Loading" scrim came (`aux` 1) or went (`aux` 0). `a` the tick on screen, `b` the
    /// positions a stream stage of the frame still lacked (0 — another wait; catch-up-shows-loading).
    Loading = 8,
    /// One layer of a composed frame's plan: `id` frame, `a` source, `b` cache index, `c` its
    /// content (a decode's serial, a stream stage's key), `aux` the layer's place.
    FrameLayer = 9,

    /// A request reached a decoder's queue. `id` [`key_id`], `a` source, `b` index, `c` packed size
    /// ([`size`]), `aux` priority, `cause` who asked (a frame, a pass).
    DecReq = 10,
    /// A queued request was withdrawn. `id` key, `a` source, `b` index.
    DecWithdraw = 11,
    /// A decoder read a span (a span). `a` source, `b` first index, `c` keys asked, `aux` pictures.
    DecSpan = 12,
    /// A decoded entry went into the cache. `id` key, `a` source, `b` index, `c` size, `aux` 1 — a device
    /// decoded it, and then the span is its way to memory.
    Decoded = 13,
    /// The cache evicted an entry. `id` key, `a` source, `b` index, `c` size, `aux` [`evict`] flags,
    /// `cause` the key whose insert pushed it out.
    CacheEvict = 14,
    /// A source's entries were dropped. `a` source, `b` entries.
    CacheInvalidate = 15,

    /// A stream stage ran for a frame (a span). `a` position, `b` positions still needed,
    /// `c` the position shown (held) or the position, `aux` [`stream`] outcome, `id` clip.
    StreamRun = 20,
    /// The prefetch thread advanced a stage's history (a span). `a` first position, `b` the target,
    /// `c` positions computed, `aux` [`stream`] outcome, `id` clip.
    StreamAdvance = 21,
    /// The stream memo evicted an entry. `id` its key, `a` bytes, `cause` the key put.
    StreamMemoEvict = 22,
    /// A stream kernel compiled positions of its schedule (a span; stream-layout-per-build). `a` the
    /// first position compiled, `b` one past the last, `c` the positions the schedule holds after it.
    StreamPlan = 23,
    /// The preview sized its stream memo (stream-layout-per-build). `a` the bound in bytes, `b` the
    /// loop's positions (0 — no loop), `c` the memory available then, in MB (0 — unknown).
    StreamMemoCap = 24,
    /// A stream history stopped because nobody wanted its frame any more (gpu-arbiter). `id` clip,
    /// `a` the position it stopped before, `aux` [`stop`] who stopped it.
    StreamStop = 25,

    /// A compute job ran (a span). `aux` kernel [`name`], `a` dispatches, `b` device time (ns),
    /// `c` the wait for its buffers (ns), `id` the caller's [`crate::sched::Class`] (gpu-arbiter).
    ComputeJob = 30,
    /// A ring admitted a submission (gpu-arbiter; a span: the wait). `id` the ring, `aux` the
    /// [`crate::sched::Class`], `a` the device time it predicted (ns), `b` the device time in flight
    /// before it (ns), `c` 1 when the ring carries a display, 2 when it fronts the person's frame without
    /// one (the slow route, the preview's own device on GL; gl-record-preview).
    GpuAdmit = 31,
    /// A frame or a compute job was cut into a piece on a ring with a display (gpu-arbiter). `id` the
    /// ring, `a` the piece's index in its frame, `b` its predicted device time (ns), `c` passes in it,
    /// `aux` the class.
    GpuPiece = 32,

    /// The executor kept a composite. `id` key, `a` bytes held after it.
    MemoStore = 40,
    /// The executor dropped a kept composite. `id` key, `cause` the key stored.
    MemoEvict = 41,
    /// A pipeline was warmed off a frame (a span). `aux` its [`name`].
    Warm = 42,
    /// A pipeline was drawn in a frame before it was warm. `aux` its [`name`].
    ColdDraw = 43,

    /// Playback changed state. `aux` [`play`] kind, `a` head tick, `b`/`c` by kind (a region's ends,
    /// a count of repeats).
    Play = 50,

    /// The audio render thread filled the ring (a span). `a` frames rendered live, `b` frames handed
    /// out from the kept mix, `c` the render head (frames).
    AudioFill = 60,
    /// The kept-mix decision for a chunk. `a` first frame, `b` frames, `c` scene hash, `aux` [`mix`].
    MixChunk = 61,
    /// An audio renderer was built (a span), `a` the project version.
    AudioBuild = 62,

    /// A job ran (a span). `aux` [`job`] kind, `id` the job, `a`/`b` by kind.
    Job = 70,

    /// A UI frame (a span). `a` its number.
    UiFrame = 80,
    /// The model took an edit. `a` revision, `b` the player's project version.
    Edit = 81,
    /// Something kept was invalidated. `aux` [`inval`] what, `a` a version or source, `b` entries.
    Invalidate = 82,
    /// A work counter moved in a busy second. `aux` the `Work` index, `a` the delta.
    Work = 83,
    /// A busy second of the load watch. `a` percent of one core ×10.
    Load = 84,

    /// The writer lost records to a full ring. `a` how many.
    Dropped = 90,

    /// A job was posted to the scheduler (`sched`, one-scheduler). `id` the job, `aux` its
    /// [`crate::sched::Class`], `a` its lane's [`name`], `cause` who posted it.
    SchedQueue = 71,
    /// A scheduled job ran (a span). `id` the job, `aux` its class, `a` its lane's name, `b` how long
    /// it waited in the queue (µs), `c` its [`crate::sched::outcome`].
    SchedRun = 72,
    /// A queued or running job was cancelled. `id` the job, `aux` the [`crate::sched::why_cancel`]
    /// reason, `a` its lane's name.
    SchedCancel = 73,
    /// The pausable classes paused (`aux` 1) or resumed (`aux` 0). `a` the [`crate::sched::why`]
    /// mask after it, `b` jobs waiting in the paused classes.
    SchedPause = 74,
    /// A blocking call on a thread that must not wait (`block`, one-scheduler): `aux` its
    /// [`crate::block::kind`], `a` the thread's [`crate::block::role`], `dur` how long it took.
    Block = 75,

    /// The memory ledger sized its growth budget (`mem`, memory-ledger). `a` the growth budget in
    /// bytes, `b` what is granted, `c` the memory available then in MB (0 — unknown), `aux` the
    /// claims held (an export takes the growth while it runs).
    MemBudget = 91,
    /// A tenant's cap changed at a sizing, or a device refused its growth (memory-ledger). `aux` the
    /// [`crate::mem::Tenant`], `a` its want, `b` its new cap, `c` the bytes it holds, `id` 1 — a
    /// device refusal set the cap.
    MemGrant = 92,
    /// The preview's decoded-frame cache was sized (frames-cache-growth). `a` its cap now in bytes,
    /// `b` the look-ahead window's peak bytes, `c` the loop region's frames in bytes (0 — no loop),
    /// `aux` the preview quality's height.
    FramesCap = 93,
    /// The process's memory in a busy second when it moved (frames-cache-growth). `a` its resident
    /// bytes (0 — unknown), `b` what the ledger's tenants hold together, `c` the memory available in
    /// MB (0 — unknown).
    MemSample = 94,
    /// A tenant's bytes in a busy second when they moved (frames-cache-growth). `aux` the
    /// [`crate::mem::Tenant`], `a` the bytes it holds, `b` its cap (bases plus grant).
    MemUsed = 95,

    /// A compute job's submission and its run on the device, on this trace's clock
    /// (stream-history-on-device, found-defects 398): `a` when it was submitted, `b` when its first
    /// dispatch started on the device, `c` when its last timed dispatch ended (0 — unknown), `aux` the
    /// calibration's error in µs (`u32::MAX` — the device gives no timestamps, `u32::MAX - 1` — not calibrated: `b`/`c` are 0), `id`
    /// the caller's [`crate::sched::Class`]. The record's own time is when the job's buffers came back.
    GpuStart = 96,
    /// One submission of a stream history walk (stream-history-on-device): `a` its first position,
    /// `b` the positions in it, `c` the pictures read back, `aux` the checkpoints it kept.
    StreamWalk = 97,
    /// Who ran a piece of device work (gpu-throughput D6, found-defects 486): `aux` 0 the device, 1 the
    /// processor; `id` the ring; `a` the piece's index in its frame or job; `b` its predicted device time
    /// (ns); `c` its passes or dispatches; `cause` the caller's.
    GpuExec = 98,

    /// Where an export's time went, one record per stage when it ends (render-speed D2): `aux` the
    /// [`export_stage`], `a` the stage's busy nanoseconds summed over its threads, `b` the export's
    /// wall nanoseconds, `c` the video frames written, `id` its frame workers (0 — the serial export).
    ExportStage = 110,
    /// A timed frame's passes came back from the device (render-ahead D7): `a` its device nanoseconds
    /// (the sum of its passes), `b` its span from the first pass's start to the last pass's end, `aux`
    /// its role (0 preview, 1 offline, 2 export). The record's own time is the harvest's.
    GpuFrame = 111,

    /// The program's close (close-while-busy, kkt-26.11.18 T1). `id` the [`shutdown`] kind: a wait of
    /// the close (a span: `dur` how long it waited), the close asked, the exit forced past its bound.
    /// `aux` who (a [`name`]), `b` 1 — still running at its bound and left behind, 0 — it ended.
    Shutdown = 120,
    /// The disk tier of preview composites (render-cache-disk D6): `aux` the [`render_cache`] kind,
    /// `a` the moment's tick, `b` bytes (a restore, a store, an eviction) or device ns (a measured
    /// moment), `c` the durable key; a restore's span is the read and the inflate.
    RenderCache = 121,
    /// A primary click as the UI read it (found-defects 817): `a` egui's count (1–3), `b` the count
    /// the program kept (`clicks::effective`: a triple only after a double), `c` µs since the click
    /// before, `aux` egui's double-click window then, ms, `id` the widget it went to (0 — none took it),
    /// `cause` where: the order of the layer on top there + 1, then x and y in points, 16 bits each
    /// (found-defects 924). Only frames that read a click record it.
    Click = 122,
    /// A stream stage's picture crossed the bus to be composed (stream-picture-stays D1): a span
    /// over the processor's conversion. `a` bytes read back from the device, `b` bytes handed to the
    /// composite to upload, `aux` [`cross`] where.
    StreamCross = 123,
    /// The stream memo's pictures kept on the compute device moved by a megabyte or more
    /// (stream-picture-stays D3, the device-memory risk on a card). `a` device bytes, `b` all the
    /// memo's bytes, `c` its bound.
    StreamHeld = 124,
    /// A project's cache folder (project-cache-folder D8): `aux` the [`cache_folder`] kind.
    CacheFolder = 125,
    /// A wait inside a frame's device part past [`GPU_WAIT_NOTED`] (gpu-waits-named; a span): `aux` what
    /// was waited for (a [`name`]: a lock, a turn, one device call, a file), `a` 1 — one call into the
    /// device, 2 — a lock or a turn somebody else held, 3 — a file, `b` the device's role (a [`name`]; 0 —
    /// not a device's).
    GpuWait = 126,
    /// A file's decoder and a device (device-decode-sources D7): `id` the file's [`name`], `aux` [`decode_open`].
    DecodeOpen = 127,
    /// A thread's priority asked of the system (deadline-thread-priority D1): `a` the [`crate::prio::Want`], `aux` 0 — off
    /// (no host or `KT_THREAD_PRIORITY=off`), 1 — granted, 2 — refused; `b` the level read back (a real-time priority,
    /// a nice value, a Windows thread priority; two's complement), `c` the tid asked for (0 — the recording thread), `id`
    /// the [`name`] of who granted it or why not.
    Priority = 130,
    /// The video device's loss was seen by the recovery machine (video-device-recovery D5, the
    /// owner's point 1 — why the device died). `id` the loss's number in the process's queue (0 —
    /// a poison a compose born, no record), `aux` the [`video_lost`] source, `a` the [`role`]
    /// code of the device's owner.
    VideoLost = 131,
    /// One attempt of the machine and its result (D5). `id` the loss's number as [`VideoLost`],
    /// `a` the attempt (1..=5), `b` the [`video_restart`] result, `aux` the [`video_lost`] source.
    VideoRestart = 132,
}

/// The shortest wait a [`Ev::GpuWait`] is written for: shorter ones are the call itself.
pub const GPU_WAIT_NOTED: std::time::Duration = std::time::Duration::from_micros(500);

/// What kind of wait ([`Ev::GpuWait`] `a`).
pub mod gpu_wait {
    /// One call into the device (a submission, a poll, a pipeline's creation, an upload).
    pub const CALL: u64 = 1;
    /// A lock or a turn somebody else held.
    pub const LOCK: u64 = 2;
    /// A file read or written.
    pub const FILE: u64 = 3;

    pub fn name(a: u64) -> &'static str {
        match a {
            CALL => "call",
            LOCK => "lock",
            FILE => "file",
            _ => "?",
        }
    }
}

/// Where a stream picture crossed ([`Ev::StreamCross`] `aux`).
pub mod cross {
    /// The kernel's bytes path: its picture read back (or taken from the memo's host copy) and converted.
    pub const KERNEL: u32 = 0;
    /// A held picture read back by an executor on another device.
    pub const EXECUTOR: u32 = 1;
}

impl Ev {
    pub const ALL: [Ev; 65] = [
        Ev::FrameAsk,
        Ev::FrameLayer,
        Ev::FrameDrop,
        Ev::FramePlan,
        Ev::FrameWait,
        Ev::FrameExec,
        Ev::FrameDone,
        Ev::FrameShow,
        Ev::Loading,
        Ev::DecReq,
        Ev::DecWithdraw,
        Ev::DecSpan,
        Ev::Decoded,
        Ev::CacheEvict,
        Ev::CacheInvalidate,
        Ev::StreamRun,
        Ev::StreamAdvance,
        Ev::StreamMemoEvict,
        Ev::StreamPlan,
        Ev::StreamMemoCap,
        Ev::StreamStop,
        Ev::ComputeJob,
        Ev::GpuAdmit,
        Ev::GpuPiece,
        Ev::MemoStore,
        Ev::MemoEvict,
        Ev::Warm,
        Ev::ColdDraw,
        Ev::Play,
        Ev::AudioFill,
        Ev::MixChunk,
        Ev::AudioBuild,
        Ev::Job,
        Ev::UiFrame,
        Ev::Edit,
        Ev::Invalidate,
        Ev::Work,
        Ev::Load,
        Ev::Dropped,
        Ev::SchedQueue,
        Ev::SchedRun,
        Ev::SchedCancel,
        Ev::SchedPause,
        Ev::Block,
        Ev::MemBudget,
        Ev::MemGrant,
        Ev::FramesCap,
        Ev::MemSample,
        Ev::MemUsed,
        Ev::GpuStart,
        Ev::StreamWalk,
        Ev::GpuExec,
        Ev::ExportStage,
        Ev::GpuFrame,
        Ev::Shutdown,
        Ev::RenderCache,
        Ev::Click,
        Ev::StreamCross,
        Ev::StreamHeld,
        Ev::CacheFolder,
        Ev::GpuWait,
        Ev::DecodeOpen,
        Ev::VideoLost,
        Ev::VideoRestart,
        Ev::Priority,
    ];

    pub fn from_u16(v: u16) -> Option<Ev> {
        Ev::ALL.iter().copied().find(|e| *e as u16 == v)
    }

    pub fn name(self) -> &'static str {
        match self {
            Ev::FrameAsk => "frame_ask",
            Ev::FrameDrop => "frame_drop",
            Ev::FramePlan => "frame_plan",
            Ev::FrameWait => "frame_wait",
            Ev::FrameExec => "frame_exec",
            Ev::FrameDone => "frame_done",
            Ev::FrameShow => "frame_show",
            Ev::Loading => "loading",
            Ev::FrameLayer => "frame_layer",
            Ev::DecReq => "dec_req",
            Ev::DecWithdraw => "dec_withdraw",
            Ev::DecSpan => "dec_span",
            Ev::Decoded => "decoded",
            Ev::CacheEvict => "cache_evict",
            Ev::CacheInvalidate => "cache_invalidate",
            Ev::StreamRun => "stream_run",
            Ev::StreamAdvance => "stream_advance",
            Ev::StreamMemoEvict => "stream_memo_evict",
            Ev::StreamPlan => "stream_plan",
            Ev::StreamMemoCap => "stream_memo_cap",
            Ev::ComputeJob => "compute_job",
            Ev::GpuAdmit => "gpu_admit",
            Ev::GpuPiece => "gpu_piece",
            Ev::StreamStop => "stream_stop",
            Ev::MemoStore => "memo_store",
            Ev::MemoEvict => "memo_evict",
            Ev::Warm => "warm",
            Ev::ColdDraw => "cold_draw",
            Ev::Play => "play",
            Ev::AudioFill => "audio_fill",
            Ev::MixChunk => "mix_chunk",
            Ev::AudioBuild => "audio_build",
            Ev::Job => "job",
            Ev::UiFrame => "ui_frame",
            Ev::Edit => "edit",
            Ev::Invalidate => "invalidate",
            Ev::Work => "work",
            Ev::Load => "load",
            Ev::Dropped => "dropped",
            Ev::SchedQueue => "sched_queue",
            Ev::SchedRun => "sched_run",
            Ev::SchedCancel => "sched_cancel",
            Ev::SchedPause => "sched_pause",
            Ev::Block => "block",
            Ev::MemBudget => "mem_budget",
            Ev::MemGrant => "mem_grant",
            Ev::FramesCap => "frames_cap",
            Ev::MemSample => "mem_sample",
            Ev::MemUsed => "mem_used",
            Ev::GpuStart => "gpu_start",
            Ev::StreamWalk => "stream_walk",
            Ev::GpuExec => "gpu_exec",
            Ev::ExportStage => "export_stage",
            Ev::Shutdown => "shutdown",
            Ev::GpuFrame => "gpu_frame",
            Ev::RenderCache => "render_cache",
            Ev::Click => "click",
            Ev::StreamCross => "stream_cross",
            Ev::StreamHeld => "stream_held",
            Ev::CacheFolder => "cache_folder",
            Ev::GpuWait => "gpu_wait",
            Ev::DecodeOpen => "decode_open",
            Ev::Priority => "priority",
            Ev::VideoLost => "video_lost",
            Ev::VideoRestart => "video_restart",
        }
    }
}

/// [`Ev::VideoLost`]/[`Ev::VideoRestart`] fields (video-device-recovery D5).
pub mod video_lost {
    /// The source of the loss, read from the reason's words (D1's `Display` fixed them).
    pub const LOST: u32 = 0;
    /// A frame refused while the device is alive.
    pub const REFUSED: u32 = 1;
    /// A rule of the API was broken by the frame.
    pub const VALIDATION: u32 = 2;
    pub fn name(a: u32) -> &'static str {
        match a {
            LOST => "lost",
            REFUSED => "refused",
            VALIDATION => "validation",
            _ => "?",
        }
    }
}

/// [`Ev::VideoLost`]/[`Ev::VideoRestart`]'s role: the device's owner, as `kt_gpu::errors::role`
/// names it.
pub mod vrole {
    pub const DISPLAY: u64 = 0;
    pub const PREVIEW: u64 = 1;
    pub const HEADLESS: u64 = 2;
    pub const EXPORT: u64 = 3;
    pub const COMPUTE: u64 = 4;
    pub fn name(a: u64) -> &'static str {
        match a {
            DISPLAY => "display",
            PREVIEW => "preview",
            HEADLESS => "headless",
            EXPORT => "export",
            COMPUTE => "compute",
            _ => "?",
        }
    }
}

/// [`Ev::VideoRestart`] `b`: what became of the attempt (video-device-recovery D5).
pub mod video_restart {
    /// The executor stands (the journal's "built in N ms").
    pub const BUILT: u64 = 0;
    /// Failed — the pause before the next attempt.
    pub const FAILED: u64 = 1;
    /// The machine gave up.
    pub const GAVE_UP: u64 = 2;
    pub fn name(b: u64) -> &'static str {
        match b {
            BUILT => "built",
            FAILED => "failed",
            GAVE_UP => "gave_up",
            _ => "?",
        }
    }
}

/// `FrameAsk.aux` bits.
pub mod ask {
    pub const PRESENT: u32 = 1;
    pub const PLAYING: u32 = 2;
    pub const RETRY: u32 = 4;
}

/// `StreamStop.aux`: who no longer wanted the frame.
pub mod stop {
    /// The preview's compose thread: a newer ask or an edit replaced the frame.
    pub const COMPOSE: u32 = 1;
    /// The prefetch thread: the playhead or the project left the advance.
    pub const PREFETCH: u32 = 2;
    /// A scheduled job (a reel strip, a poster) was cancelled.
    pub const JOB: u32 = 3;
    /// The player closes (close-while-busy): the render-ahead producer's lane was closed.
    pub const CLOSED: u32 = 4;
    /// The disk prerender at rest (render-cache-disk D4): an input, Play, an export or the close.
    pub const PRERENDER: u32 = 5;
}

/// `Shutdown.id` (close-while-busy).
pub mod shutdown {
    /// A wait of the close: a thread joined, a lane drained, a job's answer taken.
    pub const WAIT: u64 = 0;
    /// The person asked the program to close (the window's cross, File → Quit).
    pub const ASKED: u64 = 1;
    /// The exit passed its bound and was forced; `aux` names what was still waited for.
    pub const FORCED: u64 = 2;
    /// The close's durability is done (the recovery written, the lock released): from here the exit is bounded.
    pub const DURABLE: u64 = 3;
    /// eframe returned: the app was dropped (its threads joined or left), the C exit hooks are next.
    pub const RETURNED: u64 = 4;
}

/// `FrameDrop.aux`.
pub mod drop {
    /// A newer ask replaced it before it was composed.
    pub const SUPERSEDED: u32 = 1;
    /// The model moved on while it was composed: nobody shows it.
    pub const STATE_LEFT: u32 = 2;
    /// No executor, a poisoned one, or a plan it refused.
    pub const NO_PICTURE: u32 = 3;
    /// A finished frame the UI never took (a newer one came first).
    pub const UNTAKEN: u32 = 4;
}

/// `FramePlan.c`.
pub mod route {
    pub const DISPLAY: u64 = 0;
    /// The slow-chain device, as bytes.
    pub const SLOW: u64 = 1;
    pub const BYTES: u64 = 2;
}

/// `FrameWait.aux`: what a frame waits for.
pub mod wait {
    /// A layer's decoded frame is not in the cache: `a` key, `b` source, `c` index.
    pub const DECODE: u32 = 1;
    /// A stream stage lacks history: `a` position, `b` positions needed, `c` clip.
    pub const STREAM_SHORT: u32 = 2;
    /// Playing, a stream stage showed its latest held frame: `a` position, `b` held, `c` clip.
    /// Builds before catch-up-shows-loading only: nothing writes it now, older traces read.
    pub const STREAM_HELD: u32 = 3;
    /// A stream stage found a source frame missing: `a` position, `c` clip.
    pub const STREAM_SOURCE: u32 = 4;
    /// A lock (`dur`), `a` its [`super::name`].
    pub const LOCK: u32 = 5;
    /// The device finishing the frame before (`dur`).
    pub const DEVICE: u32 = 6;
    /// A nested reel's sub-composite is incomplete: `c` clip.
    pub const NEST: u32 = 7;
    /// The shared build of the state asked for (`dur`): the compose thread waited for it.
    pub const BUILD: u32 = 8;
    /// The disk tier's read of this moment (`dur`), `a` 1 — it came in time, 0 — the frame went on
    /// without it (gpu-waits-named).
    pub const DISK: u32 = 9;
}

/// `FrameExec.aux` bits.
pub mod exec {
    pub const COMPLETE: u32 = 1;
    /// The executor showed a kept composite: nothing was composed.
    pub const MEMO_HIT: u32 = 2;
    /// The composite was kept for the next lap.
    pub const MEMO_STORED: u32 = 4;
    /// A stream stage showed a held frame: not the moment's own picture, not kept as it. Builds
    /// before catch-up-shows-loading only.
    pub const STREAM_HELD: u32 = 8;
    /// Composed on the slow-chain device.
    pub const SLOW: u32 = 16;
}

/// `FrameShow.aux` bits.
pub mod show {
    pub const COMPLETE: u32 = 1;
    pub const NEW: u32 = 2;
    pub const ON_DISPLAY: u32 = 4;
    /// The picture was a stream stage's held frame (stream-history-on-device; builds before
    /// catch-up-shows-loading only).
    pub const HELD: u32 = 8;
}

/// `CacheEvict.aux` bits.
pub mod evict {
    /// Dropped before anybody read it.
    pub const UNREAD: u32 = 1;
    /// …while the latest look-ahead still wanted it (thrash).
    pub const WANTED: u32 = 2;
    pub const AUDIO: u32 = 4;
}

/// `StreamRun.aux` / `StreamAdvance.aux`.
pub mod stream {
    pub const RENDERED: u32 = 1;
    /// Builds before catch-up-shows-loading only (a held frame shown while playing).
    pub const HELD: u32 = 2;
    pub const SHORT: u32 = 3;
    pub const SOURCE_MISSING: u32 = 4;
    pub const DONE: u32 = 5;
    pub const CANCELLED: u32 = 6;
    /// Nobody wanted the frame any more: the history stopped (gpu-arbiter).
    pub const STOPPED: u32 = 7;
}

/// `Play.aux`.
pub mod play {
    pub const PLAY: u32 = 1;
    pub const PAUSE: u32 = 2;
    pub const SEEK: u32 = 3;
    pub const WRAP: u32 = 4;
    /// `b`..`c` the region (ticks), both 0 for none.
    pub const REGION: u32 = 5;
    pub const STALL: u32 = 6;
    /// `b` frames of underrun.
    pub const UNDERRUN: u32 = 7;
    pub const RESET: u32 = 8;
    pub const DIRECTION: u32 = 9;
    /// `c` repeats of the record before.
    pub const REPEATS: u32 = 10;
    /// `b` the rate ×1000 (signed, as i64).
    pub const RATE: u32 = 11;
    /// A start holds before its first frame: `b` 1 — the renderer is being built, 2 — its sound
    /// is not cached yet, 3 — the consumer has not drained the seek's flush (play-start-and-prefetch).
    pub const START_HOLD: u32 = 12;
    /// The sound device opened on Play (kept-mix-settle D7): `b` µs the open took, `c` µs from the
    /// open's start to its first callback (0 — none came within a second after the open returned).
    pub const DEVICE_OPEN: u32 = 13;
    /// The sound device closed at rest: `b` ms it stood open.
    pub const DEVICE_CLOSE: u32 = 14;
    /// The sound device failed to open at Play, or reported an error while open.
    pub const DEVICE_ERROR: u32 = 15;
    /// Play's first sound left (play-start-and-prefetch D5): `b` µs from Play to the first frames a
    /// callback handed out. Written by the render thread, never the callback.
    pub const FIRST_SOUND: u32 = 16;
    /// The sound device was paused at rest, kept for the next Play: `b` ms it had played.
    pub const DEVICE_PAUSE: u32 = 17;
    /// A paused device resumed on Play: `b` µs the resume took, `c` µs from its start to the first
    /// callback (0 — none came within a second).
    pub const DEVICE_RESUME: u32 = 18;
    /// The track stages pre-rolled before a render after a seek (track-stage-preroll D2): `a` the
    /// render's start (ticks), `b` the frames run through the stages and discarded, `c` µs it took.
    /// Written by the render thread and an offline render, never the callback.
    pub const STAGE_PREROLL: u32 = 19;
    /// The play's pressure went up (background-during-play D1): `a` the sign (0 the ring, 1 a skipped frame, 2 a slow
    /// pass). Its fall is not written: it follows a second after the last sign.
    pub const PRESSED: u32 = 20;
    /// The output thread joined COM's multithreaded apartment before its first call to cpal (found-defects
    /// 1216): `b` the HRESULT of `CoInitializeEx`, its 32 bits; `c` the process's anchor of that apartment — a
    /// thread that joined it before and stands for the process's life: 0 none, 1 it joined, 2 it was in it
    /// already, 3 its own apartment is kept, else the failing HRESULT's 32 bits.
    pub const DEVICE_APARTMENT: u32 = 21;
}

/// `MixChunk.aux`.
pub mod mix {
    /// Handed out from the kept mix.
    pub const REPLAY: u32 = 1;
    /// Rendered live and kept.
    pub const KEPT: u32 = 2;
    /// Rendered live, not kept: a starved source or a pre-roll made it unclean.
    pub const NOT_CLEAN: u32 = 3;
    /// Rendered live, not kept: the store holds this chunk's first recording.
    pub const ALREADY: u32 = 4;
    /// Rendered live outside the store (reverse, offline, no store).
    pub const OUTSIDE: u32 = 5;
    /// Not a chunk: the effects were brought back to where the store took over before the next
    /// live chunk (kept-mix-settle): `a` the chunk's head, `b` the frames rendered and discarded,
    /// `c` how — [`WARM_CONTINUED`], [`WARM_WINDOW`] or [`WARM_SEEK`].
    pub const WARM: u32 = 6;
    /// Rendered live, not kept: within the settle length after a reset the effects could not warm
    /// (a starved pre-roll, a track stage's included, or a starved chunk), so it is not what a
    /// continuous play gives; `c` why it was live, as for the others.
    pub const UNSETTLED: u32 = 7;
    /// Rendered live and clean, not kept: the store is full of the earlier bursts of the loop it
    /// keeps a prefix of (loop-keeps-its-lap) — a loop longer than the store's bound.
    pub const PASSED: u32 = 8;
    /// The effects went on from where they stopped through the replayed frames: the kept chunks
    /// are the continuous play's, byte for byte.
    pub const WARM_CONTINUED: u64 = 1;
    /// Too far for that: reset, and played through the settle length before the chunk.
    pub const WARM_WINDOW: u64 = 2;
    /// Nothing heard there keeps a state: a reset is all it takes.
    pub const WARM_SEEK: u64 = 3;
}

/// `Job.aux`.
pub mod job {
    pub const PREFETCH_PASS: u32 = 1;
    pub const THUMB: u32 = 2;
    pub const REEL_PREVIEW: u32 = 3;
    pub const FX_THUMB: u32 = 4;
    pub const POSTER: u32 = 5;
    pub const ANALYSIS: u32 = 6;
    pub const EXPORT_FRAME: u32 = 7;
    pub const VIDEO_BUILD: u32 = 8;
    pub const RECHECK_SHOWN: u32 = 9;
    pub const PEAKS: u32 = 10;
    pub const EXPORT: u32 = 11;
    /// The player's shared build of a project version (`engine-build`): `id` its seq, `a` the
    /// version, `b` the events it derived, `c` the events its memo holds after it (the rest reused).
    pub const SHARED_BUILD: u32 = 12;
    /// The render-ahead producer's composite of a moment (render-ahead D2; the loop fill's number before
    /// it): `id` the job (the cause of its records), `a` the moment's tick, `b` the outcome — 0 kept, 1
    /// incomplete (a stream stage short of its frame included), 3 the display's memo did not keep it;
    /// `c` the moments in flight with it (itself included). The span ends at the submission; on a card the
    /// device finishes the moment after it.
    pub const RENDER_AHEAD: u32 = 13;
    /// The disk prerender's composite of a moment at rest (render-cache-disk D4): `a` the moment's
    /// tick, `b` its device ns, `c` 1 written, 0 light (not written), 2 abandoned.
    pub const PRERENDER: u32 = 14;
    /// A cached render's GOP plan (cached-final-render D4): `a` the frames it named.
    pub const CACHED_PLAN: u32 = 15;
}

/// `DecodeOpen.aux` (device-decode-sources D7).
pub mod decode_open {
    /// A decoder opened on the device: `a` its surfaces' bytes, `b` the device's [`super::name`].
    pub const DEVICE: u32 = 1;
    /// It decodes on the processor: `b` why (a [`super::name`]).
    pub const PROCESSOR: u32 = 2;
    /// The file's source ended: `a` the pictures the device gave, `b` the rest, `c` the former's way to memory, ns.
    pub const CLOSED: u32 = 3;
    /// A video file was opened (hdr-sources-to-sdr D6): `a` a PQ one's peak, cd/m², `b` how its colour is taken.
    pub const COLOUR: u32 = 4;
}

/// `ExportStage.aux`: the stages of `kt_engine::export::ExportProfile`, in its report's order.
pub mod export_stage {
    pub const DECODE: u32 = 1;
    pub const COMPOSE: u32 = 2;
    pub const READBACK: u32 = 3;
    pub const CONVERT: u32 = 4;
    pub const ENCODE: u32 = 5;
    pub const AUDIO: u32 = 6;
    pub const AUDIO_ENCODE: u32 = 7;
    pub const PLAN: u32 = 8;
    pub const UPLOAD: u32 = 9;
    pub const PASSES: u32 = 10;
    pub const GPU_WAIT: u32 = 11;
    pub const COPY_OUT: u32 = 12;
    pub const WAIT_LOOKAHEAD: u32 = 13;
    pub const WAIT_NO_FRAME: u32 = 14;
    pub const WAIT_WRITER_FRAME: u32 = 15;
    pub const WAIT_WRITER_AUDIO: u32 = 16;
    /// The export as a whole: `a` the wall nanoseconds, `b` the timeline nanoseconds it covered.
    pub const WALL: u32 = 17;
    /// The readback ring of one device (export-readback D2): `a` its bound, `b` the frames in flight
    /// summed over the submissions, `c` the submissions, `id` the most in flight at once. Not a stage.
    pub const RING: u32 = 18;
    /// A frame from its submission to its collection: `a` nanoseconds summed, `b` the longest, `c` the
    /// frames. Not a stage.
    pub const LATENCY: u32 = 19;
    /// A device encoder's surface get and upload (export-host-copy D1), apart from `ENCODE`: `a` busy
    /// nanoseconds, `b` the wall, `c` the frames. A stage, recorded after the sixteen.
    pub const SURFACE_UPLOAD: u32 = 20;
    /// How the frames reached a device encoder (export-into-surface D11): `a` drawn into its own surfaces
    /// on the card, `b` uploaded, `id` why those (a [`name`]). Not a stage; absent for another encoder.
    pub const SURFACE: u32 = 21;
    /// What the export's sources decoded (device-decode-sources D6): `a` pictures on the device, `b` on the
    /// processor, `c` the device's way to memory, ns. Not a stage.
    pub const PICTURES: u32 = 22;
    pub const NAMES: [&str; 22] = [
        "decode",
        "compose",
        "readback",
        "convert",
        "encode",
        "audio",
        "audio encode",
        "plan",
        "upload",
        "passes",
        "gpu wait",
        "copy out",
        "look-ahead",
        "no frame",
        "writer/frame",
        "writer/audio",
        "wall",
        "ring",
        "latency",
        "surface upload",
        "surface",
        "pictures",
    ];
    /// The stage's name (`?` — a stage this build does not know).
    pub fn name(aux: u32) -> &'static str {
        aux.checked_sub(1).and_then(|i| NAMES.get(i as usize)).copied().unwrap_or("?")
    }
}

/// `CacheFolder.aux` (project-cache-folder D8).
pub mod cache_folder {
    /// The folder was opened: `id` its path, with why it lies elsewhere (a [`name`]), `b` its cap.
    pub const PLACE_PROJECT: u32 = 1;
    /// The same, under the user's data folder: the project is untitled.
    pub const PLACE_UNTITLED: u32 = 2;
    /// The same, under the user's data folder: the project's folder takes no files.
    pub const PLACE_NO_FILES: u32 = 3;
    /// A tenant's state, at the first count and at the close: `a` the tenant, `b` its bytes, `c` its
    /// hits, `id` its misses so far.
    pub const SIZE: u32 = 4;
    /// An entry dropped: `a` the tenant, `b` its bytes, `c` why (a [`why`] code).
    pub const DROP: u32 = 5;
    /// A write skipped, no room could be made: `b` its bytes.
    pub const SKIPPED: u32 = 6;
    /// An earlier build's folder shared by a project folder was met as a project's own was made: `b` 1 —
    /// renamed into it whole, 2 — other projects use it, the project starts its own (found-defects 1154).
    pub const ADOPT: u32 = 7;
    /// The untitled folder stayed after the first save: the system refused its removal (a decoder's file, a lock
    /// in flight, another program's). `id` the folder, `b` the system's answer (its error code). It goes at the
    /// next start's sweep (found-defects 1044).
    pub const REMOVE_REFUSED: u32 = 8;

    /// Why an entry was dropped.
    pub mod why {
        pub const CAP: u64 = 1;
        pub const DISK: u64 = 2;
        pub const QUOTA: u64 = 3;
        pub const ASKED: u64 = 4;
        pub fn name(c: u64) -> &'static str {
            match c {
                CAP => "the cap",
                DISK => "the disk",
                QUOTA => "a quota",
                ASKED => "asked",
                _ => "?",
            }
        }
    }

    /// A tenant's name by its number.
    pub fn tenant_name(t: u64) -> &'static str {
        match t {
            0 => "frames",
            1 => "mix",
            2 => "copies",
            3 => "reels",
            4 => "media",
            5 => "paths",
            _ => "?",
        }
    }
}

/// `RenderCache.aux` (render-cache-disk D6).
pub mod render_cache {
    /// A moment read from disk into the display's memo.
    pub const RESTORE: u32 = 1;
    /// A segment written: `a` its moments, `b` its bytes on disk, `c` its first moment's tick, `id`
    /// the encoder's name.
    pub const STORE: u32 = 2;
    /// A segment evicted to fit the cap: `a` its moments, `b` its bytes.
    pub const EVICT: u32 = 3;
    /// The prerender measured a moment heavy (at least half a frame period): it is written.
    pub const HEAVY: u32 = 4;
    /// The prerender measured a moment light: nothing written, its run ends there.
    pub const LIGHT: u32 = 5;
    /// The prerender stopped a moment: `b` why (the [`render_cache::why`] code). With `c`: the close left
    /// an open segment of `c` moments, whose composites took the span.
    pub const ABANDON: u32 = 6;
    /// The bars' scan at rest: `a` moments looked at, `b` found on disk.
    pub const SCAN: u32 = 7;
    /// The prerender stopped: `b` why.
    pub const STOPPED: u32 = 8;
    /// A segment reader opened (hw-segment-decode): `b` 1 — it decodes on the machine's device, 0 —
    /// on the processor; `id` the device's name or why there is none (a [`name`]).
    pub const READER: u32 = 9;
    /// The kept mix's bursts handed to the disk (durable-history-and-mix D5): `b` how many.
    pub const MIX_WRITE: u32 = 10;
    /// The kept mix's bursts restored from disk into the store: `b` how many.
    pub const MIX_RESTORE: u32 = 11;
    /// The prerender wrote a light moment the display kept (found-defects 1153): what the bars draw survives a restart.
    pub const KEPT: u32 = 12;
    /// Of a segment written (`STORE` before it), `a` moments were taken while the play ran (disk-cache-during-play D5);
    /// `c` its first moment's tick.
    pub const DURING_PLAY: u32 = 13;
    /// Why the prerender stopped (`ABANDON`/`STOPPED` `b`).
    pub mod why {
        pub const INPUT: u64 = 1;
        pub const PLAY: u64 = 2;
        pub const EXPORT: u64 = 3;
        pub const CAP: u64 = 4;
        pub const DONE: u64 = 5;
        pub const CLOSED: u64 = 6;
        pub const INCOMPLETE: u64 = 7;
        /// No encoder of the cascade opens on this machine, not even a processor's: the tier writes
        /// nothing; the record's `id` names the reason.
        pub const NO_ENCODER: u64 = 8;
        pub fn name(b: u64) -> &'static str {
            match b {
                INPUT => "input",
                PLAY => "play",
                EXPORT => "export",
                CAP => "the cap",
                DONE => "nothing left",
                CLOSED => "closed",
                INCOMPLETE => "incomplete",
                NO_ENCODER => "no encoder",
                _ => "?",
            }
        }
    }
}

/// `Invalidate.aux`.
pub mod inval {
    /// The player's renderers were rebuilt for a project version (`a`).
    pub const RENDERERS: u32 = 1;
    /// The kept final mix was cleared.
    pub const MIX_STORE: u32 = 2;
    /// Kept moments were dropped from the bars' map (`b` how many).
    pub const SHOWN: u32 = 3;
    /// A source's content changed (`a` source).
    pub const SOURCE: u32 = 4;
    /// The stream memo was cleared.
    pub const STREAM_MEMO: u32 = 5;
}

/// Text records' kinds.
pub mod text {
    /// `id` the name's hash, the text the name.
    pub const NAME: u16 = 1;
    /// `id` the thread's number, the text its name.
    pub const THREAD: u16 = 2;
    /// `key=value` about the machine.
    pub const MACHINE: u16 = 3;
    /// The run: program, version, pid.
    pub const RUN: u16 = 4;
    /// A journal line (`id` the journal's kind code), as the person reads it.
    pub const JOURNAL: u16 = 5;
}

/// One record. The meaning of `id`, `cause`, `a`, `b`, `c` and `aux` is the event's ([`Ev`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rec {
    /// Nanoseconds since the process started (a span: its start).
    pub t: u64,
    /// A span's length, nanoseconds.
    pub dur: u64,
    pub id: u64,
    pub cause: u64,
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub ev: u16,
    /// The thread's number in this run (its name is a [`text::THREAD`] record).
    pub th: u16,
    pub aux: u32,
}

const REC_BYTES: usize = 64;

impl Rec {
    pub fn kind(&self) -> Option<Ev> {
        Ev::from_u16(self.ev)
    }

    pub fn end(&self) -> u64 {
        self.t + self.dur
    }

    fn to_bytes(self) -> [u8; REC_BYTES] {
        let mut o = [0u8; REC_BYTES];
        for (i, v) in [self.t, self.dur, self.id, self.cause, self.a, self.b, self.c].into_iter().enumerate() {
            o[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        o[56..58].copy_from_slice(&self.ev.to_le_bytes());
        o[58..60].copy_from_slice(&self.th.to_le_bytes());
        o[60..64].copy_from_slice(&self.aux.to_le_bytes());
        o
    }

    fn from_bytes(b: &[u8]) -> Rec {
        let u = |i: usize| u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
        Rec {
            t: u(0),
            dur: u(1),
            id: u(2),
            cause: u(3),
            a: u(4),
            b: u(5),
            c: u(6),
            ev: u16::from_le_bytes([b[56], b[57]]),
            th: u16::from_le_bytes([b[58], b[59]]),
            aux: u32::from_le_bytes([b[60], b[61], b[62], b[63]]),
        }
    }
}

/// A text record (names, threads, the machine, the run, journal lines).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub t: u64,
    pub id: u64,
    pub th: u16,
    pub kind: u16,
    pub s: String,
}

// ---- the clock, threads, causes, ids -----------------------------------------------------------

struct Start {
    at: Instant,
    unix_ns: u64,
}

fn start() -> &'static Start {
    static S: OnceLock<Start> = OnceLock::new();
    S.get_or_init(|| Start {
        at: Instant::now(),
        unix_ns: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64),
    })
}

/// The moment the process's clock starts (the journal and the trace share it). Call early.
pub fn start_instant() -> Instant {
    start().at
}

/// Unix nanoseconds at [`start_instant`].
pub fn start_unix_ns() -> u64 {
    start().unix_ns
}

/// Nanoseconds since [`start_instant`].
#[inline]
pub fn now_ns() -> u64 {
    start().at.elapsed().as_nanos() as u64
}

static NEXT_TH: AtomicU16 = AtomicU16::new(0);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static TH: Cell<u16> = const { Cell::new(0) };
    static CAUSE: Cell<u64> = const { Cell::new(0) };
}

/// This thread's number; its first call names the thread in the trace.
fn thread_no() -> u16 {
    TH.with(|t| {
        let v = t.get();
        if v != 0 {
            return v;
        }
        let v = NEXT_TH.fetch_add(1, Ordering::Relaxed).wrapping_add(1).max(1);
        t.set(v);
        let cur = std::thread::current();
        let name = cur.name().map(str::to_string).unwrap_or_else(|| format!("{:?}", cur.id()));
        push_text(Text { t: now_ns(), id: v as u64, th: v, kind: text::THREAD, s: name });
        v
    })
}

/// A new id for a frame, a job, a span others refer to. Never 0, never with the top bit (keys).
pub fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// The cause this thread's records carry now.
pub fn cause() -> u64 {
    CAUSE.with(|c| c.get())
}

/// Records made on this thread while the guard lives carry `id` as their cause.
#[must_use]
pub fn with_cause(id: u64) -> CauseGuard {
    let prev = CAUSE.with(|c| c.replace(id));
    CauseGuard(prev)
}

pub struct CauseGuard(u64);

impl Drop for CauseGuard {
    fn drop(&mut self) {
        CAUSE.with(|c| c.set(self.0));
    }
}

fn mix64(mut h: u64, v: u64) -> u64 {
    h ^= v.wrapping_add(0x9e37_79b9_7f4a_7c15).wrapping_add(h << 6).wrapping_add(h >> 2);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce5_e4b9);
    (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb)
}

/// The id of a cache key (the decode request, the decoded entry, the eviction and the frame waiting
/// for it name the same number). Audio: size `(0, 0)`. The top bit is set: never a [`next_id`].
pub fn key_id(source: u64, w: u32, h: u32, idx: i64) -> u64 {
    let mut x = mix64(0x006b_746b_6579, source);
    x = mix64(x, size(w, h));
    mix64(x, idx as u64) | (1 << 63)
}

/// A frame size packed into one number (`w << 32 | h`).
pub fn size(w: u32, h: u32) -> u64 {
    ((w as u64) << 32) | h as u64
}

// ---- names ---------------------------------------------------------------------------------------

static NAMES: [AtomicU32; 4096] = [const { AtomicU32::new(0) }; 4096];

fn fnv32(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h.max(1)
}

/// The number of a name; the first use writes the string into the trace. Lock-free; costs a hash.
pub fn name(s: &str) -> u32 {
    let h = fnv32(s);
    if !on() {
        return h;
    }
    let mask = NAMES.len() - 1;
    let mut i = h as usize & mask;
    for _ in 0..NAMES.len() {
        match NAMES[i].load(Ordering::Relaxed) {
            v if v == h => return h,
            0 => match NAMES[i].compare_exchange(0, h, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => {
                    push_text(Text { t: now_ns(), id: h as u64, th: 0, kind: text::NAME, s: s.to_string() });
                    return h;
                }
                Err(v) if v == h => return h,
                Err(_) => {}
            },
            _ => {}
        }
        i = (i + 1) & mask;
    }
    h
}

// ---- the ring ------------------------------------------------------------------------------------

struct Slot {
    /// `2·turn` — free for the producer of that turn; `2·turn + 1` — holds its record.
    seq: AtomicU64,
    rec: UnsafeCell<Rec>,
}

struct Ring([Slot; RING]);

// SAFETY: a slot's record is written only by the producer that won its position (the CAS on HEAD
// while `seq` said free) and read only by the one writer after `seq` said full (Acquire/Release).
unsafe impl Sync for Ring {}

static SLOTS: Ring = Ring([const { Slot { seq: AtomicU64::new(0), rec: UnsafeCell::new(ZERO) } }; RING]);
const ZERO: Rec = Rec { t: 0, dur: 0, id: 0, cause: 0, a: 0, b: 0, c: 0, ev: 0, th: 0, aux: 0 };
static HEAD: AtomicU64 = AtomicU64::new(0);
static TAIL: AtomicU64 = AtomicU64::new(0);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static ON: AtomicBool = AtomicBool::new(false);

/// Is the trace recording? One relaxed load.
#[inline]
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Store one record. Never blocks; a full ring drops it and counts it.
pub fn push(r: Rec) {
    if !on() {
        return;
    }
    let mut pos = HEAD.load(Ordering::Relaxed);
    loop {
        let slot = &SLOTS.0[pos as usize & (RING - 1)];
        let turn = pos / RING as u64;
        let seq = slot.seq.load(Ordering::Acquire);
        if seq == 2 * turn {
            match HEAD.compare_exchange_weak(pos, pos + 1, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => {
                    // SAFETY: this producer owns the slot until it publishes `seq` below
                    unsafe { *slot.rec.get() = r };
                    slot.seq.store(2 * turn + 1, Ordering::Release);
                    wake();
                    return;
                }
                Err(p) => pos = p,
            }
        } else if seq < 2 * turn {
            // the writer has not freed this slot from the turn before: full
            DROPPED.fetch_add(1, Ordering::Relaxed);
            wake();
            return;
        } else {
            pos = HEAD.load(Ordering::Relaxed);
        }
    }
}

/// Take what the ring holds, in order, up to `max`.
fn drain_ring(out: &mut Vec<Rec>, max: usize) -> usize {
    let mut n = 0;
    let mut pos = TAIL.load(Ordering::Relaxed);
    while n < max {
        let slot = &SLOTS.0[pos as usize & (RING - 1)];
        let turn = pos / RING as u64;
        if slot.seq.load(Ordering::Acquire) != 2 * turn + 1 {
            break;
        }
        // SAFETY: published by its producer; nobody writes it until `seq` says free again
        out.push(unsafe { *slot.rec.get() });
        slot.seq.store(2 * turn + 2, Ordering::Release);
        pos += 1;
        n += 1;
    }
    TAIL.store(pos, Ordering::Relaxed);
    n
}

fn ring_nonempty() -> bool {
    let pos = TAIL.load(Ordering::Relaxed);
    let slot = &SLOTS.0[pos as usize & (RING - 1)];
    slot.seq.load(Ordering::Acquire) == 2 * (pos / RING as u64) + 1
}

static TEXTS: Mutex<Vec<Text>> = Mutex::new(Vec::new());
static TEXTS_PUSHED: AtomicU64 = AtomicU64::new(0);
static TEXTS_DONE: AtomicU64 = AtomicU64::new(0);

/// A text record: never from the audio render thread's loop (it locks and allocates).
pub fn push_text(t: Text) {
    if !on() {
        return;
    }
    TEXTS.lock().unwrap_or_else(|p| p.into_inner()).push(t);
    TEXTS_PUSHED.fetch_add(1, Ordering::Release);
    wake();
}

/// A line of the text journal, mirrored on the same clock.
pub fn journal(code: u64, line: &str) {
    journal_at(now_ns(), code, line);
}

/// A journal line of an event at `t` ns (a run of repeats closed later, a long frame).
pub fn journal_at(t: u64, code: u64, line: &str) {
    if on() {
        push_text(Text { t, id: code, th: thread_no(), kind: text::JOURNAL, s: line.to_string() });
    }
}

/// A fact about the machine (`key=value`); repeated at the head of every segment.
pub fn machine(key: &str, value: &str) {
    if on() {
        push_text(Text { t: now_ns(), id: 0, th: 0, kind: text::MACHINE, s: format!("{key}={value}") });
    }
}

/// What every run knows of its machine without a device: the processor, cores, memory, the OS.
pub fn machine_basics() {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let cpu = read("/proc/cpuinfo");
    if let Some(m) = cpu.lines().find(|l| l.starts_with("model name")).and_then(|l| l.split_once(':')) {
        machine("cpu", m.1.trim());
    }
    if let Ok(n) = std::thread::available_parallelism() {
        machine("cores", &n.get().to_string());
    }
    let mem = read("/proc/meminfo");
    if let Some(m) = mem.lines().find(|l| l.starts_with("MemTotal")).and_then(|l| l.split_once(':')) {
        machine("memory", m.1.trim());
    }
    let os = read("/etc/os-release");
    if let Some(m) = os.lines().find(|l| l.starts_with("PRETTY_NAME=")) {
        machine("os", m.trim_start_matches("PRETTY_NAME=").trim_matches('"'));
    } else {
        machine("os", std::env::consts::OS);
    }
    let kernel = read("/proc/sys/kernel/osrelease");
    if !kernel.trim().is_empty() {
        machine("kernel", kernel.trim());
    }
    machine("arch", std::env::consts::ARCH);
}

// ---- building records ----------------------------------------------------------------------------

/// A record under construction, stamped now with this thread and its cause. Nothing when off.
#[must_use]
pub struct E(Rec);

/// An instant event.
#[inline]
pub fn ev(e: Ev) -> E {
    if !on() {
        return E(ZERO);
    }
    E(Rec { t: now_ns(), ev: e as u16, th: thread_no(), cause: cause(), ..ZERO })
}

impl E {
    pub fn id(mut self, v: u64) -> E {
        self.0.id = v;
        self
    }
    pub fn cause(mut self, v: u64) -> E {
        self.0.cause = v;
        self
    }
    pub fn a(mut self, v: u64) -> E {
        self.0.a = v;
        self
    }
    pub fn b(mut self, v: u64) -> E {
        self.0.b = v;
        self
    }
    pub fn c(mut self, v: u64) -> E {
        self.0.c = v;
        self
    }
    pub fn aux(mut self, v: u32) -> E {
        self.0.aux = v;
        self
    }
    /// The event happened at `t` ns, not now.
    pub fn at(mut self, t: u64) -> E {
        self.0.t = t;
        self
    }
    /// A span that ended now and lasted `ns`.
    pub fn lasted(mut self, ns: u64) -> E {
        self.0.t = self.0.t.saturating_sub(ns);
        self.0.dur = ns;
        self
    }
    pub fn emit(self) {
        if self.0.ev != 0 {
            push(self.0);
        }
    }
}

/// A span: stamped at its start, recorded when dropped with its length.
#[must_use]
pub struct Span(Rec);

#[inline]
pub fn span(e: Ev) -> Span {
    Span(ev(e).0)
}

impl Span {
    pub fn id(&mut self, v: u64) -> &mut Span {
        self.0.id = v;
        self
    }
    pub fn a(&mut self, v: u64) -> &mut Span {
        self.0.a = v;
        self
    }
    pub fn b(&mut self, v: u64) -> &mut Span {
        self.0.b = v;
        self
    }
    pub fn c(&mut self, v: u64) -> &mut Span {
        self.0.c = v;
        self
    }
    pub fn aux(&mut self, v: u32) -> &mut Span {
        self.0.aux = v;
        self
    }
    pub fn cause(&mut self, v: u64) -> &mut Span {
        self.0.cause = v;
        self
    }
    /// Do not record it.
    pub fn cancel(mut self) {
        self.0.ev = 0;
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        if self.0.ev != 0 {
            self.0.dur = now_ns().saturating_sub(self.0.t);
            push(self.0);
        }
    }
}

// ---- the writer ----------------------------------------------------------------------------------

/// Where and how much.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The directory of the ring files; `None` — memory only (a test's capture).
    pub dir: Option<PathBuf>,
    pub segment_bytes: u64,
    /// All segments of all runs in the directory together.
    pub budget_bytes: u64,
    /// The program and its version, for the run record.
    pub label: String,
}

impl Config {
    pub fn new(dir: Option<PathBuf>, label: &str) -> Config {
        Config { dir, segment_bytes: 8 << 20, budget_bytes: 128 << 20, label: label.to_string() }
    }
}

static CONFIG: Mutex<Option<Config>> = Mutex::new(None);
static WRITER: OnceLock<std::thread::Thread> = OnceLock::new();
static PARKED: AtomicBool = AtomicBool::new(false);
static DRAINED: AtomicU64 = AtomicU64::new(0);
/// The writer's passes, counted at the top of each (rest-is-said D1: its own atomic, outside `rest::EPOCH` — recording
/// is not work). With `PARKED` it says rest: parked and no pass since is a writer that did not wake (t2142).
static PASSES: AtomicU64 = AtomicU64::new(0);
static PAUSED: AtomicBool = AtomicBool::new(false);
static CAPTURE: Mutex<Option<Vec<Item>>> = Mutex::new(None);
static RUN_ID: AtomicU64 = AtomicU64::new(0);

/// One thing read back from a trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Rec(Rec),
    Text(Text),
}

/// The producer's half of the park handshake (play-start-and-prefetch D2): the writer stores
/// `PARKED` and then looks at the ring, a producer publishes into the ring and then looks at
/// `PARKED`. Each side's store must be seen before its own load, or both miss the other — a store
/// followed by a load of another location may be reordered (x86's store buffer does it) — and the
/// writer parks over a record nobody wakes it for. The fence pairs with the writer's `SeqCst`.
#[inline]
fn wake() {
    std::sync::atomic::fence(Ordering::SeqCst);
    if PARKED.load(Ordering::Relaxed) && PARKED.swap(false, Ordering::AcqRel)
        && let Some(w) = WRITER.get()
    {
        w.unpark();
    }
}

/// Start recording into `cfg.dir` (the writer thread starts once; a later call changes where the
/// next segment goes). Writes the run record and the machine's basics.
pub fn install(cfg: Config) {
    let label = cfg.label.clone();
    *CONFIG.lock().unwrap_or_else(|p| p.into_inner()) = Some(cfg);
    RUN_ID.store(mix64(start_unix_ns(), std::process::id() as u64), Ordering::Relaxed);
    if WRITER.get().is_none() {
        let spawned = std::thread::Builder::new().name("trace-writer".into()).spawn(writer);
        match spawned {
            Ok(h) => {
                let _ = WRITER.set(h.thread().clone());
            }
            Err(_) => return,
        }
    }
    ON.store(true, Ordering::Release);
    push_text(Text {
        t: now_ns(),
        id: RUN_ID.load(Ordering::Relaxed),
        th: 0,
        kind: text::RUN,
        s: format!("{label} pid={}", std::process::id()),
    });
    machine_basics();
}

/// Stop recording (tests): records made after this are not stored.
pub fn uninstall() {
    // a test's: it waits for the writer as long as a test waits
    let _ = flush_until(crate::test_deadline());
    ON.store(false, Ordering::Release);
}

/// How long [`flush`] waits at most: a panic hook must not hold a dying process longer.
pub const FLUSH_LIMIT: Duration = Duration::from_secs(2);

/// How many records are taken and not yet written: the writer is a lowered thread, and on a loaded machine it writes
/// earlier records seconds later (found-defects 1172: the live `idle` read their late write as recording at rest).
pub fn unwritten() -> u64 {
    let texts = TEXTS_PUSHED.load(Ordering::Acquire).saturating_sub(TEXTS_DONE.load(Ordering::Acquire));
    HEAD.load(Ordering::Acquire).saturating_sub(DRAINED.load(Ordering::Acquire)) + texts
}

/// Wait until everything recorded so far is in the file (a panic hook, a close), at most
/// [`FLUSH_LIMIT`]. `false` — the writer stands (a busy disk) and the tail is not there yet.
#[must_use = "false: the records are not in the file yet"]
pub fn flush() -> bool {
    flush_until(Instant::now() + FLUSH_LIMIT)
}

fn flush_until(until: Instant) -> bool {
    if WRITER.get().is_none() {
        return true;
    }
    let target = (HEAD.load(Ordering::Acquire), TEXTS_PUSHED.load(Ordering::Acquire));
    while Instant::now() < until {
        if TAIL.load(Ordering::Acquire) >= target.0.min(HEAD.load(Ordering::Acquire))
            && TEXTS_DONE.load(Ordering::Acquire) >= target.1
            && DRAINED.load(Ordering::Acquire) >= target.0
        {
            return true;
        }
        if let Some(w) = WRITER.get() {
            PARKED.store(false, Ordering::Release);
            w.unpark();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    false
}

/// Records lost to a full ring so far.
pub fn dropped() -> u64 {
    DROPPED.load(Ordering::Relaxed)
}

struct Seg {
    file: std::fs::File,
    bytes: u64,
}

struct Writer {
    seg: Option<Seg>,
    dir: Option<PathBuf>,
    seq: u32,
    /// Names, threads, machine and run records: repeated at each segment's head.
    heads: Vec<Text>,
    lost_said: u64,
}

fn writer() {
    // deadline-thread-priority D6: recording is not work; the writer loses to the render under contention
    let _ = crate::prio::ask(crate::prio::Want::Background);
    let mut w = Writer { seg: None, dir: None, seq: 0, heads: Vec::new(), lost_said: 0 };
    let mut recs = Vec::with_capacity(4096);
    let mut buf: Vec<u8> = Vec::with_capacity(1 << 20);
    loop {
        PASSES.fetch_add(1, Ordering::Relaxed);
        if PAUSED.load(Ordering::Acquire) {
            std::thread::park_timeout(Duration::from_millis(5));
            continue;
        }
        let mut texts = std::mem::take(&mut *TEXTS.lock().unwrap_or_else(|p| p.into_inner()));
        recs.clear();
        let n = drain_ring(&mut recs, RING);
        let lost = DROPPED.load(Ordering::Relaxed);
        if lost != w.lost_said {
            recs.push(Rec { t: now_ns(), ev: Ev::Dropped as u16, a: lost - w.lost_said, ..ZERO });
            w.lost_said = lost;
        }
        let got = n + texts.len();
        if got > 0 || !recs.is_empty() {
            w.write(&mut texts, &recs, &mut buf);
        }
        TEXTS_DONE.fetch_add(texts.len() as u64, Ordering::AcqRel);
        DRAINED.store(TAIL.load(Ordering::Relaxed), Ordering::Release);
        if got > 0 {
            std::thread::sleep(BATCH);
            continue;
        }
        PARKED.store(true, Ordering::SeqCst);
        let pending = ring_nonempty() || !TEXTS.lock().unwrap_or_else(|p| p.into_inner()).is_empty();
        if pending {
            PARKED.store(false, Ordering::SeqCst);
            continue;
        }
        std::thread::park();
        PARKED.store(false, Ordering::SeqCst);
    }
}

impl Writer {
    fn write(&mut self, texts: &mut [Text], recs: &[Rec], buf: &mut Vec<u8>) {
        for t in texts.iter() {
            if matches!(t.kind, text::NAME | text::THREAD | text::MACHINE | text::RUN) {
                self.heads.push(t.clone());
            }
        }
        if let Ok(mut c) = CAPTURE.lock()
            && let Some(v) = c.as_mut()
        {
            v.extend(texts.iter().cloned().map(Item::Text));
            v.extend(recs.iter().copied().map(Item::Rec));
        }
        let cfg = CONFIG.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let Some(cfg) = cfg else { return };
        let Some(dir) = cfg.dir.clone() else {
            self.seg = None;
            return;
        };
        if self.dir.as_ref() != Some(&dir) || self.seg.is_none() {
            self.open(&dir, &cfg);
        }
        buf.clear();
        for t in texts.iter() {
            put_text(buf, t);
            self.roll(buf, &dir, &cfg);
        }
        for r in recs {
            buf.push(1);
            buf.extend_from_slice(&r.to_bytes());
            self.roll(buf, &dir, &cfg);
        }
        self.put(buf);
    }

    /// Past the segment's size the bytes so far go into it and a new segment opens.
    fn roll(&mut self, buf: &mut Vec<u8>, dir: &Path, cfg: &Config) {
        if self.seg.as_ref().is_some_and(|s| s.bytes + buf.len() as u64 >= cfg.segment_bytes) {
            self.put(buf);
            self.open(dir, cfg);
        }
    }

    fn put(&mut self, buf: &mut Vec<u8>) {
        if let Some(s) = self.seg.as_mut() {
            if s.file.write_all(buf).is_ok() {
                s.bytes += buf.len() as u64;
            } else {
                self.seg = None;
            }
        }
        buf.clear();
    }

    fn open(&mut self, dir: &Path, cfg: &Config) {
        self.seg = None;
        self.dir = Some(dir.to_path_buf());
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        self.seq += 1;
        let name = format!("{:013}-{}-{:05}.{EXT}", start_unix_ns() / 1_000_000, std::process::id(), self.seq);
        prune(dir, cfg.budget_bytes.saturating_sub(cfg.segment_bytes));
        let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(name)) else {
            return;
        };
        let mut head = Vec::with_capacity(4096);
        head.extend_from_slice(MAGIC);
        head.extend_from_slice(&FORMAT.to_le_bytes());
        head.extend_from_slice(&std::process::id().to_le_bytes());
        head.extend_from_slice(&RUN_ID.load(Ordering::Relaxed).to_le_bytes());
        head.extend_from_slice(&start_unix_ns().to_le_bytes());
        for t in &self.heads {
            put_text(&mut head, t);
        }
        if file.write_all(&head).is_ok() {
            self.seg = Some(Seg { file, bytes: head.len() as u64 });
        }
    }
}

fn put_text(buf: &mut Vec<u8>, t: &Text) {
    buf.push(2);
    buf.extend_from_slice(&t.t.to_le_bytes());
    buf.extend_from_slice(&t.id.to_le_bytes());
    buf.extend_from_slice(&t.th.to_le_bytes());
    buf.extend_from_slice(&t.kind.to_le_bytes());
    let s = t.s.as_bytes();
    let n = s.len().min(u16::MAX as usize * 4);
    buf.extend_from_slice(&(n as u32).to_le_bytes());
    buf.extend_from_slice(&s[..n]);
}

/// The segments of a directory, oldest first.
pub fn segments(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == EXT)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Delete the oldest segments until the rest fit `keep` bytes.
fn prune(dir: &Path, keep: u64) {
    let segs = segments(dir);
    let sizes: Vec<u64> = segs.iter().map(|p| std::fs::metadata(p).map_or(0, |m| m.len())).collect();
    let mut total: u64 = sizes.iter().sum();
    for (p, s) in segs.iter().zip(sizes) {
        if total <= keep {
            break;
        }
        if std::fs::remove_file(p).is_ok() {
            total -= s;
        }
    }
}

// ---- reading -------------------------------------------------------------------------------------

/// One run as read back: records in time order, texts, names and threads resolved.
#[derive(Debug, Default, Clone)]
pub struct Run {
    pub id: u64,
    pub pid: u32,
    pub start_unix_ns: u64,
    pub recs: Vec<Rec>,
    pub texts: Vec<Text>,
    pub names: HashMap<u32, String>,
    pub threads: HashMap<u16, String>,
    pub machine: Vec<(String, String)>,
    pub label: String,
    pub files: Vec<PathBuf>,
}

impl Run {
    pub fn name_of(&self, h: u32) -> String {
        self.names.get(&h).cloned().unwrap_or_else(|| format!("#{h:08x}"))
    }
    pub fn thread_of(&self, th: u16) -> String {
        self.threads.get(&th).cloned().unwrap_or_else(|| format!("thread {th}"))
    }
}

/// Read one segment: `(run id, pid, start, items)`.
pub fn read_segment(path: &Path) -> std::io::Result<(u64, u32, u64, Vec<Item>)> {
    let mut data = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut data)?;
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{}: not a trace", path.display()));
    if data.len() < 32 || &data[..8] != MAGIC {
        return Err(bad());
    }
    let pid = u32::from_le_bytes(data[12..16].try_into().unwrap());
    let run = u64::from_le_bytes(data[16..24].try_into().unwrap());
    let start = u64::from_le_bytes(data[24..32].try_into().unwrap());
    let mut items = Vec::new();
    let mut i = 32;
    // a killed writer may leave a torn last item: stop there
    while i < data.len() {
        match data[i] {
            1 if i + 1 + REC_BYTES <= data.len() => {
                items.push(Item::Rec(Rec::from_bytes(&data[i + 1..i + 1 + REC_BYTES])));
                i += 1 + REC_BYTES;
            }
            2 if i + 25 <= data.len() => {
                let u = |o: usize| u64::from_le_bytes(data[i + o..i + o + 8].try_into().unwrap());
                let th = u16::from_le_bytes([data[i + 17], data[i + 18]]);
                let kind = u16::from_le_bytes([data[i + 19], data[i + 20]]);
                let n = u32::from_le_bytes(data[i + 21..i + 25].try_into().unwrap()) as usize;
                if i + 25 + n > data.len() {
                    break;
                }
                let s = String::from_utf8_lossy(&data[i + 25..i + 25 + n]).into_owned();
                items.push(Item::Text(Text { t: u(1), id: u(9), th, kind, s }));
                i += 25 + n;
            }
            _ => break,
        }
    }
    Ok((run, pid, start, items))
}

/// Read a trace: a segment file, or a directory of them. Runs oldest first.
pub fn load(path: &Path) -> std::io::Result<Vec<Run>> {
    let files = if path.is_dir() { segments(path) } else { vec![path.to_path_buf()] };
    let mut runs: Vec<Run> = Vec::new();
    for f in files {
        let Ok((id, pid, start, items)) = read_segment(&f) else { continue };
        let r = match runs.iter_mut().position(|r| r.id == id) {
            Some(i) => &mut runs[i],
            None => {
                runs.push(Run { id, pid, start_unix_ns: start, ..Default::default() });
                runs.last_mut().unwrap()
            }
        };
        r.files.push(f.clone());
        for it in items {
            match it {
                Item::Rec(x) => r.recs.push(x),
                Item::Text(t) => match t.kind {
                    text::NAME => {
                        r.names.insert(t.id as u32, t.s);
                    }
                    text::THREAD => {
                        r.threads.insert(t.id as u16, t.s);
                    }
                    text::MACHINE => {
                        if let Some((k, v)) = t.s.split_once('=')
                            && !r.machine.iter().any(|(a, b)| a == k && b == v)
                        {
                            r.machine.push((k.to_string(), v.to_string()));
                        }
                    }
                    text::RUN => r.label = t.s,
                    _ => r.texts.push(t),
                },
            }
        }
    }
    for r in &mut runs {
        r.recs.sort_by_key(|x| (x.t, x.ev));
        r.texts.sort_by_key(|x| x.t);
    }
    runs.sort_by_key(|r| r.start_unix_ns);
    Ok(runs)
}

/// Tests: what the writer drained while a capture was on.
pub mod testing {
    use super::*;

    static ONE: Mutex<()> = Mutex::new(());

    /// Record into memory for the closure's length (one capture at a time in a process); the items
    /// other threads recorded meanwhile come too — select by id.
    pub fn capture(f: impl FnOnce()) -> Vec<Item> {
        let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
        let was = CONFIG.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if !on() {
            install(Config::new(None, "test"));
        }
        self::flush();
        *CAPTURE.lock().unwrap() = Some(Vec::new());
        f();
        self::flush();
        let got = CAPTURE.lock().unwrap().take().unwrap_or_default();
        if was.is_none() {
            ON.store(false, Ordering::Release);
        }
        got
    }

    /// Everything recorded so far is in the file or the capture. [`super::flush`] gives up after
    /// [`FLUSH_LIMIT`]: on a busy disk a test then read what the writer had not written (found-defects 918, 961).
    pub fn flush() {
        flush_until(crate::test_deadline());
    }

    /// [`flush`] up to `until`; past it, a failure that names the writer and what it has not written.
    pub fn flush_until(until: Instant) {
        let target = (HEAD.load(Ordering::Acquire), TEXTS_PUSHED.load(Ordering::Acquire));
        if !super::flush_until(until) {
            let left = target.0.saturating_sub(DRAINED.load(Ordering::Acquire));
            let texts = target.1.saturating_sub(TEXTS_DONE.load(Ordering::Acquire));
            let held = if PAUSED.load(Ordering::Acquire) { "held (pause_writer)" } else { "busy" };
            panic!("the trace's writer stands, {held}: {left} records and {texts} texts not written; {}", crate::testing::context());
        }
    }

    /// The records of a capture.
    pub fn recs(items: &[Item]) -> Vec<Rec> {
        items.iter().filter_map(|i| if let Item::Rec(r) = i { Some(*r) } else { None }).collect()
    }

    /// The text a [`name`] hash stands for among `items` (its first record), or "".
    pub fn name_of(items: &[Item], h: u32) -> String {
        items
            .iter()
            .find_map(|i| match i {
                Item::Text(t) if t.kind == text::NAME && t.id == h as u64 => Some(t.s.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Hold the writer (a full ring) while the guard lives.
    pub fn pause_writer() -> PauseGuard {
        PAUSED.store(true, Ordering::Release);
        PauseGuard
    }

    pub struct PauseGuard;

    impl Drop for PauseGuard {
        fn drop(&mut self) {
            PAUSED.store(false, Ordering::Release);
            if let Some(w) = WRITER.get() {
                w.unpark();
            }
        }
    }

    /// The process's one test lock for tests that change the trace's config.
    pub fn lock() -> std::sync::MutexGuard<'static, ()> {
        ONE.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[cfg(test)]
mod tests;
