//! Save frame as image (save-frame D2–D8; F-EXP-011): the frame the preview shows, RENDERED by the export's own pass at
//! the shown target's size, as a PNG or JPEG file. Three entries — the preview's menu, File › Export, the key — one body,
//! `KtApp::save_frame`. No window: the system's save dialog, the render's overwrite question, the status line.

use crate::app::KtApp;
use eframe::egui;
use crate::i18n::{k, tr};
use kt_model::{MarkerKind, Project};
use kt_time::Tick;

/// The sizes a frame is saved at (D3). The composite is RENDERED at that size, never resampled from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FrameSize {
    #[default]
    Full,
    Half,
    /// 1280×720, offered only for a 16:9 target larger than it: a thumbnail's common size.
    Hd,
}

impl FrameSize {
    pub const ALL: [FrameSize; 3] = [FrameSize::Full, FrameSize::Half, FrameSize::Hd];

    /// The size for a target of `raster`; `None` where this size is not offered.
    pub fn dims(self, (w, h): (u32, u32)) -> Option<(u32, u32)> {
        match self {
            FrameSize::Full => Some((w, h)),
            FrameSize::Half => Some(((w / 2).max(2), (h / 2).max(2))),
            FrameSize::Hd => (w as u64 * 9 == h as u64 * 16 && w > 1280).then_some((1280, 720)),
        }
    }

    /// Its line in a menu: the size it gives, so the person sees the pixels before the press.
    pub fn label(self, raster: (u32, u32)) -> Option<String> {
        let (w, h) = self.dims(raster)?;
        Some(match self {
            FrameSize::Full => crate::tf!(k::frame::FULL, w, h),
            FrameSize::Half => crate::tf!(k::frame::HALF, w, h),
            FrameSize::Hd => format!("{w}\u{00D7}{h}"),
        })
    }

    /// Its name in the workspace file.
    fn code(self) -> &'static str {
        match self {
            FrameSize::Full => "full",
            FrameSize::Half => "half",
            FrameSize::Hd => "hd",
        }
    }

    fn from_code(code: &str) -> Option<FrameSize> {
        FrameSize::ALL.into_iter().find(|s| s.code() == code)
    }

    fn probe(self) -> &'static str {
        match self {
            FrameSize::Full => "frame.full",
            FrameSize::Half => "frame.half",
            FrameSize::Hd => "frame.hd",
        }
    }
}

/// The frame's default file name (D6), beside the render's: `kt-<project>[-<marker>]-<HH>h<MM>m<SS>s<FF>f.<ext>`. The
/// marker is the named point marker at that frame, else the innermost named range marker containing it. (The version and
/// the frame format parts come with `edit-versions` and `frame-format-variants`.)
pub fn frame_file_name(project_stem: Option<&str>, marker: Option<&str>, at: Tick, fps: u32, ext: &str) -> String {
    let mut name = String::from("kt-");
    let proj = project_stem.map(crate::render_dialog::sanitize_name_part).filter(|s| !s.is_empty());
    name.push_str(&proj.unwrap_or_else(|| "untitled".into()));
    if let Some(m) = marker.map(crate::render_dialog::sanitize_name_part).filter(|s| !s.is_empty()) {
        name.push('-');
        name.push_str(&m);
    }
    let fps = fps.max(1) as i64;
    let frames = at.0.max(0) * fps / 90_000;
    let (secs, ff) = (frames / fps, frames % fps);
    format!("{name}-{:02}h{:02}m{:02}s{:02}f.{ext}", secs / 3600, secs / 60 % 60, secs % 60, ff)
}

/// The marker a frame at `at` is named by (D6): a named point marker on that frame, else the shortest named range marker
/// containing it. The program's own marks (a check's finding, a transcript's pause) name nothing.
pub fn marker_at(project: &Project, at: Tick, fps: u32) -> Option<String> {
    let step = 90_000 / fps.max(1) as i64;
    let mine = |m: &&kt_model::Marker| !m.name.is_empty() && !matches!(m.kind, MarkerKind::Check { .. } | MarkerKind::Speech { .. });
    let point = project.markers.iter().filter(mine).find(|m| !m.is_range() && m.t.0.div_euclid(step) == at.0.div_euclid(step));
    let range = || {
        project.markers.iter().filter(mine).filter(|m| m.is_range() && m.t <= at && at < m.end()).min_by_key(|m| m.duration)
    };
    point.or_else(range).map(|m| m.name.clone())
}

/// What a press took (D2): the shown project and frame, kept across the save dialog and the overwrite question, so
/// another name or Replace saves the frame that was pressed, not the one the playhead has moved to since.
#[derive(Clone)]
pub struct PressedFrame {
    pub project: Project,
    pub at: Tick,
    pub size: (u32, u32),
    pub name: String,
}

/// What a frame's job hands back: the file, its size and bytes, and the sources drawn as placeholders.
pub type Saved = Result<(std::path::PathBuf, u32, u32, usize, Vec<String>), String>;

/// The tool's state. Its last size and folder are the workspace's (rule 23: the next press's, the next session's too).
#[derive(Default)]
pub struct FrameSave {
    pub pressed: Option<PressedFrame>,
    /// The file there before Replace: its size and date, read once (the question is drawn every frame).
    pub replaces: Option<(u64, String)>,
    pub job: Option<crate::bg::BgJob<(), Saved>>,
    /// The tests' answer of the save dialog (`KT_FILE_PICK` is the process's).
    pub test_pick: Option<std::path::PathBuf>,
}

impl KtApp {
    /// The submenu of sizes, one body for the preview's menu and File › Export (D5): `Some(size)` when one was chosen.
    pub(crate) fn frame_sizes_menu(ui: &mut egui::Ui, raster: (u32, u32)) -> Option<FrameSize> {
        let mut picked = None;
        for size in FrameSize::ALL {
            let Some(label) = size.label(raster) else { continue };
            let r = ui.button(label);
            crate::widgets::field_probe::note(size.probe(), r.rect);
            if r.clicked() {
                picked = Some(size);
                ui.close();
            }
        }
        picked
    }

    /// The raster of what the preview shows: the composition entered, else the project.
    pub(crate) fn shown_raster(&self) -> (u32, u32) {
        let s = &self.model.doc().settings;
        let doc = self.model.doc();
        match self.model.editing().and_then(|id| doc.sequence(id)).and_then(|s| s.raster) {
            Some(r) => r,
            None => (s.width, s.height),
        }
    }

    /// The size the key saves at: the last one picked, kept in the workspace.
    pub fn last_frame_size(&self) -> FrameSize {
        self.workspace.frame_size.as_deref().and_then(FrameSize::from_code).unwrap_or_default()
    }

    /// Save frame as image (D2–D7): the frame the preview shows, at `size`, into a file the person names.
    pub fn save_frame(&mut self, size: FrameSize) {
        if self.frame_save.job.as_ref().is_some_and(|j| j.is_running()) {
            self.note(tr(k::frame::BUSY));
            return;
        }
        let project = self.player_project();
        let Some(dims) = size.dims(self.shown_raster()) else { return };
        // the frame shown, also while playing (rule 2): the display's position, on the frame grid
        let grid = kt_time::FpsGrid::new(project.settings.fps);
        let at = grid.align_floor(self.player.video_playhead());
        let stem = self.project_path.as_deref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string());
        let name = frame_file_name(stem.as_deref(), marker_at(&project, at, project.settings.fps).as_deref(), at, project.settings.fps, "png");
        self.workspace.frame_size = Some(size.code().to_string());
        self.frame_save.pressed = Some(PressedFrame { project, at, size: dims, name });
        self.pick_frame_file();
    }

    /// The save step of the pressed frame (again after "Choose another name").
    pub(crate) fn pick_frame_file(&mut self) {
        let Some(pressed) = self.frame_save.pressed.clone() else { return };
        let picked = match self.frame_save.test_pick.clone() {
            Some(p) => Some(p),
            None => {
                let hint = self.workspace.frame_dir.as_ref().map(|d| std::path::Path::new(d).join(&pressed.name));
                crate::app::pick_save(tr(k::frame::DIALOG), tr(k::frame::FILTER), &["png", "jpg", "jpeg"], hint.as_deref(), &pressed.name)
            }
        };
        let Some(mut path) = picked else { return };
        if kt_engine::still::StillKind::of_path(&path).is_none() {
            path.set_extension("png");
        }
        if let Some(dir) = path.parent() {
            self.workspace.frame_dir = Some(dir.to_string_lossy().into_owned());
        }
        // an existing file is asked about first, as the render's (D7): nothing is written before Replace
        let p = path.clone();
        self.disk_project(
            move || std::fs::metadata(&p).ok().map(|m| (m.len(), m.modified().ok())),
            move |app, there| match there {
                Some((len, at)) => {
                    let date = at.map(|t| crate::journal::stamp_of(t)[..16].to_string()).unwrap_or_default();
                    app.frame_save.replaces = Some((len, date));
                    app.ask = Some(crate::app::Ask::OverwriteFrame { path });
                }
                None => app.write_frame(path),
            },
        );
    }

    /// Render, encode and write the pressed frame into `path` (D8): a job of its own thread — it runs beside a play
    /// (rule 2), opens its own sources and closes them, and writes the file whole or not at all.
    pub(crate) fn write_frame(&mut self, path: std::path::PathBuf) {
        let Some(pressed) = self.frame_save.pressed.clone() else { return };
        let Some(kind) = kt_engine::still::StillKind::of_path(&path) else { return };
        let base = self.project_path.as_deref().and_then(|p| p.parent()).map(|b| b.to_path_buf());
        let project = crate::render_dialog::resolved(pressed.project, base.as_deref());
        let db_path = self.cache_folder();
        self.note(tr(k::frame::SAVING));
        crate::tele_journal::project_act("frame saved", Some(&path));
        self.frame_save.job = Some(crate::bg::BgJob::spawn("export-frame", move |ctl, _send| -> Saved {
            let mut db = db_path.as_ref().and_then(|p| kt_media::index::MediaStore::open(p).ok());
            let (sources, missing) = crate::render_dialog::open_all(&project, None, db.as_mut(), crate::util::Purpose::Export);
            let (w, h) = pressed.size;
            let mut engines = crate::app::export_video_gpu(w, h)?;
            let backends = kt_engine::ExportBackends { video_gpu: Some(engines.remove(0)), ..Default::default() };
            let target = kt_media::Quality { width: w, height: h };
            let still = kt_engine::still::render_still(&project, sources, target, pressed.at, &backends, ctl.cancel_flag())
                .map_err(|e| e.to_string())?;
            let bytes = kt_engine::still::encode_still(&still, kind).map_err(|e| e.to_string())?;
            kt_engine::still::write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((path, still.w, still.h, bytes.len(), missing))
        }));
    }

    /// The job's answer, said once (D8): the file, its size and bytes; a failure in the error style (rule 16).
    pub(crate) fn take_saved_frame(&mut self) {
        let Some(job) = self.frame_save.job.as_mut() else { return };
        job.poll();
        let Some(done) = job.done.take() else { return };
        self.frame_save.job = None;
        match done {
            Ok((path, w, h, bytes, missing)) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.note(crate::tf!(k::frame::SAVED, name, w, h, crate::render_dialog::size_text(bytes as u64)));
                if !missing.is_empty() {
                    self.warn(crate::tf!(k::frame::PLACEHOLDERS, missing.join(", ")));
                }
            }
            Err(why) => self.refuse(crate::tf!(k::frame::FAILED, why)),
        }
    }
}
