//! Render dialog (port of RenderProgressDialog): progress/phase/ETA/speed,
//! log, Cancel. Export in the background via export_mp4_with with FRESH
//! FfmpegSource (not the player's decoders); range = region, otherwise the whole project.

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::util::resolve_media_path;
use eframe::egui;
use kt_engine::export::ExportProgress;
use kt_media::MediaSource;
use kt_model::{MediaId, Project};
use kt_time::Tick;

/// What the render job's thread sends (render-window-v1-parity, D4): the engine's events and the
/// backend the job chose, in arrival order.
pub enum RenderMsg {
    Engine(kt_engine::export::ExportEvent),
    Backend(BackendLine),
    /// The finished file's size, read on the job's thread (ui-disk-calls).
    Size(u64),
    /// The sources the render opened as placeholders.
    Missing(Vec<String>),
    /// The render's normalization measures the sound first (program-loudness-levels D8): its fraction.
    Measuring(f32),
}

/// The video backend of the run: the GPU with the adapter's name, or why there is none.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendLine {
    Gpu(String),
    None(String),
}

/// One line of the render log (D9): a fact, recorded in English in the telemetry journal (and so the
/// trace; export-readback D3) and shown translated.
#[derive(Debug, Clone, PartialEq)]
pub enum LogLine {
    Engine(kt_engine::export::ExportLog),
    Opened(String),
    Backend(BackendLine),
    Pause,
    Resume,
    Cancel,
    Failed(String),
}

impl LogLine {
    /// For the telemetry journal (the journal's rule: a record is for a report — English).
    pub fn english(&self) -> String {
        use kt_engine::export::{ExportLog, ExportPhase};
        match self {
            LogLine::Engine(ExportLog::NotOpened { name, code }) => {
                format!("encoder {name} did not open (code {code})")
            }
            LogLine::Engine(ExportLog::Skipped { name, reason }) => format!("encoder {name} skipped: {reason}"),
            LogLine::Engine(ExportLog::Surface { by_surface, by_upload, why }) => {
                kt_engine::export::surface_line(*by_surface, *by_upload, why)
            }
            LogLine::Engine(ExportLog::Placeholder { label }) => format!("placeholder rendered for {label}"),
            LogLine::Engine(ExportLog::IncompleteFrames { from, to, media }) => {
                format!("no picture from {} at {}–{}", media.join(", "), tick_text(*from), tick_text(*to))
            }
            LogLine::Engine(ExportLog::Phase(ExportPhase::Video)) => "phase: video".into(),
            LogLine::Engine(ExportLog::Phase(ExportPhase::Follow)) => "phase: magic wand tracking its region".into(),
            LogLine::Engine(ExportLog::Phase(ExportPhase::Audio)) => "phase: audio".into(),
            LogLine::Engine(ExportLog::Phase(ExportPhase::Finalize) | ExportLog::Finalizing) => {
                "finalizing the file".into()
            }
            LogLine::Engine(ExportLog::Phase(ExportPhase::Done)) => "done".into(),
            LogLine::Engine(ExportLog::Error(e)) => format!("error: {e}"),
            LogLine::Opened(n) => format!("encoder {n} opened"),
            LogLine::Backend(BackendLine::Gpu(a)) => format!("video on the GPU: {a}"),
            LogLine::Backend(BackendLine::None(r)) => format!("no video device: {r}"),
            LogLine::Pause => "paused".into(),
            LogLine::Resume => "resumed".into(),
            LogLine::Cancel => "cancel requested".into(),
            LogLine::Failed(e) => format!("render failed: {e}"),
        }
    }

    /// For the window, in the person's language.
    pub fn shown(&self) -> String {
        use kt_engine::export::{ExportLog, ExportPhase};
        match self {
            LogLine::Engine(ExportLog::NotOpened { name, code }) => {
                crate::tf!(k::render::LOG_NOT_OPENED, name, code)
            }
            // the reason is the export's own fact, in English like an error text
            LogLine::Engine(ExportLog::Skipped { name, reason }) => crate::tf!(k::render::LOG_SKIPPED, name, reason),
            LogLine::Engine(ExportLog::Surface { by_surface, by_upload: 0, .. }) => {
                crate::tf!(k::render::LOG_SURFACE_ALL, by_surface, by_surface)
            }
            LogLine::Engine(ExportLog::Surface { by_surface, by_upload, why }) => {
                crate::tf!(k::render::LOG_SURFACE, by_surface, by_surface + by_upload, by_upload, why)
            }
            LogLine::Engine(ExportLog::Placeholder { label }) => crate::tf!(k::render::LOG_PLACEHOLDER, label),
            LogLine::Engine(ExportLog::IncompleteFrames { from, to, media }) => {
                crate::tf!(k::render::LOG_INCOMPLETE, media.join(", "), tick_text(*from), tick_text(*to))
            }
            LogLine::Engine(ExportLog::Phase(ExportPhase::Video)) => tr(k::render::PHASE_VIDEO).into(),
            LogLine::Engine(ExportLog::Phase(ExportPhase::Follow)) => tr(k::render::PHASE_FOLLOW).into(),
            LogLine::Engine(ExportLog::Phase(ExportPhase::Audio)) => tr(k::render::PHASE_AUDIO).into(),
            LogLine::Engine(ExportLog::Phase(ExportPhase::Finalize) | ExportLog::Finalizing) => {
                tr(k::render::PHASE_FINALIZE).into()
            }
            LogLine::Engine(ExportLog::Phase(ExportPhase::Done)) => tr(k::render::PHASE_DONE).into(),
            LogLine::Engine(ExportLog::Error(e)) => crate::tf!(k::render::ERROR_MSG, e),
            LogLine::Opened(n) => crate::tf!(k::render::LOG_OPENED, n),
            LogLine::Backend(b) => backend_text(b),
            LogLine::Pause => tr(k::render::PAUSED).into(),
            LogLine::Resume => tr(k::render::LOG_RESUMED).into(),
            LogLine::Cancel => tr(k::render::LOG_CANCEL).into(),
            LogLine::Failed(e) => crate::tf!(k::render::ERROR_MSG, e),
        }
    }
}

fn backend_text(b: &BackendLine) -> String {
    match b {
        BackendLine::Gpu(a) => crate::tf!(k::render::BACKEND_GPU, a),
        BackendLine::None(r) => crate::tf!(k::render::BACKEND_NONE, r),
    }
}

/// How many lines the window keeps (v1's `setMaximumBlockCount(800)`).
pub const LOG_LINES: usize = 800;

/// "0:42" / "1:02:03".
/// What a render costs against the preview (render-honest D3): the preview's size, the render's, the
/// frames of the range and what the preview measured over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderCost {
    pub preview: (u32, u32),
    pub render: (u32, u32),
    pub frames: u64,
    pub measured: Option<kt_engine::preview_cost::PreviewCost>,
}

impl RenderCost {
    /// How many times the pixels of a preview frame a render frame has.
    pub fn ratio(&self) -> f64 {
        let px = |(w, h): (u32, u32)| w.max(1) as f64 * h.max(1) as f64;
        px(self.render) / px(self.preview)
    }

    /// The predicted render time in seconds, when the preview measured the range.
    pub fn predicted_secs(&self) -> Option<f64> {
        self.measured.map(|m| m.predict_secs(self.frames, self.render))
    }

    /// "Preview 640×360 · render 1920×1080: 9.0× the pixels of a frame", when the sizes differ.
    pub fn size_line(&self) -> Option<String> {
        (self.preview != self.render).then(|| {
            crate::tf!(
                k::render::PREVIEW_VS,
                format!("{}×{}", self.preview.0, self.preview.1),
                format!("{}×{}", self.render.0, self.render.1),
                format!("{:.1}", self.ratio())
            )
        })
    }

    /// The predicted time with how many frames it was measured from, or that nothing was.
    pub fn time_line(&self) -> String {
        match (self.measured, self.predicted_secs()) {
            (Some(m), Some(secs)) => {
                crate::tf!(k::render::TIME_PREDICTED, secs_text(secs), m.moments.min(self.frames), self.frames)
            }
            _ => tr(k::render::TIME_UNMEASURED).to_string(),
        }
    }

    /// The journal's line at the result (render-honest D4), in English (the journal's rule).
    pub fn journal_line(&self, actual: std::time::Duration) -> String {
        let actual = actual.as_secs_f64();
        match (self.measured, self.predicted_secs()) {
            (Some(m), Some(p)) => format!(
                "render time: predicted {p:.1} s (from {} of {} frames of the preview at {}×{}, {}×{} render), actual {actual:.1} s (×{:.2} the prediction)",
                m.moments.min(self.frames),
                self.frames,
                m.size.0,
                m.size.1,
                self.render.0,
                self.render.1,
                actual / p.max(1e-9)
            ),
            _ => format!(
                "render time: no prediction (the preview at {}×{} measured none of the {} frames, {}×{} render), actual {actual:.1} s",
                self.preview.0, self.preview.1, self.frames, self.render.0, self.render.1
            ),
        }
    }
}

/// A duration of seconds as `m:ss`, or `0:01` at the least.
fn secs_text(secs: f64) -> String {
    clock_text(std::time::Duration::from_secs_f64(secs.max(1.0).round()))
}

pub fn clock_text(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// A time on the timeline in the log.
pub(crate) fn tick_text(t: kt_time::Tick) -> String {
    clock_text(std::time::Duration::from_secs_f64(t.0.max(0) as f64 / 90_000.0))
}

/// A size the way a person reads it: KB under a megabyte ("0.0 MB" said nothing about a small file,
/// live scenario `render`), MB with one decimal above, GB from ten of them.
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        crate::tf!(k::render::SIZE_KB, bytes.div_ceil(1024))
    } else if bytes < 10 << 30 {
        crate::tf!(k::render::SIZE_MB, format!("{:.1}", bytes as f64 / (1024.0 * 1024.0)))
    } else {
        crate::tf!(k::render::SIZE_GB, format!("{:.1}", bytes as f64 / (1u64 << 30) as f64))
    }
}

/// A bitrate: kbit/s under a megabit, Mbit/s with one decimal above.
pub fn bitrate_text(bps: f64) -> String {
    if bps < 1e6 {
        crate::tf!(k::render::KBPS_VALUE, format!("{:.0}", bps / 1e3))
    } else {
        crate::tf!(k::render::BITRATE_VALUE, format!("{:.1}", bps / 1e6))
    }
}

/// The quality setting under the name the opened encoder uses (F-EXP-004 trick 3): CRF for x264,
/// CQ for NVENC, QP for AMF/VAAPI, global quality for QSV; the target bitrate when one was set.
pub fn quality_text(r: &kt_media::muxer::OpenReport, opts: &kt_engine::export::ExportOptions) -> String {
    if let Some(bps) = opts.video_bitrate {
        return bitrate_text(bps as f64);
    }
    for (key, label) in [("crf", "CRF"), ("cq", "CQ"), ("qp", "QP"), ("qp_i", "QP"), ("global_quality", "global quality"), ("quality", "quality")] {
        if let Some((_, v)) = r.options.iter().find(|(k, _)| k == key) {
            return format!("{label} {v}");
        }
    }
    String::new()
}

/// The progress window's Audio row: what the file carries, not the former fixed AAC (render-settings).
pub fn audio_row(opts: &kt_engine::export::ExportOptions) -> String {
    use kt_media::muxer::format::AudioCodec;
    let a = opts.format.audio;
    match a {
        AudioCodec::None => tr(k::render::AUDIO_NONE).to_string(),
        _ if a.has_bitrate() => crate::tf!(k::render::AUDIO_LINE, a.label(), opts.audio_bitrate / 1000),
        _ => format!("{}, {}", a.label(), tr(k::render::AUDIO_FIXED)),
    }
}

/// The progress window's Container row: the container written, with `+faststart` where it is set.
pub fn mux_row(f: &kt_media::muxer::OutputFormat) -> String {
    if f.container.faststart() { format!("{} (+faststart)", f.container.label()) } else { f.container.label().to_string() }
}

pub struct RenderJob {
    /// Common frame of a background TASK (R.49, item 367): channel, cancel, pause and
    /// stopping the thread on `Drop`. Render is the reference from which the frame was
    /// extracted; everything below is its own numbers for the Run panel.
    pub job: crate::bg::BgJob<RenderMsg, Result<kt_engine::export::ExportStats, String>>,
    /// The result, moved here when it arrives (the moment the clocks stop).
    pub result: Option<Result<kt_engine::export::ExportStats, String>>,
    pub progress: ExportProgress,
    /// The encoder that opened (before the first frame) — `None` while it is being chosen.
    pub report: Option<kt_media::muxer::OpenReport>,
    pub backend: Option<BackendLine>,
    pub out_path: String,
    /// Launch settings (for the Output panel).
    pub opts: kt_engine::export::ExportOptions,
    pub out_res: (u32, u32),
    pub fps: u32,
    /// The loudness the project was mixed for when the render started, and where its range starts
    /// (loudness-norms D5): the report judges the file by them.
    pub loudness: kt_model::LoudnessTarget,
    pub from: kt_time::Tick,
    /// Sources rendered as a stub (R.33 item 10).
    pub missing: Vec<String>,
    /// THE UI OWNS EVERY CLOCK (D3): `clock` is the seam a test drives; `finished_at` stops
    /// elapsed, the speed and the final block at the moment the result arrived (T12).
    pub clock: fn() -> std::time::Instant,
    pub started: std::time::Instant,
    pub finished_at: Option<std::time::Instant>,
    /// The last speed sample: (time, video frames, video bytes).
    sample: (std::time::Instant, u64, u64),
    pub speed_min: f64,
    pub speed_max: f64,
    pub speed_sum: f64,
    pub speed_n: u64,
    pub speed_cur: f64,
    /// The video bitrate of the last sample, bit/s of OUTPUT (a ratio of counts, no clock).
    pub bitrate_cur: Option<f64>,
    pub graph: crate::graphs::RollingGraph,
    /// The last `LOG_LINES` lines with their elapsed stamps (D9).
    pub log: std::collections::VecDeque<(std::time::Duration, LogLine)>,
    /// The file's size, read once at the finish.
    pub final_size: Option<u64>,
    /// Where Cancel stood during the run: the closing buttons must not land there (trick 3).
    pub cancel_rect: Option<egui::Rect>,
    /// What the render was predicted to cost when it started (render-honest D4).
    pub cost: Option<RenderCost>,
    /// The normalization's measuring pass before the export (program-loudness-levels D8): its fraction, until the
    /// export's first progress.
    pub measuring: Option<f32>,
    /// The range's chapter list as a description takes it, made when the render started (chapters-from-markers D5).
    pub chapters_text: String,
    /// When the video phase began on the run's clock: the remaining time is counted from it, the wand's tracking
    /// before it (wand-follow D4) is not video time (spec-features' A1).
    pub video_from: Option<std::time::Duration>,
    /// The tracking phase's line and the percentage it says, made when the percentage moves (spec-features' A3).
    pub follow_line: (u64, String),
}

impl RenderJob {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        job: crate::bg::BgJob<RenderMsg, Result<kt_engine::export::ExportStats, String>>,
        out_path: String,
        opts: kt_engine::export::ExportOptions,
        out_res: (u32, u32),
        fps: u32,
        missing: Vec<String>,
        clock: fn() -> std::time::Instant,
    ) -> RenderJob {
        let now = clock();
        RenderJob {
            job,
            result: None,
            progress: ExportProgress::default(),
            report: None,
            backend: None,
            out_path,
            opts,
            out_res,
            fps: fps.max(1),
            loudness: Default::default(),
            from: kt_time::Tick(0),
            missing,
            clock,
            started: now,
            finished_at: None,
            sample: (now, 0, 0),
            speed_min: f64::MAX,
            speed_max: 0.0,
            speed_sum: 0.0,
            speed_n: 0,
            speed_cur: 0.0,
            bitrate_cur: None,
            graph: crate::graphs::RollingGraph::new(
                k::render::SPEED_GRAPH,
                crate::graphs::Axis::LinearAuto,
                vec![("×", egui::Color32::from_rgb(120, 200, 255), 4.0)],
            ),
            log: std::collections::VecDeque::with_capacity(LOG_LINES),
            final_size: None,
            cancel_rect: None,
            cost: None,
            measuring: None,
            chapters_text: String::new(),
            video_from: None,
            follow_line: (u64::MAX, String::new()),
        }
    }

    /// Elapsed time of the run — stopped at the finish.
    pub fn elapsed(&self) -> std::time::Duration {
        self.finished_at.unwrap_or_else(self.clock).saturating_duration_since(self.started)
    }

    pub fn is_running(&self) -> bool {
        self.result.is_none()
    }

    pub fn push_log(&mut self, line: LogLine) {
        let stamp = self.elapsed();
        // the line lives in the telemetry journal, at its clock time (telemetry-journal), which writes
        // it at once and mirrors it into the trace: no file of its own (export-readback D3)
        crate::tele_journal::record(crate::tele_journal::Kind::Export, &line.english());
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        self.log.push_back((stamp, line));
    }

    /// One message of the job (the same path for the background thread and a test's script).
    pub fn on_msg(&mut self, m: RenderMsg) {
        use kt_engine::export::ExportEvent;
        match m {
            RenderMsg::Size(n) => self.final_size = Some(n),
            RenderMsg::Engine(ExportEvent::Opened(r)) => {
                self.push_log(LogLine::Opened(r.encoder.clone()));
                self.report = Some(r);
            }
            RenderMsg::Measuring(f) => self.measuring = Some(f),
            RenderMsg::Engine(ExportEvent::Progress(p)) => {
                self.measuring = None;
                self.progress = p;
                if p.phase == kt_engine::export::ExportPhase::Follow {
                    // the speed's window and the estimate start with the video, not with the tracking
                    self.sample = ((self.clock)(), 0, 0);
                    let pct = (p.follow_frames * 100).checked_div(p.total_follow_frames).unwrap_or(0).min(100);
                    if self.follow_line.0 != pct {
                        self.follow_line = (pct, crate::tf!(k::render::PHASE_FOLLOW_PCT, pct));
                    }
                } else if self.video_from.is_none() {
                    self.video_from = Some(self.elapsed());
                }
                self.sample_speed();
            }
            RenderMsg::Engine(ExportEvent::Log(l)) => {
                // the video phase begins before its first frame: the estimate counts from here (spec-features' A1)
                if l == kt_engine::export::ExportLog::Phase(kt_engine::export::ExportPhase::Video) && self.video_from.is_none() {
                    self.video_from = Some(self.elapsed());
                }
                self.push_log(LogLine::Engine(l))
            }
            RenderMsg::Missing(m) => self.missing = m,
            RenderMsg::Backend(b) => {
                self.push_log(LogLine::Backend(b.clone()));
                self.backend = Some(b);
            }
        }
    }

    /// Speed (× real time of OUTPUT) and the video bitrate over ≥ 0.5 s between samples (D3).
    fn sample_speed(&mut self) {
        let now = (self.clock)();
        let (t0, f0, b0) = self.sample;
        let dt = now.saturating_duration_since(t0).as_secs_f64();
        let (f1, b1) = (self.progress.video_frames, self.progress.video_bytes);
        if dt < 0.5 || f1 <= f0 {
            return;
        }
        let out_s = (f1 - f0) as f64 / self.fps as f64;
        let cur = out_s / dt;
        self.speed_cur = cur;
        self.speed_min = self.speed_min.min(cur);
        self.speed_max = self.speed_max.max(cur);
        self.speed_sum += cur;
        self.speed_n += 1;
        self.bitrate_cur = Some(b1.saturating_sub(b0) as f64 * 8.0 / out_s);
        self.graph.push(&[cur as f32]);
        self.sample = (now, f1, b1);
    }

    /// The result arrived: the clocks stop here, the file's size is read once.
    pub fn on_result(&mut self, r: Result<kt_engine::export::ExportStats, String>) {
        self.finished_at = Some((self.clock)());
        match &r {
            Ok(stats) => {
                // the prediction against the time it took (render-honest D4)
                if let Some(c) = &self.cost {
                    crate::tele_journal::record(crate::tele_journal::Kind::Note, &c.journal_line(self.elapsed()));
                }
                // a test's script has no job to read it
                if cfg!(test) && self.final_size.is_none() {
                    self.final_size = std::fs::metadata(&self.out_path).ok().map(|m| m.len());
                }
                // both pairs always: what was announced and what was written (render-result-check D2)
                crate::tele_journal::record(crate::tele_journal::Kind::Note, &format!("render done: {}", stats.totals()));
                // a value outside its norm is a line of the log too, not only a colour (loudness-norms D9)
                if let Some(l) = &stats.loudness {
                    for line in kt_engine::export::loudness_lines(l, &self.loudness, stats.program.as_ref()) {
                        crate::tele_journal::record(crate::tele_journal::Kind::Export, &line);
                    }
                }
                if let Some(n) = &stats.normalized {
                    crate::tele_journal::record(crate::tele_journal::Kind::Export, &kt_engine::export::normalize_line(n));
                }
                // where the render's time went, into the journal the load report carries (render-speed D2)
                if !stats.stages.is_empty() {
                    crate::tele_journal::record(crate::tele_journal::Kind::Note, &stats.stages);
                }
                // the engine's own "done" line is the result: a second one only repeated it
            }
            Err(e) => self.push_log(LogLine::Failed(e.clone())),
        }
        self.result = Some(r);
    }

    /// Collect what the thread sent; `true` — something changed.
    pub fn poll(&mut self) -> bool {
        let mut msgs = Vec::new();
        let any = self.job.poll_with(|m| msgs.push(m));
        for m in msgs {
            self.on_msg(m);
        }
        if let Some(r) = self.job.done.take() {
            self.on_result(r);
        }
        any
    }

    /// Output seconds rendered and in total.
    fn output_secs(&self) -> (f64, f64) {
        let fps = self.fps as f64;
        (self.progress.video_frames as f64 / fps, self.progress.total_video_frames as f64 / fps)
    }
}

/// A duration for a display row: a negative, NaN or overflowing number of seconds is zero, never a
/// panic (render-crash-and-recovery D1).
pub(crate) fn secs(s: f64) -> std::time::Duration {
    std::time::Duration::try_from_secs_f64(s.max(0.0)).unwrap_or_default()
}

/// Render SETTINGS dialog (item 5; change render-settings): the output format, the rate, the size
/// and frame rate, the audio, the range, the metadata and the presets.
pub struct RenderSetup {
    pub encoder: Option<String>, // None = Auto
    pub quality: u32,
    /// The average (VBR) or constant (CBR) video bitrate, bit/s; kept while the mode is Quality.
    pub bitrate: u32,
    pub audio_bitrate: u32,
    pub resolution: Option<(u32, u32)>,
    /// Container, codec, rate mode, GOP, depth, colour, audio codec, metadata (render-settings D1).
    pub format: kt_media::muxer::OutputFormat,
    /// The file's frame rate; `None` — the project's.
    pub fps: Option<u32>,
    /// The whole project even when a region is set (the range is shown, rule 16).
    pub whole: bool,
    /// The size of "Custom".
    pub custom: (u32, u32),
    /// Custom size chosen (the rows are shown).
    pub custom_on: bool,
    pub open: bool,
    /// Sources unavailable at the moment the settings are opened: shown as a
    /// warning BEFORE the launch, not a surprise in the finished file.
    pub missing: Vec<String>,
    /// The size and date of the file the render would replace, read when the question was asked.
    pub replaces: Option<(u64, String)>,
    /// The window's openings and closings by the person, counted: an answer of the disk belongs to one.
    pub opened: u64,
    /// The opening whose "is there such a file" has no answer yet.
    pub looking: Option<u64>,
    /// A test's recorder of Open file / Open folder / Open log (D7): `Some` — the path is pushed
    /// here instead of starting the system's program.
    pub test_open: Option<Vec<std::path::PathBuf>>,
    /// A test's answer of the save dialog: the harness runs many tests in one process, and
    /// `KT_FILE_PICK` — an environment variable — would answer for all of them at once.
    pub test_pick: Option<std::path::PathBuf>,
    /// What this FFmpeg can write, asked when the window opens (`start_render`), never per frame:
    /// a device candidate opens its device to be listed (hw-encode-context D6).
    pub avail: kt_media::muxer::format::Availability,
    /// The presets file and its rows, read when the window opens and after a save or delete.
    pub presets: crate::user_store::RenderPresetStore,
    pub preset_rows: Vec<crate::user_store::RenderPreset>,
    /// The preset the settings came from and its pairs ("(changed)" when they moved).
    pub preset: Option<(String, Vec<(String, String)>)>,
    /// The name typed for "Save as preset".
    pub new_name: String,
    /// The last settings were restored this session (rule 23: a tool remembers).
    pub restored: bool,
    /// Write the range's chapter markers as the file's chapters (chapters-from-markers D4).
    pub chapters: bool,
    /// The Chapters line's list, by (the model's revision, the range): a frame of the open window builds nothing
    /// (invariant 12); an edit or another range builds it once.
    pub chapters_memo: Option<(u64, (Tick, Tick), std::sync::Arc<kt_model::chapters::ChapterList>)>,
    /// The render's own loudness normalization (program-loudness-levels D8); `None` — off.
    pub normalize_to: Option<kt_engine::export::NormalizeTo>,
}

impl Default for RenderSetup {
    fn default() -> RenderSetup {
        RenderSetup {
            encoder: None,
            quality: 23,
            bitrate: kt_engine::export_settings::DEFAULT_BITRATE,
            audio_bitrate: 192_000,
            resolution: None,
            format: Default::default(),
            fps: None,
            whole: false,
            custom: (1920, 1080),
            custom_on: false,
            open: false,
            missing: Vec::new(),
            replaces: None,
            opened: 0,
            looking: None,
            // a test's data directory is its own (render-finish-crash D3)
            test_open: None,
            test_pick: None,
            avail: Default::default(),
            presets: Default::default(),
            preset_rows: Vec::new(),
            preset: None,
            new_name: String::new(),
            restored: false,
            chapters: true,
            chapters_memo: None,
            normalize_to: None,
        }
    }
}

/// What the size estimate can say (F-EXP-006: exact only where the rate is a promise).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estimate {
    About(u64),
    UpTo(u64),
    Unknown,
}

impl RenderSetup {
    /// The export options these settings ask for.
    pub fn options(&self) -> kt_engine::export::ExportOptions {
        use kt_media::muxer::format::RateMode;
        kt_engine::export::ExportOptions {
            quality: self.quality,
            video_bitrate: (self.format.rate != RateMode::Quality && !self.format.video.intra_only()).then_some(self.bitrate),
            audio_bitrate: self.audio_bitrate,
            force_encoder: self.encoder.clone(),
            resolution: self.resolution,
            fps: self.fps,
            format: self.format.clone(),
            placeholders: self.missing.clone(),
            chapters: self.chapters,
            normalize_to: self.normalize_to,
            ..Default::default()
        }
    }

    /// Take the settings of `o` (a preset, the last render).
    pub fn apply(&mut self, o: &kt_engine::export::ExportOptions) {
        self.quality = o.quality;
        if let Some(b) = o.video_bitrate {
            self.bitrate = b;
        }
        self.audio_bitrate = o.audio_bitrate;
        self.encoder = o.force_encoder.clone();
        self.resolution = o.resolution;
        self.custom_on = o.resolution.is_some_and(|r| !SIZES.contains(&r));
        if let Some(r) = o.resolution.filter(|_| self.custom_on) {
            self.custom = r;
        }
        self.fps = o.fps;
        self.format = o.format.clone();
        self.chapters = o.chapters;
        self.normalize_to = o.normalize_to;
    }

    /// Name the preset these settings are (the first whose settings they equal), or none.
    pub fn match_preset(&mut self) {
        let pairs = self.pairs();
        self.preset = self
            .preset_rows
            .iter()
            .find(|r| r.options().is_ok_and(|o| kt_engine::export_settings::pairs(&o) == pairs))
            .map(|r| (r.name.clone(), pairs.clone()));
    }

    /// The pairs of the text form (kt-cli, presets).
    pub fn pairs(&self) -> Vec<(String, String)> {
        kt_engine::export_settings::pairs(&self.options())
    }

    /// The size estimate of `secs` of output.
    pub fn estimate(&self, secs: f64) -> Estimate {
        use kt_media::muxer::format::{AudioCodec, RateMode};
        let audio = match self.format.audio {
            AudioCodec::Aac | AudioCodec::Opus => Some(self.audio_bitrate as f64),
            AudioCodec::Pcm16 => Some(48_000.0 * 2.0 * 16.0),
            AudioCodec::Pcm24 => Some(48_000.0 * 2.0 * 24.0),
            // lossless and variable: at most the 24-bit PCM it holds
            AudioCodec::Flac => None,
            AudioCodec::None => Some(0.0),
        };
        let bytes = |bps: f64| (bps * secs / 8.0) as u64;
        if self.format.video.intra_only() {
            return Estimate::Unknown;
        }
        match (self.format.rate, audio) {
            (RateMode::Quality, _) => Estimate::Unknown,
            (RateMode::Cbr, Some(a)) => Estimate::About(bytes(self.bitrate as f64 + a)),
            (RateMode::Cbr, None) => Estimate::UpTo(bytes(self.bitrate as f64 + 48_000.0 * 2.0 * 24.0)),
            (RateMode::Vbr, a) => Estimate::UpTo(bytes(self.format.max_for(self.bitrate) as f64 + a.unwrap_or(48_000.0 * 2.0 * 24.0))),
        }
    }
}

/// The frame sizes the window offers besides the project's, the largest source's and Custom.
const SIZES: [(u32, u32); 4] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];
/// The frame rates the window offers besides the project's: each divides 90000 (time-model).
const RATES_FPS: [u32; 6] = [24, 25, 30, 48, 50, 60];

/// A choice of a combo, enabled or disabled with its reason shown after it (rule 16: what cannot
/// be chosen says why, it is not hidden).
fn choice<T: PartialEq + Clone>(ui: &mut egui::Ui, cur: &mut T, v: T, label: &str, why: Option<String>, probe: &str) -> bool {
    let text = match &why {
        Some(w) => format!("{label} — {w}"),
        None => label.to_string(),
    };
    let r = ui.add_enabled(why.is_none(), egui::Button::selectable(*cur == v, text));
    crate::widgets::field_probe::note(probe, r.rect);
    if r.clicked() && *cur != v {
        *cur = v;
        return true;
    }
    false
}

pub(crate) type Sources = Vec<(MediaId, Box<dyn MediaSource>)>;

/// Render sources. An unavailable file does NOT cancel the export (R.33
/// item 10): a placeholder takes its place, and the name goes into the list —
/// the user is warned before the start and sees the count afterwards.
pub(crate) fn open_all(
    project: &Project,
    base: Option<&std::path::Path>,
    mut db: Option<&mut kt_media::index::MediaStore>,
    purpose: crate::util::Purpose,
) -> (Sources, Vec<String>) {
    let mut out = Vec::new();
    let mut missing = Vec::new();
    for m in &project.media {
        let src: Box<dyn MediaSource> = match kt_media::factory::open_pseudo(&m.path) {
            Some(Ok(s)) => s,
            // a broken pseudo-path (a generator newer than this build) — the same
            // fate as a missing file: a visible placeholder + a line
            // in the list; the export is not cancelled
            Some(Err(e)) => {
                let label = crate::util::media_label(&m.path);
                missing.push(format!("{label}: {e}"));
                Box::new(kt_media::placeholder::PlaceholderSource::new(label))
            }
            None => {
                let resolved = resolve_media_path(base, &m.path);
                match kt_media::factory::open_source(&resolved, db.as_deref_mut(), purpose) {
                    Ok(s) => s,
                    Err(e) => {
                        let label = crate::util::media_label(&m.path);
                        missing.push(format!("{label}: {e}"));
                        Box::new(kt_media::placeholder::PlaceholderSource::new(label))
                    }
                }
            }
        };
        out.push((m.id, src));
    }
    (out, missing)
}

/// The project with every media path its file.
pub(crate) fn resolved(mut project: Project, base: Option<&std::path::Path>) -> Project {
    for m in &mut project.media {
        m.path = resolve_media_path(base, &m.path);
    }
    project
}

/// Unavailable project sources — for the warning BEFORE the render starts.
pub(crate) fn missing_sources(project: &Project, base: Option<&std::path::Path>) -> Vec<String> {
    project
        .media
        .iter()
        .filter(|m| match kt_media::factory::open_pseudo(&m.path) {
            // pseudo-source “unavailable” only if the path is broken
            Some(r) => r.is_err(),
            None => !std::path::Path::new(&resolve_media_path(base, &m.path)).exists(),
        })
        .map(|m| crate::util::media_label(&m.path))
        .collect()
}

/// A piece of a file name from user text: spaces become hyphens,
/// characters forbidden by the file system become underscores (R.33 item 9).
pub(crate) fn sanitize_name_part(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            c if c.is_whitespace() => '-',
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect()
}

/// Output file name from the user's template (R.33 item 9):
/// `kt-<project>-<region>-<length in seconds>s.mp4`. No project — `untitled`;
/// the region did not match a named marker (or the name is empty) — the region
/// segment is omitted so that the name does not misstate the content.
pub(crate) fn render_file_name(
    project_stem: Option<&str>,
    region_name: Option<&str>,
    len_ticks: i64,
) -> String {
    let mut name = String::from("kt-");
    let proj = project_stem.map(sanitize_name_part).filter(|s| !s.is_empty());
    name.push_str(&proj.unwrap_or_else(|| "untitled".into()));
    if let Some(r) = region_name.map(sanitize_name_part).filter(|s| !s.is_empty()) {
        name.push('-');
        name.push_str(&r);
    }
    let secs = (len_ticks.max(0) as f64 / 90_000.0).round() as i64;
    format!("{name}-{secs}s.mp4")
}

impl KtApp {
    /// Name substituted into the render save dialog.
    pub(crate) fn default_render_name(&self) -> String {
        let project = self.model.project();
        let region = project.region.filter(|_| !self.render_setup.whole);
        let (start, end) = region.map_or_else(
            || (Tick::ZERO, kt_engine::export::project_range(project)),
            |r| (r.start, r.end),
        );
        // the name is taken only from a range marker MATCHING the region: otherwise
        // the file name would contain a foreign piece of the timeline.
        let region_name = project
            .markers
            .iter()
            .find(|m| m.is_range() && m.t == start && m.end() == end && !m.name.is_empty())
            .map(|m| m.name.clone());
        let stem = self
            .project_path
            .as_deref()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string());
        let name = render_file_name(stem.as_deref(), region_name.as_deref(), (end - start).0);
        // the owner's template; only the extension follows the container (render-settings D8)
        let ext = self.render_setup.format.container.extension();
        format!("{}.{ext}", name.strip_suffix(".mp4").unwrap_or(&name))
    }

    /// “Render” button: opens the settings panel (item 5 — choice of codec etc.).
    /// What the render the window would start costs against the preview (render-honest D3): the
    /// range and size the window would render, the preview's size now, and the preview's measured
    /// device time over the range.
    pub fn render_cost(&self) -> RenderCost {
        let doc = self.model.doc_arc();
        let set = &doc.settings;
        let (a, b) = doc
            .region
            .filter(|_| !self.render_setup.whole)
            .map(|r| (r.start, r.end))
            .unwrap_or((Tick(0), kt_engine::export::project_range(&doc)));
        let render = self.render_setup.resolution.unwrap_or((set.width, set.height));
        let fps = self.render_setup.fps.unwrap_or(set.fps);
        let q = self.player.preview_quality();
        RenderCost {
            preview: (q.width, q.height),
            render,
            frames: kt_engine::export::video_frames_in(fps, a, b),
            measured: self.player.preview_cost(a, b),
        }
    }

    pub fn start_render(&mut self) {
        if self.render_job.is_some() {
            self.note(tr(k::render::ALREADY_RUNNING));
            return;
        }
        let base = self.project_path.as_deref().and_then(|p| p.parent());
        // every source's file is asked of the disk beside the window; until it answers nothing is missing
        self.render_setup.missing = Vec::new();
        let (doc, base) = (self.model.doc_arc(), base.map(|b| b.to_path_buf()));
        self.disk_project(move || missing_sources(&doc, base.as_deref()), |app, missing| app.render_setup.missing = missing);
        // what this FFmpeg can write, asked once per opening (render-settings D2)
        self.render_setup.avail = kt_media::muxer::availability();
        self.render_setup.preset_rows = self.render_setup.presets.rows();
        // a tool remembers what was entered (rule 23): the last render's settings, once a session
        if !self.render_setup.restored {
            self.render_setup.restored = true;
            if let Some(o) = self.render_setup.presets.last().and_then(|pairs| {
                kt_engine::export_settings::from_pairs(
                    kt_engine::export::ExportOptions::default(),
                    pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())),
                )
                .ok()
            }) {
                self.render_setup.apply(&o);
            }
        }
        self.render_setup.match_preset();
        self.render_setup.opened += 1;
        // The mismatch must be NAMED (rule 16, R.55 C1): from this
        // round on, INSIDE a reel the reel PLAYS, but the export still covers
        // the whole DOCUMENT. A person who pressed “Render” from inside a composition
        // would otherwise get something other than what they heard, and would learn of it
        // only from the finished file.
        if self.model.editing().is_some() {
            self.warn(tr(k::render::WHOLE_PROJECT_NOT_REEL));
        }
        self.render_setup.open = true;
    }

    /// Start after the settings are confirmed.
    pub fn launch_render(&mut self) {
        if self.render_job.is_some() {
            return;
        }
        let default_name = self.default_render_name();
        // via the shared save-dialog seam (`KT_FILE_PICK`): a direct rfd
        // in the virtual screen silently returns “nothing”, and a render from a live
        // scenario (landing screenshots) did not start at all
        let picked = match self.render_setup.test_pick.clone() {
            Some(p) => Some(p),
            None => {
                let c = self.render_setup.format.container;
                crate::app::pick_save(tr(k::render::SETTINGS_TITLE), &format!("{} video", c.label()), &[c.extension()], None, &default_name)
            }
        };
        let Some(path) = picked else { return };
        // AN EXISTING FILE IS ASKED ABOUT FIRST (D8): the muxer would truncate it at once, and a
        // cancelled or failed render would then delete it. Asked always — the native dialog's own
        // question is not guaranteed (the `KT_FILE_PICK` seam, portals that do not confirm).
        // one question at a time, and only of the window as it was pressed: the answer of a press whose
        // window was closed starts nothing
        if self.render_setup.looking == Some(self.render_setup.opened) {
            self.note(tr(k::render::LOOKING_AT_FILE));
            return;
        }
        let opened = self.render_setup.opened;
        self.render_setup.looking = Some(opened);
        let (p, asked) = (path.clone(), self.disk_asks.len());
        self.disk_project(
            move || std::fs::metadata(&p).ok().map(|m| (m.len(), m.modified().ok())),
            move |app, there| {
                if app.render_setup.looking == Some(opened) {
                    app.render_setup.looking = None;
                }
                if app.render_setup.opened != opened || app.render_job.is_some() {
                    return;
                }
                match there {
                    Some((len, at)) => {
                        // read once: the question is drawn every frame (gpu-waits-named)
                        let date = at.map(|t| crate::journal::stamp_of(t)[..16].to_string()).unwrap_or_default();
                        app.render_setup.replaces = Some((len, date));
                        app.render_setup.open = false;
                        app.ask = Some(crate::app::Ask::OverwriteRender { path });
                    }
                    None => app.start_render_to(path),
                }
            },
        );
        // the disk has not said whether there is such a file: the click did something, and what is named
        if self.disk_asks.len() > asked {
            self.note(tr(k::render::LOOKING_AT_FILE));
        }
    }

    /// Start the render into `path` (asked about already, or new).
    pub fn start_render_to(&mut self, path: std::path::PathBuf) {
        if self.render_job.is_some() {
            return;
        }
        let out_path = path.to_string_lossy().to_string();
        crate::tele_journal::project_act("export started", Some(&path));
        // its media by their files: another project may be open while it renders (found-defects 978)
        let project = resolved(self.model.document(), self.project_path.as_deref().and_then(|p| p.parent()));
        let proj_res = (project.settings.width, project.settings.height);
        let proj_fps = project.settings.fps;
        let loudness = project.loudness;
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let range = project.region.filter(|_| !self.render_setup.whole).map(|r| (r.start, r.end));
        let opts = kt_engine::export::ExportOptions {
            tight: {
                let (w, h) = self.render_setup.resolution.unwrap_or(proj_res);
                kt_gpu::memory::tight(kt_gpu::memory::available(), w, h)
            },
            // the picture checks the person left on (picture-check D6)
            picture: self.picture_checks(),
            ..self.render_setup.options()
        };
        // the next opening starts from these settings (rule 23); a store that cannot be written
        // costs the memory, never the render
        let pairs = self.render_setup.pairs();
        if let Err(e) = self.render_setup.presets.set_last(&pairs) {
            crate::journal::log("RENDER", &format!("render settings not remembered: {e}"));
        }
        let mut opts_thread = opts.clone();
        let out_path_thread = out_path.clone();
        let db_path = self.cache_folder();
        // the wand's paths the range lacks are laid before the first frame, into the player's store (wand-follow D4)
        let wand = self.player.wand_follow();
        let job = crate::bg::BgJob::spawn("render", move |ctl, send| {
            // an export pauses the background classes while it runs (one-scheduler): its vote is
            // down when the body returns, whatever the window does after
            let export_vote = kt_time::sched::Vote::new(kt_time::sched::why::EXPORT);
            export_vote.set(true);
            // and takes back the preview's memory growth before it counts its devices and its tight
            // mode (memory-ledger D6): here, not on the UI thread — the preview's memo drops its
            // composites under its engine's lock
            let _room = kt_time::mem::claim();
            // the render's sources decode with the threads of a render, set for this thread's opening
            // only: a preview source opened meanwhile keeps the preview's (gpu-arbiter, row 94;
            // memory-ledger D11)
            let (rw, rh) = opts_thread.resolution.unwrap_or(proj_res);
            let free = kt_gpu::memory::available();
            opts_thread.tight = kt_gpu::memory::tight(free, rw, rh);
            let settings = kt_ffmpeg::DecodeSettings {
                decode_threads: kt_gpu::memory::decode_threads(free, rw, rh),
                rgba_threads: kt_gpu::memory::rgba_threads(free, rw, rh),
                device: kt_ffmpeg::decode_device(),
                claim: true,
            };
            // what the audio-reactive generators hear, before their sources are raised
            // (gen-audio-reactive): the file never depends on whether the background job finished
            let mut db = db_path.as_ref().and_then(|p| kt_media::index::MediaStore::open(p).ok());
            let _heard = kt_engine::listen::ensure(
                &project,
                &|path| resolve_media_path(base.as_deref(), path),
                &|f| crate::util::open_source(f).ok(),
                db.as_mut().map(|d| d as &mut dyn kt_media::listen::SeriesStore),
                &|| ctl.should_stop(),
            );
            let ((a, missing), (v, _)) = kt_ffmpeg::with_decode_settings(settings, || {
                // the sound's sources read no picture
                (
                    open_all(&project, base.as_deref(), db.as_mut(), crate::util::Purpose::Facts),
                    open_all(&project, base.as_deref(), db.as_mut(), crate::util::Purpose::Export),
                )
            });
            // what is rendered as placeholders is what the render's own opening found: the window's list may
            // not have come yet (a share that stands: exactly then)
            opts_thread.placeholders = missing.clone();
            send.send(RenderMsg::Missing(missing));
            // R.29: its own headless devices per job (the UI queue does not share time with the
            // export); with no engine the export fails, and the window says why (D4)
            let mut engines = match crate::app::export_video_gpu(rw, rh) {
                Ok(e) => {
                    send.send(RenderMsg::Backend(BackendLine::Gpu(e[0].info().name.clone())));
                    e
                }
                Err(reason) => {
                    send.send(RenderMsg::Backend(BackendLine::None(reason)));
                    Vec::new()
                }
            };
            let video_gpu = (!engines.is_empty()).then(|| engines.remove(0));
            let backends = kt_engine::ExportBackends { video_gpu, video_gpu_more: engines, wand: Some(wand), ..Default::default() };
            // the render's own normalization (D8): measured over the range after the program stage, before the
            // export; the window says "measuring the sound" with its bar
            if let Some(to) = opts_thread.normalize_to {
                let (target, ceiling) = to.numbers(&project);
                let measuring = send.clone();
                let step = kt_engine::program::normalize_step(
                    &project,
                    range,
                    target,
                    ceiling,
                    &mut |q| open_all(q, base.as_deref(), None, crate::util::Purpose::Facts).0,
                    ctl.cancel_flag(),
                    &mut |done, all| measuring.send(RenderMsg::Measuring(done as f32 / all.max(1) as f32)),
                )
                .map_err(|e| e.to_string())?;
                opts_thread.normalize = step;
            }
            let sizes = send.clone();
            kt_engine::export::export_mp4_with_backends(
                &project,
                a,
                v,
                &out_path_thread,
                range,
                &opts_thread,
                &backends,
                ctl.cancel_flag(),
                ctl.pause_flag(),
                move |e| send.send(RenderMsg::Engine(e)),
            )
            .inspect(|_| {
                if let Ok(m) = std::fs::metadata(&out_path_thread) {
                    sizes.send(RenderMsg::Size(m.len()));
                }
            })
            .map_err(|e| e.to_string())
        });
        let cost = self.render_cost();
        let out_res = opts.resolution.unwrap_or(proj_res);
        let file_fps = opts.fps.unwrap_or(proj_fps);
        self.render_found = None;
        self.render_job = Some(RenderJob::new(
            job,
            out_path,
            opts,
            out_res,
            file_fps,
            self.render_setup.missing.clone(),
            std::time::Instant::now,
        ));
        if let Some(j) = &mut self.render_job {
            j.cost = Some(cost);
            j.loudness = loudness;
            j.from = range.map_or(kt_time::Tick(0), |r| r.0);
            let (a, b) = range.unwrap_or((kt_time::Tick(0), kt_engine::export::project_range(self.model.doc())));
            j.chapters_text = kt_model::chapters::youtube_text(&kt_model::chapters::list(self.model.doc(), a, b));
        }
        self.render_setup.open = false;
    }

    /// Render settings panel (before the launch), in groups (R.66): preset, video, size and rate,
    /// audio, file; the buttons stay outside the scroll.
    pub fn draw_render_setup(&mut self, ctx: &egui::Context) {
        if !self.render_setup.open || self.render_job.is_some() {
            return;
        }
        let mut open = true;
        let mut launch = false;
        let proj = self.model.project().settings.clone();
        let max_src = self.max_source_resolution_cached();
        let (region, full_len) = {
            let p = self.model.project();
            (p.region.map(|r| (r.start, r.end)), kt_engine::export::project_range(p))
        };
        let shown = crate::window_shell::Shell::new(
            egui::Id::new("kt_render_settings"),
            tr(k::render::SETTINGS_TITLE),
            crate::window_shell::Kind::Dialog,
        )
            .width(600.0, [440.0, 260.0])
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                crate::widgets::window_body(ui, |ui| {
                // the groups are cards in columns (fx-form-width): a card is never narrower than
                // the window's own minimum, the width its rows are made to fit
                let mut flow = crate::widgets::CardFlow::new(ui, "render_groups", 440.0);
                flow.card(|ui| self.render_preset_group(ui));
                flow.card(|ui| self.render_video_group(ui));
                flow.card(|ui| self.render_size_group(ui, &proj, max_src));
                flow.card(|ui| self.render_audio_group(ui));
                let cost = self.render_cost();
                flow.card(|ui| self.render_file_group(ui, region, full_len, &cost));
                // a switch per check, the edit's findings now (picture-check D6)
                flow.card(|ui| self.compliance_group(ui));
                flow.end(ui);
                if !self.render_setup.missing.is_empty() {
                    ui.add_space(4.0);
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 190, 120),
                        crate::tf!(
                            k::render::MISSING_WARN,
                            self.render_setup.missing.len(),
                            self.render_setup.missing.join(", ")
                        ),
                    );
                }
                // WHAT WILL NOT GET INTO THE FILE (R.62): mute and solo — are the
                // project's content and affect the export (owner's decision),
                // so they must be mentioned BEFORE the start and in the same place as
                // the unavailable sources (rules 16, 19).
                // The “where to change it” address is the track header, and it is named
                // by the track's own name.
                let doc = self.model.doc_arc();
                let silenced = kt_model::silenced_tracks(&*doc);
                if !silenced.is_empty() {
                    ui.add_space(4.0);
                    let col = egui::Color32::from_rgb(255, 190, 120);
                    if !silenced.muted.is_empty() {
                        let r = ui.colored_label(
                            col,
                            crate::tf!(
                                k::render::MUTED_WARN,
                                silenced.muted.len(),
                                silenced.muted.join(", ")
                            ),
                        );
                        crate::widgets::field_probe::note("render.muted", r.rect);
                    }
                    if !silenced.solo.is_empty() {
                        let r = ui.colored_label(
                            col,
                            crate::tf!(
                                k::render::SOLO_WARN,
                                silenced.solo.len(),
                                silenced.solo.join(", ")
                            ),
                        );
                        crate::widgets::field_probe::note("render.solo", r.rect);
                    }
                }
                });
                crate::widgets::window_actions(ui, |ui| {
                ui.horizontal(|ui| {
                    let start = ui.button(tr(k::render::START));
                    crate::widgets::field_probe::note("render.start", start.rect);
                    crate::widgets::lesson_mark::control(ui, "render.start", &start);
                    if start.clicked() {
                        launch = true;
                    }
                    if ui.button(tr(k::render::CANCEL)).clicked() {
                        self.render_setup.open = false;
                        self.render_setup.opened += 1;
                    }
                });
                });
            });
        if shown.closed() {
            open = false;
        }
        // the window frame as a whole — the landing screenshots are cropped by it (site/screenshots.py)
        if let Some(r) = &shown.response {
            crate::widgets::field_probe::note("win.render", r.rect);
        }
        if !open {
            self.render_setup.open = false;
            self.render_setup.opened += 1;
        }
        if launch {
            self.launch_render();
        }
    }

    /// Preset: the list (the person's, then the factory ones), Save as, Delete.
    fn render_preset_group(&mut self, ui: &mut egui::Ui) {
        crate::widgets::group(ui, "render.preset", tr(k::render::GRP_PRESET), |ui| {
            let s = &mut self.render_setup;
            let pairs = s.pairs();
            let mut chosen: Option<usize> = None;
            egui::Grid::new("render_preset").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(tr(k::render::PRESET));
                ui.horizontal(|ui| {
                    let cur = s.preset.as_ref().map(|p| p.0.clone()).unwrap_or_default();
                    // settings that match no preset read "(changed)" rather than an empty list
                    let changed = s.preset.as_ref().is_none_or(|p| p.1 != pairs);
                    let shown = if changed { format!("{cur} {}", tr(k::render::PRESET_CHANGED)).trim().to_string() } else { cur };
                    let combo = egui::ComboBox::from_id_salt("rpreset").selected_text(shown).width(300.0).show_ui(ui, |ui| {
                        for (i, r) in s.preset_rows.iter().enumerate() {
                            let label = if r.unknown.is_empty() {
                                r.name.clone()
                            } else {
                                format!("{} — {}", r.name, crate::tf!(k::render::PRESET_SKIPPED, r.unknown.join(", ")))
                            };
                            let resp = ui.selectable_label(s.preset.as_ref().is_some_and(|p| p.0 == r.name), label);
                            crate::widgets::field_probe::note(&format!("render.preset.{i}"), resp.rect);
                            if resp.clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
                    crate::widgets::field_probe::note("render.preset", combo.response.rect);
                });
                ui.end_row();
                ui.label(tr(k::render::PRESET_NAME));
                ui.horizontal(|ui| {
                    // a third of the row, so the window's width reaches the field (t1127)
                    let w = ui.available_width() / 3.0;
                    let r = ui.add(egui::TextEdit::singleline(&mut s.new_name).desired_width(w));
                    crate::widgets::field_probe::note("render.preset_name", r.rect);
                    let save = ui.add_enabled(!s.new_name.trim().is_empty(), egui::Button::new(tr(k::render::PRESET_SAVE)));
                    crate::widgets::field_probe::note("render.preset_save", save.rect);
                    if save.clicked() {
                        let name = s.new_name.trim().to_string();
                        if s.presets.add(&name, &pairs).is_ok() {
                            s.preset_rows = s.presets.rows();
                            s.preset = Some((name, pairs.clone()));
                            s.new_name.clear();
                        }
                    }
                    let mine = s.preset.as_ref().is_some_and(|p| s.preset_rows.iter().any(|r| r.name == p.0 && !r.factory));
                    let del = ui.add_enabled(mine, egui::Button::new(tr(k::render::PRESET_DELETE)));
                    crate::widgets::field_probe::note("render.preset_delete", del.rect);
                    if del.clicked()
                        && let Some((name, _)) = s.preset.take()
                        && s.presets.remove(&name).is_ok()
                    {
                        s.preset_rows = s.presets.rows();
                    }
                });
                ui.end_row();
            });
            ui.weak(tr(k::render::PRESET_WHERE));
            if let Some(i) = chosen {
                let r = s.preset_rows[i].clone();
                if let Ok(o) = r.options() {
                    s.apply(&o);
                    s.preset = Some((r.name, s.pairs()));
                }
            }
        });
    }

    fn render_video_group(&mut self, ui: &mut egui::Ui) {
        use kt_media::muxer::format::{BitDepth, Matrix, Range, RateMode, Speed, VideoCodec};
        crate::widgets::group(ui, "render.video", tr(k::grp::VIDEO), |ui| {
            let s = &mut self.render_setup;
            egui::Grid::new("render_setup").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(tr(k::render::CODEC));
                let combo = egui::ComboBox::from_id_salt("rcodec").selected_text(s.format.video.label()).show_ui(ui, |ui| {
                    for v in VideoCodec::ALL {
                        let why = if !s.avail.has_video(v) {
                            Some(tr(k::render::NA_FFMPEG).to_string())
                        } else if !s.format.container.allows_video(v) {
                            Some(crate::tf!(k::render::NA_CONTAINER, s.format.container.label()))
                        } else {
                            None
                        };
                        if choice(ui, &mut s.format.video, v, v.label(), why, &format!("render.codec.{}", kt_engine::export_settings::video_word(v))) {
                            // a forced encoder of another codec goes back to Auto
                            if !s.avail.encoders(v).iter().any(|e| Some(&e.name) == s.encoder.as_ref()) {
                                s.encoder = None;
                            }
                        }
                    }
                });
                crate::widgets::field_probe::note("render.codec", combo.response.rect);
                ui.end_row();

                ui.label(tr(k::render::ENCODER));
                let sel = s.encoder.clone().unwrap_or_else(|| tr(k::render::ENCODER_AUTO).to_string());
                let encoders = s.avail.encoders(s.format.video).to_vec();
                let combo = egui::ComboBox::from_id_salt("enc").selected_text(&sel).show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.encoder, None, tr(k::render::ENCODER_AUTO));
                    for e in &encoders {
                        // a device encoder names the device it will use (hw-encode-context D6)
                        let label = match &e.device {
                            Some(d) => format!("{} ({d})", e.name),
                            None => e.name.clone(),
                        };
                        let r = ui.selectable_value(&mut s.encoder, Some(e.name.clone()), label);
                        crate::widgets::field_probe::note(&format!("render.encoder.{}", e.name), r.rect);
                    }
                });
                crate::widgets::field_probe::note("render.encoder", combo.response.rect);
                ui.end_row();

                let intra = s.format.video.intra_only();
                ui.label(tr(k::render::RATE));
                if intra {
                    ui.weak(tr(k::render::INTRA_ONLY));
                } else {
                    let label = |r: RateMode| match r {
                        RateMode::Quality => tr(k::render::RATE_QUALITY),
                        RateMode::Vbr => tr(k::render::RATE_VBR),
                        RateMode::Cbr => tr(k::render::RATE_CBR),
                    };
                    let combo = egui::ComboBox::from_id_salt("rrate").selected_text(label(s.format.rate)).show_ui(ui, |ui| {
                        for r in kt_engine::export_settings::RATES {
                            let why = (!s.avail.has_rate(s.format.video, r)).then(|| tr(k::render::NA_RATE).to_string());
                            choice(ui, &mut s.format.rate, r, label(r), why, &format!("render.rate.{}", kt_engine::export_settings::rate_word(r)));
                        }
                    });
                    crate::widgets::field_probe::note("render.rate", combo.response.rect);
                }
                ui.end_row();

                if !intra {
                    let mbps = |label, probe| crate::widgets::NumRow {
                        label,
                        probe,
                        unit: kt_model::ParamUnit::None,
                        min: 0.1,
                        max: 400.0,
                        step: 0.1,
                        // a slider over 0.1–400 says nothing at 8: the number alone
                        slider: None,
                    };
                    match s.format.rate {
                        RateMode::Quality => {
                            let row = crate::widgets::NumRow {
                                label: tr(k::render::QUALITY_ROW),
                                probe: "render.quality",
                                unit: kt_model::ParamUnit::Count,
                                min: 0.0,
                                max: 51.0,
                                step: 1.0,
                                slider: Some(160.0),
                            };
                            let mut q = s.quality as f64;
                            if crate::widgets::plain_row(ui, &row, &mut q).changed() {
                                s.quality = q.round().clamp(0.0, 51.0) as u32;
                            }
                            ui.end_row();
                        }
                        RateMode::Vbr | RateMode::Cbr => {
                            let label = if s.format.rate == RateMode::Vbr { tr(k::render::AVG_MBPS) } else { tr(k::render::CBR_MBPS) };
                            let mut m = s.bitrate as f64 / 1e6;
                            if crate::widgets::plain_row(ui, &mbps(label, "render.bitrate"), &mut m).changed() {
                                s.bitrate = (m.clamp(0.1, 400.0) * 1e6) as u32;
                            }
                            ui.end_row();
                            if s.format.rate == RateMode::Vbr {
                                let mut m = s.format.max_for(s.bitrate) as f64 / 1e6;
                                if crate::widgets::plain_row(ui, &mbps(tr(k::render::MAX_MBPS), "render.maxrate"), &mut m).changed() {
                                    s.format.max_bitrate = Some((m.clamp(0.1, 400.0) * 1e6) as u32);
                                }
                                ui.end_row();
                            }
                        }
                    }

                    ui.label(tr(k::render::ENC_SPEED));
                    let sl = |sp: Speed| match sp {
                        Speed::Fastest => tr(k::render::SPEED_FASTEST),
                        Speed::Fast => tr(k::render::SPEED_FAST),
                        Speed::Balanced => tr(k::render::SPEED_BALANCED),
                        Speed::Slow => tr(k::render::SPEED_SLOW),
                        Speed::Slowest => tr(k::render::SPEED_SLOWEST),
                    };
                    let combo = egui::ComboBox::from_id_salt("rspeed").selected_text(sl(s.format.speed)).show_ui(ui, |ui| {
                        for sp in kt_engine::export_settings::SPEEDS {
                            choice(ui, &mut s.format.speed, sp, sl(sp), None, &format!("render.speed.{}", kt_engine::export_settings::speed_word(sp)));
                        }
                    });
                    crate::widgets::field_probe::note("render.speed", combo.response.rect);
                    ui.end_row();

                    let row = crate::widgets::NumRow {
                        label: tr(k::render::KEYINT),
                        probe: "render.keyint",
                        unit: kt_model::ParamUnit::Sec,
                        min: 0.1,
                        max: 60.0,
                        step: 0.1,
                        slider: None,
                    };
                    let mut v = s.format.keyint_tenths as f64 / 10.0;
                    if crate::widgets::plain_row(ui, &row, &mut v).changed() {
                        s.format.keyint_tenths = (v.clamp(0.1, 60.0) * 10.0).round() as u32;
                    }
                    ui.end_row();
                    let row = crate::widgets::NumRow {
                        label: tr(k::render::BFRAMES),
                        probe: "render.bframes",
                        unit: kt_model::ParamUnit::Count,
                        min: 0.0,
                        max: 4.0,
                        step: 1.0,
                        slider: None,
                    };
                    let mut v = s.format.b_frames as f64;
                    if crate::widgets::plain_row(ui, &row, &mut v).changed() {
                        s.format.b_frames = v.round().clamp(0.0, 4.0) as u32;
                    }
                    ui.end_row();
                }

                ui.label(tr(k::render::DEPTH));
                let dl = |d: BitDepth| if d == BitDepth::Ten { tr(k::render::DEPTH_10) } else { tr(k::render::DEPTH_8) };
                if intra {
                    ui.weak(tr(k::render::DEPTH_10));
                } else {
                    let combo = egui::ComboBox::from_id_salt("rdepth").selected_text(dl(s.format.depth)).show_ui(ui, |ui| {
                        choice(ui, &mut s.format.depth, BitDepth::Eight, dl(BitDepth::Eight), None, "render.depth.8");
                        let why = (!s.avail.has_ten_bit(s.format.video)).then(|| tr(k::render::NA_TEN_BIT).to_string());
                        choice(ui, &mut s.format.depth, BitDepth::Ten, dl(BitDepth::Ten), why, "render.depth.10");
                    });
                    crate::widgets::field_probe::note("render.depth", combo.response.rect);
                }
                ui.end_row();

                ui.label(tr(k::render::COLOUR));
                // `None` — the matrix by the file's size, as the decode reads it (found-defects 1054)
                let cl = |m: Option<Matrix>, r: Range| {
                    let range = if r == Range::Full { tr(k::render::RANGE_FULL) } else { tr(k::render::RANGE_LIMITED) };
                    match m {
                        None => crate::tf!(k::render::COLOUR_BY_SIZE, range),
                        Some(m) => format!("{} {range}", if m == Matrix::Bt709 { "BT.709" } else { "BT.601" }),
                    }
                };
                let mut cur = (s.format.matrix, s.format.range);
                let combo = egui::ComboBox::from_id_salt("rcolour").selected_text(cl(cur.0, cur.1)).show_ui(ui, |ui| {
                    for (tag, c) in [
                        ("auto", (None, Range::Limited)),
                        ("0", (Some(Matrix::Bt601), Range::Limited)),
                        ("1", (Some(Matrix::Bt709), Range::Limited)),
                        ("auto_full", (None, Range::Full)),
                        ("2", (Some(Matrix::Bt601), Range::Full)),
                        ("3", (Some(Matrix::Bt709), Range::Full)),
                    ] {
                        choice(ui, &mut cur, c, &cl(c.0, c.1), None, &format!("render.colour.{tag}"));
                    }
                });
                crate::widgets::field_probe::note("render.colour", combo.response.rect);
                (s.format.matrix, s.format.range) = cur;
                ui.end_row();
            });
        });
    }

    fn render_size_group(&mut self, ui: &mut egui::Ui, proj: &kt_model::ProjectSettings, max_src: Option<(u32, u32)>) {
        crate::widgets::group(ui, "render.size", tr(k::render::GRP_SIZE), |ui| {
            let s = &mut self.render_setup;
            egui::Grid::new("render_size").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(tr(k::render::RESOLUTION));
                let cur = if s.custom_on {
                    tr(k::render::CUSTOM).to_string()
                } else {
                    s.resolution
                        .map(|(w, h)| format!("{w}×{h}"))
                        .unwrap_or_else(|| crate::tf!(k::render::RES_PROJECT, proj.width, proj.height))
                };
                let combo = egui::ComboBox::from_id_salt("rres").selected_text(cur).show_ui(ui, |ui| {
                    let mut pick = |ui: &mut egui::Ui, v: Option<(u32, u32)>, custom: bool, label: String| {
                        let on = s.custom_on == custom && (custom || s.resolution == v);
                        let r = ui.selectable_label(on, label);
                        if custom {
                            crate::widgets::field_probe::note("render.size.custom", r.rect);
                        }
                        if r.clicked() {
                            s.custom_on = custom;
                            s.resolution = if custom { Some(s.custom) } else { v };
                        }
                    };
                    pick(ui, None, false, crate::tf!(k::render::RES_PROJECT, proj.width, proj.height));
                    for r in SIZES {
                        pick(ui, Some(r), false, format!("{}×{}", r.0, r.1));
                    }
                    if let Some((mw, mh)) = max_src {
                        pick(ui, Some((mw, mh)), false, format!("Max ({mw}×{mh})"));
                    }
                    pick(ui, None, true, tr(k::render::CUSTOM).to_string());
                });
                crate::widgets::field_probe::note("render.size", combo.response.rect);
                ui.end_row();
                if s.custom_on {
                    for (label, probe, i) in [(tr(k::render::WIDTH), "render.width", 0), (tr(k::render::HEIGHT), "render.height", 1)] {
                        let row = crate::widgets::NumRow {
                            label,
                            probe,
                            unit: kt_model::ParamUnit::Px,
                            min: 16.0,
                            max: 8192.0,
                            step: 2.0,
                            slider: None,
                        };
                        let mut v = if i == 0 { s.custom.0 } else { s.custom.1 } as f64;
                        if crate::widgets::plain_row(ui, &row, &mut v).changed() {
                            let n = (v.clamp(16.0, 8192.0) as u32) & !1;
                            if i == 0 {
                                s.custom.0 = n;
                            } else {
                                s.custom.1 = n;
                            }
                            s.resolution = Some(s.custom);
                        }
                        ui.end_row();
                    }
                }

                ui.label(tr(k::render::FPS));
                let fl = |f: Option<u32>| match f {
                    None => crate::tf!(k::render::FPS_PROJECT, proj.fps),
                    Some(f) => f.to_string(),
                };
                let combo = egui::ComboBox::from_id_salt("rfps").selected_text(fl(s.fps)).show_ui(ui, |ui| {
                    choice(ui, &mut s.fps, None, &fl(None), None, "render.fps.project");
                    for f in RATES_FPS {
                        choice(ui, &mut s.fps, Some(f), &fl(Some(f)), None, &format!("render.fps.{f}"));
                    }
                });
                crate::widgets::field_probe::note("render.fps", combo.response.rect);
                ui.end_row();
            });
        });
    }

    fn render_audio_group(&mut self, ui: &mut egui::Ui) {
        use kt_media::muxer::format::AudioCodec;
        let loud = self.model.doc().loudness;
        crate::widgets::group(ui, "render.audio", tr(k::grp::AUDIO), |ui| {
            let s = &mut self.render_setup;
            egui::Grid::new("render_audio").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(tr(k::render::AUDIO_CODEC));
                let al = |a: AudioCodec| if a == AudioCodec::None { tr(k::render::AUDIO_NONE).to_string() } else { a.label().to_string() };
                let combo = egui::ComboBox::from_id_salt("racodec").selected_text(al(s.format.audio)).show_ui(ui, |ui| {
                    for a in AudioCodec::ALL {
                        let why = if !s.avail.has_audio(a) {
                            Some(tr(k::render::NA_FFMPEG).to_string())
                        } else if !s.format.container.allows_audio(a) {
                            Some(crate::tf!(k::render::NA_CONTAINER, s.format.container.label()))
                        } else {
                            None
                        };
                        choice(ui, &mut s.format.audio, a, &al(a), why, &format!("render.audio.{}", kt_engine::export_settings::audio_word(a)));
                    }
                });
                crate::widgets::field_probe::note("render.audio", combo.response.rect);
                ui.end_row();
                if s.format.audio.has_bitrate() {
                    ui.label(tr(k::render::AUDIO_BITRATE));
                    egui::ComboBox::from_id_salt("abr").selected_text(format!("{} kbps", s.audio_bitrate / 1000)).show_ui(ui, |ui| {
                        for b in [96_000u32, 128_000, 160_000, 192_000, 256_000, 320_000] {
                            ui.selectable_value(&mut s.audio_bitrate, b, format!("{} kbps", b / 1000));
                        }
                    });
                    ui.end_row();
                }
                if s.format.audio != AudioCodec::None {
                    ui.label("");
                    ui.weak(tr(k::render::AUDIO_FIXED));
                    ui.end_row();
                    // the render's own loudness step (program-loudness-levels D8): one project, two deliveries, no edit
                    use kt_engine::export::NormalizeTo;
                    ui.label(tr(k::render::NORMALIZE));
                    let project = crate::tf!(k::render::NORMALIZE_PROJECT, format!("{:.1}", loud.target_lufs), format!("{:.1}", loud.ceiling_dbtp));
                    let shown = match s.normalize_to {
                        None => tr(k::render::NORMALIZE_OFF).to_string(),
                        Some(NormalizeTo::Project) => project.clone(),
                        Some(NormalizeTo::Custom { .. }) => tr(k::render::NORMALIZE_CUSTOM).to_string(),
                    };
                    ui.horizontal(|ui| {
                        let combo = egui::ComboBox::from_id_salt("rnorm").selected_text(shown).show_ui(ui, |ui| {
                            let r = ui.selectable_label(s.normalize_to.is_none(), tr(k::render::NORMALIZE_OFF));
                            crate::widgets::field_probe::note("render.normalize.off", r.rect);
                            if r.clicked() {
                                s.normalize_to = None;
                            }
                            let r = ui.selectable_label(s.normalize_to == Some(NormalizeTo::Project), project.as_str());
                            crate::widgets::field_probe::note("render.normalize.project", r.rect);
                            if r.clicked() {
                                s.normalize_to = Some(NormalizeTo::Project);
                            }
                            let custom = matches!(s.normalize_to, Some(NormalizeTo::Custom { .. }));
                            let r = ui.selectable_label(custom, tr(k::render::NORMALIZE_CUSTOM));
                            crate::widgets::field_probe::note("render.normalize.custom", r.rect);
                            if r.clicked() && !custom {
                                s.normalize_to = Some(NormalizeTo::Custom { target: loud.target_lufs, ceiling: loud.ceiling_dbtp });
                            }
                        });
                        crate::widgets::field_probe::note("render.normalize", combo.response.rect);
                        if let Some(NormalizeTo::Custom { target, ceiling }) = &mut s.normalize_to {
                            // the project settings' own rows: the same limits as the project's target
                            let row = crate::widgets::NumRow {
                                label: "",
                                probe: "render.normalize.target",
                                unit: kt_model::ParamUnit::None,
                                min: *kt_model::TARGET_LUFS.start(),
                                max: *kt_model::TARGET_LUFS.end(),
                                step: 0.5,
                                slider: None,
                            };
                            crate::widgets::plain_row(ui, &row, target);
                            ui.label("LUFS");
                            let row = crate::widgets::NumRow {
                                label: "",
                                probe: "render.normalize.ceiling",
                                unit: kt_model::ParamUnit::None,
                                min: *kt_model::CEILING_DBTP.start(),
                                max: *kt_model::CEILING_DBTP.end(),
                                step: 0.1,
                                slider: None,
                            };
                            crate::widgets::plain_row(ui, &row, ceiling);
                            ui.label("dBTP");
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }

    fn render_file_group(&mut self, ui: &mut egui::Ui, region: Option<(Tick, Tick)>, full_len: Tick, cost: &RenderCost) {
        use kt_media::muxer::format::Container;
        // the chapters of the range this window renders (chapters-from-markers D5): O(markers), the root's
        let range = match region {
            Some(r) if !self.render_setup.whole => r,
            _ => (Tick(0), full_len),
        };
        let rev = self.model.revision();
        let chapters = match &self.render_setup.chapters_memo {
            Some((r, at, l)) if *r == rev && *at == range => l.clone(),
            _ => {
                let l = std::sync::Arc::new(kt_model::chapters::list(self.model.doc(), range.0, range.1));
                self.render_setup.chapters_memo = Some((rev, range, l.clone()));
                l
            }
        };
        let mut chap_act = None;
        crate::widgets::group(ui, "render.file", tr(k::grp::FILE), |ui| {
            let s = &mut self.render_setup;
            egui::Grid::new("render_file").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label(tr(k::render::CONTAINER));
                let combo = egui::ComboBox::from_id_salt("rcont").selected_text(s.format.container.label()).show_ui(ui, |ui| {
                    for c in Container::ALL {
                        let why = (!s.avail.has_container(c)).then(|| tr(k::render::NA_FFMPEG).to_string());
                        if choice(ui, &mut s.format.container, c, c.label(), why, &format!("render.container.{}", c.extension())) {
                            // what the new container cannot hold moves to its first codec it can
                            if !c.allows_video(s.format.video) {
                                s.format.video = kt_media::muxer::format::VideoCodec::ALL
                                    .into_iter()
                                    .find(|&v| c.allows_video(v) && s.avail.has_video(v))
                                    .unwrap_or(s.format.video);
                                s.encoder = None;
                            }
                            if !c.allows_audio(s.format.audio) {
                                s.format.audio = kt_media::muxer::format::AudioCodec::ALL
                                    .into_iter()
                                    .find(|&a| c.allows_audio(a) && s.avail.has_audio(a))
                                    .unwrap_or(kt_media::muxer::format::AudioCodec::None);
                            }
                        }
                    }
                });
                crate::widgets::field_probe::note("render.container", combo.response.rect);
                ui.end_row();

                ui.label(tr(k::render::RANGE));
                let whole = crate::tf!(k::render::RANGE_WHOLE, tick_text(full_len));
                match region {
                    Some((a, b)) => {
                        let reg = crate::tf!(k::render::RANGE_REGION, tick_text(a), tick_text(b));
                        let combo = egui::ComboBox::from_id_salt("rrange")
                            .selected_text(if s.whole { whole.clone() } else { reg.clone() })
                            .show_ui(ui, |ui| {
                                choice(ui, &mut s.whole, false, &reg, None, "render.range.region");
                                choice(ui, &mut s.whole, true, &whole, None, "render.range.whole");
                            });
                        crate::widgets::field_probe::note("render.range", combo.response.rect);
                    }
                    None => {
                        ui.label(whole);
                    }
                }
                ui.end_row();

                ui.label(tr(k::render::META_TITLE));
                let r = ui.add(egui::TextEdit::singleline(&mut s.format.title).desired_width(f32::INFINITY));
                crate::widgets::field_probe::note("render.title", r.rect);
                ui.end_row();
                ui.label(tr(k::render::META_COMMENT));
                let r = ui.add(egui::TextEdit::singleline(&mut s.format.comment).desired_width(f32::INFINITY));
                crate::widgets::field_probe::note("render.comment", r.rect);
                ui.end_row();

                // one line for the chapters (rule 13), its findings under it in the error style (rule 16)
                ui.label(tr(k::render::CHAPTERS));
                ui.horizontal_wrapped(|ui| {
                    if chapters.items.is_empty() {
                        let r = ui.weak(tr(k::render::CHAPTERS_NONE));
                        crate::widgets::field_probe::note("render.chapters.none", r.rect);
                    } else {
                        let r = ui.label(crate::tf!(k::render::CHAPTERS_N, chapters.items.len()));
                        crate::widgets::field_probe::note("render.chapters.count", r.rect);
                        let r = ui.checkbox(&mut s.chapters, tr(k::render::CHAPTERS_IN_FILE));
                        crate::widgets::field_probe::note("render.chapters.in_file", r.rect);
                        let b = ui.button(tr(k::render::CHAPTERS_COPY));
                        crate::widgets::field_probe::note("render.chapters.copy", b.rect);
                        if b.clicked() {
                            chap_act = Some(ChapAct::Copy);
                        }
                    }
                });
                ui.end_row();
                let long = kt_model::chapters::long(&chapters);
                for f in &chapters.findings {
                    ui.label("");
                    ui.horizontal_wrapped(|ui| {
                        let r = ui.colored_label(crate::app::HINT_ERROR, chapter_finding_text(f, long));
                        crate::widgets::field_probe::note("render.chapters.finding", r.rect);
                        if matches!(f, kt_model::chapters::Finding::NoChapterAtStart { .. }) {
                            let b = ui.button(tr(k::render::CHAPTERS_ADD_START));
                            crate::widgets::field_probe::note("render.chapters.add_start", b.rect);
                            if b.clicked() {
                                chap_act = Some(ChapAct::AddStart(range.0));
                            }
                        }
                    });
                    ui.end_row();
                }

                let len = match region {
                    Some((a, b)) if !s.whole => b - a,
                    _ => full_len,
                };
                let est = match s.estimate(len.0.max(0) as f64 / 90_000.0) {
                    Estimate::About(b) => crate::tf!(k::render::ESTIMATE, size_text(b)),
                    Estimate::UpTo(b) => crate::tf!(k::render::ESTIMATE_MAX, size_text(b)),
                    Estimate::Unknown => tr(k::render::ESTIMATE_UNKNOWN).to_string(),
                };
                ui.label("");
                let r = ui.weak(est);
                crate::widgets::field_probe::note("render.estimate", r.rect);
                ui.end_row();

                // what the render costs against the preview (render-honest D3, row 711)
                if let Some(line) = cost.size_line() {
                    ui.label("");
                    let r = ui.weak(line);
                    crate::widgets::field_probe::note("render.preview_vs", r.rect);
                    ui.end_row();
                }
                ui.label("");
                let r = ui.weak(cost.time_line());
                crate::widgets::field_probe::note("render.time", r.rect);
                // the state for a live scenario: the dump carries rectangles, not text
                let state = if cost.measured.is_some() { "render.time.measured" } else { "render.time.none" };
                crate::widgets::field_probe::note(state, r.rect);
                ui.end_row();
            });
        });
        match chap_act {
            Some(ChapAct::Copy) => self.copy_chapters(ui.ctx(), Some(range)),
            Some(ChapAct::AddStart(at)) => self.add_chapter_at(at),
            None => {}
        }
    }

    /// The chapter list of `range` (the whole project when `None`) on the clipboard as a YouTube description takes it,
    /// said in the status line (chapters-from-markers D5, rule 10). No chapter marker: said, nothing copied.
    pub(crate) fn copy_chapters(&mut self, ctx: &egui::Context, range: Option<(Tick, Tick)>) {
        let doc = self.model.doc();
        let (a, b) = range.unwrap_or((Tick(0), kt_engine::export::project_range(doc)));
        let list = kt_model::chapters::list(doc, a, b);
        if list.items.is_empty() {
            self.note(tr(k::msg::CHAPTERS_EMPTY));
            return;
        }
        ctx.copy_text(kt_model::chapters::youtube_text(&list));
        crate::tele_journal::record(crate::tele_journal::Kind::Act, "chapter list copied");
        self.note(crate::tf!(k::msg::CHAPTERS_COPIED, list.items.len()));
    }

    /// "Add a chapter marker at the start" (D3): a Chapter marker named Intro at the range's start, one undo step; a
    /// marker already there becomes the chapter, its name kept.
    pub(crate) fn add_chapter_at(&mut self, at: Tick) {
        use kt_model::{Command, MarkerKind};
        let there = self.model.project().markers.iter().find(|m| m.t == at).map(|m| m.name.is_empty());
        let mut cmds = Vec::new();
        if there.is_none() {
            cmds.push(Command::AddMarker { at, duration: Tick::ZERO });
        }
        if there.unwrap_or(true) {
            cmds.push(Command::SetMarkerName { at, name: tr(k::render::CHAPTER_INTRO).to_string() });
        }
        cmds.push(Command::SetMarkerKind { at, kind: MarkerKind::Chapter });
        self.apply_batch(cmds);
    }

    pub fn draw_render_dialog(&mut self, ctx: &egui::Context) {
        self.draw_render_setup(ctx);
        // the result's findings as rows, made once when it arrives (picture-check D3): the window draws them every frame
        if self.render_found.is_none()
            && let Some(job) = &self.render_job
            && let Some(Ok(stats)) = &job.result
        {
            let rows: std::sync::Arc<[crate::compliance::Row]> = self.export_rows(stats, job.from, job.fps).into();
            self.render_found = Some((self.model.revision(), rows));
        }
        let pic_any = self.picture_checks().any();
        // the same rows, no copy; edited since, the list says its times are of that render
        let found_rows = self.render_found.as_ref().map(|(rev, rows)| (*rev != self.model.revision(), rows.clone()));
        let Some(job) = &mut self.render_job else { return };
        let job_container = job.opts.format.container.label();
        // a detached progress window's pass sends its news to the main window (detached-windows D1)
        if job.poll() {
            crate::wake::repaint_root(ctx);
        }
        // the window moves only while the job runs (invariant 12, the t38 family)
        if job.is_running() {
            ctx.request_repaint_after_for(std::time::Duration::from_millis(100), egui::ViewportId::ROOT);
        }
        #[derive(Clone, Copy, PartialEq)]
        enum Act {
            Pause,
            Cancel,
            OpenFile,
            OpenFolder,
            OpenLog,
            Close,
        }
        let mut act: Option<Act> = None;
        let mut hover: Option<String> = None;
        const FORM_W: f32 = 380.0;
        let running = job.is_running();
        let phase = match job.progress.phase {
            kt_engine::export::ExportPhase::Video => tr(k::render::PHASE_VIDEO),
            kt_engine::export::ExportPhase::Audio => tr(k::render::PHASE_AUDIO),
            kt_engine::export::ExportPhase::Finalize => tr(k::render::PHASE_FINALIZE),
            kt_engine::export::ExportPhase::Done => tr(k::render::PHASE_DONE),
            // the wand paths laid before the first frame (wand-follow D4): the wait says what it is and how far
            kt_engine::export::ExportPhase::Follow => job.follow_line.1.as_str(),
        };
        let phase = match &job.result {
            Some(Ok(_)) => tr(k::render::PHASE_DONE),
            _ => phase,
        };
        // THE ROWS COME FROM THE RUN (D5): the encoder that opened, never a guessed name
        let video = match &job.report {
            Some(r) => {
                let kind = tr(if r.hardware { k::render::HARDWARE } else { k::render::SOFTWARE });
                // a device encoder names its device (hw-encode-context D6)
                let kind = match &r.device {
                    Some(d) => format!("{kind} · {d}"),
                    None => kind.to_string(),
                };
                format!("{} ({kind}) · {} · {}", r.encoder, r.pix_fmt, quality_text(r, &job.opts))
            }
            // a run that ended without one is not choosing any more
            None if matches!(job.result, Some(Err(_))) => tr(k::render::NO_ENCODER).to_string(),
            None => tr(k::render::CHOOSING).to_string(),
        };
        let mut copied = None;
        let mut found: Option<std::sync::Arc<[crate::compliance::Row]>> = None;
        let mut found_act = None;
        let out_rows: Vec<(&str, String)> = vec![
            (tr(k::render::ROW_RESOLUTION), format!("{}×{}", job.out_res.0, job.out_res.1)),
            (tr(k::render::ROW_FPS), crate::tf!(k::render::FPS_VALUE, job.fps)),
            (tr(k::render::ROW_VIDEO), video),
            (tr(k::render::ROW_AUDIO), audio_row(&job.opts)),
            (tr(k::render::ROW_MUX), mux_row(&job.opts.format)),
            (tr(k::render::ROW_BACKEND), job.backend.as_ref().map(backend_text).unwrap_or_else(|| "—".into())),
            (tr(k::render::ROW_FILE), job.out_path.clone()),
        ];
        let p = job.progress;
        // CLAMPED (render-crash-and-recovery D1): a counter past its total once made the
        // remaining time negative, and `Duration::from_secs_f64` panicked on the UI thread
        let frac = match &job.result {
            Some(Ok(_)) => 1.0,
            _ if p.total_video_frames > 0 => {
                (p.video_frames as f64 / p.total_video_frames as f64).clamp(0.0, 1.0)
            }
            _ => 0.0,
        };
        let elapsed = job.elapsed();
        let (done_s, total_s) = job.output_secs();
        let so_far = p.video_bytes + p.audio_bytes;
        let mut run_rows: Vec<(&str, String)> = vec![
            (tr(k::render::ROW_PHASE), phase.to_string()),
            (tr(k::render::ROW_FRAMES), format!("{} / {}", p.video_frames, p.total_video_frames)),
            (tr(k::render::ROW_ELAPSED), clock_text(elapsed)),
        ];
        if running && frac > 0.01 {
            // from the video phase's start: the wand's tracking before it is not video time (spec-features' A1)
            let video = elapsed.saturating_sub(job.video_from.unwrap_or_default());
            let left = video.as_secs_f64() / frac * (1.0 - frac);
            run_rows.push((tr(k::render::ROW_REMAINING), clock_text(secs(left))));
        }
        run_rows.push((
            tr(k::render::ROW_LENGTH),
            format!(
                "{} / {}",
                clock_text(secs(done_s)),
                clock_text(secs(total_s))
            ),
        ));
        let size = match (job.final_size, running && frac >= 0.02) {
            (Some(f), _) => size_text(f),
            (None, true) => crate::tf!(
                k::render::SIZE_VALUE,
                size_text(so_far),
                size_text(((so_far as f64 / frac) as u64).max(so_far))
            ),
            (None, false) => size_text(so_far),
        };
        run_rows.push((tr(k::render::ROW_SIZE), size));
        if let Some(b) = job.bitrate_cur {
            run_rows.push((tr(k::render::ROW_BITRATE), bitrate_text(b)));
        }
        let form = |ui: &mut egui::Ui, id: &str, title: &str, rows: &[(&str, String)]| {
            ui.strong(title);
            egui::Grid::new(id).num_columns(2).spacing([12.0, 2.0]).show(ui, |ui| {
                for (key, value) in rows {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(*key);
                    });
                    // truncated, not stretched: a long output path widened the window past the
                    // screen and took Close with it (live scenario `render`)
                    ui.add(egui::Label::new(egui::RichText::new(value).monospace()).truncate());
                    ui.end_row();
                }
            });
        };
        let shown = crate::window_shell::Shell::new(
            egui::Id::new("kt_render_progress"),
            crate::tf!(k::render::PROGRESS_TITLE, job_container),
            crate::window_shell::Kind::Progress {
                why: "an export runs for minutes; an Esc meant for the timeline must not kill it, and the window has its own Cancel",
            },
        )
            .detachable("kt_render_progress")
            .stamp(so_far ^ ((frac * 1e6) as u64).rotate_left(32) ^ elapsed.as_secs())
            // 600: the loudness table (four rows with their norms, F-EXP-010) sits under the
            // summary; at 520 its last row — the channels — opened under the fold
            .default_size([2.0 * FORM_W + 40.0, 600.0])
            .default_pos(ctx.content_rect().center() - egui::vec2(FORM_W + 20.0, 300.0))
            .show(ctx, |ui| {
                crate::widgets::window_body(ui, |ui| {
                    // the forms side by side when there is room, else one under the other (rule 3)
                    if ui.available_width() >= 2.0 * FORM_W {
                        ui.columns(2, |c| {
                            form(&mut c[0], "render_out", tr(k::render::OUT_TITLE), &out_rows);
                            form(&mut c[1], "render_run", tr(k::render::RUN_TITLE), &run_rows);
                        });
                    } else {
                        form(ui, "render_out", tr(k::render::OUT_TITLE), &out_rows);
                        ui.add_space(6.0);
                        form(ui, "render_run", tr(k::render::RUN_TITLE), &run_rows);
                    }
                    ui.add_space(6.0);
                    if job.speed_n > 0 {
                        ui.weak(crate::tf!(
                            k::render::SPEED,
                            format!("{:.2}", if job.speed_min == f64::MAX { 0.0 } else { job.speed_min }),
                            format!("{:.2}", job.speed_sum / job.speed_n as f64),
                            format!("{:.2}", if running { job.speed_cur } else { 0.0 }),
                            format!("{:.2}", job.speed_max),
                        ));
                    }
                    let chart = ui.scope(|ui| job.graph.draw(ui, 120.0)).response.rect;
                    crate::widgets::field_probe::note("render.chart", chart);
                    // THE FINISHED RUN IS FROZEN AND SUMMARISED (D6)
                    match &job.result {
                        Some(Ok(stats)) => {
                            let secs = elapsed.as_secs_f64().max(1e-3);
                            let backend = match &job.backend {
                                Some(BackendLine::Gpu(_)) => "GPU",
                                Some(BackendLine::None(_)) => "—",
                                None => "—",
                            };
                            let avg_bitrate = p.video_bytes as f64 * 8.0 / done_s.max(1e-3);
                            ui.add_space(4.0);
                            ui.colored_label(
                                egui::Color32::from_rgb(120, 230, 120),
                                crate::tf!(
                                    k::render::FINAL,
                                    clock_text(elapsed),
                                    format!("{:.1}", done_s / secs),
                                    stats.video_frames,
                                    &stats.encoder,
                                    backend,
                                    size_text(job.final_size.unwrap_or(so_far)),
                                    bitrate_text(avg_bitrate)
                                ),
                            );
                            ui.weak(crate::tf!(k::render::FINAL_AUDIO, stats.audio_frames));
                            // an incomplete render no longer looks like a success (R.33
                            // item 10): stubs and lost layers are named directly
                            if !job.missing.is_empty() {
                                ui.colored_label(
                                    egui::Color32::from_rgb(255, 190, 120),
                                    crate::tf!(k::render::MISSING_AFTER, job.missing.len(), job.missing.join(", ")),
                                );
                            }
                            // Loudness is computed on the same pass (R.49, item 371), FOR
                            // REFERENCE: the normalization target is a person's choice. Each value
                            // stands against its norm and a bad one is coloured (F-EXP-010, v26.10
                            // T14: "you pay no attention to the numbers at all … it is unclear what counts
                            // as the norm for each parameter")
                            if let Some(l) = stats.loudness {
                                loudness_table(ui, &l, &job.loudness, stats.program.as_ref());
                            }
                            // the picture's and the sound's findings in one list (picture-check D3); a picture the
                            // encoder took from the card is said to be unmeasured, never clean
                            if !stats.picture.measured && pic_any {
                                ui.weak(tr(k::compliance::UNMEASURED));
                            }
                            if let Some((edited, rows)) = &found_rows {
                                if *edited {
                                    ui.weak(tr(k::compliance::OF_THAT_RENDER));
                                }
                                found_act = crate::compliance::findings_list(
                                    ui,
                                    rows,
                                    crate::compliance::ListAt::RenderFound,
                                    &[crate::compliance::Group::Picture, crate::compliance::Group::Sound],
                                );
                                found = found_act.is_some().then(|| rows.clone());
                            }
                            // what the render's own normalization did (program-loudness-levels D8)
                            if let Some(n) = &stats.normalized {
                                let r = ui.label(crate::tf!(
                                    k::render::NORMALIZED,
                                    format!("{:+.1}", n.step.gain_db),
                                    format!("{:.1}", n.step.target),
                                    format!("{:.1}", n.took_lu)
                                ));
                                crate::widgets::field_probe::note("render.normalized", r.rect);
                            }
                            // the chapters the file got and the same Copy (chapters-from-markers D5)
                            if stats.chapters > 0 {
                                ui.horizontal(|ui| {
                                    let r = ui.label(crate::tf!(k::render::CHAPTERS_WRITTEN, stats.chapters));
                                    crate::widgets::field_probe::note("render.chapters.written", r.rect);
                                    let b = ui.button(tr(k::render::CHAPTERS_COPY));
                                    crate::widgets::field_probe::note("render.chapters.copy_done", b.rect);
                                    if b.clicked() {
                                        ui.ctx().copy_text(job.chapters_text.clone());
                                        copied = Some(stats.chapters);
                                    }
                                });
                            }
                            let (frames, sound) = stats.short();
                            if let Some((n, of)) = frames {
                                ui.colored_label(
                                    egui::Color32::from_rgb(255, 190, 120),
                                    crate::tf!(k::render::SHORT_FRAMES, n, of),
                                );
                            }
                            if let Some((n, of)) = sound {
                                ui.colored_label(
                                    egui::Color32::from_rgb(255, 190, 120),
                                    crate::tf!(k::render::SHORT_SOUND, n, of),
                                );
                            }
                            if stats.missing_video_layers > 0 {
                                ui.colored_label(
                                    egui::Color32::from_rgb(255, 190, 120),
                                    crate::tf!(k::render::MISSING_LAYERS, stats.missing_video_layers),
                                );
                            }
                        }
                        Some(Err(e)) => {
                            ui.colored_label(egui::Color32::from_rgb(255, 120, 120), crate::tf!(k::render::ERROR_MSG, e));
                        }
                        None => {}
                    }
                    // THE LOG (D9): closed while healthy, opened by itself after an error
                    let failed = match &job.result {
                        Some(Ok(stats)) => stats.missing_video_layers > 0,
                        Some(Err(_)) => true,
                        None => false,
                    };
                    let r = egui::CollapsingHeader::new(tr(k::render::LOG_TITLE))
                        .id_salt("render_log")
                        .open(failed.then_some(true))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical().max_height((ui.clip_rect().height() * 0.4).max(160.0)).stick_to_bottom(true).show(ui, |ui| {
                                for (stamp, line) in &job.log {
                                    ui.monospace(format!("[{}] {}", clock_text(*stamp), line.shown()));
                                }
                            });
                        });
                    crate::widgets::field_probe::note("render.log", r.header_response.rect);
                });
                crate::widgets::window_actions(ui, |ui| {
                    // before the export, the normalization measures the sound: said with its own bar (UI checklist 35)
                    if let Some(f) = job.measuring {
                        let text = crate::tf!(k::render::MEASURING, (f * 100.0).round() as u32);
                        let w = ui.available_width();
                        let r = ui.add(egui::ProgressBar::new(f).text(crate::widgets::bar_text(ui, &text, w)).desired_width(w));
                        crate::widgets::field_probe::note("render.measuring", r.rect);
                    }
                    ui.add(egui::ProgressBar::new(frac as f32).show_percentage());
                    ui.horizontal(|ui| {
                        if running {
                            let paused = job.job.is_paused();
                            let r = ui.button(if paused { tr(k::render::RESUME) } else { tr(k::render::PAUSE) });
                            crate::widgets::field_probe::note("render.pause", r.rect);
                            if r.clicked() {
                                act = Some(Act::Pause);
                            }
                            if paused {
                                ui.colored_label(egui::Color32::from_rgb(255, 200, 100), tr(k::render::PAUSED));
                            }
                            // a cancel during the final mux would throw a finished file away
                            let finishing = p.phase == kt_engine::export::ExportPhase::Finalize;
                            let r = ui.add_enabled(!finishing, egui::Button::new(tr(k::render::CANCEL)));
                            crate::widgets::field_probe::note("render.cancel", r.rect);
                            job.cancel_rect = Some(r.rect);
                            // `hovered()` is always false on a disabled widget: the pointer itself is asked
                            if finishing && r.contains_pointer() {
                                hover = Some(tr(k::render::CANCEL_FINALIZING).to_string());
                            }
                            if r.clicked() {
                                act = Some(Act::Cancel);
                            }
                        } else {
                            // the finished actions stand at the FAR RIGHT, Close the farthest: the
                            // place where Cancel stood stays empty (trick 3), now that the window
                            // keeps its size and the row no longer moves down at the finish
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let r = ui.button(tr(k::render::CLOSE));
                                crate::widgets::field_probe::note("render.close", r.rect);
                                if r.clicked() {
                                    act = Some(Act::Close);
                                }
                                if matches!(job.result, Some(Ok(_))) {
                                    let r = ui.button(tr(k::render::OPEN_FOLDER));
                                    crate::widgets::field_probe::note("render.open_folder", r.rect);
                                    if r.clicked() {
                                        act = Some(Act::OpenFolder);
                                    }
                                    let r = ui.button(tr(k::render::OPEN_FILE));
                                    crate::widgets::field_probe::note("render.open_file", r.rect);
                                    if r.clicked() {
                                        act = Some(Act::OpenFile);
                                    }
                                } else {
                                    let r = ui.button(tr(k::render::OPEN_LOG));
                                    crate::widgets::field_probe::note("render.open_log", r.rect);
                                    if r.clicked() {
                                        act = Some(Act::OpenLog);
                                    }
                                }
                            });
                        }
                    });
                });
            });
        // the window frame as a whole — the landing screenshots are cropped by it (site/screenshots.py)
        if let Some(r) = &shown.response {
            crate::widgets::field_probe::note("win.render_progress", r.rect);
        }
        if let Some(h) = hover {
            self.hover_hint = Some(h);
        }
        // a finding's row moves the playhead to its place, "Mark" puts its check's findings on the ruler
        if let Some(rows) = found {
            self.findings_act(&rows, found_act);
        }
        if let Some(n) = copied {
            self.note(crate::tf!(k::msg::CHAPTERS_COPIED, n));
        }
        let Some(job) = &mut self.render_job else { return };
        match act {
            Some(Act::Pause) => {
                let paused = job.job.is_paused();
                job.job.set_paused(!paused);
                job.push_log(if paused { LogLine::Resume } else { LogLine::Pause });
            }
            Some(Act::Cancel) => {
                job.job.cancel();
                job.push_log(LogLine::Cancel);
            }
            Some(Act::OpenFile) => {
                let p = std::path::PathBuf::from(&job.out_path);
                self.open_render_path(p);
            }
            Some(Act::OpenFolder) => {
                let p = std::path::PathBuf::from(&job.out_path);
                let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or(p);
                self.open_render_path(dir);
            }
            Some(Act::OpenLog) => {
                // the render's lines are the telemetry journal's (export-readback D3)
                self.open_render_path(crate::tele_journal::path());
            }
            Some(Act::Close) => {
                // the dialog lets the job go: the export's facts (telemetry-identify-activity)
                if let Some(job) = self.render_job.take() {
                    crate::telemetry::signal(crate::telemetry::Signal::ExportEnded(&job));
                }
            }
            None => {}
        }
    }

    /// Open a file or a folder of the render in the system (D7): the test records it; a spawn
    /// failure is an error notice naming the path (rule 16).
    fn open_render_path(&mut self, p: std::path::PathBuf) {
        if let Some(rec) = self.render_setup.test_open.as_mut() {
            rec.push(p);
            return;
        }
        self.disk_paths(
            move || crate::util::open_in_file_manager(&p).map_err(|_| p),
            |app, done| {
                if let Err(p) = done {
                    app.warn(crate::tf!(k::render::OPEN_FAILED, p.display()));
                }
            },
        );
    }
}

/// How a loudness value stands against its norm (F-EXP-010).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Verdict {
    Ok,
    /// Outside the norm, not a fault in every delivery (amber).
    Off,
    /// Wrong anywhere: a peak over the ceiling, a silent or far-off channel (the error colour).
    Bad,
}

/// One row of the render's loudness table: what, its value, its norm, how it stands.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct LoudRow {
    pub what: crate::i18n::Key,
    pub value: String,
    pub norm: String,
    pub verdict: Verdict,
}

/// The norms: the PROJECT's loudness (loudness-norms, the owner's B6) — integrated within 1 LU of its
/// target, within 3 amber, past that or louder than −9 red; the true peak at most its ceiling; EBU Tech
/// 3342's range; the channels within 3 LU of each other, 6 LU or a silent one red; what the program
/// stage did, amber when its limiter took over 1 LU.
pub(crate) fn loudness_rows(
    l: &kt_fx::audio::loudness::Loudness,
    t: &kt_model::LoudnessTarget,
    stage: Option<&kt_engine::export::ProgramReport>,
) -> Vec<LoudRow> {
    let mut rows = Vec::with_capacity(5);
    let norm = crate::tf!(k::render::LOUD_NORM_INTEGRATED, format!("{:.0}", t.target_lufs));
    let (value, verdict) = match l.lufs {
        Some(lufs) => {
            let off = (lufs - t.target_lufs).abs();
            let verdict = if lufs > -9.0 || off > 3.0 {
                Verdict::Bad
            } else if off > 1.0 {
                Verdict::Off
            } else {
                Verdict::Ok
            };
            (crate::tf!(k::render::LOUD_LUFS, format!("{lufs:.1}")), verdict)
        }
        None => (tr(k::render::LOUD_SILENT).to_string(), Verdict::Bad),
    };
    rows.push(LoudRow { what: k::render::LOUD_INTEGRATED, value, norm, verdict });
    let peak = l.dbtp;
    rows.push(LoudRow {
        what: k::render::LOUD_PEAK,
        value: if peak.is_finite() {
            crate::tf!(k::render::LOUD_DBTP, format!("{peak:.1}"))
        } else {
            tr(k::render::LOUD_SILENT).to_string()
        },
        norm: crate::tf!(k::render::LOUD_NORM_PEAK, format!("{:.0}", t.ceiling_dbtp)),
        verdict: if peak > t.ceiling_dbtp { Verdict::Bad } else { Verdict::Ok },
    });
    rows.push(LoudRow {
        what: k::render::LOUD_RANGE,
        value: crate::tf!(k::render::LOUD_LU, format!("{:.1}", l.lra)),
        norm: tr(k::render::LOUD_NORM_RANGE).to_string(),
        verdict: if l.lra > 20.0 { Verdict::Off } else { Verdict::Ok },
    });
    let [a, b] = [l.channels[0].lufs, l.channels[1].lufs];
    let side = |v: Option<f64>| v.map_or_else(|| tr(k::render::LOUD_SILENT).to_string(), |x| format!("{x:.1}"));
    let verdict = match (a, b) {
        (Some(a), Some(b)) if (a - b).abs() > 6.0 => Verdict::Bad,
        (Some(a), Some(b)) if (a - b).abs() > 3.0 => Verdict::Off,
        (Some(_), Some(_)) | (None, None) => Verdict::Ok,
        _ => Verdict::Bad,
    };
    rows.push(LoudRow {
        what: k::render::LOUD_CHANNELS,
        value: crate::tf!(k::render::LOUD_LR, side(a), side(b)),
        norm: tr(k::render::LOUD_NORM_CHANNELS).to_string(),
        verdict,
    });
    if let Some(g) = stage {
        rows.push(LoudRow {
            what: k::render::LOUD_STAGE,
            value: crate::tf!(
                k::render::LOUD_STAGE_DID,
                format!("{:+.1}", g.gain_db),
                format!("{:.1}", g.took_lu),
                format!("{:.1}", g.deepest_db)
            ),
            norm: tr(k::render::LOUD_NORM_STAGE).to_string(),
            verdict: if g.took_lu > 1.0 { Verdict::Off } else { Verdict::Ok },
        });
    }
    rows
}

/// The table in the result block: the value in the error colour when it is out (rule 16), the norm
/// beside it, how many are out, and that it was measured before the codec.
pub(crate) fn loudness_table(
    ui: &mut egui::Ui,
    l: &kt_fx::audio::loudness::Loudness,
    t: &kt_model::LoudnessTarget,
    stage: Option<&kt_engine::export::ProgramReport>,
) {
    let rows = loudness_rows(l, t, stage);
    let out = rows.iter().filter(|r| r.verdict != Verdict::Ok).count();
    let title = ui.label(egui::RichText::new(crate::tf!(k::render::LOUD_TITLE, out)).strong());
    crate::widgets::field_probe::note(if out == 0 { "render.loud.good" } else { "render.loud.out" }, title.rect);
    egui::Grid::new("render-loudness").num_columns(3).spacing([12.0, 2.0]).show(ui, |ui| {
        for r in &rows {
            ui.label(tr(r.what));
            let text = egui::RichText::new(&r.value);
            let shown = match r.verdict {
                Verdict::Ok => ui.label(text),
                Verdict::Off => ui.label(text.color(egui::Color32::from_rgb(255, 190, 120))),
                Verdict::Bad => ui.label(text.color(egui::Color32::from_rgb(255, 120, 120)).strong()),
            };
            if r.verdict == Verdict::Bad {
                crate::widgets::field_probe::note("render.loud.bad", shown.rect);
            }
            ui.weak(&r.norm);
            ui.end_row();
        }
    });
    ui.weak(tr(k::render::LOUD_NOTE));
}

/// What a finding of the sound says.
pub(crate) fn finding_text(s: &kt_fx::audio::findings::SoundSpan) -> String {
    use kt_fx::audio::findings::SoundFinding as F;
    match s.what {
        F::OverCeiling => crate::tf!(k::render::FOUND_OVER, format!("{:.1}", s.value)),
        F::Silent(0) => tr(k::render::FOUND_SILENT_L).to_string(),
        F::Silent(_) => tr(k::render::FOUND_SILENT_R).to_string(),
        F::Louder(0) => crate::tf!(k::render::FOUND_LOUDER_L, format!("{:.0}", s.value)),
        F::Louder(_) => crate::tf!(k::render::FOUND_LOUDER_R, format!("{:.0}", s.value)),
    }
}

/// What the Chapters line's button asked.
enum ChapAct {
    Copy,
    AddStart(Tick),
}

/// A break of YouTube's chapter rules in the person's language: the chapter and its time named (rule 16).
fn chapter_finding_text(f: &kt_model::chapters::Finding, long: bool) -> String {
    use kt_model::chapters::{Finding, YOUTUBE_RULES, stamp, untitled};
    match f {
        Finding::NoChapterAtStart { .. } => crate::tf!(k::render::CHAPTERS_NO_START, stamp(0, long)),
        Finding::TooFew(n) => crate::tf!(k::render::CHAPTERS_TOO_FEW, n, YOUTUBE_RULES.min_chapters),
        Finding::TooShort { title, at, secs } => {
            crate::tf!(k::render::CHAPTERS_TOO_SHORT, stamp(*at, long), title, secs, YOUTUBE_RULES.min_secs)
        }
        Finding::Untitled { n, at } => crate::tf!(k::render::CHAPTERS_UNTITLED, stamp(*at, long), untitled(*n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test t4136 (export-into-surface D11): the log says how the frames reached a device encoder: all on the
    /// card, or how many and why the rest — in the journal's English, and in the window's language with the
    /// same numbers and the export's own reason.
    #[test]
    fn t4136_the_log_says_which_way_the_frames_went() {
        let line = |by_surface, by_upload, why: &str| {
            LogLine::Engine(kt_engine::export::ExportLog::Surface { by_surface, by_upload, why: why.into() })
        };
        let all = line(60, 0, "");
        assert_eq!(all.english(), "handed to the encoder on the card: 60 of 60");
        let some = line(9, 51, "from frame 10: no surface");
        assert_eq!(some.english(), "handed to the encoder on the card: 9 of 60; by upload: 51 (from frame 10: no surface)");
        let shown = all.shown();
        assert!(shown.matches("60").count() == 2 && !shown.contains('{'), "{shown}");
        let shown = some.shown();
        assert!(["9", "60", "51", "from frame 10: no surface"].iter().all(|w| shown.contains(w)), "{shown}");
    }
}
