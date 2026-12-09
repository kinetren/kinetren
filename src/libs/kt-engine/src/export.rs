//! Export. Invariants 7 and 9:
//! - a SINGLE render path: the same AudioRenderer/VideoRenderer as the preview
//!   (a different clock — “as ready”, a different Quality — the project's resolution);
//! - zero temporary files: the frames and the audio go to libavcodec/libavformat in this process
//!   (`kt_media::muxer`), which encode and mux on the fly; no external binary, no pipe.
//!   (The old engine wrote gigabytes of rgb24+s16le into tmpfs — defect o.)
//!
//! `render_raw_*` hands raw streams to the callbacks — the golden tests stand on this
//! (test 11: stream hashes + “preview == export” by construction).

use crate::audio::AudioRenderer;
use crate::fetch::DirectFetcher;
use crate::fxstore::FxStateStore;
use crate::source_id;
use crate::video::{VideoRenderer, video_cache_idx};
use crate::video_plan::VideoGpuExec;
use kt_cache::{BurstCache, CacheConfig};
use kt_media::{MediaSource, Quality};
use kt_model::{MediaId, Project};
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub use crate::export_pipeline::{ExportConverter, ExportProfile, ExportSink, MuxConverter, mux_converter, mux_layout};

/// Export progress (ETA/speed is computed by the UI — wall-clock is not ours, inv. 11).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExportProgress {
    pub audio_frames: u64,
    pub total_audio_frames: u64,
    pub video_frames: u64,
    pub total_video_frames: u64,
    /// Current phase (item 17: visible what the export is busy with).
    pub phase: ExportPhase,
    /// Encoded bytes handed to the muxer so far, per stream (render-window-v1-parity, D2):
    /// counts, never times — the size, the estimate and the bitrate are the caller's arithmetic.
    pub video_bytes: u64,
    pub audio_bytes: u64,
    /// Frames of the wand paths laid before the video (wand-follow D4, `ExportPhase::Follow`), of those the range lacks.
    pub follow_frames: u64,
    pub total_follow_frames: u64,
}

/// What an export reports (render-window-v1-parity, D1): EVENTS, not a state — the encoder that
/// opened (once, before the first frame), the progress steps, and log facts. None carries a clock
/// (invariant 11): two runs of one export give the same stream (t955).
#[derive(Debug, Clone, PartialEq)]
pub enum ExportEvent {
    Opened(kt_media::muxer::OpenReport),
    Progress(ExportProgress),
    Log(ExportLog),
}

/// A log FACT, not preformatted text: the UI translates it, a test compares values.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportLog {
    /// A candidate of the cascade exists in this FFmpeg but did not open.
    NotOpened { name: String, code: i32 },
    /// A device candidate skipped before its open (hw-encode-context D3): no device, the
    /// hardware context functions missing, or the frames context refused.
    Skipped { name: String, reason: String },
    /// A source is rendered as its placeholder (the caller's list).
    Placeholder { label: String },
    /// How the frames reached a device encoder (export-into-surface D11): drawn into its own surfaces on the
    /// card, uploaded, and why the rest — or all — went by upload.
    Surface { by_surface: u64, by_upload: u64, why: String },
    /// Consecutive frames were composed without a layer (export-pipeline-determinism D4): the first
    /// and the last frame's time, and the media that gave no picture.
    IncompleteFrames { from: Tick, to: Tick, media: Vec<String> },
    Phase(ExportPhase),
    Finalizing,
    Error(String),
}

/// The log's line of how the frames reached a device encoder (export-into-surface D11), in English.
pub fn surface_line(by_surface: u64, by_upload: u64, why: &str) -> String {
    let total = by_surface + by_upload;
    match by_upload {
        0 => format!("handed to the encoder on the card: {by_surface} of {total}"),
        _ => format!("handed to the encoder on the card: {by_surface} of {total}; by upload: {by_upload} ({why})"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportPhase {
    #[default]
    Video,
    Audio,
    Finalize,
    Done,
    /// The wand paths the range lacks are laid before the first frame (wand-follow D4): reported only when there are.
    Follow,
}

#[derive(Debug, Clone, Default)]
pub struct ExportStats {
    /// Frames and samples WRITTEN, counted where the sink takes them.
    pub video_frames: u64,
    pub audio_frames: u64,
    /// What the export announced (the progress totals); 0 — it announced nothing (render_raw_*).
    pub announced_video: u64,
    pub announced_audio: u64,
    pub underruns: u64,
    /// Which video encoder was chosen (for the UI); empty for render_raw_*.
    pub encoder: String,
    /// Video layers not decoded by the frame's time (in export this is an error
    /// of the source, not of timing — the decode is blocking).
    /// Layers frames were written without: counted at the frame, so a span that failed and healed
    /// is not a loss, and one loss is counted once.
    pub missing_video_layers: u64,
    /// Loudness of the MIXED material (R.49, item 371). `None` — audio was not
    /// measured (video pass) or the material is entirely below the absolute gate.
    ///
    /// Measured on the pass that RUNS ANYWAY: the meter is fed the finished
    /// chunk buffer — not a single new decode and not a single new cycle.
    ///
    /// WITHOUT the master gain — and this is not an oversight: the master gain lives only in
    /// `Player`, it is not in `Project`, nor in .otio, export does not
    /// apply it, and it is set by the meter panel's fader. This is the loudness of
    /// CONTROL, not of the material. Consequence: the number in the preview and the
    /// file's number coincide by construction.
    pub loudness: Option<kt_fx::audio::loudness::Loudness>,
    /// What the program stage did; `None` — the document has none.
    pub program: Option<ProgramReport>,
    /// What the render's own normalization did (program-loudness-levels D8); `None` — off.
    pub normalized: Option<NormalizeReport>,
    /// What the sound says at its times: over the ceiling, a silent channel, an imbalance.
    pub spans: Vec<kt_fx::audio::findings::SoundSpan>,
    /// What the picture says at its times (picture-check D2): black, frozen footage, levels, flashing.
    pub picture: crate::picture::PictureReport,
    /// Where the export's time went, one line (render-speed D2, `ExportProfile::summary`): the render
    /// window writes it into the telemetry journal. Empty for render_raw_*.
    pub stages: String,
    /// The chapters written into the file (chapters-from-markers D4); 0 — none.
    pub chapters: usize,
}

/// What the program stage did to the mix (loudness-norms D9).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ProgramReport {
    pub gain_db: f64,
    /// Loudness the limiter took, LU, and its deepest reduction, dB.
    pub took_lu: f64,
    pub deepest_db: f64,
}

/// A render's normalization step (program-loudness-levels D8): a gain and the true-peak limiter after the program
/// stage, measured over the rendered range by `program::normalize_step`. The project is not changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizeStep {
    pub gain_db: f64,
    pub target: f64,
    pub ceiling_dbtp: f64,
}

/// What the normalization did: its gain, its target and what its limiter took, LU.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizeReport {
    pub step: NormalizeStep,
    pub took_lu: f64,
}

/// The normalization stage over a stream that is fed as it comes: its look-ahead dropped at the head, flushed at the
/// end, so it hands out exactly the frames it was fed.
struct NormTail {
    stage: kt_fx::audio::program::Stage,
    skip: usize,
    buf: Vec<f32>,
    /// The stream before the step, for what the limiter took.
    before: kt_fx::audio::loudness::LoudnessMeter,
    step: NormalizeStep,
}

impl NormTail {
    fn new(step: NormalizeStep) -> NormTail {
        let p = kt_fx::audio::program::Params { gain_db: step.gain_db, ceiling_dbtp: step.ceiling_dbtp };
        NormTail {
            stage: kt_fx::audio::program::Stage::new(p),
            skip: kt_fx::audio::program::LOOKAHEAD * AUDIO_CHANNELS,
            buf: Vec::new(),
            before: kt_fx::audio::loudness::LoudnessMeter::new(),
            step,
        }
    }

    fn feed(&mut self, x: &[f32]) -> &[f32] {
        self.before.feed(x);
        self.buf.clear();
        self.buf.extend_from_slice(x);
        self.stage.process(&mut self.buf);
        let d = self.skip.min(self.buf.len());
        self.skip -= d;
        &self.buf[d..]
    }

    /// The look-ahead's frames, out of zeros.
    fn finish(&mut self) -> Vec<f32> {
        self.buf.clear();
        self.buf.resize(kt_fx::audio::program::LOOKAHEAD * AUDIO_CHANNELS, 0.0);
        self.stage.process(&mut self.buf);
        let d = self.skip.min(self.buf.len());
        self.skip -= d;
        self.buf[d..].to_vec()
    }
}

/// The report's values that stand outside the project's norm, in English (the render log, kt-cli): one
/// line each, and the program stage's own line.
pub fn loudness_lines(
    l: &kt_fx::audio::loudness::Loudness,
    t: &kt_model::LoudnessTarget,
    stage: Option<&ProgramReport>,
) -> Vec<String> {
    let mut out = Vec::new();
    match l.lufs {
        Some(v) if v > -9.0 || (v - t.target_lufs).abs() > 1.0 => {
            out.push(format!("loudness: {v:.1} LUFS against the project's {:.1}", t.target_lufs))
        }
        None => out.push("loudness: silent".to_string()),
        _ => {}
    }
    if l.dbtp > t.ceiling_dbtp {
        out.push(format!("true peak: {:.1} dBTP over the project's {:.1}", l.dbtp, t.ceiling_dbtp));
    }
    if l.lra > 20.0 {
        out.push(format!("loudness range: {:.1} LU", l.lra));
    }
    match [l.channels[0].lufs, l.channels[1].lufs] {
        [Some(a), Some(b)] if (a - b).abs() > 3.0 => out.push(format!("channels: L {a:.1}, R {b:.1} LUFS")),
        [Some(_), None] => out.push("channels: the right one is silent".to_string()),
        [None, Some(_)] => out.push("channels: the left one is silent".to_string()),
        _ => {}
    }
    if let Some(g) = stage {
        out.push(format!(
            "program stage: {:+.1} dB, the limiter took {:.1} LU, deepest {:.1} dB",
            g.gain_db, g.took_lu, g.deepest_db
        ));
    }
    out
}

/// The normalization's report line (D8), in English.
pub fn normalize_line(n: &NormalizeReport) -> String {
    format!("render normalization: {:+.1} dB to {:.1} LUFS, the limiter took {:.1} LU", n.step.gain_db, n.step.target, n.took_lu)
}

impl ExportStats {
    /// The pairs that differ: (frames written, announced) and (samples written, announced)
    /// (render-result-check D2).
    pub fn short(&self) -> (Option<(u64, u64)>, Option<(u64, u64)>) {
        let pair = |w: u64, n: u64| (n > 0 && w != n).then_some((w, n));
        (pair(self.video_frames, self.announced_video), pair(self.audio_frames, self.announced_audio))
    }

    /// Both pairs in one line, for the journal.
    pub fn totals(&self) -> String {
        format!(
            "frames {}/{}, sound {}/{} samples",
            self.video_frames, self.announced_video, self.audio_frames, self.announced_audio
        )
    }
}

/// Export video cache budget.
pub const EXPORT_VIDEO_CACHE_BYTES: usize = 192 * 1024 * 1024;

/// The export's own stream memo (datamosh-codec-path D3): both export bodies size it by this one
/// number (class-walk-revision found two copies of the literal).
pub const EXPORT_STREAM_MEMO_BYTES: usize = 64 << 20;

/// How many frames to decode in one batch so that they GUARANTEED
/// survive in the cache until composition (R.15 item 1). A batch takes no more than
/// half the budget; `layers` — the maximum of SIMULTANEOUS video layers
/// (R.31 item 4: each moment of the chunk holds one frame PER LAYER in the cache —
/// a batch computed for one layer was evicting the pre-frames of neighbouring tracks
/// before composition, and the render lost layers).
pub fn export_chunk_frames(budget_bytes: usize, width: u32, height: u32, layers: usize) -> i64 {
    let frame = (width.max(1) as usize) * (height.max(1) as usize) * 4 * layers.max(1);
    ((budget_bytes / 2) / frame.max(1)).clamp(1, 120) as i64
}

pub fn project_range(project: &Project) -> Tick {
    let material = project.clips.iter().map(|c| c.start + c.duration).max().unwrap_or(Tick::ZERO);
    // a foreign file's edit length (trailing Gap) is counted as its end: the render
    // reaches it with black/silence, as in the reference and melt (R.25)
    project.timeline_end.map_or(material, |e| e.max(material))
}

/// The export audio stream: interleaved f32 48k/2ch in chunks per burst.
/// The same AudioRenderer as in the player; DirectFetcher = “clock as ready”.
pub fn render_raw_audio(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    emit: impl FnMut(&[f32]) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    render_raw_audio_range(project, sources, None, None, &AtomicBool::new(false).into(), |_| {}, emit)
}

/// The full variant: range, the program stage, cancel, progress. `program` is the caller's word
/// (loudness-norms D3): the export gives the document's, a reel's envelope, the measuring jobs and the
/// golden stream none. The loudness is measured after it.
pub fn render_raw_audio_range(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    range: Option<(Tick, Tick)>,
    program: Option<kt_fx::audio::program::Params>,
    cancel: &Arc<AtomicBool>,
    progress: impl FnMut(u64),
    emit: impl FnMut(&[f32]) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    render_raw_audio_normalized(project, sources, range, program, None, cancel, progress, emit)
}

/// The same with a render's normalization step after the program stage (program-loudness-levels D8): what is measured,
/// checked and emitted is its output. `None` is `render_raw_audio_range` byte for byte.
#[allow(clippy::too_many_arguments)]
pub fn render_raw_audio_normalized(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    range: Option<(Tick, Tick)>,
    program: Option<kt_fx::audio::program::Params>,
    normalize: Option<NormalizeStep>,
    cancel: &Arc<AtomicBool>,
    mut progress: impl FnMut(u64),
    mut emit: impl FnMut(&[f32]) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    let mut stats = ExportStats::default();
    let mut fetcher = DirectFetcher::new(None);
    for (id, s) in sources {
        fetcher.add_source(id, s);
    }
    // Generators are opened BY export ITSELF (R.59, stage 2): their addresses
    // are derived from events, and the caller has nowhere to take them from — and the list is
    // the same `gen_sources` by which the player raises them. If the two
    // diverged, the export would render something other than the preview showed.
    for (addr, state) in crate::gen_sources(project) {
        fetcher.add_source(addr, kt_media::factory::open_gen(&state));
    }
    let renderer = AudioRenderer::new(project);
    let mut store = FxStateStore::new();
    renderer.sync_fx(&mut store);
    let (start_frame, end_frame) = match range {
        Some((a, b)) => (a.to_audio_frames(), b.to_audio_frames()),
        None => (0, project_range(project).to_audio_frames()),
    };
    let mut meter = kt_fx::audio::loudness::LoudnessMeter::new();
    let mut finder = kt_fx::audio::findings::Finder::new(project.loudness.ceiling_dbtp);
    let mut chunk = vec![0f32; AUDIO_BURST_FRAMES * AUDIO_CHANNELS];
    let mut head = start_frame;
    // the stage reads the mix its look-ahead early: primed at the head, as the player's
    let mut stage = program.map(|p| (kt_fx::audio::program::Stage::new(p), kt_fx::audio::loudness::LoudnessMeter::new(), p));
    let mut lead = 0i64;
    if let Some((st, before, _)) = &mut stage {
        lead = kt_fx::audio::program::LOOKAHEAD as i64;
        let ahead = &mut chunk[..lead as usize * AUDIO_CHANNELS];
        stats.underruns += renderer.render_frames_with(&mut fetcher, &mut store, head, ahead).underruns;
        before.feed(&ahead[..((end_frame - head).clamp(0, lead)) as usize * AUDIO_CHANNELS]);
        st.prime(ahead);
    }
    let mut deepest = 0f64;
    let mut norm = normalize.map(NormTail::new);
    while head < end_frame {
        // a pausable lane's job (a poster, an analysis, a strip) stops here while the play needs the machine
        // (background-during-play 2.3); an export on its own thread has no job, and goes on
        kt_time::sched::checkpoint_here();
        if cancel.load(Ordering::Acquire) {
            return Err(std::io::Error::other("cancelled"));
        }
        progress(stats.audio_frames);
        let n = ((end_frame - head) as usize).min(AUDIO_BURST_FRAMES);
        let sub = &mut chunk[..n * AUDIO_CHANNELS];
        let s = renderer.render_frames_with(&mut fetcher, &mut store, head + lead, sub);
        stats.underruns += s.underruns;
        if let Some((st, before, _)) = &mut stage {
            before.feed(&sub[..((end_frame - head - lead).clamp(0, n as i64)) as usize * AUDIO_CHANNELS]);
            st.process(sub);
            deepest = deepest.max(st.take_deepest_db());
        }
        let out: &[f32] = match &mut norm {
            Some(t) => t.feed(sub),
            None => sub,
        };
        meter.feed(out);
        finder.feed(out);
        emit(out)?;
        stats.audio_frames += n as u64;
        head += n as i64;
    }
    if let Some(t) = &mut norm {
        let tail = t.finish();
        meter.feed(&tail);
        finder.feed(&tail);
        emit(&tail)?;
    }
    let after = meter.finish();
    // the program stage's output: the step's input where there is one
    let mid = norm.as_mut().map(|t| std::mem::take(&mut t.before).finish().lufs);
    stats.normalized = norm.map(|t| {
        let took_lu = match (mid.flatten(), after.lufs) {
            (Some(b), Some(a)) => (b + t.step.gain_db - a).max(0.0),
            _ => 0.0,
        };
        NormalizeReport { step: t.step, took_lu }
    });
    let stage_out = mid.unwrap_or(after.lufs);
    stats.program = stage.map(|(_, before, p)| ProgramReport {
        gain_db: p.gain_db,
        // what the limiter took: the mix raised by the gain against what came out
        took_lu: match (before.finish().lufs, stage_out) {
            (Some(b), Some(a)) => (b + p.gain_db - a).max(0.0),
            _ => 0.0,
        },
        deepest_db: deepest,
    });
    stats.loudness = Some(after);
    stats.spans = finder.finish();
    Ok(stats)
}

/// Export render backends (R.29): the product (kt-app/kt-cli) passes the executor; without one
/// an export fails with `NO_DEVICE`.
#[derive(Default, Clone)]
pub struct ExportBackends {
    pub video_gpu: Option<Arc<dyn VideoGpuExec>>,
    /// More executors on devices of their own: a software adapter runs one frame per queue, so
    /// each frame worker composes on its own (compute-kernels-render, D4). Empty on a real card.
    pub video_gpu_more: Vec<Arc<dyn VideoGpuExec>>,
    /// How many of several devices compose (render-honest D1): by the measured time, or a script
    /// a test drives.
    pub devices: DeviceCount,
    /// The player's wand follow (wand-follow D4): the export lays the paths its range lacks before its first frame and
    /// its renderer reads them. `None` (the CLI, tests): the seeds stand at their keys, as in a preview with no opener.
    pub wand: Option<Arc<crate::wand_follow::WandFollow>>,
}

/// How many of an export's devices compose its frames (render-honest D1).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum DeviceCount {
    /// As many as the frames written per second of wall say (`export_pipeline::DeviceRule`).
    #[default]
    Measured,
    /// The counts in turn, four frames each, round and round: a test changes the count on purpose.
    Script(Vec<usize>),
}

/// How many frames an export of `[r0, r1)` renders at `fps`: the grid frames from the one that
/// CONTAINS `r0` (the frame the preview shows there, invariant 7) up to, not including, `r1`.
/// The progress total and the render loop both follow this rule (render-crash-and-recovery D1).
pub fn video_frames_in(fps: u32, r0: Tick, r1: Tick) -> u64 {
    let grid = kt_time::FpsGrid::new(fps);
    let step = grid.frame_step();
    let first = grid.align_floor(r0).0;
    if r1.0 <= first {
        return 0;
    }
    ((r1.0 - first + step - 1) / step) as u64
}

/// The export's video stream: RGBA frames on the project's fps grid, the composite is THE SAME
/// frame plan (`VideoRenderer::frame_plan`) as in the preview. A GPU error is an export error.
#[allow(clippy::too_many_arguments)]
pub fn render_raw_video_range_with(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    range: Option<(Tick, Tick)>,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    progress: impl FnMut(u64),
    mut emit: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    render_raw_video_planes(project, sources, quality, range, backends, cancel, None, None, None, &|_, _| {}, progress, |f| match f {
        SerialFrame::Bytes(b) => emit(b),
        SerialFrame::Surface(_) => unreachable!("no surfaces were given"),
    })
}

/// A following wand seed reads its path in an export as in the preview (wand-follow D4): what the range's events lack is
/// laid before the first frame, on this thread, and the renderer reads the store. Without the player's follow nothing is
/// laid and nothing is read: the seeds stand at their keys. A cancel stops the laying; the frame loop then stops too.
pub(crate) fn follow_wands(
    project: &Project,
    range: Option<(Tick, Tick)>,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    video: &mut VideoRenderer,
    on: &mut dyn FnMut(u64, u64),
) {
    let Some(w) = &backends.wand else { return };
    w.lay_for(project, range, video.grid.frame_step(), &|| !cancel.load(Ordering::Acquire), on);
    video.set_wand_paths(Some(w.paths.clone()));
}

/// What every offline job does with its cache before it decodes (found-defects 1068): its sources' names
/// are adopted, as a player's workers do, and the renderer reads them. The front memo of a stream stage is
/// the process's: without names its entry is a media id and a time, and another project's file, or the one
/// before a replacement, answers for this one.
pub fn adopt_sources<'a>(
    cache: &std::sync::Arc<BurstCache>,
    video: &mut VideoRenderer,
    sources: impl IntoIterator<Item = (MediaId, &'a dyn MediaSource)>,
) {
    for (m, s) in sources {
        adopt_source(cache, m, s);
    }
    video.set_source_idents(cache.ident_reader());
}

/// One source's name, as it is opened.
pub fn adopt_source(cache: &BurstCache, m: MediaId, s: &dyn MediaSource) {
    cache.adopt(crate::source_id(m), s.identity().unwrap_or_else(kt_cache::SourceIdent::once));
}

/// A frame of the serial pass.
enum SerialFrame<'a> {
    Bytes(&'a [u8]),
    Surface(crate::surface::Held),
}

/// The serial video pass with its stage times (export-throughput D6): `profile` only receives
/// clock readings, the render does not see them. Each frame's RGBA, or with `layout` the encoder's
/// packed planes made on the composing device (export-host-copy D3), or with `surfaces` the encoder's own
/// surface it was drawn into (export-into-surface D4), to `emit`.
#[allow(clippy::too_many_arguments)]
fn render_raw_video_planes(
    project: &Project,
    sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    range: Option<(Tick, Tick)>,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    profile: Option<&ExportProfile>,
    layout: Option<crate::yuv::YuvLayout>,
    surfaces: Option<&crate::surface::Run>,
    incomplete: &(dyn Fn(Tick, &[MediaId]) + Sync),
    mut progress: impl FnMut(u64),
    mut emit: impl FnMut(SerialFrame<'_>) -> std::io::Result<()>,
) -> std::io::Result<ExportStats> {
    let gpu = backends.video_gpu.as_ref().ok_or_else(|| std::io::Error::other("no video device"))?;
    // while it runs the preview's memos keep only their bases (memory-ledger D6)
    let _room = kt_time::mem::claim();
    let mut stats = ExportStats::default();
    let mut src: std::collections::HashMap<MediaId, Box<dyn MediaSource>> =
        sources.into_iter().collect();
    // see `render_raw_audio_range`: export opens the generators itself
    for (addr, state) in crate::gen_sources(project) {
        src.insert(addr, kt_media::factory::open_gen(&state));
    }
    // source facts: native for the decode scale step (R.46, item 321) and
    // procedural for continuous time (R.56, item 448). Export must ask
    // THE SAME things as the preview — otherwise the preview and the file would diverge.
    let mut facts = crate::video::SourceFacts::default();
    for (m, s) in src.iter() {
        facts.observe(*m, s.info());
    }
    // A cache of a pair of frames: the composite reads from the cache (the same code as the preview),
    // export only fills it with a blocking decode.
    let cache = std::sync::Arc::new(BurstCache::new(CacheConfig {
        max_audio_bytes: 1,
        max_video_bytes: EXPORT_VIDEO_CACHE_BYTES,
    }));
    let mut video = VideoRenderer::new_with_facts(project, &facts);
    adopt_sources(&cache, &mut video, src.iter().map(|(m, s)| (*m, s.as_ref())));
    follow_wands(project, range, backends, cancel, &mut video, &mut |_, _| {});
    // an export owns its stream memo (datamosh-codec-path, D3): a preview on another thread cannot
    // evict what this export is about to read
    video.set_stream_memo(std::sync::Arc::new(kt_plugin_api::stream::StreamMemo::new(EXPORT_STREAM_MEMO_BYTES)));
    let (mut t, end) = match range {
        Some((a, b)) => (video.grid.align_floor(a), b),
        None => (Tick(0), project_range(project)),
    };
    let step = video.grid.frame_step();
    // Frames are taken in BATCHES via read_video_span — by the same path as the
    // preview (item 14 round 14). Previously this was a per-frame read_video_frame:
    // when the project's fps > the source's fps, on every second frame it went into
    // a seek + decoder recreation, and the sampling semantics diverged from the
    // span — hence judder in the finished file and a violation of invariant 7.
    // The chunk size is computed from MEMORY, not “120 and that's it” (R.15 item 1):
    // 120 frames of 1080p are 995 MB; they did not fit into the export cache, and the LRU
    // evicted them BEFORE composition, and the render came out black with rare
    // surviving frames. At 320×180 (where I “checked” this) the chunk fit —
    // hence the missed regression.
    // Computed by the LARGEST decode quality (R.46, item 318): a clip that is taken
    // larger than the Quality occupies S^2 times more in the cache —
    // at Quality the chunk would be underestimated and would bring back the same regression.
    let dq_max = video.max_decode_quality(quality);
    let chunk_frames = export_chunk_frames(
        EXPORT_VIDEO_CACHE_BYTES,
        dq_max.width,
        dq_max.height,
        video.max_concurrent_layers(),
    );
    let mut frame_buf = Vec::new();
    while t < end {
        // a pausable lane's job (a poster, an analysis, a strip) stops here while the play needs the machine
        // (background-during-play 2.3); an export on its own thread has no job, and goes on
        kt_time::sched::checkpoint_here();
        if cancel.load(Ordering::Acquire) {
            return Err(std::io::Error::other("cancelled"));
        }
        let chunk_end = Tick((t.0 + chunk_frames * step).min(end.0));
        // chunk keys for each source: strictly increasing, duplicates removed
        // group key — (media, DECODE QUALITY): the decoder span does not mix
        // sizes (kt-media), and the request already comes with the quality (R.46)
        let mark = Instant::now();
        let requests = chunk_requests(&video, (t, chunk_end), quality, |m| src.contains_key(&m), |sid, dq, idx| {
            cache.get_video(sid, Some(dq), idx).is_some()
        });
        for (media, keys) in requests {
            decode_requests(src.get_mut(&media).unwrap(), media, &keys, &cache, None);
        }
        ExportProfile::add(profile.map(|p| &p.decode_ns), mark);
        while t < chunk_end {
            // a pausable lane's job (a poster, an analysis, a strip) stops here while the play needs the machine
            // (background-during-play 2.3); an export on its own thread has no job, and goes on
            kt_time::sched::checkpoint_here();
            if cancel.load(Ordering::Acquire) {
                return Err(std::io::Error::other("cancelled"));
            }
            progress(stats.video_frames);
            stream_preroll(&video, &cache, &mut src, t, quality);
            let mark = Instant::now();
            let mut span = kt_time::trace::span(kt_time::trace::Ev::Job);
            span.aux(kt_time::trace::job::EXPORT_FRAME).a(t.0 as u64);
            let plan = video.frame_plan(&cache, t, quality);
            // composed once, no memo, its runs in the settled form (gpu-leftovers D3)
            let once = |plan: &crate::video_plan::FramePlan<'_>, buf: &mut Vec<u8>| match &layout {
                Some(l) => gpu.execute_once_yuv(plan, l, buf),
                None => gpu.execute_once(plan, buf),
            };
            let drawn = surfaces.zip(layout.as_ref()).and_then(|(run, l)| serial_surface(&**gpu, run, l, &plan, stats.video_frames).transpose());
            let (drawn, complete) = match drawn.transpose()? {
                Some((held, target, complete)) => (Some((held, target)), complete),
                None => {
                    let c = once(&plan, &mut frame_buf).map_err(|e| std::io::Error::other(format!("gpu render: {e:?}")))?;
                    (None, c)
                }
            };
            let mut complete = complete;
            // an incomplete frame is not written as it came (gpu-leftovers D5, found-defects 522): what
            // it lacks is decoded alone and the frame composed again; only what the input cannot give
            // twice in a row is written without its layer and named below
            for _ in 0..RETRIES {
                if complete {
                    break;
                }
                for (media, keys) in chunk_requests(&video, (t, Tick(t.0 + step)), quality, |m| src.contains_key(&m), |sid, dq, idx| {
                    cache.get_video(sid, Some(dq), idx).is_some()
                }) {
                    let s = src.get_mut(&media).unwrap();
                    for key in keys {
                        decode_requests(s, media, &[key], &cache, None);
                    }
                }
                let plan = video.frame_plan(&cache, t, quality);
                complete = match (&drawn, &layout) {
                    (Some((_, target)), Some(l)) => crate::surface::draw_again(&**gpu, &plan, l, target, &mut frame_buf),
                    _ => once(&plan, &mut frame_buf),
                }
                .map_err(|e| std::io::Error::other(format!("gpu render: {e:?}")))?;
            }
            ExportProfile::add(profile.map(|p| &p.compose_ns), mark);
            if !complete {
                let absent = video.absent_layers(&cache, t, quality);
                stats.missing_video_layers += absent.len().max(1) as u64;
                incomplete(t, &absent);
            }
            emit(match drawn {
                Some((held, _)) => SerialFrame::Surface(held),
                None => SerialFrame::Bytes(&frame_buf),
            })?;
            stats.video_frames += 1;
            t = Tick(t.0 + step);
        }
    }
    ExportProfile::decoded(profile, src.values());
    Ok(stats)
}

type Drawn = (crate::surface::Held, crate::surface::Imported, bool);

/// One frame of the serial pass drawn into a surface; `None` — by upload. One surface at a time: the encoder
/// took every frame before this one, so an empty pool gives nothing to wait for.
fn serial_surface(
    gpu: &dyn VideoGpuExec,
    run: &crate::surface::Run,
    layout: &crate::yuv::YuvLayout,
    plan: &crate::video_plan::FramePlan<'_>,
    i: u64,
) -> std::io::Result<Option<Drawn>> {
    let Some(way) = run.way() else { return Ok(None) };
    let got = way.acquire().and_then(|h| h.map(|h| way.target(gpu, &h).map(|t| (h, t))).transpose());
    let (held, target) = match got {
        Ok(Some(d)) => d,
        Ok(None) => {
            run.missed();
            return Ok(None);
        }
        Err(why) => {
            run.stop(i, why);
            return Ok(None);
        }
    };
    let drawn = gpu.submit_surface(plan, layout, &target).and_then(|ticket| gpu.collect(ticket, &mut Vec::new()));
    match drawn {
        Ok(complete) => {
            run.drew();
            Ok(Some((held, target, complete)))
        }
        Err(e) => match crate::surface::refused(e) {
            Ok(why) => {
                run.stop(i, why);
                Ok(None)
            }
            Err(e) => Err(std::io::Error::other(format!("gpu render: {e:?}"))),
        },
    }
}

/// How often an export composes an incomplete frame again before it writes it without its layer
/// (gpu-leftovers D5): the same answer twice from the same cache is the input's.
pub(crate) const RETRIES: usize = 2;

/// One chunk's decode requests per source (export-throughput D7): the frames the chunk names
/// and the cache lacks, as (key, decode quality) ordered by key — one forward pass per source
/// whatever qualities it is asked at. A request of a source not in `has` counts its keys missing.
/// The serial and the pipelined export both decode through this and `decode_requests`.
pub(crate) fn chunk_requests(
    video: &VideoRenderer,
    (t0, t1): (Tick, Tick),
    quality: Quality,
    has: impl Fn(MediaId) -> bool,
    mut in_cache: impl FnMut(kt_cache::SourceId, Quality, i64) -> bool,
) -> Vec<(MediaId, Vec<(Tick, Quality)>)> {
    let mut per_media: std::collections::BTreeMap<MediaId, Vec<(Tick, Quality)>> = Default::default();
    for (media, src_pts, dq) in video.wanted_frames(kt_time::TickRange::new(t0, t1), quality) {
        per_media.entry(media).or_default().push((src_pts, dq));
    }
    let mut out = Vec::new();
    for (media, mut keys) in per_media {
        if !has(media) {
            continue;
        }
        let sid = source_id(media);
        keys.sort();
        keys.dedup();
        keys.retain(|(k, dq)| !in_cache(sid, *dq, video_cache_idx(*k)));
        if !keys.is_empty() {
            out.push((media, keys));
        }
    }
    out
}

/// Decode one source's requests into the cache. What counts as lost is decided at the frame, by what
/// it lacked: a span that failed may still give all its frames. With `held` (the pipelined export) each frame is inserted held and its key noted: only a frame that
/// really arrived has a hold to give back. And a frame the span did not give is asked again alone,
/// before anything composes it, in both exports: a failed span drops every key after the failure.
pub(crate) fn decode_requests(
    s: &mut Box<dyn MediaSource>,
    media: MediaId,
    keys: &[(Tick, Quality)],
    cache: &BurstCache,
    mut held: Option<&mut Vec<kt_cache::BurstKey>>,
) {
    let sid = source_id(media);
    let mut arrived = std::collections::HashSet::new();
    let mut insert = |k: Tick, dq: Quality, frame: kt_media::VideoFrame, arrived: &mut std::collections::HashSet<(Tick, Quality)>| {
        let idx = video_cache_idx(k);
        arrived.insert((k, dq));
        match held.as_mut() {
            Some(held) => {
                cache.insert_video_held(sid, Some(dq), idx, frame.into());
                held.push(kt_cache::BurstKey { source: sid, kind: kt_cache::BurstKind::video(Some(dq)), idx });
            }
            None => cache.insert_video(sid, Some(dq), idx, frame.into()),
        }
    };
    let _ = s.read_video_span_qualities(keys, &mut |k, dq, frame| insert(k, dq, frame, &mut arrived));
    // a frame the span did not give is asked alone, up to `RETRIES` times (gpu-leftovers D5): a read
    // that fails once is not the input's verdict
    for &(k, dq) in keys.iter().filter(|key| !arrived.contains(key)).collect::<Vec<_>>() {
        for _ in 0..RETRIES {
            let mut again = std::collections::HashSet::new();
            let _ = s.read_video_span(&[k], Some(dq), &mut |k, frame| insert(k, dq, frame, &mut again));
            if again.contains(&(k, dq)) {
                break;
            }
        }
    }
}

/// A run of consecutive frames composed without a layer, and what was missing.
struct IncompleteRun {
    from: Tick,
    to: Tick,
    media: std::collections::BTreeSet<MediaId>,
}

impl IncompleteRun {
    fn into_log(self, project: &Project) -> ExportLog {
        let name = |id: MediaId| match project.media.iter().find(|m| m.id == id) {
            Some(m) => std::path::Path::new(&m.path)
                .file_name()
                .map_or_else(|| m.path.clone(), |f| f.to_string_lossy().into_owned()),
            None => format!("media {}", id.0),
        };
        ExportLog::IncompleteFrames { from: self.from, to: self.to, media: self.media.into_iter().map(name).collect() }
    }
}

/// Joins consecutive incomplete frames into runs, in the frame order they are told.
struct IncompleteRuns {
    step: Tick,
    run: std::sync::Mutex<Option<IncompleteRun>>,
}

impl IncompleteRuns {
    fn new(step: Tick) -> IncompleteRuns {
        IncompleteRuns { step, run: std::sync::Mutex::new(None) }
    }

    /// The run this frame ended, if it does not continue the last one.
    fn note(&self, t: Tick, media: &[MediaId]) -> Option<IncompleteRun> {
        let mut run = self.run.lock().unwrap();
        if let Some(r) = run.as_mut()
            && t.0 <= r.to.0 + self.step.0
        {
            r.to = t;
            r.media.extend(media);
            return None;
        }
        run.replace(IncompleteRun { from: t, to: t, media: media.iter().copied().collect() })
    }

    fn finish(&self) -> Option<IncompleteRun> {
        self.run.lock().unwrap().take()
    }
}

/// Times a paused export's wait found the pause still on (t2261): once when it paused, once more per
/// wake that was not its resume — with a timer it was every 40 ms.
pub static PAUSE_WAITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The stream stages' PRE-ROLL before frame `t` (datamosh-codec-path, D6): while the frame names
/// source frames the cache lacks (a range starting inside a mosh, an evicted memo entry), decode the
/// EARLIEST of them in a batch bounded by half the cache's video budget and advance the codecs over
/// it. Every batch leaves its results in the memo, so the loop ends; a frame no source can give
/// ends it too. Every offline path with its own sources runs it before a composite — the export,
/// and the reel strip and project poster (decode-request-storm: they read the whole history into a
/// 16–64 MB cache at once, which dropped its front before the composite read it).
pub fn stream_preroll(
    video: &VideoRenderer,
    cache: &BurstCache,
    src: &mut std::collections::HashMap<MediaId, Box<dyn MediaSource>>,
    t: Tick,
    quality: Quality,
) {
    let mut last: Option<Vec<(MediaId, Tick, Quality)>> = None;
    loop {
        // a job that set a stop check and was cancelled reads no more of the history (gpu-arbiter)
        if crate::video::stopping() {
            return;
        }
        let missing: Vec<(MediaId, Tick, Quality)> = video
            .layers_at(t, quality)
            .into_iter()
            .filter(|(m, pts, q)| cache.get_video(source_id(*m), Some(*q), video_cache_idx(*pts)).is_none())
            .collect();
        if missing.is_empty() || last.as_ref() == Some(&missing) {
            return;
        }
        let frame_bytes = missing.iter().map(|(_, _, q)| q.width as usize * q.height as usize * 4).max().unwrap_or(1);
        let batch = (cache.max_video_bytes() / 2 / frame_bytes.max(1)).max(1);
        let mut per_src: std::collections::BTreeMap<(MediaId, Quality), Vec<Tick>> = Default::default();
        for &(m, pts, q) in missing.iter().take(batch) {
            per_src.entry((m, q)).or_default().push(pts);
        }
        for ((m, q), mut keys) in per_src {
            let Some(s) = src.get_mut(&m) else { continue };
            keys.sort();
            keys.dedup();
            let sid = source_id(m);
            let _ = s.read_video_span(&keys, Some(q), &mut |k, frame| {
                cache.insert_video(sid, Some(q), video_cache_idx(k), frame.into());
            });
        }
        video.stream_advance(cache, t, quality);
        last = Some(missing);
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    // the message alone: a person reads it in the render window, and "io" names a Rust type
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("audio thread panicked")]
    AudioThread,
    #[error("export cancelled")]
    Cancelled,
    #[error("no video device: {0}")]
    NoDevice(String),
}

/// Export settings (item 5): codec choice, quality, bitrate, resolution.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    /// CRF/CQ/QP (23 ≈ visually transparent). Ignored when video_bitrate is set.
    pub quality: u32,
    /// Target video bitrate, bit/s (None = quality mode).
    pub video_bitrate: Option<u32>,
    pub audio_bitrate: u32,
    /// None = automatic choice with hw priority; Some = only this encoder
    /// (if it does not open — an explicit error, no fallback).
    pub force_encoder: Option<String>,
    /// Resolution override (None = from the project settings).
    pub resolution: Option<(u32, u32)>,
    /// Labels of the sources the caller opened as placeholders: each becomes a log fact
    /// (render-window-v1-parity, D1) — export cannot tell a placeholder from a source itself.
    pub placeholders: Vec<String>,
    /// The former one-thread export (export-throughput D2): video pass, then audio pass, the
    /// encoder on one thread. The reference the pipelined export is held to (t1451) and the
    /// "before" of `kt-cli export --serial --time`.
    pub serial: bool,
    /// The video encoder's threads, when not the export's own choice (`auto`, serial `1`): at the
    /// same count the pipelined and the serial streams can be compared packet by packet.
    pub encoder_threads: Option<u32>,
    /// The machine is short of memory: half the frame cache, four encoder threads (gpu-render-hardening, D1).
    pub tight: bool,
    /// Collects the busy time of every stage for the caller (`kt-cli export --time` prints it); with
    /// `None` the export keeps its own, and every export writes it into the trace when it ends.
    pub profile: Option<Arc<ExportProfile>>,
    /// Container, codec, rate mode, GOP, depth, colour, audio codec, metadata (render-settings D1).
    pub format: kt_media::muxer::OutputFormat,
    /// The frame rate of the file, `None` — the project's (render-settings D1).
    pub fps: Option<u32>,
    /// Write the range's chapter markers as the file's chapters (chapters-from-markers D4): on by default, acting
    /// only where the range has chapter markers.
    pub chapters: bool,
    /// Which picture checks run in the export pass (picture-check D6): one that is off is not computed.
    pub picture: crate::picture::PictureChecks,
    /// The render's own loudness normalization, measured before the export by `program::normalize_step`
    /// (program-loudness-levels D8); `None` — off, the sound byte for byte as before.
    pub normalize: Option<NormalizeStep>,
    /// What the render preset asks of it: `None` — off; whoever starts the export measures `normalize` from it.
    pub normalize_to: Option<NormalizeTo>,
    /// A cached render (cached-final-render D4): GOPs start where the timeline's shape changes and every GOP carries
    /// the index of its frames' picture keys. Off — the file is byte for byte the former one (t3324).
    pub cached: bool,
}

/// A render preset's normalization (program-loudness-levels D8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalizeTo {
    /// The project's target and ceiling.
    Project,
    Custom { target: f64, ceiling: f64 },
}

impl NormalizeTo {
    /// The target and ceiling it asks of `p`.
    pub fn numbers(self, p: &Project) -> (f64, f64) {
        match self {
            NormalizeTo::Project => (p.loudness.target_lufs, p.loudness.ceiling_dbtp),
            NormalizeTo::Custom { target, ceiling } => (target, ceiling),
        }
    }
}

impl Default for ExportOptions {
    fn default() -> ExportOptions {
        ExportOptions {
            quality: 23,
            video_bitrate: None,
            audio_bitrate: 192_000,
            force_encoder: None,
            resolution: None,
            placeholders: Vec::new(),
            serial: false,
            encoder_threads: None,
            tight: false,
            profile: None,
            format: Default::default(),
            fps: None,
            chapters: true,
            picture: Default::default(),
            normalize: None,
            normalize_to: None,
            cached: false,
        }
    }
}

/// Product variant (kt-app/kt-cli): render backends are passed explicitly —
/// the GPU engine composes (R.29).
#[allow(clippy::too_many_arguments)]
pub fn export_mp4_with_backends(
    project: &Project,
    audio_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    video_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    out_path: &str,
    range: Option<(Tick, Tick)>,
    opts: &ExportOptions,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    pause: &Arc<AtomicBool>,
    events: impl Fn(ExportEvent) + Send + Sync + 'static,
) -> Result<ExportStats, ExportError> {
    if backends.video_gpu.is_none() {
        return Err(ExportError::NoDevice("no Vulkan, DX12 or Metal device".into()));
    }
    // a frame-rate override renders on a clone whose settings carry it (render-settings D1): the
    // frame plan, the totals and the muxer read one value
    let overridden;
    let project = match opts.fps {
        Some(f) if f > 0 && f != project.settings.fps => {
            overridden = {
                let mut p = project.clone();
                p.settings.fps = f;
                p
            };
            &overridden
        }
        _ => project,
    };
    // every ring admits the export's frames and compute jobs last (gpu-arbiter D5); the pipeline's
    // threads take the class again
    let _class = kt_time::sched::with_class(kt_time::sched::Class::Offline);
    // compile what the project reaches on every device before the first frame (pipeline-prewarm
    // D5): the same work, but no frame worker stands in a compiler while the ring waits for it
    {
        let ids: Vec<String> = crate::prewarm::effect_ids(project).into_iter().map(String::from).collect();
        let execs: Vec<&Arc<dyn VideoGpuExec>> = backends.video_gpu.iter().chain(&backends.video_gpu_more).collect();
        let runs = crate::prewarm::run_list(&crate::prewarm::run_shapes(project));
        for e in &execs {
            e.prewarm(&ids);
            e.prewarm_runs(&runs);
        }
        crate::prewarm::compute(&ids);
        for e in &execs {
            e.settle_prewarm();
        }
    }
    // pause (port of v1 waitWhilePaused): cancellable, checked on every frame/chunk via the progress
    // wrappers; it waits on the scheduler's gate, which the window's pause, resume and cancel notify
    // (gpu-arbiter, row 271: it slept 40 ms in a loop)
    let wait_paused = {
        let pause = pause.clone();
        let cancel = cancel.clone();
        move || {
            kt_time::sched::wait_gate(|| {
                let held = pause.load(Ordering::Acquire) && !cancel.load(Ordering::Acquire);
                if held {
                    PAUSE_WAITS.fetch_add(1, Ordering::Relaxed);
                }
                held
            });
        }
    };
    let (ow, oh) = opts.resolution.unwrap_or((project.settings.width, project.settings.height));
    let quality = Quality { width: ow.max(2) & !1, height: oh.max(2) & !1 };
    let fps = project.settings.fps;
    let (r0, r1) = match range {
        Some((a, b)) => (a, b),
        None => (Tick(0), project_range(project)),
    };
    let total_audio = (r1.to_audio_frames() - r0.to_audio_frames()).max(0) as u64;
    // the SAME count the loop of `render_raw_video_range_with` renders (render-crash-and-recovery
    // D1): the floored `(r1 - r0) / step` was one frame short on an off-grid region, and the
    // progress window's fraction went past 1
    let total_video = video_frames_in(fps, r0, r1);

    // In-process muxer: codecs are taken from the SYSTEM FFmpeg,
    // so its hardware encoders are available. An external ffmpeg binary
    // and mkfifo are no longer needed (invariant 9 strengthened: not only without
    // temporary files, but also without external processes).
    let config = kt_media::muxer::MuxConfig {
        path: out_path.to_string(),
        width: quality.width,
        height: quality.height,
        frame_rate: kt_media::muxer::Rate::whole(fps),
        time_base: None,
        quality: opts.quality,
        video_bitrate: opts.video_bitrate,
        audio_bitrate: opts.audio_bitrate,
        force_encoder: opts.force_encoder.clone(),
        threads: opts.encoder_threads.unwrap_or(if opts.serial { 1 } else if opts.tight { 4 } else { 0 }),
        format: kt_media::muxer::OutputFormat { chapters: out_chapters(project, opts, r0, r1), ..opts.format.clone() },
    };
    let chapters = config.format.chapters.len();
    // where the composing device is the encoder's card, frames are drawn into its surfaces
    // (export-into-surface D5); each export asks again, its driver first in a throwaway process
    let devices: Vec<&Arc<dyn VideoGpuExec>> = backends.video_gpu.iter().chain(&backends.video_gpu_more).collect();
    // a cached render's GOP plan, before anything is decoded (D4)
    let gops = if opts.cached {
        match crate::cached_render::plan_for(project, &video_sources, range, quality, &config.format, backends, cancel) {
            Ok(Some(p)) => Some(p),
            Ok(None) => return Err(ExportError::Cancelled),
            Err(why) => {
                events(ExportEvent::Log(ExportLog::Error(why.clone())));
                return Err(ExportError::Io(std::io::Error::other(why)));
            }
        }
    } else {
        None
    };
    let (muxer, way) = crate::surface::open(&devices, crate::surface::Ask::Again, || match &gops {
        Some(p) => kt_media::muxer::Muxer::open_gops(&config, p.clone()),
        None => kt_media::muxer::Muxer::open(&config),
    });
    let events = Arc::new(events);
    let mut muxer = match muxer {
        Ok(m) => m,
        Err(e) => {
            events(ExportEvent::Log(ExportLog::Error(e.to_string())));
            return Err(ExportError::Io(std::io::Error::other(e)));
        }
    };
    // THE ENCODER IS NAMED BEFORE THE FIRST FRAME (D1): the cascade's failures first, then the
    // one that opened
    let opened = muxer.open_report().clone();
    for (name, code) in &opened.tried {
        events(ExportEvent::Log(ExportLog::NotOpened { name: name.clone(), code: *code }));
    }
    for (name, reason) in &opened.skipped {
        events(ExportEvent::Log(ExportLog::Skipped { name: name.clone(), reason: reason.clone() }));
    }
    events(ExportEvent::Opened(opened));
    for label in &opts.placeholders {
        events(ExportEvent::Log(ExportLog::Placeholder { label: label.clone() }));
    }

    // Audio and video are rendered sequentially into one muxer (it
    // interleaves packets itself via av_interleaved_write_frame).
    let a_done = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let v_done = Arc::new(std::sync::atomic::AtomicU64::new(0));
    // the muxer's byte counts, stored after each write (the writer owns the muxer)
    let v_bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let a_bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let report = {
        let events = events.clone();
        let a_done = a_done.clone();
        let v_done = v_done.clone();
        let v_bytes = v_bytes.clone();
        let a_bytes = a_bytes.clone();
        move |phase: ExportPhase| {
            events(ExportEvent::Progress(ExportProgress {
                audio_frames: a_done.load(Ordering::Relaxed),
                total_audio_frames: total_audio,
                video_frames: v_done.load(Ordering::Relaxed),
                total_video_frames: total_video,
                phase,
                video_bytes: v_bytes.load(Ordering::Relaxed),
                audio_bytes: a_bytes.load(Ordering::Relaxed),
                // the follow is over before the first of these (its own phase's events carry it)
                ..Default::default()
            }))
        }
    };
    let store_bytes = |m: &kt_media::muxer::Muxer| {
        let (v, a) = m.bytes();
        v_bytes.store(v, Ordering::Relaxed);
        a_bytes.store(a, Ordering::Relaxed);
    };

    // 1) video (an error/cancel inside the phases — delete the partial file, item 17)
    let cleanup_on_err = |e: ExportError| {
        if !matches!(e, ExportError::Cancelled) {
            events(ExportEvent::Log(ExportLog::Error(e.to_string())));
        }
        let _ = std::fs::remove_file(out_path);
        e
    };
    // every export keeps its profile and writes it into the trace when it ends (render-speed D2): the
    // person's run says where its time went, not only `kt-cli export --time`
    let own_profile = opts.profile.clone().unwrap_or_default();
    let profile = Some(&*own_profile);
    let started = Instant::now();
    // 0) the wand paths the range lacks (wand-follow D4), a phase of its own: the window says what the wait is for
    if let Some(w) = &backends.wand {
        let mut said = false;
        w.lay_for(project, range, kt_time::FpsGrid::new(fps).frame_step(), &|| !cancel.load(Ordering::Acquire), &mut |done, of| {
            if of == 0 {
                return;
            }
            if !said {
                events(ExportEvent::Log(ExportLog::Phase(ExportPhase::Follow)));
                said = true;
            }
            if done % 10 == 0 || done == of {
                events(ExportEvent::Progress(ExportProgress {
                    follow_frames: done,
                    total_follow_frames: of,
                    total_video_frames: total_video,
                    total_audio_frames: total_audio,
                    phase: ExportPhase::Follow,
                    ..Default::default()
                }));
            }
        });
        // a pausable lane's job (a poster, an analysis, a strip) stops here while the play needs the machine
        // (background-during-play 2.3); an export on its own thread has no job, and goes on
        kt_time::sched::checkpoint_here();
        if cancel.load(Ordering::Acquire) {
            return Err(cleanup_on_err(ExportError::Cancelled));
        }
    }
    events(ExportEvent::Log(ExportLog::Phase(ExportPhase::Video)));
    // a frame without a layer is told where it happens, in frame order (D4)
    let incomplete_runs = IncompleteRuns::new(Tick(kt_time::FpsGrid::new(fps).frame_step()));
    let incomplete = |t: Tick, media: &[MediaId]| {
        if let Some(run) = incomplete_runs.note(t, media) {
            events(ExportEvent::Log(run.into_log(project)));
        }
    };
    let (surfaces, no_way) = match way {
        Ok(way) => (Some(crate::surface::Run::new(way)), None),
        Err(why) => (None, Some(why).filter(|w| !w.is_empty())),
    };
    // a stream stage no longer keeps the serial export (stream-round-trips D6, found-defects 490): the
    // pipeline pre-rolls on its decode thread and walks the history in frame order on its compose thread
    let serial = opts.serial;
    let (vstats, astats) = if serial {
        let vstats = {
            let v_done = v_done.clone();
            let report = report.clone();
            // the encoder's planes from the composing device, copied into the frame (export-host-copy D3)
            let layout = crate::export_pipeline::mux_layout(&muxer);
            let mut vf = muxer.alloc_video_frame().map_err(|e| cleanup_on_err(ExportError::Io(std::io::Error::other(e))))?;
            render_raw_video_planes(
                project,
                video_sources,
                quality,
                range,
                backends,
                cancel,
                profile,
                Some(layout),
                surfaces.as_ref(),
                &incomplete,
                |done| {
                    wait_paused();
                    v_done.store(done, Ordering::Relaxed);
                    if done % 10 == 0 {
                        report(ExportPhase::Video);
                    }
                },
                |frame| {
                    let mark = Instant::now();
                    if let SerialFrame::Bytes(planes) = &frame {
                        vf.fill_packed(planes).map_err(std::io::Error::other)?;
                        ExportProfile::add(profile.map(|p| &p.convert_ns), mark);
                    }
                    let mark = Instant::now();
                    let up = muxer.surface_upload_ns();
                    match frame {
                        SerialFrame::Bytes(_) => muxer.write_video_frame(&vf).map_err(std::io::Error::other)?,
                        SerialFrame::Surface(s) => ExportSink::write_surface(&mut muxer, s)?,
                    }
                    ExportProfile::encode_apart(profile, mark, muxer.surface_upload_ns() - up);
                    store_bytes(&muxer);
                    Ok(())
                },
            )
            .map_err(|e| cleanup_on_err(e.into()))?
        };
        // the renderer reports the frames done BEFORE each frame: the last frame is counted here, or
        // the finished window would read "179 / 180" (live scenario `render`)
        v_done.store(vstats.video_frames, Ordering::Relaxed);
        // 2) audio
        events(ExportEvent::Log(ExportLog::Phase(ExportPhase::Audio)));
        let audio_started = Instant::now();
        let astats = {
            let a_done = a_done.clone();
            let report = report.clone();
            crate::export::render_raw_audio_normalized(
                project,
                audio_sources,
                range,
                crate::program::params(project),
                opts.normalize,
                cancel,
                |done| {
                    wait_paused();
                    a_done.store(done, Ordering::Relaxed);
                    if done % 48_000 < 1024 {
                        report(ExportPhase::Audio);
                    }
                },
                |chunk| {
                    let mark = Instant::now();
                    muxer.write_audio(chunk).map_err(std::io::Error::other)?;
                    ExportProfile::add(profile.map(|p| &p.audio_encode_ns), mark);
                    store_bytes(&muxer);
                    Ok(())
                },
            )
            .map_err(|e| cleanup_on_err(e.into()))?
        };
        if let Some(p) = profile {
            let pass = audio_started.elapsed().as_nanos() as u64;
            let enc = p.audio_encode_ns.load(Ordering::Relaxed);
            p.audio_ns.fetch_add(pass.saturating_sub(enc), Ordering::Relaxed);
            p.wall_ns.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }
        (vstats, astats)
    } else {
        // 1+2) the stages concurrently (export-throughput D2): the same frames and samples
        let paused = &wait_paused;
        let video_done = |done: u64| {
            v_done.store(done, Ordering::Relaxed);
            if done.is_multiple_of(10) {
                report(ExportPhase::Video);
            }
        };
        // the writer's counts, in its fixed order (t955): a second of audio written after the
        // last video frame is a step of the audio phase
        let audio_done = |done: u64| {
            let before = a_done.swap(done, Ordering::Relaxed);
            if done / 48_000 != before / 48_000 && v_done.load(Ordering::Relaxed) >= total_video {
                report(ExportPhase::Audio);
            }
        };
        let bytes = |(v, a): (u64, u64)| {
            v_bytes.store(v, Ordering::Relaxed);
            a_bytes.store(a, Ordering::Relaxed);
        };
        let video_finished = || {
            events(ExportEvent::Log(ExportLog::Phase(ExportPhase::Audio)));
            report(ExportPhase::Audio);
        };
        let hooks = crate::export_pipeline::Hooks {
            wait_paused: paused,
            video_done: &video_done,
            audio_done: &audio_done,
            bytes: &bytes,
            video_finished: &video_finished,
            profile,
            budget: EXPORT_VIDEO_CACHE_BYTES / if opts.tight { 2 } else { 1 },
            incomplete: &incomplete,
            surfaces: surfaces.as_ref(),
            picture: opts.picture,
            normalize: opts.normalize,
        };
        crate::export_pipeline::run(
            project,
            video_sources,
            audio_sources,
            quality,
            range,
            backends,
            cancel,
            &hooks,
            &mut muxer,
        )
        .map_err(|e| cleanup_on_err(e.into()))?
    };
    v_done.store(vstats.video_frames, Ordering::Relaxed);
    let by_way = surfaces.as_ref().map(|r| r.summary()).or_else(|| no_way.map(|why| (0, why)));
    if let Some((by_surface, why)) = by_way {
        let by_upload = vstats.video_frames.saturating_sub(by_surface);
        *own_profile.surfaces.lock().unwrap() = Some((by_surface, by_upload, why.clone()));
        events(ExportEvent::Log(ExportLog::Surface { by_surface, by_upload, why }));
    }
    // the imports go before the encoder's frames
    drop(surfaces);
    if let Some(run) = incomplete_runs.finish() {
        events(ExportEvent::Log(run.into_log(project)));
    }

    if cancel.load(Ordering::Acquire) {
        drop(muxer);
        let _ = std::fs::remove_file(out_path);
        return Err(ExportError::Cancelled);
    }
    a_done.store(astats.audio_frames, Ordering::Relaxed);
    store_bytes(&muxer);
    events(ExportEvent::Log(ExportLog::Finalizing));
    report(ExportPhase::Finalize);
    let encoder = muxer.encoder_name().to_string();
    if let Err(e) = muxer.finish() {
        events(ExportEvent::Log(ExportLog::Error(e.to_string())));
        return Err(ExportError::Io(std::io::Error::other(e)));
    }
    let timeline_ns = (r1.0 - r0.0).max(0) as u64 * 1_000_000_000 / kt_time::TICK_HZ as u64;
    own_profile.trace(vstats.video_frames, timeline_ns);
    events(ExportEvent::Log(ExportLog::Phase(ExportPhase::Done)));
    report(ExportPhase::Done);
    Ok(ExportStats {
        video_frames: vstats.video_frames,
        audio_frames: astats.audio_frames,
        announced_video: total_video,
        announced_audio: total_audio,
        underruns: astats.underruns,
        missing_video_layers: vstats.missing_video_layers,
        encoder,
        // the loudness is computed on the audio pass — with the same meter, the same
        // buffer and without the master gain (item 371)
        loudness: astats.loudness,
        normalized: astats.normalized,
        program: astats.program,
        spans: astats.spans,
        picture: vstats.picture,
        stages: own_profile.summary(vstats.video_frames, timeline_ns, (quality.width, quality.height)),
        chapters,
    })
}

/// The file's chapters of `[r0, r1)` (chapters-from-markers D2, D4): the one list the render window and the clipboard
/// read, in ticks from the file's start; none when the setting is off.
pub fn out_chapters(project: &Project, opts: &ExportOptions, r0: Tick, r1: Tick) -> Vec<kt_media::muxer::OutChapter> {
    if !opts.chapters {
        return Vec::new();
    }
    kt_model::chapters::list(project, r0, r1)
        .items
        .into_iter()
        .map(|c| kt_media::muxer::OutChapter { start: c.start.0, end: c.end.0, title: c.title })
        .collect()
}

/// The pipelined export of `project` into any sink (export-throughput D2, t1451): the product
/// passes the muxer, a test a recorder. No pause, no progress.
#[allow(clippy::too_many_arguments)]
pub fn render_pipelined<S: ExportSink>(
    project: &Project,
    audio_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    video_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    range: Option<(Tick, Tick)>,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    profile: Option<&ExportProfile>,
    sink: &mut S,
) -> std::io::Result<ExportStats> {
    render_pipelined_budget(
        project,
        audio_sources,
        video_sources,
        quality,
        range,
        backends,
        cancel,
        profile,
        EXPORT_VIDEO_CACHE_BYTES,
        sink,
    )
}

/// `render_pipelined` on another serial budget: the cache's pressure is the ratio of the budget to
/// the frame size, so a test gets the export's pressure with small frames.
#[allow(clippy::too_many_arguments)]
pub fn render_pipelined_budget<S: ExportSink>(
    project: &Project,
    audio_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    video_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    range: Option<(Tick, Tick)>,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    profile: Option<&ExportProfile>,
    budget: usize,
    sink: &mut S,
) -> std::io::Result<ExportStats> {
    render_pipelined_checked(
        project,
        audio_sources,
        video_sources,
        quality,
        range,
        backends,
        cancel,
        profile,
        budget,
        crate::picture::PictureChecks::default(),
        sink,
    )
}

/// The same, with the picture checks the person left on (picture-check D6).
#[allow(clippy::too_many_arguments)]
pub fn render_pipelined_checked<S: ExportSink>(
    project: &Project,
    audio_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    video_sources: Vec<(MediaId, Box<dyn MediaSource>)>,
    quality: Quality,
    range: Option<(Tick, Tick)>,
    backends: &ExportBackends,
    cancel: &Arc<AtomicBool>,
    profile: Option<&ExportProfile>,
    budget: usize,
    picture: crate::picture::PictureChecks,
    sink: &mut S,
) -> std::io::Result<ExportStats> {
    let hooks = crate::export_pipeline::Hooks {
        wait_paused: &|| {},
        video_done: &|_| {},
        audio_done: &|_| {},
        bytes: &|_| {},
        video_finished: &|| {},
        profile,
        budget,
        incomplete: &|_, _| {},
        surfaces: None,
        picture,
        normalize: None,
    };
    let (v, a) = crate::export_pipeline::run(
        project,
        video_sources,
        audio_sources,
        quality,
        range,
        backends,
        cancel,
        &hooks,
        sink,
    )?;
    Ok(ExportStats {
        video_frames: v.video_frames,
        missing_video_layers: v.missing_video_layers,
        audio_frames: a.audio_frames,
        announced_video: v.announced_video,
        announced_audio: a.announced_audio,
        underruns: a.underruns,
        loudness: a.loudness,
        normalized: a.normalized,
        program: a.program,
        spans: a.spans,
        picture: v.picture,
        encoder: String::new(),
        stages: String::new(),
        chapters: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video_plan::{FramePlan, GpuBackendInfo, GpuExecError};
    use kt_model::ProjectSettings;

    /// An executor of blank frames: these tests count frames.
    struct Blank(GpuBackendInfo);
    impl VideoGpuExec for Blank {
        fn execute_into(&self, p: &FramePlan<'_>, out: &mut Vec<u8>) -> Result<bool, GpuExecError> {
            out.clear();
            out.resize((p.out_w * p.out_h * 4) as usize, 0);
            Ok(true)
        }
        fn info(&self) -> &GpuBackendInfo {
            &self.0
        }
    }

    /// Test 1070 (render-crash-and-recovery D1): the frames the raw render delivers equal the
    /// announced total on any region, and the progress never reports more. The owner's render
    /// crashed on an off-grid region: the floored total was one frame short.
    #[test]
    fn t1070_announced_total_is_the_rendered_frames() {
        let p = Project::new(ProjectSettings {
            fps: 30,
            width: 32,
            height: 18,
            sample_rate: 48000,
            pitch_engine: Default::default(),
            default_shape: Default::default(),
            conform: Default::default(),
            settings_explicit: false,
        });
        let step = 3000; // 90000 / 30
        let regions = [
            (Tick(10 * step + step / 2), Tick(40 * step + step / 3)), // both edges off the grid
            (Tick(10 * step), Tick(40 * step)),                       // on the grid
            (Tick(5 * step), Tick(5 * step)),                         // empty
            (Tick(7 * step + 100), Tick(7 * step + 900)),             // shorter than a frame
            (Tick(7 * step + 2900), Tick(8 * step + 100)),            // across one grid line
        ];
        for (r0, r1) in regions {
            let total = video_frames_in(30, r0, r1);
            let mut emitted = 0u64;
            let mut max_progress = 0u64;
            let info = GpuBackendInfo { name: String::new(), backend: String::new(), software: true, driver: String::new() };
            let backends = ExportBackends { video_gpu: Some(Arc::new(Blank(info))), ..Default::default() };
            let stats = render_raw_video_range_with(
                &p,
                Vec::new(),
                Quality { width: 32, height: 18 },
                Some((r0, r1)),
                &backends,
                &AtomicBool::new(false).into(),
                |done| max_progress = max_progress.max(done),
                |_| {
                    emitted += 1;
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(emitted, total, "{r0:?}..{r1:?}: rendered {emitted}, announced {total}");
            assert_eq!(stats.video_frames, total, "{r0:?}..{r1:?}");
            assert!(max_progress <= total, "{r0:?}..{r1:?}: progress {max_progress} > {total}");
        }
        // the owner's case in numbers: the former floored count is short of what is rendered
        // (29 announced, 31 rendered here) — the fraction went past 1
        let (r0, r1) = regions[0];
        assert_eq!(((r1.0 - r0.0) / step) as u64, 29);
        assert_eq!(video_frames_in(30, r0, r1), 31);
    }
}
