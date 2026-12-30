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

/// What the sizes' submenu picks: a file at a size, or a still card in the bin (D13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramePick {
    Size(FrameSize),
    Bin,
}

/// A still card's state (D13), laid out once per revision and build: its moment changed since it was rendered, or it
/// stands inside its own moment and cannot follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StillState {
    pub changed: bool,
    pub own: bool,
    /// The update for this moment's key failed (C2): the card says so, and the rest does not try it again.
    pub failed: bool,
}

/// How long the person is left alone before an automatic still renders again (D13: at rest, never during play).
pub const AUTO_REST: std::time::Duration = std::time::Duration::from_millis(1500);

/// A still's update job: the media, whether it runs by itself (a touch cancels it), the key it renders.
pub struct StillUpdate {
    pub media: kt_model::MediaId,
    pub auto: bool,
    pub key: u64,
    /// The media's new path as the document writes it (the old one with the key in its name).
    pub doc_path: String,
    pub job: crate::bg::BgJob<(), Saved>,
}

/// A still's file for the moment's `key`: the same folder and name, the key after `@` (an earlier key's replaced).
pub fn keyed_path(path: &str, key: u64) -> String {
    let p = std::path::Path::new(path);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("frame");
    let stem = stem.split_once('@').map_or(stem, |(s, _)| s);
    let name = format!("{stem}@{key:016x}.{ext}");
    match p.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(d) => d.join(name).to_string_lossy().into_owned(),
        None => name,
    }
}

/// Is this file name one an update wrote, `<stem>@<16 hex>.<ext>` (`keyed_path`)? A file a person put in the folder
/// under another name is never one.
pub fn is_keyed_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    let Some((head, key)) = stem.rsplit_once('@') else { return false };
    !head.is_empty()
        && key.len() == 16
        && key.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && matches!(ext, "png" | "jpg" | "jpeg")
}

/// Remove the given keyed pictures (spec-features' A6 on save-frame): every update writes a new `<stem>@<key>.png` and
/// leaves the one before for its undo, and nothing took them away, megabytes per 1080p PNG over a session. Only a keyed
/// name is ever removed, whatever the list holds.
pub fn remove_stills(files: Vec<std::path::PathBuf>) {
    for f in files {
        if f.file_name().is_some_and(|n| is_keyed_name(&n.to_string_lossy())) {
            let _ = std::fs::remove_file(f);
        }
    }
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
    /// The origin a frame saved into the bin will carry when its job lands (D13).
    pub into_bin: Option<kt_model::StillOrigin>,
    /// The still cards' states and the stamp they were laid out for (revision, build, context).
    pub states: std::collections::HashMap<kt_model::MediaId, StillState>,
    pub states_stamp: Option<(u64, u64, Option<kt_model::MediaId>)>,
    /// A still's update running (by hand or automatic).
    pub update: Option<StillUpdate>,
    /// The last input the program saw: an automatic still waits `AUTO_REST` after it.
    pub touched: Option<std::time::Instant>,
    /// The moment a running save renders: said over the preview while it runs (checklist 35).
    pub running_at: Option<Tick>,
    /// A still's update that failed, by media: the key it was for and why (C2: no retry at rest for that key).
    pub failed: std::collections::HashMap<kt_model::MediaId, (u64, String)>,
    /// The keyed pictures THIS program's updates wrote this session, once their update landed (A6): the only files a
    /// collection may remove. A running update's file is not here yet (a save during it keeps it, spec-features' B1),
    /// and another project's or an earlier session's file never is (frames folders are shared after Save as, B2).
    pub written: std::collections::HashSet<std::path::PathBuf>,
    /// A picture hold waiting for its frame (frame-hold-kinds D2): applied when the picture lands.
    pub hold: Option<crate::frame_hold::PendingHold>,
    /// Copy frame (D4): the card that lands goes onto the clipboard as a 2 s event.
    pub copy: bool,
}

impl KtApp {
    /// The submenu of sizes, one body for the preview's menu and File › Export (D5): a size to save a file at, or the
    /// bin (D13: a still card that remembers its moment).
    /// The key that saves again (`key`, empty where the style binds none) stands on the row of the size it saves at,
    /// the last one picked (`last`).
    pub(crate) fn frame_sizes_menu(ui: &mut egui::Ui, raster: (u32, u32), last: FrameSize, key: &str) -> Option<FramePick> {
        let mut picked = None;
        // the key's row: the last size where it is offered here, else the full size it falls back to
        let keyed = if last.dims(raster).is_some() { last } else { FrameSize::Full };
        for size in FrameSize::ALL {
            let Some(label) = size.label(raster) else { continue };
            let r = crate::widgets::menu_button(ui, &label, if size == keyed { key } else { "" });
            crate::widgets::field_probe::note(size.probe(), r.rect);
            if r.clicked() {
                picked = Some(FramePick::Size(size));
                ui.close();
            }
        }
        ui.separator();
        let r = ui.button(tr(k::frame::INTO_BIN));
        crate::widgets::field_probe::note("frame.bin", r.rect);
        if r.clicked() {
            picked = Some(FramePick::Bin);
            ui.close();
        }
        picked
    }

    /// What the sizes' submenu picked.
    pub(crate) fn frame_pick(&mut self, pick: FramePick) {
        match pick {
            FramePick::Size(size) => self.save_frame(size),
            FramePick::Bin => self.save_frame_into_bin(),
        }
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

    /// The submenu's hint: what it saves, and the key that saves again at the last size where the style binds one.
    pub(crate) fn frame_hint(&self, key: &str) -> String {
        if key.is_empty() {
            tr(k::frame::HINT).to_string()
        } else {
            format!("{}; {}", tr(k::frame::HINT), crate::tf!(k::frame::HINT_KEY, key))
        }
    }

    /// The size the key saves at: the last one picked, kept in the workspace.
    pub fn last_frame_size(&self) -> FrameSize {
        self.workspace.frame_size.as_deref().and_then(FrameSize::from_code).unwrap_or_default()
    }

    /// Save frame as image (D2–D7): the frame the preview shows, at `size`, into a file the person names.
    pub fn save_frame(&mut self, size: FrameSize) {
        if self.frame_save.job.as_ref().is_some_and(|j| j.is_running()) {
            self.refuse(tr(k::frame::BUSY));
            return;
        }
        let project = self.player_project();
        let raster = self.shown_raster();
        // the key's last size may not be offered for this frame (1280×720 in a vertical or square one): the full size,
        // said (checklist 34)
        let dims = match size.dims(raster) {
            Some(d) => d,
            None => {
                self.warn(crate::tf!(k::frame::HD_FALLBACK, raster.0, raster.1));
                raster
            }
        };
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
        self.frame_save.running_at = Some(pressed.at);
        self.frame_save.job = Some(spawn_frame_job(project, db_path, pressed.at, pressed.size, path, kind, false, false, self.player.wand_follow()));
    }

    /// Save frame as image ▸ Into the bin (D13): the frame shown, at full size, into `<project> frames/` beside the
    /// project file, and a still card that remembers the moment, its target and its key, sync Off (the classic still).
    pub fn save_frame_into_bin(&mut self) {
        if self.frame_save.job.as_ref().is_some_and(|j| j.is_running()) {
            self.refuse(tr(k::frame::BUSY));
            return;
        }
        let Some(file) = self.project_path.clone() else {
            self.refuse(tr(k::frame::BIN_NEEDS_FILE));
            return;
        };
        let project = self.player_project();
        let size = self.shown_raster();
        let grid = kt_time::FpsGrid::new(project.settings.fps);
        let at = grid.align_floor(self.player.video_playhead());
        let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let dir = file.parent().map(|d| d.join(format!("{stem} frames"))).unwrap_or_default();
        let name = frame_file_name(Some(&stem), marker_at(&project, at, project.settings.fps).as_deref(), at, project.settings.fps, "png");
        let key = self.player.moment_key_at(at, kt_media::Quality::new(size.0, size.1));
        let base = file.parent().map(|b| b.to_path_buf());
        let project = crate::render_dialog::resolved(project, base.as_deref());
        self.frame_save.into_bin =
            Some(kt_model::StillOrigin { at, reel: self.model.editing(), size, key, sync: kt_model::StillSync::Off });
        self.note(tr(k::frame::SAVING));
        self.frame_save.running_at = Some(at);
        // the folder and a free name are the job's to find: the disk is not asked on this thread
        self.frame_save.job = Some(spawn_frame_job(project, self.cache_folder(), at, size, dir.join(name), kt_engine::still::StillKind::Png, true, false, self.player.wand_follow()));
    }

    /// A still card's sync (D13): Off, By hand, Automatic — one undo step.
    pub(crate) fn set_still_sync(&mut self, media: kt_model::MediaId, sync: kt_model::StillSync) {
        let Some(origin) = self.model.doc().file(media).and_then(|m| m.still_of) else { return };
        self.apply(kt_model::Command::SetStillOrigin { id: media, origin: Some(kt_model::StillOrigin { sync, ..origin }) });
    }

    /// Update the frame (D13): the still's moment rendered again into its file; the card's key follows in one undo step
    /// when it lands. `auto` — started at rest by itself, a touch cancels it.
    pub(crate) fn update_still(&mut self, media: kt_model::MediaId, auto: bool) {
        if self.frame_save.update.is_some() {
            return;
        }
        let Some(m) = self.model.doc().file(media).cloned() else { return };
        let Some(origin) = m.still_of else { return };
        if origin.reel != self.model.editing() {
            self.refuse(tr(k::frame::OTHER_CONTEXT));
            return;
        }
        let base = self.project_path.as_deref().and_then(|p| p.parent()).map(|b| b.to_path_buf());
        let key = self.player.moment_key_at(origin.at, kt_media::Quality::new(origin.size.0, origin.size.1));
        // a NEW file named by its key (spec-features' C1): the old picture stays where the undo finds it
        let doc_path = keyed_path(&m.path, key);
        let path = std::path::PathBuf::from(crate::util::resolve_media_path(base.as_deref(), &doc_path));
        let project = crate::render_dialog::resolved(self.player_project(), base.as_deref());
        let Some(kind) = kt_engine::still::StillKind::of_path(&path) else { return };
        let job = spawn_frame_job(project, self.cache_folder(), origin.at, origin.size, path, kind, false, false, self.player.wand_follow());
        self.frame_save.running_at = Some(origin.at);
        self.frame_save.update = Some(StillUpdate { media, auto, key, doc_path, job });
    }

    /// The still cards' states (D13), laid out once per revision, build and context: no frame is composed to know a
    /// moment changed, its key is asked of the build the player plays.
    pub(crate) fn still_states(&mut self) {
        let stamp = (self.model_rev, self.player.built_seq(), self.model.editing());
        if self.frame_save.states_stamp == Some(stamp) {
            return;
        }
        self.frame_save.states_stamp = Some(stamp);
        let doc = self.model.doc_arc();
        let editing = self.model.editing();
        self.frame_save.states.clear();
        for m in doc.media.iter() {
            let Some(o) = m.still_of else { continue };
            let own = kt_engine::still::still_in_own_moment(&doc, m.id, &o);
            let now = (o.sync != kt_model::StillSync::Off && !own && o.reel == editing)
                .then(|| self.player.moment_key_at(o.at, kt_media::Quality::new(o.size.0, o.size.1)));
            let changed = now.is_some_and(|k| k != o.key);
            let failed = now.is_some_and(|k| self.frame_save.failed.get(&m.id).is_some_and(|(f, _)| *f == k));
            self.frame_save.states.insert(m.id, StillState { changed, own, failed });
        }
    }

    /// Once a frame (from `draw_late_windows`): the jobs' answers, the cards' states, and an automatic still's update at
    /// rest (D13: after the person stops, never during a play or a render; a touch cancels it).
    pub(crate) fn still_frame(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| !i.events.is_empty() || i.pointer.any_down()) {
            self.frame_save.touched = Some(std::time::Instant::now());
            if self.frame_save.update.as_ref().is_some_and(|u| u.auto) {
                // a touch cancels the automatic render: it runs again at the next rest
                self.frame_save.update = None;
            }
        }
        self.take_still_update();
        self.still_states();
        if self.frame_save.states.is_empty() {
            return;
        }
        let busy = self.player.transport.is_playing()
            || self.render_job.is_some()
            || self.frame_save.update.is_some()
            || self.frame_save.job.as_ref().is_some_and(|j| j.is_running());
        // the first frame (a project just opened) is no rest yet (spec-features' A3)
        let Some(touched) = self.frame_save.touched else {
            self.frame_save.touched = Some(std::time::Instant::now());
            return;
        };
        let rested = touched.elapsed() >= AUTO_REST;
        if busy || !rested {
            return;
        }
        let doc = self.model.doc_arc();
        let auto = doc.media.iter().find(|m| {
            m.still_of.is_some_and(|o| o.sync == kt_model::StillSync::Auto)
                && self.frame_save.states.get(&m.id).is_some_and(|s| s.changed && !s.failed)
        });
        if let Some(m) = auto {
            self.update_still(m.id, true);
        }
    }

    /// When an automatic still waits for the rest to begin (`rest_wake`).
    pub(crate) fn still_wake(&self) -> Option<std::time::Duration> {
        let waiting = self.frame_save.states.iter().any(|(id, s)| {
            s.changed
                && !s.failed
                && self.model.doc().file(*id).is_some_and(|m| m.still_of.is_some_and(|o| o.sync == kt_model::StillSync::Auto))
        });
        (waiting && self.frame_save.update.is_none())
            .then(|| AUTO_REST.saturating_sub(self.frame_save.touched.map_or(AUTO_REST, |t| t.elapsed())) + std::time::Duration::from_millis(5))
    }

    /// An update's answer: the card's key follows (one undo step), the picture is opened anew where it is used.
    fn take_still_update(&mut self) {
        let Some(u) = self.frame_save.update.as_mut() else { return };
        u.job.poll();
        let Some(done) = u.job.done.take() else { return };
        let (media, key, auto, doc_path) = (u.media, u.key, u.auto, u.doc_path.clone());
        self.frame_save.update = None;
        // the cards' states are laid out again: a failure changes them with no new revision
        self.frame_save.states_stamp = None;
        match done {
            Ok(_) => {
                self.frame_save.failed.remove(&media);
                let base = self.project_path.as_deref().and_then(|p| p.parent()).map(|b| b.to_path_buf());
                self.frame_save.written.insert(crate::util::resolve_media_path(base.as_deref(), &doc_path).into());
                if auto {
                    // by itself: outside the person's undo (C1), the path and the key together
                    if self.model.note_still_rendered(media, doc_path, key) {
                        self.model_rev += 1;
                        self.push_project_to_player();
                        self.sync_media_sources();
                        self.dirty_content = true;
                    }
                } else if let Some(origin) = self.model.doc().file(media).and_then(|m| m.still_of) {
                    // by hand: ONE undo step, the path and the key together — an undo names the old file again
                    self.apply_batch(vec![
                        kt_model::Command::SetMediaPath { id: media, path: doc_path },
                        kt_model::Command::SetStillOrigin { id: media, origin: Some(kt_model::StillOrigin { key, ..origin }) },
                    ]);
                }
                self.note(tr(k::frame::UPDATED));
            }
            // a failed update is remembered for its key (C2): not tried again at rest until the moment changes or the
            // person asks; the card says it
            Err(why) => {
                self.frame_save.failed.insert(media, (key, why.clone()));
                self.refuse(crate::tf!(k::frame::FAILED, why));
            }
        }
    }

    /// A running save over the preview (checklist 35): "saving the frame 00:00:03:00…" and its cancel, at the picture's
    /// bottom left — not in the status line, where a hover hint covers a notice. Answers the chip's rect when it drew,
    /// so the wand's corner line (drawn beside it) stands ABOVE it while the save runs.
    pub(crate) fn draw_frame_saving(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, shown: egui::Rect) -> Option<egui::Rect> {
        let running = self.frame_save.job.as_ref().is_some_and(|j| j.is_running()) || self.frame_save.update.is_some();
        let at = self.frame_save.running_at.filter(|_| running)?;
        let fps = self.model.doc().settings.fps;
        let text = crate::tf!(k::frame::SAVING_AT, crate::util::format_timecode(at, fps));
        let font = egui::FontId::proportional(13.0);
        let g = painter.layout_no_wrap(text, font.clone(), egui::Color32::from_gray(240));
        let x = painter.layout_no_wrap(crate::icons::CLEAR.to_string(), font, egui::Color32::from_gray(240));
        let at_pt = shown.left_bottom() + egui::vec2(10.0, -14.0 - g.size().y);
        let text_rect = egui::Rect::from_min_size(at_pt, g.size());
        let cancel = egui::Rect::from_min_size(text_rect.right_top() + egui::vec2(10.0, 0.0), x.size()).expand(3.0);
        let back = text_rect.union(cancel).expand(5.0);
        painter.rect_filled(back, 3.0, egui::Color32::from_black_alpha(190));
        painter.galley(at_pt, g, egui::Color32::from_gray(240));
        let r = ui.interact(cancel, egui::Id::new("frame-saving-cancel"), egui::Sense::click());
        if r.hovered() {
            painter.rect_filled(cancel, 2.0, egui::Color32::from_white_alpha(40));
        }
        painter.galley(cancel.center() - x.size() / 2.0, x, egui::Color32::from_gray(240));
        crate::widgets::field_probe::note("frame.saving", back);
        crate::widgets::field_probe::note("frame.cancel", cancel);
        let r = self.hint(r, tr(k::frame::CANCEL));
        if r.clicked() {
            self.cancel_frame_save();
        }
        Some(back)
    }

    /// The wand's state line over the picture's lower left corner (wand-follow D10's place 1, tasks 4.4/4.6; beside
    /// the frame save's chip, its place and style): ONE snapshot of the published map per repaint — every looked-at
    /// wand whose state stands ON THE FRAME ON SCREEN — each its word in the error colour, elided to the picture's
    /// width, whole on hover; a click goes where the state has a place to go. A refusal (not followed) names its
    /// cause's whole sentence and has no place to go — the bell's button has; a loss and a stop stand inside their
    /// run, the click seeks its start; past the re-find (no run) no line stands. Lines stack, three at most, the
    /// third ending with "+N" of the rest; with a running frame save BOTH stand, the wand's above the save's chip.
    /// Drawn where the chip is drawn (`draw_preview`), so it stands in the detached preview as the chip does.
    /// Nothing here asks a wake or a frame: the line is drawn at a repaint that came for another reason (its rest is
    /// t4824's). Probe `preview.wand_state` — each line's own rect; the instrument panel of found-defects 1486's run
    /// (`wd.*`, `wand.corner.diag`) reads the edited wand beside it.
    pub(crate) fn draw_wand_corner(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        shown: egui::Rect,
        save_chip: Option<egui::Rect>,
    ) {
        // a display consumer reads the DISPLAY playhead (the shown frame), not the raw one
        let playhead = self.player.video_playhead();
        let follow = self.player.wand_follow();
        // the instrument panel the coverage guard's row names, read for the wand being edited
        if let Some(edit) = self.mask_ctl.as_ref()
            && let Some(mask) = edit.mask
            && let Some(at) = crate::masks::wand_at(edit.owner, mask)
        {
            let st = follow.mask_state(at);
            let val = |v: bool| if v { 1.0 } else { 0.0 };
            crate::widgets::field_probe::note("wd.st", egui::Rect::from_pos(egui::pos2(val(st.is_some()), 1.0)));
            if let Some(s) = &st {
                crate::widgets::field_probe::note("wd.laid", egui::Rect::from_pos(egui::pos2(val(s.laid), 1.0)));
                crate::widgets::field_probe::note("wd.lost", egui::Rect::from_pos(egui::pos2(val(s.lost_at.is_some()), 1.0)));
                crate::widgets::field_probe::note("wd.stop", egui::Rect::from_pos(egui::pos2(val(s.stopped_at.is_some()), 1.0)));
            }
            let runs_n = follow.lost_runs(at).len() as f32;
            crate::widgets::field_probe::note("wd.runs", egui::Rect::from_pos(egui::pos2(runs_n, 1.0)));
            if let Some(memo) = self.wand_path_memo.as_ref() {
                let mut frames = 0.0f32;
                let mut lost = 0.0f32;
                for (_, ps) in memo.paths.iter() {
                    for p in ps {
                        for (_tick, smp) in &p.frames {
                            frames += 1.0;
                            if smp.lost {
                                lost += 1.0;
                            }
                        }
                    }
                }
                crate::widgets::field_probe::note("wd.pframes", egui::Rect::from_pos(egui::pos2(frames, 1.0)));
                crate::widgets::field_probe::note("wd.plost", egui::Rect::from_pos(egui::pos2(lost, 1.0)));
            }
        }
        // the frame on screen's states, ONE snapshot of the map (D10's walk): a refusal stands on every frame its
        // event holds (nothing of the frame is wrong — the cause stands while it stands); a loss and a stop stand
        // inside their run. "Holds" is the event taking part in the SHOWN frame — its cell [key, key+step), the
        // key aligned to the grid: a seek quantizes to the audio grid and can land a couple of ticks before an
        // event whose first frame straddles the cell, and the refusal must not blink there. The walk is "on the
        // tracks that are shown" (D10): `event_shown` is the composite's own rule read from the model facts, so a
        // wand on a hidden track, at a zero level or wholly under a full piece puts no line over a foreign frame
        let doc = self.model.doc();
        let fps = doc.settings.fps;
        let grid = self.player.video_grid();
        let step = grid.frame_step().max(1);
        let key = crate::app::preview_key_tick(grid, playhead);
        let cell = (key, key + step);
        let solo_on = doc.tracks.iter().any(|t| t.kind == kt_model::LaneKind::Video && t.solo);
        let mut lines: Vec<(String, Option<kt_time::Tick>, kt_engine::wand_follow::MaskAt)> = Vec::new();
        for (at, st) in follow.states() {
            if let Some(why) = st.unfollowed {
                let holds = doc.clips.iter().any(|c| {
                    c.id == at.0
                        && c.start.0 < key + step
                        && key < (c.start + c.duration).0
                        && lane_shown(&doc.tracks, solo_on, c.lane)
                        && !covered_over(&doc.clips, &doc.tracks, &doc.transitions, solo_on, c.lane, cell)
                });
                if !holds {
                    continue;
                }
                let sentence = match why {
                    kt_engine::wand_follow::Unfollowed::Composition => tr(k::masks::FOLLOW_OFF_COMPOSITION),
                    kt_engine::wand_follow::Unfollowed::Executor => tr(k::masks::FOLLOW_OFF_EXECUTOR),
                };
                lines.push((sentence.to_string(), None, at));
            } else if let Some(run) = follow.state_at_frame(at, playhead) {
                if !event_shown(doc, solo_on, at.0, cell, kt_model::MAX_NEST_DEPTH) {
                    continue;
                }
                let word = if run.stopped { k::preview::WAND_STOPPED } else { k::preview::WAND_LOST };
                let text = crate::tf!(word, crate::util::format_timecode(run.start, fps));
                lines.push((text, Some(run.start), at));
            }
        }
        lines.sort_by_key(|l| ((l.2).0 .0, (l.2).1, (l.2).2));
        let count = lines.len();
        crate::widgets::field_probe::note("wand.corner.diag", egui::Rect::from_pos(egui::pos2(count as f32, 1.0)));
        if count > 3 {
            lines.truncate(3);
            if let Some(last) = lines.last_mut() {
                last.0.push_str(&format!(" +{}", count - 3));
            }
        }
        let font = egui::FontId::proportional(13.0);
        let wide = (shown.width() - 20.0).max(40.0);
        // the stacking goes up from the chip's place: the lowest line where the single one stood, above the save's
        // chip while it runs (both stand, the wand's above)
        let mut bottom = match save_chip {
            Some(chip) => chip.top() - 6.0,
            None => shown.bottom() - 14.0,
        };
        for (text, click_to, at) in &lines {
            let g = crate::widgets::elide_galley(painter, text.clone(), font.clone(), crate::app::HINT_ERROR, wide);
            bottom -= g.size().y;
            let at_pt = egui::pos2(shown.left() + 10.0, bottom);
            let back = egui::Rect::from_min_size(at_pt, g.size()).expand(5.0);
            painter.rect_filled(back, 3.0, egui::Color32::from_black_alpha(190));
            painter.galley(at_pt, g.clone(), crate::app::HINT_ERROR);
            crate::widgets::field_probe::note("preview.wand_state", back);
            let r = ui.interact(
                back,
                egui::Id::new(("wand-corner", (at.0).0, at.1, at.2)),
                egui::Sense::click(),
            );
            let r = crate::app::hint_when(&mut self.hover_hint, r, || text.clone());
            if let Some(t) = click_to
                && r.clicked()
            {
                self.player.seek(*t);
            }
            bottom -= 4.0;
        }
    }

    /// Stop a running save: nothing is written (the file is written whole or not at all), nothing is added.
    pub(crate) fn cancel_frame_save(&mut self) {
        if let Some(j) = self.frame_save.job.take() {
            j.cancel();
        }
        if let Some(u) = self.frame_save.update.take() {
            u.job.cancel();
        }
        self.frame_save.into_bin = None;
        self.frame_save.hold = None;
        self.frame_save.copy = false;
        self.frame_save.running_at = None;
        self.note(tr(k::frame::CANCELLED));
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
                // a picture hold (frame-hold-kinds D2): the picture and the hold, one undo step
                if let Some(hold) = self.frame_save.hold.take() {
                    self.land_picture_hold(hold, path);
                    return;
                }
                // into the bin: the card and its origin, one undo step (D13)
                if let Some(origin) = self.frame_save.into_bin.take() {
                    let id = kt_model::MediaId(self.next_media_id());
                    let added = self.apply_batch(vec![
                        kt_model::Command::AddMedia { id, path: path.to_string_lossy().into_owned() },
                        kt_model::Command::SetStillOrigin { id, origin: Some(origin) },
                    ]);
                    // Copy frame (D4): the card's 2 s event onto the clipboard, said instead of the save
                    if std::mem::take(&mut self.frame_save.copy) && added {
                        self.land_copy_frame(id);
                        return;
                    }
                }
                self.note(crate::tf!(k::frame::SAVED, name, w, h, crate::render_dialog::size_text(bytes as u64)));
                if !missing.is_empty() {
                    self.warn(crate::tf!(k::frame::PLACEHOLDERS, missing.join(", ")));
                }
            }
            Err(why) => {
                self.frame_save.into_bin = None;
                self.frame_save.hold = None;
                self.frame_save.copy = false;
                self.refuse(crate::tf!(k::frame::FAILED, why))
            }
        }
    }
}

impl KtApp {
    /// The pictures this session's updates wrote that nothing names any more (A6): the document's media, and with
    /// `history` every undo and redo state's too (a step back must find its picture). They leave `written`.
    pub(crate) fn stills_unnamed(&mut self, history: bool) -> Vec<std::path::PathBuf> {
        if self.frame_save.written.is_empty() {
            return Vec::new();
        }
        let base = self.project_path.as_deref().and_then(|p| p.parent()).map(|b| b.to_path_buf());
        let doc = self.model.doc_arc();
        let hist: Vec<&str> = if history { self.model.history_media_paths().collect() } else { Vec::new() };
        let named: std::collections::HashSet<std::path::PathBuf> = doc
            .media
            .iter()
            .map(|m| m.path.as_str())
            .chain(hist)
            .map(|p| crate::util::resolve_media_path(base.as_deref(), p).into())
            .collect();
        let (kept, gone): (std::collections::HashSet<_>, std::collections::HashSet<_>) =
            std::mem::take(&mut self.frame_save.written).into_iter().partition(|p| named.contains(p));
        self.frame_save.written = kept;
        gone.into_iter().collect()
    }

    /// After a save landed (A6): this session's pictures nothing in the document or its history names go, on the save
    /// lane (the disk is never touched on the UI thread).
    pub(crate) fn collect_stills_after_save(&mut self) {
        let gone = self.stills_unnamed(true);
        if !gone.is_empty() {
            crate::app::save_lane().post(move |_| remove_stills(gone));
        }
    }
}

impl KtApp {
    /// A still card's mark (D13), in its top-left corner: the sync sign when it follows the edit, an amber dot when its
    /// moment changed, a warning when it stands inside its own moment. A classic still (Off) wears none.
    pub(crate) fn draw_still_mark(&self, p: &egui::Painter, thumb: egui::Rect, id: kt_model::MediaId) {
        // only a still has a state: every other card returns here, with no walk of the media (ui-frame-cost)
        if !self.frame_save.states.contains_key(&id) {
            return;
        }
        let Some(o) = self.model.doc().file(id).and_then(|m| m.still_of) else { return };
        // the still's card, where a person right-clicks it (a live scenario aims here)
        crate::widgets::field_probe::note("bin.still.card", thumb);
        let st = self.frame_save.states.get(&id).copied().unwrap_or_default();
        // a changed card wears a dot beside its sign, not only another colour (spec-features' A1); a failed update and
        // a card inside its own moment wear the warning
        let (text, colour) = if (st.own || st.failed) && o.sync != kt_model::StillSync::Off {
            (crate::icons::WARN.to_string(), egui::Color32::from_rgb(255, 105, 97))
        } else if st.changed {
            (format!("{}\u{2022}", crate::icons::LOOP), egui::Color32::from_rgb(255, 200, 80))
        } else if o.sync != kt_model::StillSync::Off {
            (crate::icons::LOOP.to_string(), egui::Color32::from_gray(230))
        } else {
            return;
        };
        let at = thumb.left_top() + egui::vec2(4.0, 2.0);
        let r = egui::Rect::from_min_size(at, egui::vec2(if st.changed { 22.0 } else { 14.0 }, 14.0));
        p.rect_filled(r.expand(1.0), 2.0, egui::Color32::from_black_alpha(170));
        p.text(r.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(11.0), colour);
        crate::widgets::field_probe::note(if st.changed { "bin.still.changed" } else { "bin.still" }, r);
    }

    /// What the card's hint says of its still (D13): changed, or inside its own moment.
    pub(crate) fn still_hint(&self, id: kt_model::MediaId) -> Option<String> {
        if !self.frame_save.states.contains_key(&id) {
            return None;
        }
        let o = self.model.doc().file(id).and_then(|m| m.still_of)?;
        let st = self.frame_save.states.get(&id).copied().unwrap_or_default();
        if o.sync == kt_model::StillSync::Off {
            None
        } else if st.own {
            Some(tr(k::frame::OWN).to_string())
        } else if st.failed {
            let why = self.frame_save.failed.get(&id).map(|(_, w)| w.clone()).unwrap_or_default();
            Some(crate::tf!(k::frame::UPDATE_FAILED, why))
        } else if st.changed {
            Some(tr(k::frame::CHANGED).to_string())
        } else if o.reel != self.model.editing() {
            // taken inside another composition: from here its moment is not judged (spec-features' A2)
            Some(tr(k::frame::OTHER_CONTEXT).to_string())
        } else {
            None
        }
    }

    /// The card's still items (D13): Sync ▸ Off / By hand / Automatic, and Update the frame — nothing else is added to
    /// any window (the owner's "без нагромождений").
    pub(crate) fn still_menu(&mut self, ui: &mut egui::Ui, id: kt_model::MediaId) {
        let Some(o) = self.model.doc().file(id).and_then(|m| m.still_of) else { return };
        let own = self.frame_save.states.get(&id).is_some_and(|s| s.own);
        let mut set = None;
        let r = ui.menu_button(tr(k::frame::SYNC), |ui| {
            for (sync, key, probe) in [
                (kt_model::StillSync::Off, k::frame::SYNC_OFF, "bin.still.off"),
                (kt_model::StillSync::Hand, k::frame::SYNC_HAND, "bin.still.hand"),
                (kt_model::StillSync::Auto, k::frame::SYNC_AUTO, "bin.still.auto"),
            ] {
                // inside its own moment it cannot follow: By hand and Automatic are offered disabled, the reason under
                // them (C4)
                let r = ui.add_enabled(!own || sync == kt_model::StillSync::Off, egui::RadioButton::new(o.sync == sync, tr(key)));
                crate::widgets::field_probe::note(probe, r.rect);
                if r.clicked() {
                    set = Some(sync);
                    ui.close();
                }
            }
        });
        crate::widgets::field_probe::note("bin.still.sync", r.response.rect);
        if own {
            ui.label(egui::RichText::new(tr(k::frame::OWN)).color(egui::Color32::from_rgb(255, 105, 97)).small());
        }
        if o.sync != kt_model::StillSync::Off && !own {
            let r = ui.button(tr(k::frame::UPDATE));
            crate::widgets::field_probe::note("bin.still.update", r.rect);
            if r.clicked() {
                ui.close();
                self.update_still(id, false);
            }
        }
        if let Some(sync) = set {
            self.set_still_sync(id, sync);
        }
    }
}

// D10's walk is "on the tracks that are shown", and «shown» is the composite's own rule read from the
// model facts the walk already holds — the engine builds the plan by the same ones (`video.rs`'s
// `silent_lane`, the plan's silent skip and its alpha weights). The line must never stand over a
// FOREIGN frame — a frame the wand's picture does not reach — so the reading errs by hiding the line:
// only a piece the model paints WHOLE over the frame removes it, everything it cannot promise whole
// leaves the line standing (the row and the bell carry the cause meanwhile). The review's gap: the
// line stood for any event whose span held the frame — on a hidden track, at a zero level or wholly
// under an upper full piece.

/// Whether the video lane `lane` of this level reaches the composite: not muted, not voted out by a
/// solo, level above zero. No explicit track of the level — an old project's implicit lane — is shown.
fn lane_shown(tracks: &[kt_model::Track], solo_on: bool, lane: u32) -> bool {
    kt_model::track_index(tracks, kt_model::LaneKind::Video, lane)
        .map(|i| &tracks[i])
        .is_none_or(|t| !t.mute && !(solo_on && !t.solo) && t.opacity > 0.0)
}

/// Whether a piece the composite paints WHOLE over the frame's cell stands above `lane` — the
/// composite's foreground is the SMALLER lane number (`video.rs`: the background first, the large
/// lanes; the foreground, lane 0, last; the live scenario's own cover check reads the same): its track
/// shown, at full level, Normal, without masks of its own; the event at full level, no masks, the
/// identity geometry, no transition window on it, and pixels the model promises opaque — a generator
/// whose kind declares no alpha; a file's frame is whole in practice. A mask, a fade window, a
/// partial level, a moved geometry, a title's own alpha — anything that may leave a part of the
/// frame through — is not a whole piece, and the line stays.
fn covered_over(
    clips: &kt_model::shared::Events<kt_model::ClipEvent>,
    tracks: &[kt_model::Track],
    transitions: &kt_model::shared::Events<kt_model::TransitionEvent>,
    solo_on: bool,
    lane: u32,
    cell: (i64, i64),
) -> bool {
    clips.iter().any(|o| {
        o.kind == kt_model::ClipKind::Video
            && o.lane < lane
            && o.start.0 < cell.1
            && cell.0 < o.start.0 + o.duration.0
            && lane_shown(tracks, solo_on, o.lane)
            && kt_model::track_index(tracks, kt_model::LaneKind::Video, o.lane)
                .map(|i| &tracks[i])
                .is_none_or(|t| t.opacity >= 1.0 && t.blend == kt_model::BlendMode::Normal && t.masks.is_empty())
            && o.opacity >= 1.0
            && o.masks.is_empty()
            && o.geometry == kt_model::EventGeometry::default()
            && !transitions.iter().any(|t| t.a == Some(o.id) || t.b == Some(o.id))
            && match &o.r#gen {
                Some(k) => !kt_media::generator::kind_has_alpha(k),
                None => true,
            }
    })
}

/// Whether the event's picture reaches the screen at the frame's cell. A root event: its own track
/// shown and nothing whole over it. An event inside a composition: its own reel track shown, and an
/// instance of that reel stands over the frame — a root one by its own facts, a nested one through
/// its own chain, bounded by the model's nest depth. The pass mapped the shown frame into this
/// event's span itself (`state_at_frame`); the reel's own layers are not walked — the interface asks
/// no plan on the UI thread (D5's rule), the walk holds the model facts only.
fn event_shown(
    doc: &Project,
    solo_on: bool,
    id: kt_model::ClipId,
    cell: (i64, i64),
    depth: usize,
) -> bool {
    if let Some(c) = doc.clips.iter().find(|c| c.id == id) {
        return lane_shown(&doc.tracks, solo_on, c.lane)
            && !covered_over(&doc.clips, &doc.tracks, &doc.transitions, solo_on, c.lane, cell);
    }
    if depth == 0 {
        return false;
    }
    doc.sequences.iter().any(|s| {
        s.clips.iter().find(|c| c.id == id).is_some_and(|c| {
            let solo = s.tracks.iter().any(|t| t.kind == kt_model::LaneKind::Video && t.solo);
            lane_shown(&s.tracks, solo, c.lane) && instance_over(doc, solo_on, s.id, cell, depth - 1)
        })
    })
}

/// Whether an instance of the reel `seq` stands over the frame's cell shown: a root instance by its
/// own facts (track shown, nothing whole over it), a nested one by its reel's track alone.
fn instance_over(doc: &Project, solo_on: bool, seq: kt_model::MediaId, cell: (i64, i64), depth: usize) -> bool {
    let over = |i: &kt_model::ClipEvent| {
        i.kind == kt_model::ClipKind::Video
            && i.media == seq
            && i.start.0 < cell.1
            && cell.0 < i.start.0 + i.duration.0
    };
    if doc
        .clips
        .iter()
        .any(|i| over(i) && lane_shown(&doc.tracks, solo_on, i.lane) && !covered_over(&doc.clips, &doc.tracks, &doc.transitions, solo_on, i.lane, cell))
    {
        return true;
    }
    if depth == 0 {
        return false;
    }
    doc.sequences.iter().any(|outer| {
        let solo = outer.tracks.iter().any(|t| t.kind == kt_model::LaneKind::Video && t.solo);
        outer.clips.iter().any(|i| {
            over(i)
                && lane_shown(&outer.tracks, solo, i.lane)
                && instance_over(doc, solo_on, outer.id, cell, depth - 1)
        })
    })
}

/// `dir/name`, or `name-2`, `-3`… when taken: a card's file never replaces another's.
fn free_name(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "png"));
    (2..).map(|n| dir.join(format!("{stem}-{n}.{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Render the frame at `at` of `project` at `size` into `path` (D8): a job of its own thread, beside a play; its own
/// sources and device, closed when it ends; the file whole or not at all. `bin`: the frames folder of the bin is made
/// and a free name beside `path`'s is taken (never another card's file). `alpha`: the picture keeps its transparency (a
/// picture hold, frame-hold-kinds D2), PNG only.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_frame_job(
    project: Project,
    db_path: Option<std::path::PathBuf>,
    at: Tick,
    size: (u32, u32),
    path: std::path::PathBuf,
    kind: kt_engine::still::StillKind,
    bin: bool,
    alpha: bool,
    wand: std::sync::Arc<kt_engine::wand_follow::WandFollow>,
) -> crate::bg::BgJob<(), Saved> {
    crate::bg::BgJob::spawn("export-frame", move |ctl, _send| -> Saved {
        let mut path = path;
        if bin && let Some(dir) = path.parent().map(|d| d.to_path_buf()) {
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            path = free_name(&dir, &name);
        }
        let mut db = db_path.as_ref().and_then(|p| kt_media::index::MediaStore::open(p).ok());
        let (sources, missing) = crate::render_dialog::open_all(&project, None, db.as_mut(), crate::util::Purpose::Export);
        let (w, h) = size;
        // ONE device: a still is one frame, and the export's set on a software adapter opens one per core — each a
        // device of its own that a single frame never uses (spec-features' A1: memory rose by hundreds of MB a save)
        let engine = kt_gpu::export_engine()? as std::sync::Arc<dyn kt_engine::VideoGpuExec>;
        // the frame's wand paths are laid first, as a render's (wand-follow D4): the file is the preview's picture
        let backends = kt_engine::ExportBackends { video_gpu: Some(engine), wand: Some(wand), ..Default::default() };
        let target = kt_media::Quality::new(w, h);
        let still =
            kt_engine::still::render_still(&project, sources, target, at, &backends, ctl.cancel_flag()).map_err(|e| e.to_string())?;
        let bytes = if alpha { kt_engine::still::encode_still_alpha(&still) } else { kt_engine::still::encode_still(&still, kind) };
        let bytes = bytes.map_err(|e| e.to_string())?;
        kt_engine::still::write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((path, still.w, still.h, bytes.len(), missing))
    })
}
