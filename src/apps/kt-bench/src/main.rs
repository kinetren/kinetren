//! `kt-bench`: the hot paths of playback as numbers (app-lib-bench, kkt-26.12.25 z9,
//! the benches the memory research named — `openspec/changes/memory-pools-research`):
//!
//! - `decode-frames [--frames N] [--size WxH] [--file PATH]` — the frame production
//!   path (research Part 2 site 1: a fresh zeroed heap block per decoded frame).
//!   Synthetic frames by default; `--file` runs the real decode path against a fixture
//!   (`src/fixtures/out/*.mp4`; `src/fixtures/gen.sh` makes them).
//! - `ledger-probe [--calls N]` — `kt_gpu::memory::available()`, the /proc walk the
//!   research measured at ~1000 calls per second of playback (site 3).
//! - `audio-quantum [--seconds S]` — the audio render's per-burst path over a synthetic
//!   project with FX (the pass's samples): warm, it must stay at ZERO allocations —
//!   the bench form of t2684.
//!
//! Every run prints its allocator (`kt_alloc::chosen`) and, per section,
//! ns/op, allocations/op and bytes/op — the counting allocator wraps `KtAlloc`, so the
//! numbers are true under both the default (jemalloc) and the kill-switch (glibc).

use std::alloc::{GlobalAlloc, Layout};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use kt_alloc::KtAlloc;
use kt_media::{MediaSource, Quality};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

// ---- the counting allocator: wraps the process's allocator, counts calls and bytes ----

static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
/// Around a SOURCE read: the decoder's allocations are the decode's, not the render's
/// (the same line t2684 draws — a bench of the render counts the render).
static PAUSED: AtomicBool = AtomicBool::new(false);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !PAUSED.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
        }
        BYTES.fetch_add(l.size() as u64, Relaxed);
        unsafe { <KtAlloc as GlobalAlloc>::alloc(&KtAlloc, l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { <KtAlloc as GlobalAlloc>::dealloc(&KtAlloc, p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if !PAUSED.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(n as u64, Relaxed);
        }
        unsafe { <KtAlloc as GlobalAlloc>::realloc(&KtAlloc, p, l, n) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if !PAUSED.load(Relaxed) {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(l.size() as u64, Relaxed);
        }
        unsafe { <KtAlloc as GlobalAlloc>::alloc_zeroed(&KtAlloc, l) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Run `f` with the counters reset: (value, ns, calls, bytes).
fn section<T>(f: impl FnOnce() -> T) -> (T, u64, u64, u64) {
    CALLS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    let t = Instant::now();
    let v = f();
    let took = t.elapsed().as_nanos().max(1) as u64;
    (v, took, CALLS.load(Relaxed), BYTES.load(Relaxed))
}

fn arg_num(args: &[String], key: &str, default: u64) -> u64 {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn arg_size(args: &[String], default: (u32, u32)) -> (u32, u32) {
    if let Some(i) = args.iter().position(|a| a == "--size")
        && let Some(v) = args.get(i + 1)
        && let Some((w, h)) = v.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
    {
        return (w, h);
    }
    default
}

fn arg_str<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.iter().position(|a| a == key).and_then(|i| args.get(i + 1)).map(|v| v.as_str())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("");
    println!("kt-bench (allocator: {})", kt_alloc::chosen());
    match cmd {
        "decode-frames" => decode_frames(&args[1..]),
        "ledger-probe" => ledger_probe(&args[1..]),
        "audio-quantum" => audio_quantum(&args[1..]),
        _ => {
            eprintln!(
                "usage: kt-bench decode-frames [--frames N] [--size WxH] [--file PATH]\n       \
                 kt-bench ledger-probe [--calls N]\n       \
                 kt-bench audio-quantum [--seconds S]\n\nA fixture for --file: \
                 src/fixtures/out/testsrc_h264.mp4 (src/fixtures/gen.sh makes them)."
            );
            std::process::exit(if cmd.is_empty() { 0 } else { 2 });
        }
    }
}

/// Site 1 of the research: a fresh, zeroed heap block per frame. The first frame warms
/// the source (and the allocator) in; the line below is the steady rate.
fn decode_frames(args: &[String]) {
    let frames = arg_num(args, "--frames", 300);
    let (w, h) = arg_size(args, (1280, 720));
    let fps = 30.0;
    let step = Tick((kt_time::TICK_HZ as f64 / fps) as i64);
    let quality = Quality::new(w, h);
    let file = arg_str(args, "--file").map(|p| p.to_string());

    let mut source: Box<dyn MediaSource> = match &file {
        Some(path) => {
            let mut db = None;
            match kt_media::factory::open_source(path, db.as_mut(), kt_media::factory::Purpose::Preview) {
                Ok(s) => {
                    let (sw, sh) = (s.info().width, s.info().height);
                    println!("decode-frames: {path} (native {sw}x{sh}, asked {w}x{h})");
                    s
                }
                Err(e) => {
                    eprintln!("kt-bench: {path}: {e} (make fixtures with src/fixtures/gen.sh)");
                    std::process::exit(2);
                }
            }
        }
        None => {
            let minutes = (frames as i64 * step.0 + kt_time::TICK_HZ) / kt_time::TICK_HZ + 5;
            println!("decode-frames: synthetic {w}x{h}");
            Box::new(SyntheticSource::new(Tick(kt_time::TICK_HZ * minutes), AudioPattern::Sine { hz: 330.0 }))
        }
    };

    // warm one frame in, then measure
    let _ = source.read_video_frame(Tick(0), Some(quality));
    let ((), took, calls, bytes) = section(|| {
        for i in 1..=frames {
            let pts = Tick(i as i64 * step.0);
            let frame = source.read_video_frame(pts, Some(quality)).expect("a frame");
            black_box(frame.pts);
            black_box(frame.rgba.len());
        }
    });
    println!(
        "  {frames} frames of {w}x{h}: {:?}/frame, {} allocs/frame, {:.2} MB/frame, {:.1} MB/s of fresh zeroed blocks",
        std::time::Duration::from_nanos(took / frames.max(1)),
        calls / frames.max(1),
        bytes as f64 / frames.max(1) as f64 / 1e6,
        bytes as f64 / took.max(1) as f64,
    );
}

/// Site 3 of the research: the ledger's probe walks /proc/meminfo and the cgroup tree.
fn ledger_probe(args: &[String]) {
    let calls = arg_num(args, "--calls", 200);
    kt_gpu::memory::available().expect("the memory probe answers");
    let ((), took, c, bytes) = section(|| {
        for _ in 0..calls {
            black_box(kt_gpu::memory::available());
        }
    });
    println!(
        "  {calls} probes: {:?}/probe, {} allocs/probe, {} B/probe — the ledger asks this {} times/s of playback",
        std::time::Duration::from_nanos(took / calls.max(1)),
        c / calls.max(1),
        bytes / calls.max(1),
        1_000_000_000 / (took / calls.max(1)).max(1),
    );
    println!(
        "  at the ~1000 probes/s the ledger asks during playback that is {} ms of processor per second",
        (took / calls.max(1)) as f64 / 1e6,
    );
}

/// The fetcher that does not count: a source read is the decoder's, not the render's
/// (the line t2684 draws - a bench of the render counts the render).
struct NoCount {
    inner: kt_engine::DirectFetcher,
}

impl kt_engine::AudioFetcher for NoCount {
    fn audio_burst(&mut self, media: MediaId, idx: i64) -> Option<std::sync::Arc<kt_media::AudioBurst>> {
        PAUSED.store(true, Relaxed);
        let r = self.inner.audio_burst(media, idx);
        PAUSED.store(false, Relaxed);
        r
    }
}

/// The pass's samples: the audio render per burst over a project with FX, warps and a
/// keyed stage — warm it MUST be zero allocations (t2684's bench form).
fn audio_quantum(args: &[String]) {
    let seconds = arg_num(args, "--seconds", 4);
    kt_plugins_builtin::install();
    let bursts: u64 = seconds * 48; // one burst ≈ 21.3 ms

    let p = project();
    let mut direct = kt_engine::DirectFetcher::new(None);
    direct.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(kt_time::TICK_HZ * 600), AudioPattern::Sine { hz: 330.0 })));
    let mut f = NoCount { inner: direct };
    let r = kt_engine::AudioRenderer::new(&p);
    let mut store = kt_engine::FxStateStore::new();
    r.sync_fx(&mut store);
    let mut buf = vec![0f32; AUDIO_BURST_FRAMES * AUDIO_CHANNELS];

    // warm: rings, pools, the FX states — and the measured section CONTINUES from the
    // warm position (a restart at 0 would be a seek, and a seek legitimately allocates:
    // the first version of this bench counted its own seek that way)
    let mut at = 0i64;
    for _ in 0..188 {
        r.render_frames_with(&mut f, &mut store, at, &mut buf);
        at += AUDIO_BURST_FRAMES as i64;
    }
    let ((), took, calls, bytes) = section(|| {
        for _ in 0..bursts {
            r.render_frames_with(&mut f, &mut store, at, &mut buf);
            at += AUDIO_BURST_FRAMES as i64;
        }
    });
    println!(
        "  {bursts} bursts of {} frames over warp+fx+stage: {:?}/burst, {} allocs/burst, {} B/burst{}",
        AUDIO_BURST_FRAMES,
        std::time::Duration::from_nanos(took / bursts.max(1)),
        calls / bursts.max(1),
        bytes / bursts.max(1),
        if calls == 0 { " — the render is clean (t2684 holds)" } else { " — ALLOCATIONS IN THE WARM RENDER (t2684 broken)" },
    );
    drop(p);
}

/// A small project with each render path: a warped event with an FX chain, a plain
/// event, and a keyed track stage (the mixdown_alloc kit's shape, trimmed).
fn project() -> Project {
    use kt_model::LaneKind::Audio as A;
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: PitchEngine::Wsola,
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:1".to_string()));
    let len = 48_000 * 20;
    let mut fx = FxInstance::all().iter().find(|f| f.tag() == "slowed_reverb").expect("built-in").clone();
    fx.set_param("rate", 0.7);
    fx.set_param("mix", 0.3);
    p.clips.push(ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Audio,
        lane: 0,
        start: Tick::from_audio_frames(0),
        duration: Tick::from_audio_frames(len),
        source_in: Tick::from_audio_frames(4_800),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx: vec![fx],
        fx_auto: Vec::new(),
        fx_bypass: vec![],
        fx_off: false,
        fx_in: Vec::new(),
        opacity: 1.0,
    });
    p.ensure_tracks(A, 1);
    let t = p.track_at_mut(A, 0).unwrap();
    t.fx = vec![FxInstance::all().iter().find(|f| f.tag() == "limiter").expect("built-in").clone()];
    p.validate().expect("a valid project");
    p
}
