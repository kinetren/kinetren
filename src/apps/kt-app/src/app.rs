//! KtApp: application state, panels, keys, drops, lifecycle.

// the video device's recovery machine (video-device-recovery D2) — its own file, wired here
// because the module list lives in main.rs and W2 does not touch that file
#[path = "video_recovery.rs"]
pub(crate) mod video_recovery;

/// The machine's builder (video-device-recovery D2's seam, the shape its text names):
/// answers a new executor in the frame, or `None` — the build answered no device. The test
/// seam sets it (`set_video_builder_for_tests`); the product's field stays empty and the
/// machine builds on the device the start kept (`video_rs`).
type VideoBuilderForTests = Box<dyn FnMut() -> Option<Arc<dyn kt_engine::VideoGpuExec>> + Send>;

use crate::audio_out;
use crate::controls::Arrangement;
use crate::i18n::{k, tr};
use crate::telemetry::OpenHow;
use crate::timeline::{CtxTarget, Drag};
use crate::util::*;
use eframe::egui;
use kt_engine::Player;
use kt_model::*;
use kt_time::Tick;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Notification importance (item 18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warn,
}

/// A question the program must get answered BEFORE an action (R.49).
/// A separate type, not a flag per case: there will be several questions
/// (a busy project, unsaved work), and they are all drawn in one place —
/// otherwise each would get its own “Cancel” button with its own behaviour.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The project is busy in another copy of the program — write anyway?
    SaveOverLock { pid: Option<u32> },
    /// There is unsaved work in the editor, and the user is leaving.
    Unsaved(Pending),
    /// A FOREIGN PROJECT was dropped onto the window (R.55, C6): open it or insert it
    /// as a composition. The owner’s words: “I drag a project file onto the timeline
    /// and a new timeline opens, but I want it to give me a choice.” Until this round
    /// there was no choice — and, worse, no question about unsaved work either: it
    /// vanished silently. Since R.70 a project is `.kt`;
    /// a file dropped onto the window is not a project,
    /// but a hint about the import door.
    DropProject,
    /// The render's output file already exists (render-window-v1-parity D8): the muxer would
    /// truncate it at once, and a cancelled or failed render would then delete it. Nothing is
    /// written before Replace.
    OverwriteRender { path: std::path::PathBuf },
    /// A saved frame's file already exists (save-frame D7): the render's question, nothing written before Replace.
    OverwriteFrame { path: std::path::PathBuf },
}

/// What the program was going to do when it asked about unsaved changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    New,
    Quit,
    Open,
    /// IMPORT DOOR (R.67, R.70): legacy `.ktproj`, our old `.otio`,
    /// a foreign `.otio` — the result opens as a document of its own format.
    ImportOlder,
    /// Open a PROJECT DROPPED ONTO THE WINDOW (R.55, C6). The path lives in a separate
    /// field `KtApp.pending_drop`: `Pending` is `Copy`, and a `PathBuf` is not put
    /// into it.
    DropOpen,
    /// A start tile or a Help item (welcome-window-and-tour): what it goes to lives in
    /// `KtApp.start.pending` — `Pending` is `Copy`.
    Start,
}

/// The answer to the question. Three states, not a `bool`: “do not save” and “cancel” are
/// DIFFERENT answers (the first continues the action, the second cancels it), and confusing
/// them means losing work on pressing the “Cancel” button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    Cancel,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub at: String,
    pub severity: Severity,
    pub text: String,
    /// How many times in a row this same message came (shown as “×N”).
    pub repeats: u32,
    /// More text under a collapsed "Details" (the telemetry entry): the line stays calm and
    /// short, the rest is one click away.
    pub details: Option<String>,
    /// A button under the line.
    pub action: Option<NoticeAction>,
}

/// Where a notice's button leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeAction {
    /// Preferences → “Persistent cache”.
    PersistentCache,
    /// The video device's restart (video-device-recovery D3): the same body as the button
    /// under the words of the preview's place — `KtApp::restart_video_device`.
    RestartVideoDevice,
    /// The wand's bell (wand-follow D10's place 4, task 4.5): the playhead to the frame, the
    /// event selected; the row is not opened — that is the person's next click.
    GoThere(kt_model::ClipId, kt_time::Tick),
}

/// Window “what to name the inserted thing” (R.35 item 4).
/// Auto-ducking dialog (R.48, item 341): on which track to measure pauses and
/// how much to attenuate. A snapshot, not a live sidechain — therefore this is an
/// ordinary model edit with a single undo step.
/// Dialog “save the chain as a preset” (R.48, item 344). A preset is a file of the
/// USER, not of the model: project undo does not roll it back.
pub struct PresetSaveDialog {
    /// What we save (the chain at the moment of the press).
    pub block: kt_model::ops::FxChainBlock,
    pub name: String,
    /// Renaming an existing item instead of creating a new one.
    pub rename_of: Option<String>,
    pub focus: bool,
}

/// Level of the path inside nested items (R.50, B1).
///
/// Stores the WHOLE VIEW from the outside: exiting must mean “came back to the same place”,
/// not “ended up at the start of the timeline with an empty selection” (rule 14 —
/// the feature works repeatedly, and rule 5 — an action does not wipe the neighbouring
/// state).
#[derive(Clone)]
pub struct NestStep {
    /// Where we stood BEFORE entering (`None` — the root).
    pub parent: Option<kt_model::MediaId>,
    /// Through which instance we entered: the cursor is translated back by it.
    pub inst: ClipId,
    /// Reel name — for breadcrumbs.
    pub name: String,
    pub view_start: f64,
    pub ticks_per_px: f64,
    pub tl_scroll: f32,
    pub cursor: Tick,
    pub region: Option<kt_model::Region>,
    /// The loop of the context left, with its region (found-defects 987).
    pub loop_on: bool,
    pub selected: std::collections::BTreeSet<ClipId>,
    /// Selection of service rows. Stored for exactly the same reason as
    /// `selected`: `enter_nest` clears it (inside a reel it is meaningless),
    /// and without restoring, exit stopped being an identity — the rule “a gesture
    /// works repeatedly” broke on the morph layer and the camera.
    pub selected_morph: std::collections::BTreeSet<MorphId>,
    pub selected_camera: std::collections::BTreeSet<kt_model::CameraId>,
    /// An instance EXPANDED in the context being left at the moment of entry (R.58,
    /// item 461) — including `inst` itself if entered through its band with a
    /// second Enter. The owner’s decision of R.58 (revision of R.56 item 5):
    /// restore EVERYTHING, including the entry band — the Enter/Esc cascade
    /// is symmetric. The id is stored, not the `Band`: on return the band is
    /// RE-computed by `expand_band` (the reel’s content could have changed
    /// inside — bases and length differ); if the instance disappeared or stopped being
    /// a nested item — silently without a band.
    pub band: Option<ClipId>,
}

/// Reel name window (R.50). The same form as the preset name window: live
/// preview, Enter/Esc, focus is returned on close (rule 14).
pub struct SeqNameDialog {
    pub seq: kt_model::MediaId,
    pub name: String,
    pub focus: bool,
}

pub struct PasteNamesDialog {
    /// Insert position, frozen at the moment of Ctrl+V.
    pub at: kt_time::Tick,
    /// And the ROW of the insert — for the same reason: under the window the person
    /// may move both the cursor and the mouse (R.56, item 450).
    pub row: Option<(LaneKind, u32)>,
    /// Prefix word and side (R.38 item 19: default is SUFFIX).
    pub affix: String,
    pub before: bool,
    /// Take focus into the field on the first frame — and RETURN it on close
    /// (rule 14: the feature must work repeatedly).
    pub focus: bool,
}

/// What Enter does on the selected nested item (R.56, item 451).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterOnNest {
    /// Collapsed — expand IN PLACE (the default mode).
    Expand,
    /// Already expanded — FULL ENTRY: the reel plays from its zero.
    Enter,
    /// Not a reel — the key has nothing to do here.
    NotANest,
}

/// Selection frame in the model domain: [start, end) and the touched tracks.
pub type Band = (kt_time::Tick, kt_time::Tick, Vec<(LaneKind, u32)>);

/// Where the engine built on its thread arrives (pipeline-prewarm D3).
type EngineBuild = std::sync::mpsc::Receiver<Result<std::sync::Arc<kt_gpu::GpuFxEngine>, String>>;

pub struct KtApp {
    pub model: TimelineModel,
    pub project_path: Option<PathBuf>,
    /// Edits of CONTENT (clips, FX, morpher, markers, tracks, media):
    /// only they give the asterisk and trigger autosave (item 5 round 11).
    pub dirty_content: bool,
    /// CONVENIENCE edits (region/loop, bin layout, track names,
    /// row order): the user changed nothing — no asterisk,
    /// they reach the disk incidentally on save/exit.
    pub dirty_ui: bool,
    pub player: Player,
    /// The newest loss's number this app has read from kt-gpu's queue (video-device-recovery
    /// D6): the per-frame read takes the newer records and tells the player — a loss at rest
    /// reaches it on the frame the wake asked, not at the first click (found-defects 1207).
    video_loss_seen: u64,
    /// The owner's role of the last loss read from the queue (`errors::role`): the machine's
    /// journal lines name it ("attempt 2 of 5 on display"). A poison born of a compose has no
    /// record — the preview's executor is the one poisoned, so the role falls back to it.
    video_loss_role: Option<&'static str>,
    /// The recovery machine (video-device-recovery D2): five attempts, the pauses 1, 2, 4, 8 s,
    /// given up into the words and the button. Stepped once per UI frame in `draw_all`.
    pub(crate) video_recovery: self::video_recovery::VideoRecovery,
    /// The machine's builder for the tests (D2's seam): the harness has no window device, so
    /// `gpu_building` cannot be set there — a test hands the machine a builder of its own and
    /// with none the machine gives up at once (the lost-device-words tests keep their rest).
    video_builder: Option<VideoBuilderForTests>,
    /// The device the start's `init_video_gpu` kept (D2): the machine's attempt builds on it —
    /// the thread `engine-build` and `take_video_gpu` as at the start. `None` until the first
    /// frame of `ui()` ran; the harness never runs it, and with the seam absent too there is
    /// no builder — the machine gives up at once.
    video_rs: Option<eframe::egui_wgpu::RenderState>,
    /// The last loss's block (D5): the crash report carries it under its heading, with the
    /// number of losses of the session beside it. Set at every run the machine starts.
    last_loss_block: Option<String>,
    /// How many losses (runs) the machine started this session (D5, the crash report's number).
    video_loss_count: u32,
    /// How many executors `take_video_gpu` handed out (D12): the first is the start's — the
    /// `lost-for=K` stand-in counts the REBUILDS after it (K lost rebuilds give up; the
    /// button's rebuilds come plain, and the picture is back).
    video_handouts: u32,
    /// A `KT_VIDEO_DEVICE` value that does not parse said why in the bell once (D12).
    stand_in_bad_said: bool,
    /// Keep-alive handle of the cpal stream (Drop = stops the output).
    #[allow(dead_code)]
    pub audio: Option<audio_out::AudioOutput>,
    pub peaks: Arc<Mutex<HashMap<MediaId, Peaks>>>,
    /// Index service: ONE thread per project with a queue (R.49, item 368).
    /// Previously three tasks pretending to be a service stood in its place.
    pub index: crate::util::IndexService,
    /// Index errors are reported (once per address).
    pub index_errs_said: std::collections::HashSet<String>,
    /// Media loudness: (LUFS, dBTP, LRA). Read from the index DB as it
    /// becomes ready (R.49, item 373).
    pub loudness: Arc<Mutex<crate::util::LoudnessMap>>,
    /// Offline analysis of material (item 372).
    pub analysis: crate::analysis::Analysis,
    /// Ducking intervals computed in the background, and the number of unavailable media.
    /// Ducking settings waiting for their intervals.
    pub texture: Option<egui::TextureHandle>,
    pub view_start: f64, // ticks
    pub ticks_per_px: f64,
    /// The timeline's zoom on its way (canvas-view D5): the shared canvas view over ticks (`Axes::X`), zoom = px per
    /// tick, pan = `view_start`. Each frame steps it and writes `view_start`/`ticks_per_px`; a view moved from elsewhere
    /// (a scroll, a reveal, a follow) is taken over (`tl_wrote`).
    pub tl_cv: crate::canvas_view::CanvasView,
    /// What the ease last wrote: (view_start, ticks_per_px).
    pub tl_wrote: Option<(f64, f64)>,
    /// Selected events (R.33 item 7): a set, not one — the frame,
    /// Ctrl+click and double-click on a range marker select in batches.
    pub selected: std::collections::BTreeSet<ClipId>,
    /// The selection as the last frame began, and the region it was made under (kkt-26.11.29 F2): a region
    /// other than that one was set AFTER the selection, and is what Copy and Cut take.
    pub(crate) sel_made: (std::collections::BTreeSet<ClipId>, Option<kt_model::Region>),
    /// The frame the region or the selection last changed, and the frame the window on top first appeared: Esc undoes
    /// the newer of the two first (UI checklist item 36, the owner's H32: "esc does not close the window but rather clears
    /// the region").
    marks_since: (u64, u64),
    top_window_since: Option<u64>,
    /// Selection tool mode (toolbar button, as in Vegas): a plain
    /// drag on empty space draws a frame instead of a region. Session-only —
    /// not written into the project.
    pub sel_tool: bool,
    /// Lock of the automation graph axis — ONE FOR THE WHOLE PROGRAM and
    /// remembered in the project (R.40 item 15, the user’s decision verbatim:
    /// “One for the whole program, remembered in the project”). Until now it lived in
    /// `AutoView` of each window and died with the window.
    pub auto_axis_linked: bool,
    /// Selected morph blocks (H1; priority over the clip on Del).
    ///
    /// A SET, per R.40: it was `Option`, and the selection frame physically did not
    /// fit more than one morpher — and caught zero, because its own catch was a
    /// `Vec<ClipId>`.
    pub selected_morph: BTreeSet<MorphId>,
    /// Selected cameras (R.38 item 5, “I do not understand how the camera track works”):
    /// until that round the camera could be neither selected nor deleted
    /// from the keyboard — only through the context menu. A set — per R.40.
    pub selected_camera: BTreeSet<kt_model::CameraId>,
    /// Placement mode of a morpher (port of pendingMorpherPlacement v1):
    /// frozen targets + view; Esc — cancel.
    pub drag: Option<Drag>,
    /// Main (fixed) playback speed (items 4-5 v1.4).
    pub base_rate: f32,
    /// The J/L run's signed speed; `None` — no run. Temporary: the base stays (rule of item 120).
    pub shuttle_rate: Option<f32>,
    /// Position of the shuttle slider while it is held (None = not held).
    pub shuttle_override: Option<f32>,
    /// Which speed-control band is grabbed by a drag: Some(true) = upper
    /// (persistent), Some(false) = lower (shuttle). Items 18-19 round 7.
    pub speed_drag_upper: Option<bool>,
    /// Virtual cursor of the speed band in pixels from its left edge
    /// (R.57): the drag accumulates INCREMENTS, so Shift slows the motion rather than
    /// teleporting the value (`drag_advance`).
    pub speed_drag_vx: f32,
    /// Open speed input field — IN PLACE of the band, not a window (R.57).
    pub speed_entry: Option<SpeedEntry>,
    /// Rectangle of the speed control of the last frame (live `rate.py`).
    pub speed_rect: egui::Rect,
    /// Deferred single click on the preview (item 11 round 7): we wait for the
    /// double-click window, then play/pause.
    pub preview_click_at: Option<std::time::Instant>,
    /// Mouse position during file DnD (X11 polling; None on Wayland).
    pub dnd_hover: Option<egui::Pos2>,
    /// Alt and Shift held while a file from the system is dragged over the window: read beside the pointer, since the
    /// window gets no keys during a foreign drag (the owner's I1: Alt — the start at the playhead, Alt+Shift — the end)
    pub dnd_mods: (bool, bool),
    /// A bin card over the lanes this frame: where its event would start and its length
    /// (bin-drag-moment) — the drop ghost draws the real event.
    pub dnd_bin: Option<(i64, Option<Tick>)>,
    /// Timeline geometry cache of the last frame (drop, item 2 v1.4).
    pub tl_geom: Option<crate::timeline::TlGeom>,
    /// KT_GEOM_DUMP — path for the geometry dump to live scenarios (R.27).
    pub(crate) geom_dump_path: Option<String>,
    pub(crate) geom_dumped_at: Option<std::time::Instant>,
    /// The shell windows of the previous frame that take Esc, bottom to top
    /// (shared-window-shell): Esc closes the LAST one — the window the person sees on top.
    pub(crate) shell_seen: Vec<egui::Id>,
    /// The windows `escape_action` picked, one per press of the frame (found-defects 905); armed
    /// after `handle_keys`, each closed by its `show`.
    pub(crate) shell_esc: Vec<egui::Id>,
    /// What the double click of the CURRENT gesture did to the view (selection-copy-target, D3):
    /// a triple click sets the region over the event and undoes it — the FX window it opened
    /// closes, the reel it expanded collapses.
    pub(crate) pending_double: Option<(ClipId, crate::timeline::DoubleEffect)>,
    /// Display order of tracks (item 6 v1.4); normalized each frame,
    /// stored in the project’s UiState.
    /// The preview is split into its own window (item 7 v1.4, second monitor).
    pub preview_detached: bool,
    // Economy UI and the language choice are PROGRAM preferences: they live in the user store
    // (`self.start.store.start`), which `replace_with` carries — as fields here File → New lost
    // them (welcome-window-and-settings D8).
    /// Anonymous usage telemetry (change telemetry-posthog). One per PROCESS: File → New/Open
    /// rebuild `KtApp` in place and pick the same value up from `telemetry::global()`, so a
    /// new document never sends a second `app_started`. `None` in the harness.
    pub telemetry: Option<std::sync::Arc<crate::telemetry::Telemetry>>,
    /// The daily new-version check (change update-check). One per PROCESS for the same reason
    /// as telemetry: a rebuilt `KtApp` must neither ask nor say it again. `None` in the harness.
    pub update: Option<std::sync::Arc<crate::update_check::Checker>>,
    /// Moment of the last pause (double Space = stop, item 15 round 6).
    pub paused_at: Option<std::time::Instant>,
    /// Stall episodes already posted to the bell (R.72, M5).
    pub seen_stalls: u64,
    /// Since when a Play has waited for its sound device to open (P1): `None` while it plays or rests.
    pub device_wait_since: Option<std::time::Instant>,
    /// The live bench's pressure seam (`press 1`): a held pressure vote (background-during-play D4).
    pub bench_press: Option<kt_time::sched::Vote>,
    /// What a click on a track header's free area jumped from: its double click is a rename,
    /// and the rename gives the view back (the same way as the triple click on an event).
    pub gutter_jump_from: Option<(f64, i64)>,
    /// The track a header click targeted under a style that places on the selected track (controls-preset-look D2):
    /// by id, so a reorder keeps it. A convenience, not saved.
    pub target_track: Option<kt_model::TrackId>,
    /// Where the range-marker edge being dragged stood at the press: its snap leaves it out.
    pub marker_edge_from: i64,
    /// The Space press being held (item 3 round 16, R.72). None = not held.
    pub space_press: Option<SpacePress>,
    /// The frame clock the key gestures are judged on (test-hygiene): when this frame began and
    /// how long a busy frame takes.
    pub key_clock: KeyClock,
    /// Input held back for the next frame: the moves after a button's event (`clicks::hold_back`).
    pub(crate) held_input: Vec<egui::Event>,
    /// The field that held the focus at the last frame's end: a move of it ends a gesture (F6).
    gesture_focus: std::collections::HashMap<egui::ViewportId, Option<egui::Id>>,
    /// Where the gesture being coalesced took its last edit, and the revision seen then: a pass ends only a gesture
    /// begun in its own viewport — egui's focus is per viewport, and a detached window's pass ended every keystroke
    /// of a field in the main window (detached-windows, spec-features' review).
    gesture_at: (egui::ViewportId, u64),
    /// Current speed-up multiplier from holding Space (None = not speeding up). After a
    /// release during playback it stays set while it decays to 1× (USABILITY 3).
    pub space_boost: Option<f32>,
    /// Seconds the current hold has been boosting: the ease-in reads it.
    pub space_held_s: f32,
    /// The window follows the cursor during play; fades on manual pan/zoom
    /// (item 14 round 6) — used in L2, set in on_play.
    pub follow_playhead: bool,
    /// Moment of the last MANUAL scroll/zoom (item 30 round 7: grace for follow_rearm).
    pub last_user_scroll: Option<std::time::Instant>,
    /// Window drag started from the expanded state: first restore the
    /// window, StartDrag — on the NEXT frame (item 10 round 8, X11).
    pub pending_unmax_drag: bool,
    /// The window has stood at a normal size in this run: the window manager knows one to restore.
    pub(crate) window_was_normal: bool,
    /// Frames since the start, up to [`crate::window_frame::STARTED`].
    pub(crate) start_frames: u8,
    /// Where to scroll the timeline window on the next frame (item 11 round 9:
    /// jump to the stop point must show the cursor).
    pub pending_reveal: Option<i64>,

    /// Individual row heights (R.38 item 11) — a mirror of

    /// Active inline input for the marker name (item 1 round 10).
    pub marker_edit: Option<MarkerEdit>,
    /// Request focus for the marker name field (once, on open).
    pub marker_edit_focus: bool,
    /// Active inline input of a marker's NOTE (marker-notes, `v26.10` U8): multi-line, written as
    /// one undo step when it closes.
    pub marker_note: Option<MarkerNoteEdit>,
    /// The Viewer (fx-graph D11): the preview shows the picture after a node of one event's chain.
    pub viewer: Option<crate::node_editor::Viewer>,
    /// Active inline input for the track name (item 2 round 10).
    pub lane_edit: Option<LaneEdit>,
    pub area_edit: Option<AreaEdit>,
    pub area_edit_focus: bool,
    /// Request focus for the track name field.
    pub lane_edit_focus: bool,
    /// Timecode input in the toolbar (item 4 round 10): Some — the field is open.
    pub tc_edit: Option<String>,
    /// The bottom row's group widths as last drawn in the row (`toolbar::draw_toolbar_strip`).
    pub(crate) tb_group_w: [f32; crate::toolbar::TB_GROUPS],
    /// How far the wheel has slid a bottom row that does not fit (`v26.10` U10).
    pub(crate) tb_scroll: f32,
    pub tc_edit_focus: bool,
    /// Project search palette (item 3 round 10).
    pub search_open: bool,
    pub search_focus: bool,
    pub search_query: String,
    pub search_sel: usize,
    /// Vertical scroll of the track zone, px (item 12 round 6).
    pub tl_scroll: f32,
    /// Explicit row height (Shift+Ctrl+wheel); None = auto-fit.
    pub tl_v_zoom: Option<f32>,
    /// Last successful preview bucket in the bin (scrubbing without flicker, item 11 round 6).
    pub bin_last_good: HashMap<MediaId, crate::thumbs::ThumbKey>,
    /// The bin scrub's timecode (F-MED-008): `(media, file tick, fps, card width, laid-out text)`,
    /// rebuilt only when the moment under the cursor changes — a hover frame allocates nothing.
    pub bin_scrub_tc: Option<(MediaId, i64, u32, u32, std::sync::Arc<egui::Galley>)>,
    /// Previous offline snapshot of the bin: detection of offline→online (item 1 round 7).
    pub bin_last_offline: std::collections::HashSet<kt_model::MediaId>,
    /// Media bin: free layout (item 7 round 8) instead of the grid.
    pub bin_free: bool,
    /// Positions of cards in the free layout (live in the project, UiState).
    pub bin_layout: BinLayout,
    /// The bin's cards of this state (ui-frame-cost): the list, the reels among it, and the
    /// state the free layout was last given its new cards in. Built per frame, the list copied
    /// every path and the layout hashed every card.
    pub(crate) bin_list: BinList,
    /// Which card is being dragged inside the bin (free mode).
    pub bin_drag: Option<crate::bin_panel::BinDragState>,
    /// A group moved by its frame in the bin (the owner's H29): the pointer where it was taken and its members' places.
    pub(crate) bin_group_drag: Option<(egui::Pos2, Vec<(MediaId, egui::Pos2)>)>,
    /// The file moment under the press that started dragging a card, and the file's length
    /// (bin-drag-moment): the event lands with that moment under the mouse.
    pub bin_press_moment: Option<(MediaId, i64, Tick)>,
    /// An effect's centre being dragged on the preview (fx-center-on-preview).
    pub handle_drag: Option<crate::handlectl::HandleDrag>,
    /// Card groups of the bin (item 13 round 11): they live here; they go into
    /// the project together with the rest of UiState.
    pub bin_groups: Vec<kt_model::BinGroup>,
    /// Card selection (by frame or Ctrl+click) — in this session only.
    pub bin_sel: std::collections::BTreeSet<kt_model::MediaId>,
    /// Start of the selection frame, in the bin area's coordinates (its top-left is 0,0).
    pub bin_rubber: Option<egui::Pos2>,
    /// Group rename: index + buffer.
    pub bin_group_edit: Option<(usize, String)>,
    /// The focus in the group name field is requested ONCE (as for markers):
    /// an unconditional request_focus every frame kept the field from losing focus,
    /// and Enter did not save the name at all (complaint of round 13).
    pub bin_group_focus: bool,
    /// Zones where window resize does NOT start (item 9 round 12): window buttons, menu,
    /// bell. The resize zone reads the raw pointer at the end of the frame and
    /// bypasses egui’s hit test, taking the press for itself, so buttons 16 px
    /// from the edge were practically unclickable. The buffer is reused.
    pub no_resize_rects: Vec<egui::Rect>,
    /// The window frame — ONE decision for the process (`window_frame::current`); the window
    /// builder, the window buttons, the drag strip and the resize edges read it. A harness
    /// test sets it to probe the other frame.
    pub window_frame: crate::window_frame::Frame,
    /// Rectangles of the cards of this frame (free mode): needed by the
    /// selection frame and group frames, and also give the harness test a place to aim
    /// the mouse at. The buffer is reused, not allocated per frame.
    pub bin_card_rects: Vec<(kt_model::MediaId, egui::Rect)>,
    /// Fader handle grab: the cursor offset relative to the handle —
    /// we drag “relatively”, without jumping to the position (item 2 round 8).
    pub fader_grab: Option<f32>,
    /// Last sent window title (we send Title only on change).
    pub(crate) last_title: String,
    /// `last_title` ends with the translated "(outdated)" word (the title row paints it apart).
    pub(crate) title_outdated: bool,
    /// The bytes of the last composite that came back (empty on the display path); the one
    /// before goes back to the preview's thread for reuse (no per-frame allocations).
    pub(crate) preview_buf: Vec<u8>,
    /// The picture on the device; `None` — the bytes path (no engine, the harness).
    preview_display: Option<crate::preview_display::PreviewDisplay>,
    /// The video engine being built on its thread (pipeline-prewarm D3): taken by the frame it arrives.
    gpu_building: Option<(EngineBuild, eframe::egui_wgpu::RenderState)>,
    preview_refused_said: bool,
    /// The last frame shown lives in `preview_display`, not in `texture`.
    pub(crate) preview_on_display: bool,
    /// The window's device is the UI thread's alone (GL): the preview composes off it and takes the
    /// bytes path (gl-context-holder); the geometry dump says so.
    pub(crate) display_ui_only: bool,
    /// The preview's engine as installed (the live bench's `gl_stall` holds its device).
    preview_engine: Option<std::sync::Arc<kt_gpu::GpuFxEngine>>,
    /// Throttling of the glow mip: every N new frames (ambient does not flicker).
    glow_skip: u8,
    /// Name of the wgpu adapter/backend (perf panel diagnostics).
    pub gpu_info: Option<String>,
    /// Notice about loss of GPU video rendering was shown (once per session, R.29).
    pub gpu_fx_lost_notified: bool,
    /// Cache of max_source_resolution by the files it opens (R.31 item 3: the function opens
    /// ALL media files — it must not be called per frame from the render window), and the
    /// files of the one being found on a thread (ui-never-waits: keyed by the revision, every
    /// edit opened them all again on the UI thread while the render window was open).
    pub max_src_cache: Option<(u64, Option<(u32, u32)>)>,
    pub max_src_job: Option<MaxSrcJob>,
    /// Background autosave (R.31 item 2): (snapshot rev, result). The UI thread
    /// no longer writes the file itself — it only serializes the snapshot and waits for the result.
    pub autosave_rx: Option<(u64, std::sync::mpsc::Receiver<std::io::Result<SaveOutcome>>)>,
    /// The autosave in flight as a job not yet started (stream-memo-budget, found-defects 513): when
    /// it was posted and its body, which the first lane to start it takes. Held past another interval
    /// on the Background lane (a playback's vote), it is posted on the insurance lane too.
    pub autosave_job: Option<(std::time::Instant, AutosaveBody)>,
    /// Ctrl+S in flight (one-scheduler, row 98): the write and its two fsyncs run on the save
    /// lane; the UI takes the outcome within `ANSWER_GRACE` or in a later frame.
    pub saving: Option<Saving>,
    /// What waits for the save in flight (save-then-act): "Save and continue", "Next lesson", a
    /// gesture that met a Ctrl+S still writing. Run by `take_saved` when the write LANDS; a failed,
    /// refused or cancelled save drops it, so the work is never left behind unsaved.
    pub after_save: Option<Pending>,
    /// Media gestures waiting for their file's open on the media lane (one-scheduler, row 148).
    pub media_asks: Vec<MediaAsk>,
    /// A project file being read on the media lane (scheduler-followups D3, row 270): the window
    /// keeps the project it shows until the text answers.
    pub opening: Option<Opening>,
    /// Project write guard (R.32): the model revision WRITTEN to disk
    /// last. The background autosave must check against it before replacing the
    /// file — otherwise it would overwrite a newer Ctrl+S with its stale snapshot
    /// (a race found by live scenarios).
    /// The largest event number born in THIS session (item 356).
    pub clip_id_hw: std::cell::Cell<u64>,
    pub saved_rev: std::sync::Arc<std::sync::Mutex<u64>>,
    /// Guard of the RECOVERY file — separate from the project guard (R.49,
    /// item 350). One mutex for two different targets began to cancel Ctrl+S
    /// because of another revision: a background recovery write raised the bar, and
    /// the next explicit project write turned out to be “stale”.
    pub recovery_rev: std::sync::Arc<std::sync::Mutex<u64>>,
    /// Lock on the project file (item 352). `None` — the project is unnamed or
    /// busy with another copy: then `lock_holder` carries its process number.
    pub project_lock: Option<crate::project_lock::ProjectLock>,
    /// The lock that is asked and not answered yet; a save waits for it (ui-disk-calls).
    pub(crate) lock_ask: Option<LockAsk>,
    pub(crate) save_after_lock: bool,
    /// Disk calls on their way (`disk.rs`).
    pub(crate) disk_asks: Vec<crate::disk::DiskAsk>,
    /// Process number of the holder, if the project is busy not by us.
    pub lock_holder: Option<Option<u32>>,
    /// The question “the project is busy — save anyway?” is asked ONCE per
    /// session: afterwards the user has already decided.
    pub lock_override: bool,
    /// The asked and not yet answered question.
    pub ask: Option<Ask>,
    /// Exit is already allowed by the user: the next `close_requested` is not
    /// intercepted, otherwise the window would never close.
    pub quit_confirmed: bool,
    /// The close was recorded (close-while-busy): once per app.
    pub close_noted: bool,
    /// The bands of the auto-ducking (auto-ducking-by-role 3.1): the automatic gain curves,
    /// computed once per content key on the analysis lane.
    pub(crate) bands: crate::duck_bands::Bands,
    /// The marked counts per role, valid for one (instance, revision) — the section's list
    /// asks per frame and the counts are per-revision content (auto-ducking-by-role 3.3).
    pub(crate) duck_counts:
        Option<((u64, u64), std::sync::Arc<std::collections::HashMap<String, usize>>)>,
    /// The ROLE BRUSH (auto-ducking-by-role D9.4): the role the pointer carries. Armed by a
    /// chip (the Auto-ducking section's, or a track header's with Alt); a click on an event
    /// marks it, a click on nothing, a right click or Esc puts the brush down (rule 38).
    pub(crate) role_brush: Option<String>,
    /// The track whose header chip is picking a role (the chip's click opens the picker): the
    /// track, where the popup stands, and the pass it opened at (the opening click must not
    /// close it).
    pub(crate) role_pick: Option<(kt_model::TrackId, egui::Pos2, u64)>,
    /// Last line of defence is enabled (item 354). Disabled in the harness: a thousand
    /// apps created and destroyed must not scatter recovery files
    /// into the shared data directory.
    pub recovery_on_drop: bool,
    /// Target of the PANEL context menu (R.49, item 363). Mutually cancels with
    /// `ctx_target`: there is one menu on screen.
    pub ctx_panel: Option<crate::ctx_menu::PanelTarget>,
    /// Found unsaved work and the chosen candidate (item 353).
    pub recovery_offer: Vec<RecoveryCandidate>,
    pub recovery_pick: usize,
    pub recovery_open: bool,
    /// Recovery file written by THIS copy of the program. We delete only it on
    /// save: otherwise Ctrl+S in one copy would kill the recovery of another
    /// (R.49, item 351).
    pub recovery_written: Option<PathBuf>,
    pub snap_line: Option<i64>,
    /// The material cuts the edges of a drag sit on this frame (mass-edge-edits D2): (tick, kind, lane).
    pub cut_lines: Vec<(i64, kt_model::ClipKind, u32)>,
    /// The last event clicked or Ctrl+clicked: where a Shift+click's run starts (mass-edge-edits D3). A convenience.
    pub click_anchor: Option<ClipId>,
    /// The selection a click replaced, for the double click that may follow (mass-edge-edits D4).
    pub click_prev: Option<std::collections::BTreeSet<ClipId>>,
    /// (transport generation, display lap) on the previous frame of the
    /// preview. A change of either is a legitimate reason for the display key to go back:
    /// seek bumps the generation, while loop-wrap deliberately does NOT bump it (audio
    /// and FX tails continue), so it has its own counter — without it, on the second lap of the
    /// loop the picture froze (item 14 round 14, round 15 item 2). The counter is the SHOWN
    /// frame's lap (`Player::video_playhead_lap`), not `Transport::wraps`: under an output
    /// latency the head wraps earlier than the picture folds (loop-play-latency-hold).
    pub preview_gen: (u64, u64),
    /// Magnet temporarily off (Ctrl held during dragging, item 2 round 11).
    /// Useful behaviour is the default; the modifier TURNS IT OFF.
    pub snap_off: bool,
    /// Last playback direction (item 5 round 13): the cursor trail
    /// glows behind it, and on pause it must not jump from side to side —
    /// we keep the sign of the last non-zero speed.
    pub play_dir_back: bool,
    /// Width of the meters panel (dragged by its own strip, item 6 round 13). “Convenience”:
    /// goes into UiState, does not light the asterisk.
    pub meters_w: f32,
    /// The user’s workspace (R.49, item 360): meter width and view by
    /// projects live HERE, not in someone else’s project file.
    pub workspace: crate::user_store::Workspace,
    /// Interval of the background recovery write. A separate field for the sake of live
    /// scenarios (`KT_AUTOSAVE_SECS`): waiting half a minute in each run
    /// would be dishonest toward the check, while faking the timer from inside would mean
    /// checking not the program the user runs.
    pub autosave_secs: u64,
    /// Where to write the workspace. `None` — the user’s shared file; in the
    /// harness and live scenarios it is substituted, otherwise a hundred and fifty tests
    /// would write into the developer’s home directory.
    pub workspace_file: Option<PathBuf>,
    /// View, READ from the project file. Written back as is:
    /// byte-stability of someone else’s file is intact, and our view edits go to the
    /// workspace.
    pub ui_passthrough: Option<kt_model::UiState>,
    pub ctx_target: Option<CtxTarget>,
    /// Timeline row under the right click (item 5 round 16): a new track from the
    /// context menu is placed RIGHT BELOW it, not at the very bottom.
    pub ctx_row: Option<(LaneKind, u32)>,
    /// TIME of the right click (R.56, item 450): “Paste” from the menu puts the block
    /// where the person pointed, not where the cursor is.
    pub ctx_at: Option<kt_time::Tick>,
    /// Live volume of the volume rail until release (id, dB).
    pub live_gain: Option<(ClipId, f32)>,
    /// Live preview of video level during line drag (R.28, item 12).
    pub live_opacity: Option<(ClipId, f32)>,
    pub status: Option<(String, std::time::Instant)>,
    /// Media for which a placeholder now stands (R.33 item 10): the file did not
    /// open when the project loaded. Empties when the file returns.
    pub placeholder_media: std::collections::HashSet<MediaId>,
    /// Internal clipboard (block of clips+transitions, rebased to zero).
    pub clipboard: kt_model::ops::ClipBlock,
    /// The media the clipboard's events named when they were copied, whole (path, still origin): an undo frees a media
    /// id and the next import takes it, so a paste checks each id still names the same file (found-defects 943).
    pub clipboard_media: Vec<kt_model::MediaRef>,
    /// Passthrough remainders of an imported exchange file (foreign fields/schemas/
    /// metadata): they travel in the project file in the `otio` field and come back on
    /// export, outside undo (R.24, R.70).
    pub retained: kt_otio::Retained,
    /// Where to offer to save for an unnamed document (R.70): after
    /// importing `film.otio` — `film.kt` next to the source. The project path itself
    /// stays empty: writing `.kt` under a foreign name is not allowed, and silently placing
    /// the file next to it is no better; the person chooses the name in the dialog.
    pub save_hint: Option<PathBuf>,
    /// The file Save As leaves, while its dialog stands: the caches follow from its folder.
    save_from: Option<PathBuf>,
    /// Requested READ of the system envelope buffer (R.61).
    ///
    /// There is NO LONGER a mirror of the buffer inside the program: it blocked the button on
    /// content copied in another window, and forbade pasting into a foreign effect view.
    /// What lives here is not the content but the final task “go read it” — on X11 a
    /// synchronous read of one’s own buffer would hang in the event loop
    /// that is drawing at that moment.
    pub env_read: Option<crate::envclip::ClipJob>,
    /// The remainder of matching that the person decides: curves whose names the
    /// target lacks, and the target’s free parameters.
    pub env_fit: Option<crate::envclip::FitDialog>,
    /// FX chain/slot buffer.
    pub fx_clipboard: Option<kt_model::ops::FxChainBlock>,
    /// Media whose files are now unavailable (the media watch, looked at on events).
    pub offline: Arc<Mutex<std::collections::HashSet<MediaId>>>,
    /// Drop stops the watchdog thread (reopening without leaks).
    #[allow(dead_code)]
    pub watchdog: Option<crate::util::WatchdogHandle>,
    /// What the media watch saw last: (window focus, playing) — a change of either pokes it.
    watch_seen: (Option<bool>, bool),
    pub meter: crate::meters::MeterState,
    pub smooth_scaling: bool,
    pub fx_editors: Vec<crate::fx_editor::FxEditor>,
    /// Transition windows (R.33 C4) — one per transition.
    pub transition_editors: Vec<crate::transition_editor::TransitionEditor>,
    /// Media paths for which the player has raised sources — a snapshot for
    /// `sync_media_sources` (R.52): a change of path (generator window,
    /// undo/redo) is visible as a diff against it.
    pub(crate) media_paths: HashMap<MediaId, String>,
    /// Generator values for which EVENT SOURCES have been raised
    /// (R.59, stage 2). From this round the parameters live on the event, and
    /// the source address is computed from it (`kt_engine::clip_source_addr`),
    /// so the snapshot is keyed by the event, not by the media.
    pub(crate) gen_states: HashMap<ClipId, kt_model::GenState>,
    /// The first sync call takes the build_player state as given.
    pub(crate) media_synced: bool,
    /// Model revision at which the sync ran (R.53, item 413): the path map
    /// is not rebuilt while the model has not changed.
    pub(crate) media_synced_rev: u64,
    /// How many times the path map was actually rebuilt (guard t503).
    pub(crate) media_sync_builds: u64,
    /// Font families whose substitution has already been announced (R.53, item 413):
    /// otherwise, with a missing font, each edit of a title’s path gave its own
    /// notice — during a drag that is a storm of identical messages.
    pub(crate) font_warned: std::collections::HashSet<String>,
    /// Camera windows (R.34 K3).
    pub camera_editors: Vec<crate::camera_editor::CameraEditor>,
    pub morph_editors: Vec<crate::morpher_editor::MorphEditor>,
    pub gesture_counter: u64,
    pub render_job: Option<crate::render_dialog::RenderJob>,
    /// Save frame as image: its last size and folder, the pressed frame, its job (save-frame).
    pub frame_save: crate::save_frame::FrameSave,
    pub render_setup: crate::render_dialog::RenderSetup,
    pub last_autosave: std::time::Instant,
    /// Hint of the hovered toolbar button — duplicated in the status bar (port).
    pub hover_hint: Option<String>,
    /// The hint of what the pointer is over in a detached window: its pass takes it, the main status bar shows it
    /// (rule 10, detached-windows).
    child_hint: Option<String>,
    /// The places a detached window's last pass noted, kept for the live dump while the window is out.
    child_probes: std::collections::HashMap<egui::Id, Vec<(String, egui::Rect)>>,
    /// Keys pressed in a detached window, handed to the main window's next frame (detached-windows D1).
    forwarded_keys: Vec<egui::Event>,
    /// A source dot dragged out of a graph or a generator's form: released over an event or a track
    /// header, it sets that source (second-source-input D4).
    pub source_pick: Option<crate::source_ui::SourcePick>,
    /// The armed pick's press point and whether it waits for a click (a click on the dot armed it) rather than a
    /// release (a drag out of the dot): canvas-view-and-pick D5.
    pub(crate) pick_arm: Option<(egui::Pos2, bool)>,
    /// Why the pick cannot take what is under the pointer, this frame: an error in the status line (rule 16).
    pub pick_refusal: Option<String>,
    /// What a drag in flight cannot do as asked, for this frame (rule 16: in the error style): an Alt+Shift landing
    /// clamped to the edit's start.
    pub drop_refusal: Option<String>,
    /// Refusal of an action outside the timeline (R.62): shown as an ERROR in the
    /// status line, like the gesture’s stop (`blocked`), with the same TTL as the status.
    pub error_status: Option<(String, std::time::Instant)>,
    /// Obstacle of the current gesture (item 5 R.28): highlighted on the timeline,
    /// the hint is in the ERROR style and says where to look.
    pub blocked: Option<crate::timeline::Blocked>,
    /// END OF MATERIAL that the trim ran into (R.63 item 2): the tick where
    /// the file ends. An obstacle here is not an event but the edge of the source —
    /// there is nothing to highlight, but we MUST say it (rule 16), otherwise
    /// the edge simply stops moving and this looks like the mouse lagging.
    pub blocked_material: Option<i64>,
    /// A LOCKED track that the gesture ran into (R.62): highlighted in red for exactly one frame,
    /// like any other obstacle.
    /// The locked track that the gesture ran into, and the MOMENT of refusal. Time is not
    /// for beauty here: refusal also comes from a KEY (delete, cut), and `handle_keys` runs before
    /// the timeline is drawn — if the highlight went out every frame, the person would see it
    /// for exactly one frame, that is, never.
    /// It lives as long as the refusal text in the status line
    /// (`STATUS_TTL_MS`).
    pub blocked_track: Option<(kt_model::TrackId, std::time::Instant)>,
    /// What a refused ripple ran into (ripple-and-trim-modes, rule 16): drawn as a gesture's obstacle for as long as
    /// the refusal's line lives — a key or a menu item has no gesture to keep it.
    pub refused_obstacle: Option<(crate::timeline::Blocked, std::time::Instant)>,
    /// A slip, slide or roll that ran into its material's end (D5): the status line's error, one frame, as `blocked`.
    pub gesture_stop: Option<String>,
    /// The modifiers held at the last press on the timeline: a slip, slide or roll is chosen by them (D5).
    pub press_mods: egui::Modifiers,
    /// What the last edit freed or took (ripple-and-trim-modes D2): the post-edit ripple's footprint.
    pub last_edit: Option<crate::ripple_ui::EditFootprint>,
    /// The last selection frame in the MODEL DOMAIN (time × track keys)
    /// — from it a named area is made (R.35 item 2). Session-only:
    /// it has no need to survive a restart.
    pub last_band: Option<Band>,
    /// Insert prefix window (R.35 item 4). Non-blocking, with a FROZEN
    /// insert position: the cursor under the window does not move it.
    pub paste_names: Option<PasteNamesDialog>,
    /// Timeline row UNDER THE MOUSE (R.56, item 450) — only while the pointer is
    /// over the timeline. Ctrl+V puts the block here: keyboard paste
    /// must land in the same place the menu paste would.
    pub tl_hover_row: Option<(LaneKind, u32)>,
    pub preset_save: Option<PresetSaveDialog>,
    /// “Project settings” window (R.62).
    pub settings_win: Option<crate::settings_window::SettingsWindow>,
    /// The program stage's window and its light (loudness-norms).
    pub program_win: bool,
    pub program_lit: Option<std::time::Instant>,
    /// The Loudness panel's state (program-loudness-levels D6).
    pub loud: crate::program_ui::LoudPanel,
    /// TRACK window (R.62): properties and chain. One per program — like the
    /// settings window; a second window for the same track is not opened.
    pub track_win: Option<crate::track_window::TrackWindow>,
    /// Rename window of a nested reel (R.50).
    pub seq_name: Option<SeqNameDialog>,
    /// The "Create multicam…" session (multicam-convenience 3.1): one at a time.
    pub multicam_create: Option<crate::multicam_ui::McCreate>,
    /// The angle viewer's session (multicam-convenience 3.2/3.4).
    pub mc_viewer: Option<crate::multicam_ui::McViewer>,
    /// The corner button's caches (a frame costs what is visible): the
    /// multicam-anywhere answer by model revision, and the piece-at-playhead
    /// answer by (revision, playhead frame).
    pub mc_any_cache: (Option<u64>, bool),
    pub mc_piece_cache: (Option<(u64, i64)>, bool),
    /// Dialog for the name of the published handle (R.59, stage 3).
    pub publish_dialog: Option<crate::pubparam::PublishDialog>,
    /// “Public parameters” window of a reel — the AUTHOR side. One per
    /// program: the set is declared at the reel you are standing in.
    pub published_win: Option<crate::pubparam::PublishedWin>,
    /// “Composition parameters” windows of instances — the CONSUMER side.
    /// A list, not one: comparing two releases side by side is a normal task.
    /// Path inside nested items: one level per input (R.50, B1).
    pub nest_path: Vec<NestStep>,
    /// Band expanded INSIDE the reel at the moment of leaving it (R.58,
    /// item 461): returned to the same reel — expansion in place. A pair for
    /// `NestStep::band` (that one remembers the band of the LEAVING context at
    /// entry, this one — at exit). The id is stored: the band is recomputed.
    pub reel_bands: std::collections::HashMap<kt_model::MediaId, ClipId>,
    /// The region and the loop of each reel's timeline, kept when it is left and given back when it is entered
    /// (found-defects 987): they lie in the reel's time. The root's ride in `NestStep`.
    pub reel_regions: std::collections::HashMap<kt_model::MediaId, (Option<kt_model::Region>, bool)>,
    /// Reels about which “stands in N places” has already been said (R.55, C5).
    /// PER REEL, not for the whole session: two different shared reels — two
    /// different warnings, and that is honest. Not written to the file.
    pub shared_warned: std::collections::HashSet<kt_model::MediaId>,
    /// Project dropped onto the window: path and drop location (R.55, C6).
    pub pending_drop: Option<(PathBuf, Option<(Tick, (ClipKind, u32))>)>,
    /// FX preset library (R.48): a user file shared by all
    /// projects. Loaded lazily on first access.
    pub presets: crate::user_store::FxPresetStore,
    /// State of the preset library already shown (once per session).
    pub presets_reported: bool,
    /// The impossibility of resetting the catalog was reported (once per session).
    pub dir_sync_warned: bool,
    /// Rectangle of the status line (filled when it is drawn).
    pub statusbar_rect: egui::Rect,
    /// What is actually shown in the hint line (for the harness test).
    pub status_line_shown: (String, HintKind),
    /// Timeline rect of the previous frame (for the floating toolbar).
    pub timeline_rect: egui::Rect,
    /// Notification retrospective (item 18): ring + unread counter;
    /// the window opens with the bell in the status bar.
    pub notices: std::collections::VecDeque<Notice>,
    pub notices_unread: usize,
    pub notices_open: bool,
    /// What the wand's bell has SAID (wand-follow D10's place 4, task 4.5): by event, mask and
    /// cause — said once per finding, again when it comes back after it was gone.
    pub wand_said: std::collections::HashSet<(kt_model::ClipId, Option<usize>, kt_model::MaskId, u8)>,
    /// View → FFmpeg… (windows-build): where FFmpeg was found, Download/Locate/Rescan.
    pub ffmpeg_ui: crate::ffmpeg_setup::FfmpegUi,
    /// Soft renderer (llvmpipe/Cpu) — detected once (items 17, 19).
    pub sw_render: Option<bool>,
    pub perf: PerfState,
    /// Key of the last preview frame UPLOADED to the texture: (playhead tick,
    /// quality, whether complete). The texture is updated only on change —
    /// earlier the frame was pushed to the GPU 60 times/s even when paused (item 1).
    pub preview_key: Option<(i64, (u32, u32), bool)>,
    /// Ongoing gesture of the on-screen geometry controls (R.64).
    pub geom_drag: Option<crate::geomctl::GeomDrag>,
    /// Active set of on-screen controls (mirror of `UiState.geom_controls`).
    pub geom_ctl: crate::geomctl::GeomMode,
    /// The controls reached gesture parsing in this frame (the scene is not degenerate).
    pub geom_ctl_drawn: bool,
    /// Mask editing on the preview (shape-masks); `None` — the R.64 frame rules the picture.
    pub mask_ctl: Option<crate::maskctl::MaskEdit>,
    /// The masks reached the overlay in this frame (a diagnostic, like `geom_ctl_drawn`).
    pub mask_ctl_drawn: bool,
    /// The followed seeds' paths of the owner being edited (wand-follow D5), once per model revision and path-store
    /// generation: the overlay puts the seeds where the picture has them and draws their path on a pause.
    pub(crate) wand_path_memo: Option<crate::maskctl::WandPathMemo>,
    pub(crate) wand_draw_memos: Vec<crate::maskctl::WandDrawMemo>,
    /// Version of the CONTENT of the sources at the last composite
    /// (R.53, item 412): the preview key must account for it, otherwise an edit of
    /// parameters with a still cursor does not reach the screen.
    pub preview_content: u64,
    /// PROJECT version in the player at the last composite (R.62,
    /// t722b): a model edit while paused — a conform rule, an FX parameter,
    /// a level — moves neither the cursor, nor the quality, nor the content of the
    /// sources, and without this field the preview hung with the old frame until the
    /// first movement of the playhead (found by the live scenario `conform`).
    pub preview_project: u64,
    /// `Player::video_gpu_epoch` of the shown frame's ask (found-defects 990).
    pub preview_device: u64,
    /// When the preview first became incomplete (the “Loading” scrim — after 180 ms,
    /// as in v1, so it does not flicker on quick misses; item 14).
    pub incomplete_since: Option<std::time::Instant>,
    /// The positions a stream stage of the frame on screen still lacks (0 — none): the Loading scrim
    /// writes the catch-up where it writes Loading (catch-up-shows-loading, kkt-26.11.10b K2).
    pub preview_catching_up: u64,
    /// Last attempt of a composite of an incomplete frame (retry throttling, item 1).
    pub last_compose_retry: std::time::Instant,
    /// The ask on its way to the preview's thread: its number and (tick, size, content, project).
    pub preview_asked: Option<(u64, PreviewAsk)>,
    /// The picture drawn in this frame is the one this frame asks for: its moment, size and state, whole
    /// (the dump's `compose.current`: a scenario reads no pixel of the picture before it).
    pub(crate) preview_current: bool,
    /// How long a frame waits for its composite, so that a fast one shows in this very frame.
    /// A bound and nothing more: past it the frame goes on with the old picture.
    pub compose_grace: std::time::Duration,
    /// The cache's epoch the last incomplete composite saw, and the pause before a retry with
    /// nothing new in the cache. Doubles; past `COMPOSE_RETRY_MAX` the frame waits for news.
    pub compose_retry_epoch: u64,
    pub compose_retry_gap: std::time::Duration,
    /// Blurred mini-copy of the frame for the ambient glow (item 18): 32×18,
    /// updated together with the frame, drawn by LINEAR stretching.
    pub glow_texture: Option<egui::TextureHandle>,
    /// Rect of the preview of the previous frame (for the glow overlay above the UI, item 8).
    pub preview_rect: egui::Rect,
    /// Rectangle of the PICTURE ITSELF inside the preview (letterbox margins already cut):
    /// the “canvas → screen” scale is computed from it, not from the panel.
    pub preview_img_rect: egui::Rect,
    /// The preview's zoom and pan (preview-canvas-and-gizmos D1): not stored, a new document opens at Fit.
    pub viewer2d: crate::viewer::Viewer2d,
    /// The zoom's corner menu was open last frame: its button stays while the pointer is in the menu.
    pub(crate) viewer_menu_open: bool,
    /// The edit check's last list and what it was made of: (revision, checks off, rows) (picture-check D5).
    pub(crate) compliance_cache: Option<crate::compliance::CheckCache>,
    /// Edit › Check the edit asked: the Diagnostics window shows the Edit check section.
    pub(crate) edit_check_open: bool,
    /// The last render's findings as rows (picture-check D3), made once when its result arrived, with the model's
    /// revision then.
    pub(crate) render_found: Option<(u64, std::sync::Arc<[crate::compliance::Row]>)>,
    /// The bytes texture's filter as last set: a zoom across 200 % sets it again from the frame held.
    pub(crate) preview_tex_smooth: bool,
    /// Rectangle of the media bin of the previous frame (R.49, item 365):
    /// it catches a right click on the free background.
    pub bin_rect: egui::Rect,
    /// Rect of the meters of the previous frame + colour of the dominant zone.
    /// (meters panel, intensity 0..1, dB level) — the overlay paints the halo
    /// by height ZONES (item 8 v1.4), not in a single colour.
    pub meter_glow: Option<(egui::Rect, f32, f32)>,
    pub thumbs: crate::thumbs::ThumbService,
    /// Effect thumbnails for the picker (R.54): their own service, because
    /// it computes not the source frame but the chain ON the frame (item 430).
    pub fx_thumbs: crate::fx_thumbs::FxThumbService,
    /// Filmstrip textures (LRU is held by ThumbService, here are egui handles).
    pub thumb_textures: HashMap<crate::thumbs::ThumbKey, egui::TextureHandle>,
    /// Texture insertion order — LRU eviction instead of clear() (item 2).
    pub thumb_lru: std::collections::VecDeque<crate::thumbs::ThumbKey>,
    /// Model version (bumped in apply/undo/redo) — the key of the drawing caches (item 1).
    pub model_rev: u64,
    /// Cache of coverage polls: (cache.epoch, model_rev, quality) → per-clip
    /// runs. Previously draw_timeline took the cache lock TWICE per clip per frame.
    pub coverage_cache: CoverageCache,
    /// Cache of clip names/name suppression by model_rev (there were 2 HashMaps plus
    /// O(n²) per frame).
    pub names_cache: NamesCache,
    /// “Places in the edit” per media, by model revision (R.53, item 416).
    uses_cache: (Option<u64>, Arc<HashMap<MediaId, usize>>),
    /// Time-stretch maps per clip, by model_rev (R.37 item 3).
    /// The preview must compute the position with the SAME map as the render, but
    /// building the profile per pixel column — an allocation in the draw path
    /// (invariant #12), so once per revision.
    pub warp_cache: WarpCache,
    /// What the timeline needs per event and a frame cannot change (ui-frame-cost).
    pub tl_facts: TlFacts,
    /// Preview of nested reels: frames and envelope (R.56, item 452).
    pub reel_previews: crate::reel_preview::ReelPreviews,
    /// Frame textures of the band: (reel key, frame index).
    pub reel_textures: HashMap<(crate::reel_preview::ReelKey, usize), egui::TextureHandle>,
    /// Reel REVISIONS on the current model (preview key). Computed by
    /// `model_rev`, like the warp maps: `content_hash` walks the reel content, and
    /// doing that every UI frame is pointless.
    /// The timeline's events as meshes, for the frames of a pointer passing over them.
    pub(crate) event_paint: Option<crate::timeline::EventPaint>,
    /// How many frames laid the events out (a test's view of `Work::EventPass`).
    pub(crate) event_passes: u64,
    /// When the last pointer move over a static timeline ran (found-defects 847): egui asks one empty frame after every
    /// frame with input, and the empty frames that soon after replay the events too.
    pub(crate) hover_frame: Option<f64>,
    /// How many composites this app asked for (`perf.compose_n` is reset per sample).
    pub(crate) composites: u64,
    /// The complete composites taken since this project opened (no-partial-picture): a picture on
    /// screen while it is zero would be a partial one; the geometry dump publishes both at one instant.
    pub(crate) complete_composites: u64,
    pub reel_hash_cache: (Option<u64>, Arc<HashMap<ClipId, crate::reel_preview::ReelKey>>),
    /// The start, the Guide and the tour (welcome-window-and-tour): the state that lives
    /// BETWEEN projects. `replace_with` carries it across the in-place rebuild of File → New/Open.
    pub start: crate::welcome::Start,
    /// Files that came back under a media with no edit of the model (`scene_rev`).
    media_swaps: u64,
    /// The persistent cache of the preview on the interface's side.
    pub(crate) copies_ui: crate::copies_ui::CopiesUi,
}

impl KtApp {
    fn empty_project() -> Project {
        Project::new(ProjectSettings {
            fps: 30,
            width: 1280,
            height: 720,
            sample_rate: 48000,
            pitch_engine: Default::default(),

            default_shape: Default::default(),

            conform: Default::default(),

            settings_explicit: false, precision: Default::default(),
        })
    }

    /// R.29: assemble the GPU video-FX engine on the live eframe device and
    /// inject it into the player. Called from the first frame of ui() — and therefore
    /// repeated for each new KtApp (opening a project recreates both the player and
    /// the real detection). A creation failure: no picture, and the notice says why.
    /// The device's words reach the player (video-device-recovery D6, found-defects 1207): once
    /// per UI frame the losses past the last one seen are told to it, each with the owner's role
    /// and the callback's message. The wake hook (`run`'s install) asks the frame this runs on —
    /// at rest a loss is met here, not at the first click. The machine that rebuilds (D2) reads
    /// the poison from `video_backend`.
    fn note_video_losses(&mut self) {
        for loss in kt_gpu::errors::losses_past(self.video_loss_seen) {
            self.video_loss_seen = loss.n;
            // the owner's role rides the record (D6): the machine's journal lines name it
            if loss.role == kt_gpu::errors::role::DISPLAY || loss.role == kt_gpu::errors::role::PREVIEW {
                self.video_loss_role = Some(loss.role);
            }
            self.player.note_device_lost(loss.role, &loss.message);
            if loss.role == kt_gpu::errors::role::HEADLESS {
                // the headless device's loss (D4/D6, task 4.7): the slow and the ahead
                // executors are taken away by the player's door; the bases are opened again by
                // their asks (the offline base first — the side and the wand are its siblings,
                // their asks then see their own device flagged and build on the new one) — and
                // the setters take the new ones, as the start's build did. While they build the
                // slow route composes on the display's device, as before a slow device stood
                let offline = kt_gpu::offline_engine();
                let side = kt_gpu::side_engine();
                let _wand = kt_gpu::wand_engine();
                let slow = self.player.slow_gpu_setter();
                let ahead = self.player.ahead_gpu_setter();
                slow(offline.map(|e| {
                    e.serve_preview();
                    e as std::sync::Arc<dyn kt_engine::VideoGpuExec>
                }));
                ahead(side.map(|e| e as std::sync::Arc<dyn kt_engine::VideoGpuExec>));
                crate::journal::log(
                    "GPU-RESTART",
                    &format!(
                        "the {} base was opened again and the slow and the ahead executors take it",
                        loss.role
                    ),
                );
            }
        }
    }

    /// The machine's builder for the tests (video-device-recovery D2's seam): the harness has
    /// no window device and `gpu_building` cannot be set there, so the machine takes the
    /// builder through this door. `None` from the builder means the build answered no device.
    #[cfg(test)]
    pub(crate) fn set_video_builder_for_tests(&mut self, b: VideoBuilderForTests) {
        self.video_builder = Some(b);
    }

    /// The recovery machine's step, once per UI frame (video-device-recovery D2): the facts of
    /// the frame, the acts executed — the notice said once with the button, the builder asked
    /// at once, the pause's one clock, a journal line per attempt.
    fn step_video_recovery(&mut self, ctx: &egui::Context) {
        let backend = self.player.video_backend();
        let (poisoned, missing, stands) = match &backend {
            kt_engine::VideoBackendStatus::Poisoned { reason, .. } => (Some(reason.clone()), false, true),
            kt_engine::VideoBackendStatus::Missing => (None, true, false),
            kt_engine::VideoBackendStatus::Gpu(_) => (None, false, true),
        };
        let facts = self::video_recovery::Facts {
            poisoned,
            missing,
            stands,
            building: self.gpu_building.is_some(),
            epoch: self.player.video_gpu_epoch(),
            frame_landed: self.preview_key.is_some_and(|(_, _, complete)| complete),
            now: std::time::Instant::now(),
        };
        let mut act = self.video_recovery.step(facts);
        // a Loss chains into the ask, the ask into its pause or the give-up — one frame
        for _ in 0..4 {
            match act {
                self::video_recovery::Act::Rest => break,
                self::video_recovery::Act::Loss { reason } => {
                    // the notice with the button, said ONCE per loss (D2); the source names
                    // itself in `{0}` (D7)
                    self.gpu_fx_lost_notified = true;
                    let src = self::video_recovery::one_line(&reason);
                    let text = match self::video_recovery::source_of(&reason) {
                        self::video_recovery::Source::Refused => {
                            crate::tf!(k::msg::VIDEO_FX_FRAME_REFUSED, src)
                        }
                        _ => crate::tf!(k::msg::VIDEO_FX_GPU_LOST, src),
                    };
                    self.warn_action(text, NoticeAction::RestartVideoDevice);
                    // THE BLOCK (D5): what was in flight, on which device, from which source,
                    // at which attempt — the journal's own record and the crash report's last
                    // block, so "why did the device die" has facts to answer with
                    let facts = self.gather_block_facts(self.recovery_role(), &reason);
                    let block = self::video_recovery::loss_block(&facts);
                    crate::journal::log("GPU-LOSS", &block);
                    crate::journal::note_video_loss(&block);
                    self.last_loss_block = Some(block.clone());
                    self.video_loss_count += 1;
                    // the typed event of the loss (D5, kt-time's trace): the source and the
                    // role as fields, the loss's number as the id
                    kt_time::trace::ev(kt_time::trace::Ev::VideoLost)
                        .id(facts.loss_n)
                        .aux(self::video_recovery::source_aux(&reason))
                        .a(self::video_recovery::role_aux(self.recovery_role()))
                        .emit();
                    match self.recovery_attempt() {
                        Some(a) => act = a,
                        None => break,
                    }
                }
                self::video_recovery::Act::Resume { next } => {
                    debug_assert!((1..=self::video_recovery::ATTEMPTS).contains(&next), "the machine's attempt number");
                    match self.recovery_attempt() {
                        Some(a) => act = a,
                        None => break,
                    }
                }
                other => {
                    self.follow_recovery_act(ctx, other);
                    break;
                }
            }
        }
        // The pause's clock rides every frame the machine runs (D2: one clock, no frame asked):
        // egui's repaint asks are PER FRAME — a frame the mouse moved or the notice's status
        // line asked would erase the pause's wake, and the machine would sleep past its own
        // pause. A frame that runs anyway re-arms the REMAINDER; at rest no frame runs and the
        // ask stands alone.
        if let self::video_recovery::State::Pause { next, since } = self.video_recovery.state() {
            let pause = self::video_recovery::PAUSES[(*next - 2) as usize];
            let rest = pause.saturating_sub(std::time::Instant::now().duration_since(*since));
            if rest > std::time::Duration::ZERO {
                ctx.request_repaint_after(rest);
            }
        }
    }

    /// The attempt the machine asked for (D2): the test's seam answers in the frame; the
    /// program builds on the device the start kept — the thread `engine-build` and
    /// `take_video_gpu` as at the start. The journal carries a line per attempt.
    fn recovery_attempt(&mut self) -> Option<self::video_recovery::Act> {
        use self::video_recovery::{Act, ATTEMPTS};
        let now = std::time::Instant::now();
        let attempt = self.video_recovery.attempt_words().unwrap_or(1);
        let (role, total) = (self.recovery_role(), ATTEMPTS);
        if let Some(b) = &mut self.video_builder {
            return match b() {
                Some(exec) => {
                    self.player.set_video_gpu(Some(exec));
                    let ms = self.video_recovery.built(self.player.video_gpu_epoch()).unwrap_or(0);
                    self.recovery_journal(&format!(
                        "attempt {attempt} of {total} on {role}: built in {ms} ms"
                    ));
                    None
                }
                None => {
                    let act = self.video_recovery.build_failed(now, "the build answered no device");
                    if let Some(Act::Failed { failed, .. }) = &act {
                        self.recovery_journal(&format!(
                            "attempt {failed} of {total} on {role}: failed: the build answered no device"
                        ));
                    }
                    act
                }
            };
        }
        let Some(rs) = self.video_rs.clone() else {
            // no device was ever kept: the machine gives up at once (D2's no builder — no
            // attempts); the live program keeps `video_rs` at its first frame, so this is a
            // test's shape
            let reason = self.video_recovery.seen_reason().unwrap_or("the video device is lost").to_string();
            return Some(self.video_recovery.gave_up_without_builder(reason));
        };
        let before = self.gpu_building.is_some();
        self.build_video_gpu(&rs);
        if self.gpu_building.is_some() && !before {
            // the build runs: the place says Loading — the truth for a device on its way
            // (ui-timeline); the journal's line comes when the executor lands or it fails
            self.video_recovery.build_asked();
            None
        } else if self.gpu_building.is_none() {
            let act = self.video_recovery.build_failed(now, "the builder answered no device");
            if let Some(Act::Failed { failed, .. }) = &act {
                self.recovery_journal(&format!(
                    "attempt {failed} of {total} on {role}: failed: the builder answered no device"
                ));
            }
            act
        } else {
            None
        }
    }

    /// The acts that end a step: the journal's line and the pause's one clock, or the words
    /// and the notice of giving up — with NO clock (D2).
    fn follow_recovery_act(&mut self, ctx: &egui::Context, act: self::video_recovery::Act) {
        use self::video_recovery::{Act, ATTEMPTS};
        let (role, total) = (self.recovery_role(), ATTEMPTS);
        // the attempt's typed event (D5): one per attempt, with its result; the id is the
        // loss's number the read last saw (0 — a poison a compose born, no record)
        let loss_n = self.video_loss_seen;
        let trace_attempt = |attempt: u32, result: u64| {
            kt_time::trace::ev(kt_time::trace::Ev::VideoRestart)
                .id(loss_n)
                .a(attempt as u64)
                .b(result)
                .aux(0)
                .emit();
        };
        match act {
            Act::Built { attempt, ms } => {
                self.recovery_journal(&format!(
                    "attempt {attempt} of {total} on {role}: built in {ms} ms"
                ));
                trace_attempt(attempt, kt_time::trace::video_restart::BUILT);
            }
            Act::Failed { failed, next, after, built_ms, why } => {
                let line = match built_ms {
                    Some(ms) => format!(
                        "attempt {failed} of {total} on {role}: built in {ms} ms, then failed: {why}"
                    ),
                    None => format!("attempt {failed} of {total} on {role}: failed: {why}"),
                };
                self.recovery_journal(&format!("{line}; attempt {next} follows in {} s", after.as_secs()));
                trace_attempt(failed, kt_time::trace::video_restart::FAILED);
                // the pause is the only clock the place has while the machine runs (D2)
                ctx.request_repaint_after(after);
            }
            Act::GivenUp { reason, built_ms, why, no_builder } => {
                if no_builder {
                    self.recovery_journal("nobody can rebuild here: no builder for a new executor");
                } else {
                    let line = match built_ms {
                        Some(ms) => format!(
                            "attempt {ATTEMPTS} of {ATTEMPTS} on {role}: built in {ms} ms, then failed: {why} — giving up"
                        ),
                        None => format!(
                            "attempt {ATTEMPTS} of {ATTEMPTS} on {role}: failed: {why} — giving up"
                        ),
                    };
                    self.recovery_journal(&line);
                }
                // the words of the place and the notice say the picture is off, the button
                // stands, and the program rests — no clock — until the button (D2)
                let src = self::video_recovery::one_line(&reason);
                self.warn_action(crate::tf!(k::msg::VIDEO_FX_GIVEN_UP, src), NoticeAction::RestartVideoDevice);
                trace_attempt(ATTEMPTS, kt_time::trace::video_restart::GAVE_UP);
            }
            _ => {}
        }
    }


    fn recovery_role(&self) -> &'static str {
        self.video_loss_role.unwrap_or(kt_gpu::errors::role::PREVIEW)
    }

    /// The block's facts of the frame (D5): gathered from sources that need no lock of the
    /// player or of the model (the panic hook's rule) — the ledger's snapshot, the actors' busy
    /// list, this struct's own small facts, the device the start kept.
    pub(crate) fn gather_block_facts(
        &self,
        role: &'static str,
        reason: &str,
    ) -> self::video_recovery::BlockFacts {
        // the ledger's line (D5's "memory on device"): the tenants a device holds, named
        let snap = kt_time::mem::snapshot();
        let gibs = |b: u64| b as f64 / (1024.0 * 1024.0 * 1024.0);
        let mut memory = String::new();
        for tenant in [
            kt_time::mem::Tenant::Kept,
            kt_time::mem::Tenant::History,
            kt_time::mem::Tenant::Frames,
            kt_time::mem::Tenant::Upload,
            kt_time::mem::Tenant::Readback,
            kt_time::mem::Tenant::Transient,
            kt_time::mem::Tenant::Compute,
            kt_time::mem::Tenant::Surfaces,
            kt_time::mem::Tenant::Contours,
        ] {
            let used = gibs(snap.used(tenant));
            memory.push_str(&format!("{} {used:.1} GiB, ", tenant.name()));
        }
        let mut used_all = 0u64;
        for u in snap.used.iter() {
            used_all += u;
        }
        memory.push_str(&format!(
            "— budget {:.1} GiB, free {:.1} GiB",
            gibs(snap.budget),
            gibs(snap.budget.saturating_sub(used_all))
        ));

        // the work in flight (D5's "in flight"): the actors' own words, then the app's facts
        let busy = kt_time::rest::busy();
        let playing = self.player.transport.is_playing();
        let head = self.player.video_playhead();
        let secs = head.0 / 90_000;
        let preview_line = if playing {
            format!(
                "playing at {}:{:02}:{:02}.{:03}",
                secs / 3600,
                secs % 3600 / 60,
                secs % 60,
                (head.0 % 90_000) * 1000 / 90_000
            )
        } else {
            "idle".into()
        };
        let export_line: String = match &self.render_job {
            Some(j) if j.is_running() => "one runs".into(),
            _ => "none".into(),
        };
        let wand_line = if busy.iter().any(|b| b.name.contains("wand")) {
            "one runs"
        } else {
            "none"
        };
        let in_flight = format!(
            "{}; the preview: {preview_line}; an export: {export_line}; a wand pass: {wand_line}",
            kt_time::rest::said(&busy)
        );

        // the errors before (D5's "errors before"): the roles' counts, the last words of this
        // role
        let mut errors = String::new();
        for r in [
            kt_gpu::errors::role::DISPLAY,
            kt_gpu::errors::role::PREVIEW,
            kt_gpu::errors::role::HEADLESS,
        ] {
            let n = kt_gpu::errors::errors_seen(r);
            if n > 0 {
                errors.push_str(&format!("{r} {n}, "));
            }
        }
        if errors.is_empty() {
            errors.push_str("none, ");
        }
        let errors_before = format!(
            "{}— the last on {role}: {}",
            errors,
            kt_gpu::errors::last_error(role).unwrap_or_else(|| "nothing".into())
        );

        // the device the start kept: its adapter and driver, as the adapter names them
        let (adapter, driver) = self
            .video_rs
            .as_ref()
            .map(|rs| {
                let info = rs.adapter.get_info();
                (
                    Some(format!(
                        "{} ({:?}, {:?}, {:04x}:{:04x})",
                        info.name, info.device_type, info.backend, info.vendor, info.device
                    )),
                    format!("{} {}", info.driver, info.driver_info),
                )
            })
            .unwrap_or((None, String::new()));

        self::video_recovery::BlockFacts {
            role,
            reason: reason.to_string(),
            loss_n: self.video_loss_seen,
            adapter,
            driver,
            memory,
            in_flight,
            errors_before,
            attempt: self.video_recovery.attempt_words().unwrap_or(1),
        }
    }

    fn recovery_journal(&self, what: &str) {
        crate::journal::log("GPU-RESTART", what);
    }

    /// The button's one body (video-device-recovery D3): the machine's given up goes, the
    /// attempt counter to zero, the first attempt at once. Two doors — the button under the
    /// words of the preview's place (the docked one and the detached window draw the same
    /// place) and the notice's button. With no device at all the press looks for a device
    /// again as at the start: a device that stands brings the picture, none and the bell says
    /// why again. While an attempt runs the body is the disabled button's: nothing.
    pub(crate) fn restart_video_device(&mut self, ctx: &egui::Context) {
        if self.video_recovery.is_running() {
            return;
        }
        let backend = self.player.video_backend();
        if matches!(backend, kt_engine::VideoBackendStatus::Missing) {
            match self.video_rs.clone() {
                Some(rs) => self.build_video_gpu(&rs),
                None if std::env::var("KT_VIDEO_DEVICE").as_deref() == Ok("none") => {
                    self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, "KT_VIDEO_DEVICE=none"));
                }
                None => self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, "no video device to build on")),
            }
            return;
        }
        let poisoned = match &backend {
            kt_engine::VideoBackendStatus::Poisoned { reason, .. } => Some(reason.clone()),
            _ => None,
        };
        let act = self
            .video_recovery
            .pressed(std::time::Instant::now(), poisoned, self.player.video_gpu_epoch());
        match act {
            self::video_recovery::Act::Rest => {}
            self::video_recovery::Act::Resume { .. } => {
                if let Some(next) = self.recovery_attempt() {
                    self.follow_recovery_act(ctx, next);
                }
            }
            other => self.follow_recovery_act(ctx, other),
        }
    }

    fn init_video_gpu(&mut self, frame: &eframe::Frame) {
        // KT_VIDEO_DEVICE=none — the program as a machine with no video device shows it (lost-device-words): the
        // place's words cannot be seen live otherwise, the UI and the preview sharing the display's device. What a
        // build that failed answers: the bell says why, and no engine is built
        if std::env::var("KT_VIDEO_DEVICE").as_deref() == Ok("none") {
            self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, "KT_VIDEO_DEVICE=none"));
            return;
        }
        let Some(rs) = frame.wgpu_render_state() else {
            self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, "no wgpu render state"));
            return;
        };
        // the recovery machine's builder (video-device-recovery D2): the device the start kept,
        // so an attempt builds on it without the frame — the same body as here
        self.video_rs = Some(rs.clone());
        self.build_video_gpu(rs);
    }

    /// The body of the start's build (R.29) on a given device, shared with the recovery
    /// machine's attempts (D2): the thread `engine-build` and `take_video_gpu` as at the
    /// start. `rs` — the device, kept by `init_video_gpu` at the first frame.
    fn build_video_gpu(&mut self, rs: &eframe::egui_wgpu::RenderState) {
        // built on a thread (pipeline-prewarm D3): compiling every pipeline took 0.95–1.9 s of a
        // frozen window on llvmpipe, at start and at every project open. The display device lives
        // as long as the process, so its pipelines are kept and the next project's engine takes them.
        let (tx, rx) = std::sync::mpsc::channel();
        // on GL the window's device is the UI thread's alone (gl-context-holder): every call into it
        // takes one context lock, egui's paint panics after six seconds without it, and a thread of
        // ours stalled under it by the system ended the program. The preview composes on a device of
        // its own there and takes the bytes path
        // the off-display device's ONE attempt per process (bad-gpu-is-said D7): the reason is
        // remembered in kt-gpu, the journal said it once, no thread is started again
        if let Some(why) = kt_gpu::refuse::preview_device_refused() {
            if !self.preview_refused_said {
                self.preview_refused_said = true;
                self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, why));
            }
            return;
        }
        let spawned = if kt_gpu::display_is_ui_only(&rs.adapter.get_info()) {
            std::thread::Builder::new().name("engine-build".into()).spawn(move || {
                let _me = kt_time::rest::Actor::new("engine-build");
                let built = kt_gpu::preview_engine_off_display().ok_or_else(|| "no device for the preview".to_string());
                let _ = tx.send(built);
                crate::wake::now();
            })
        } else {
            // the window's one context: the compute host's too where it shares the device (D2)
            let ctx = kt_gpu::compute::share_display(&rs.device, &rs.queue, rs.adapter.get_info());
            std::thread::Builder::new().name("engine-build".into()).spawn(move || {
                let _me = kt_time::rest::Actor::new("engine-build");
                let _ = tx.send(kt_gpu::GpuFxEngine::new_kept(ctx).map_err(|e| e.to_string()));
                crate::wake::now();
            })
        };
        match spawned {
            Ok(_) => self.gpu_building = Some((rx, rs.clone())),
            Err(e) => self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, e)),
        }
    }

    /// The engine `init_video_gpu` started, when it stands: into the player and the display.
    fn take_video_gpu(&mut self) {
        let Some((rx, _)) = &self.gpu_building else { return };
        let built = match rx.try_recv() {
            Ok(b) => b,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("the engine build ended".into()),
        };
        let Some((_, rs)) = self.gpu_building.take() else { return };
        match built {
            Ok(engine) => {
                // THE STAND-INS (video-device-recovery D12): `KT_VIDEO_DEVICE=lost-after=N` /
                // `lost-for=K` — ONE read here, where the executor is handed out; the wrapper is
                // the tests' `LostGpu`. The first handout is the start's (its executor IS the
                // loss); `lost-for` counts the REBUILDS after it — K lost rebuilds give the
                // machine up, and the button's rebuilds come plain, the picture back. `none` is
                // `init_video_gpu`'s own door; a value that does not parse says why in the bell.
                self.video_handouts += 1;
                let rebuild_no = self.video_handouts.saturating_sub(1); // 0 — the start's handout
                use kt_engine::VideoGpuExec as _;
                // the executor the PLAYER gets: the stand-in wraps the concrete engine, the
                // app's own handles (the display texture, the readback path) keep the concrete
                // one — the wrapper answers for it in composes, which is what the stand-in is.
                // The counts are D12's own, found-defects 1488's walk: `lost-after=N` loses THE
                // START executor only — every rebuild comes plain, the picture is back by the
                // first attempt and STAYS (the old code re-wrapped every rebuild, a loss every
                // N composes for ever); `lost-for=K` loses the start's executor (its executor
                // IS the loss, it triggers the machine) AND the first K rebuilds — attempt N
                // runs on rebuild N, so K lost rebuilds give the machine up on the fifth
                // attempt — and the button's rebuild comes plain. (The old code never lost the
                // start's executor: no loss ever began, the give-up scene could not start.)
                let engine_for_player: std::sync::Arc<dyn kt_engine::VideoGpuExec> =
                    match self::video_recovery::parse_stand_in(
                        &std::env::var("KT_VIDEO_DEVICE").unwrap_or_default(),
                    ) {
                        self::video_recovery::StandIn::None => engine.clone(),
                        self::video_recovery::StandIn::LostAfter(n) if rebuild_no == 0 => {
                            kt_engine::testkit::LostGpu::after(
                                engine.clone(),
                                n,
                                kt_engine::testkit::LostAnswer::DeviceLost,
                                engine.info().clone(),
                            )
                        }
                        self::video_recovery::StandIn::LostAfter(_) => engine.clone(),
                        stand_in @ (self::video_recovery::StandIn::LostFor(_) | self::video_recovery::StandIn::Bad(_)) => {
                            match stand_in {
                                self::video_recovery::StandIn::LostFor(k) if rebuild_no <= k => {
                                    kt_engine::testkit::LostGpu::device_lost(engine.info().clone())
                                }
                                self::video_recovery::StandIn::Bad(why) => {
                                    if !self.stand_in_bad_said {
                                        self.stand_in_bad_said = true;
                                        self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, why));
                                    }
                                    engine.clone()
                                }
                                _ => engine.clone(),
                            }
                        }
                    };
                // KT_PREVIEW_READBACK=1: the bytes path, to compare a picture or its cost; on GL the
                // engine is not on the window's device, so the bytes path is the only one
                self.display_ui_only = kt_gpu::display_is_ui_only(&rs.adapter.get_info());
                self.preview_engine = Some(engine.clone());
                let readback = std::env::var_os("KT_PREVIEW_READBACK").is_some() || self.display_ui_only;
                self.preview_display =
                    (!readback).then(|| crate::preview_display::PreviewDisplay::new(engine.clone(), rs));
                self.player.set_video_gpu(Some(engine_for_player));
                self.player.set_compose_wake(std::sync::Arc::new(crate::wake::now));
                // the device a slow chain moves to: building it takes seconds, and until it
                // stands everything composes on the display's device
                let slow = self.player.slow_gpu_setter();
                let ahead = self.player.ahead_gpu_setter();
                let _ = std::thread::Builder::new().name("offline-engine".into()).spawn(move || {
            // rest-is-said D1: it works for its life
            let _me = kt_time::rest::Actor::new("offline-engine");
                    // the slow route has the offline engine to itself (effect cells, reel strips
                    // and posters compose on its sibling), and its ring bounds what stands in front
                    // of the route's frame (scheduler-followups D6, row 290)
                    slow(kt_gpu::offline_engine().map(|e| {
                        e.serve_preview();
                        e as std::sync::Arc<dyn kt_engine::VideoGpuExec>
                    }));
                    // the render-ahead producer composes on the display's own device; the side engine
                    // serves it only under KT_RENDER_AHEAD_DEVICE=side (render-ahead D3)
                    ahead(kt_gpu::side_engine().map(|e| e as std::sync::Arc<dyn kt_engine::VideoGpuExec>));
                });
            }
            Err(e) => self.warn(crate::tf!(k::msg::VIDEO_DEVICE_MISSING, e)),
        }
    }

    /// The player of a project, with no source yet (scheduler-followups D1, row 270): its first
    /// version is built on its own thread and its sources open on the media lane
    /// (`load_sources`), so making it never stands on the UI thread.
    fn build_player(project: &Project) -> (Player, Option<audio_out::AudioOutput>) {
        // where a project's caches go when its own folder takes no files (project-cache-folder D4)
        kt_media::cache_folder::set_data_root(&crate::journal::data_dir());
        kt_media::cache_folder::on_notice(crate::wake::now);
        let (player, ring) = Player::new_deferred(project.clone());
        // the harness has no window device: the offline engine composes its frames
        if cfg!(test) {
            crate::plugins::install();
            player.set_video_gpu(kt_gpu::offline_engine().map(|e| e as _));
        }
        // “black box” of the panic hook (item 355). Reassigned on every recreation of the application:
        // the dump must be from the LIVE player.
        crate::journal::set_flight(player.flight.clone());
        // and into the telemetry journal as it is recorded (telemetry-journal)
        if let Some(sink) = crate::tele_journal::flight_sink() {
            player.flight.set_sink(sink);
        }
        // the device opens on Play and closes at rest (kept-mix-settle D5); its errors reach the bell
        let audio = Some(audio_out::start(ring, &player));
        (player, audio)
    }

    /// Open the project's sources on the media lane and hand them to the player (row 270): an
    /// unavailable file gets a placeholder and the project opens all the same, the preview and the
    /// render work (R.33 item 10). The answer lands in `take_media` (`MediaThen::Load`): the
    /// placeholders, one bell line per missing file and their count, the measured lengths. The lane
    /// is FIFO, so a sync an edit posts during the load runs after it.
    fn load_sources(&mut self) {
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        // the disk tier of preview composites in the project's cache folder (project-cache-folder D1b);
        // the harness keeps none
        if !cfg!(test) {
            self.set_persistent_cache();
        }
        let db = self.cache_folder();
        let doc = self.model.doc();
        let media: Vec<(MediaId, String, String)> = doc
            .media
            .iter()
            .map(|m| (m.id, resolve_media_path(base.as_deref(), &m.path), crate::util::media_label(&m.path)))
            .collect();
        let (w, h) = (doc.settings.width, doc.settings.height);
        let sources = self.player.sources();
        let (answer, reply) = kt_time::sched::Answer::new();
        media_lane().post(move |_| {
            wait_load_hold();
            // the preview's decoders take a render's threads, by the memory measured now (memory-ledger
            // D11): libavcodec's auto is a thread per core, and a project of five VP9 files then held
            // 4.4 GB of frames in its decoders before anything was cached
            let available = kt_gpu::memory::available();
            kt_ffmpeg::set_decode_threads(kt_gpu::memory::decode_threads(available, w, h));
            // and convert a span's pictures on a render's threads (gpu-throughput D4): the same bytes, and
            // a Loading or a history's decode no longer converts on the decoder's one thread
            kt_ffmpeg::set_rgba_threads(kt_gpu::memory::rgba_threads(available, w, h));
            let mut done = Vec::new();
            for (id, resolved, label) in media {
                let (src, err) = crate::util::open_source_or_placeholder(&resolved, db.as_deref(), &label, crate::util::Purpose::Preview);
                // MEDIA LENGTHS (R.63 item 2): only the one who opened the source knows them
                let len = src.info().duration;
                sources.add_media(id, src);
                done.push((id, label, err, len));
            }
            reply.send(MediaDone::Loaded(done));
            crate::wake::now();
        });
        self.media_asks.push(MediaAsk { answer, then: MediaThen::Load });
        // a small project lands in this frame; the harness waits its bound, so a test sees it
        self.take_media(media_grace());
    }

    pub(crate) fn new_empty(error: Option<String>) -> KtApp {
        Self::new_with_project(error, Self::empty_project())
    }

    /// An unnamed document over `project` (a template of the welcome window, D6).
    pub(crate) fn new_with_project(error: Option<String>, project: Project) -> KtApp {
        // every KtApp reads projects: the built-in plugin set first (a no-op after `run` did it)
        crate::plugins::install();
        let startup_error = error;
        crate::telemetry::signal(crate::telemetry::Signal::ProjectOpened(OpenHow::New, &project));
        crate::tele_journal::project_act("project new", None);
        let project2 = project.clone();
        listen_from(None);
        let (player, audio) = Self::build_player(&project);
        let peaks: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let loudness_map: Arc<Mutex<crate::util::LoudnessMap>> =
            Arc::new(Mutex::new(Default::default()));
        let index = crate::util::IndexService::start(peaks.clone(), loudness_map.clone());
        let mut app = KtApp {
            model: TimelineModel::new(project),
            project_path: None,
            dirty_content: false,
            dirty_ui: false,
            player,
            // the losses this app has already read (video-device-recovery D6): a fresh app starts
            // past the process's queue — other runs' losses in the same process are not its own
            video_loss_seen: kt_gpu::errors::last_loss_n(),
            video_loss_role: None,
            // the recovery machine (D2): no loss in sight, no builder until the first frame of
            // ui() (the program) or a test's seam sets one
            video_recovery: self::video_recovery::VideoRecovery::new(),
            video_builder: None,
            video_rs: None,
            last_loss_block: None,
            video_loss_count: 0,
            video_handouts: 0,
            stand_in_bad_said: false,
            audio,
            peaks,
            index,
            index_errs_said: Default::default(),
            loudness: loudness_map,
            analysis: Default::default(),
            texture: None,
            view_start: 0.0,
            ticks_per_px: 900.0,
            tl_cv: crate::canvas_view::CanvasView::default(),
            tl_wrote: None,
            selected: std::collections::BTreeSet::new(),
            sel_made: Default::default(),
            marks_since: (0, 0),
            top_window_since: None,
            sel_tool: false,
            auto_axis_linked: Self::default_axis_linked(),
            selected_morph: BTreeSet::new(),
            selected_camera: BTreeSet::new(),
            drag: None,
            base_rate: 1.0,
            shuttle_rate: None,
            shuttle_override: None,
            speed_drag_upper: None,
            speed_drag_vx: 0.0,
            speed_entry: None,
            speed_rect: egui::Rect::NOTHING,
            preview_click_at: None,
            dnd_hover: None,
            dnd_mods: (false, false),
            dnd_bin: None,
            tl_geom: None,
            geom_dump_path: std::env::var("KT_GEOM_DUMP").ok(),
            geom_dumped_at: None,
            shell_seen: Vec::new(),
            shell_esc: Vec::new(),
            pending_double: None,
            // KT_DETACH_PREVIEW=1 — start with the preview detached (debugging)
            preview_detached: std::env::var_os("KT_DETACH_PREVIEW").is_some(),
            telemetry: crate::telemetry::global(),
            update: crate::update_check::global(),
            paused_at: None,
            seen_stalls: 0,
            device_wait_since: None,
            bench_press: None,
            gutter_jump_from: None,
            target_track: None,
            marker_edge_from: 0,
            space_press: None,
            key_clock: KeyClock::default(),
            held_input: Vec::new(),
            gesture_focus: Default::default(),
            gesture_at: (egui::ViewportId::ROOT, 0),
            space_boost: None,
            space_held_s: 0.0,
            follow_playhead: false,
            last_user_scroll: None,
            pending_unmax_drag: false,
            window_was_normal: false,
            start_frames: 0,
            pending_reveal: None,
            marker_edit: None,
            marker_edit_focus: false,
            marker_note: None,
            viewer: None,
            lane_edit: None,
            area_edit: None,
            area_edit_focus: false,
            lane_edit_focus: false,
            tc_edit: None,
            tb_group_w: [0.0; crate::toolbar::TB_GROUPS],
            tb_scroll: 0.0,
            tc_edit_focus: false,
            search_open: false,
            search_focus: false,
            search_query: String::new(),
            search_sel: 0,
            tl_scroll: 0.0,
            tl_v_zoom: None,
            bin_last_good: HashMap::new(),
            bin_scrub_tc: None,
            bin_last_offline: std::collections::HashSet::new(),
            bin_free: true,
            bin_layout: BinLayout::default(),
            bin_drag: None,
            bin_group_drag: None,
            bin_press_moment: None,
            handle_drag: None,
            bin_groups: Vec::new(),
            bin_sel: Default::default(),
            bin_rubber: None,
            bin_group_edit: None,
            bin_group_focus: false,
            no_resize_rects: Vec::new(),
            window_frame: crate::window_frame::current(),
            bin_card_rects: Vec::new(),
            fader_grab: None,
            last_title: String::new(),
            title_outdated: false,
            preview_buf: Vec::new(),
            preview_display: None,
            gpu_building: None,
            preview_refused_said: false,
            preview_on_display: false,
            display_ui_only: false,
            preview_engine: None,
            glow_skip: 0,
            gpu_info: None,
            gpu_fx_lost_notified: false,
            max_src_cache: None,
            max_src_job: None,
            autosave_rx: None,
            autosave_job: None,
            saving: None,
            after_save: None,
            media_asks: Vec::new(),
            opening: None,
            clip_id_hw: std::cell::Cell::new(0),
            saved_rev: std::sync::Arc::new(std::sync::Mutex::new(0)),
            recovery_rev: std::sync::Arc::new(std::sync::Mutex::new(0)),
            project_lock: None,
            lock_ask: None,
            save_after_lock: false,
            disk_asks: Vec::new(),
            lock_holder: None,
            lock_override: false,
            ask: None,
            quit_confirmed: false,
            close_noted: false,
            bands: crate::duck_bands::Bands::new(),
            duck_counts: None,
            role_brush: None,
            role_pick: None,
            recovery_on_drop: true,
            ctx_panel: None,
            recovery_offer: Vec::new(),
            recovery_pick: 0,
            recovery_open: false,
            recovery_written: None,
            save_hint: None,
            save_from: None,
            snap_line: None,
            cut_lines: Vec::new(),
            click_anchor: None,
            click_prev: None,
            preview_gen: (0, 0),
            snap_off: false,
            play_dir_back: false,
            meters_w: 70.0,
            workspace: crate::user_store::Workspace::default(),
            workspace_file: None,
            autosave_secs: std::env::var("KT_AUTOSAVE_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .filter(|v| *v > 0)
                .unwrap_or(AUTOSAVE_SECS),
            ui_passthrough: None,
            ctx_target: None,
            ctx_row: None,
            ctx_at: None,
            live_gain: None,
            live_opacity: None,
            status: None,
            placeholder_media: Default::default(),
            clipboard: kt_model::ops::ClipBlock::default(),
            clipboard_media: Vec::new(),
            retained: kt_otio::Retained::default(),
            env_read: None,
            env_fit: None,
            fx_clipboard: None,
            offline: Arc::new(Mutex::new(std::collections::HashSet::new())),
            watchdog: None,
            watch_seen: (None, false),
            meter: Default::default(),
            smooth_scaling: true,
            glow_texture: None,
            preview_rect: egui::Rect::NOTHING,
            preview_img_rect: egui::Rect::NOTHING,
            viewer2d: Default::default(),
            viewer_menu_open: false,
            compliance_cache: None,
            edit_check_open: false,
            render_found: None,
            preview_tex_smooth: true,
            bin_rect: egui::Rect::NOTHING,
            meter_glow: None,
            thumbs: crate::thumbs::ThumbService::start(&project2, None),
            fx_thumbs: crate::fx_thumbs::FxThumbService::start(),
            fx_editors: Vec::new(),
            transition_editors: Vec::new(),
            media_paths: HashMap::new(),
            gen_states: HashMap::new(),
            media_synced: false,
            media_synced_rev: 0,
            media_sync_builds: 0,
            font_warned: std::collections::HashSet::new(),
            camera_editors: Vec::new(),
            morph_editors: Vec::new(),
            gesture_counter: 0,
            render_job: None,
            frame_save: Default::default(),
            render_setup: Default::default(),
            last_autosave: autosave_from(),
            hover_hint: None,
            child_hint: None,
            child_probes: Default::default(),
            forwarded_keys: Vec::new(),
            source_pick: None,
            pick_arm: None,
            pick_refusal: None,
            drop_refusal: None,
            error_status: None,
            blocked: None,
            blocked_material: None,
            blocked_track: None,
            refused_obstacle: None,
            gesture_stop: None,
            press_mods: egui::Modifiers::NONE,
            last_edit: None,
            last_band: None,
            paste_names: None,
            tl_hover_row: None,
            preset_save: None,
            settings_win: None,
            program_win: false,
            program_lit: None,
            loud: Default::default(),
            track_win: None,
            seq_name: None,
            multicam_create: None,
            mc_viewer: None,
            mc_any_cache: (None, false),
            mc_piece_cache: (None, false),
            publish_dialog: None,
            published_win: None,
            nest_path: Vec::new(),
            reel_bands: std::collections::HashMap::new(),
            reel_regions: std::collections::HashMap::new(),
            shared_warned: Default::default(),
            pending_drop: None,
            presets: Default::default(),
            presets_reported: false,
            dir_sync_warned: false,
            statusbar_rect: egui::Rect::NOTHING,
            status_line_shown: (String::new(), HintKind::Idle),
            timeline_rect: egui::Rect::NOTHING,
            notices: std::collections::VecDeque::new(),
            notices_unread: 0,
            notices_open: false,
            wand_said: std::collections::HashSet::new(),
            ffmpeg_ui: Default::default(),
            sw_render: None,
            perf: PerfState::new(),
            preview_key: None,
            geom_drag: None,
            geom_ctl: Self::default_geom_mode(None),
            geom_ctl_drawn: false,
            mask_ctl: None,
            mask_ctl_drawn: false,
            wand_path_memo: None,
            wand_draw_memos: Vec::new(),
            preview_content: 0,
            preview_project: 0,
            preview_device: 0,
            incomplete_since: None,
            preview_catching_up: 0,
            last_compose_retry: std::time::Instant::now(),
            preview_asked: None,
            preview_current: false,
            compose_grace: COMPOSE_GRACE,
            compose_retry_epoch: 0,
            compose_retry_gap: COMPOSE_RETRY_MIN,
            thumb_textures: HashMap::new(),
            thumb_lru: std::collections::VecDeque::new(),
            model_rev: 0,
            coverage_cache: Default::default(),
            names_cache: Default::default(),
            uses_cache: Default::default(),
            warp_cache: Default::default(),
            tl_facts: Default::default(),
            bin_list: Default::default(),
            reel_previews: Default::default(),
            reel_textures: HashMap::new(),
            event_paint: None,
            event_passes: 0,
            hover_frame: None,
            composites: 0,
            complete_composites: 0,
            reel_hash_cache: (None, Arc::new(HashMap::new())),
            start: Default::default(),
            media_swaps: 0,
            copies_ui: Default::default(),
        };
        // failure to open a file at startup is an ERROR, not a line for five
        // seconds (rule 16): the person reads it in the bell, when the hover hint
        // has already covered the status line (R.67)
        if let Some(e) = startup_error {
            app.refuse(e);
        }
        app.begin_load();
        app
    }

    /// The sync snapshot is the project's media as the load job opens them, then the job: an edit
    /// during the load diffs against what is being opened (scheduler-followups D2).
    fn begin_load(&mut self) {
        self.media_paths = self.model.doc().media.iter().map(|m| (m.id, m.path.clone())).collect();
        self.media_synced = true;
        // the first sync still runs once (the generator snapshot)
        self.media_synced_rev = u64::MAX;
        self.load_sources();
    }

    pub(crate) fn open(path: &Path) -> Result<KtApp, String> {
        let text = read_project_text(path)?;
        Self::open_text(path, text)
    }

    /// The body of an Open once its file is read: parse, then the app (it opens nothing). A `.kt` of the former
    /// build is refused here and named the import item (project-extension-ktren D1): the recents, the start and the
    /// recovery import it themselves.
    fn open_text(path: &Path, text: String) -> Result<KtApp, String> {
        if kt_model::project_file::is_former_name(path) {
            // what the content says comes first (a file of the former program's name, a newer version); a file
            // that reads is named the import door
            return Err(match parse_project_text(path, text) {
                Err(e) => e,
                Ok(_) => crate::tf!(k::msg::KT_IMPORT_ONLY, tr(k::menu::file::IMPORT_OLDER)),
            });
        }
        let (project, retained, notices) = parse_project_text(path, text)?;
        crate::telemetry::signal(crate::telemetry::Signal::ProjectOpened(OpenHow::Open, &project));
        crate::tele_journal::project_act("project opened", Some(path));
        Self::open_loaded(path, project, retained, notices)
    }

    /// IMPORT DOOR (R.67, R.70): legacy `.ktproj`, our `.otio` of any
    /// envelope version (repairs of old forms are done by `kt_otio::import_older`)
    /// and a foreign `.otio`. The result is a document of ITS OWN format without a name, with
    /// the edit flag raised and a hint “save as `<name>.ktren` next to it”; a project of the former `.kt`
    /// extension comes here too (project-extension-ktren);
    /// the source file is never touched by the import. A project file does not go here —
    /// it has the “Open” door.
    pub(crate) fn open_older(path: &Path) -> Result<KtApp, String> {
        let text = read_project_text(path)?;
        Self::import_text(path, &text)
    }

    /// The body of the import once its file is read.
    fn import_text(path: &Path, text: &str) -> Result<KtApp, String> {
        let text = text.to_string();
        // version — for the notification: the legacy file carries its own, our envelope — kt.v,
        // a foreign file — 0
        let version = match kt_otio::detect(&text) {
            Ok(kt_otio::FileFormat::LegacyKtproj) => kt_model::FORMAT_VERSION,
            Ok(kt_otio::FileFormat::FormerProject) => kt_model::project_file::PROJECT_FILE_VERSION,
            _ => kt_otio::parse_document(&text)
                .ok()
                .and_then(|tl| kt_otio::kt_version(&tl))
                .unwrap_or(0),
        };
        let b = match kt_otio::import_interchange(&text, path.parent()) {
            Ok(b) => b,
            // a project of the former extension (project-extension-ktren D2): the same reader by content, the
            // document unnamed, its media resolved against its own folder, the original untouched
            Err(kt_otio::Error::ProjectFile) if kt_model::project_file::is_former_name(path) => {
                let (project, retained, notices) = parse_project_text(path, text.clone())?;
                let version = kt_model::project_file::version_for(&project);
                crate::telemetry::signal(crate::telemetry::Signal::ProjectOpened(OpenHow::Import, &project));
                crate::tele_journal::project_act("project imported", Some(path));
                let mut app = Self::open_loaded(path, project, retained, notices)?;
                app.project_path = None;
                app.save_hint = Some(path.with_extension(kt_model::project_file::EXTENSION));
                app.dirty_content = true;
                app.note(crate::tf!(k::msg::IMPORT_OLDER_DONE, version));
                return Ok(app);
            }
            Err(kt_otio::Error::ProjectFile) => {
                return Err(crate::tf!(k::msg::ALREADY_PROJECT, tr(k::menu::file::OPEN)));
            }
            Err(e) => return Err(e.to_string()),
        };
        crate::telemetry::signal(crate::telemetry::Signal::ProjectOpened(OpenHow::Import, &b.project));
        crate::tele_journal::project_act("project imported", Some(path));
        let mut app = Self::open_loaded(path, b.project, b.retained, b.notices)?;
        app.project_path = None;
        app.save_hint = Some(path.with_extension(kt_model::project_file::EXTENSION));
        app.dirty_content = true;
        app.note(crate::tf!(k::msg::IMPORT_OLDER_DONE, version));
        Ok(app)
    }

    /// Text of the project file for this document: the model plus the foreign
    /// passthrough, if there is one. ONE body for Ctrl+S, autosave and `Drop`.
    /// `base_dir` — the file’s directory, relative to which media paths are written.
    pub(crate) fn project_text(&self, doc: &Project, base_dir: Option<&Path>) -> String {
        project_text_of(doc, &self.retained, base_dir)
    }

    /// Common body of `open`/`open_older`: the project has already been read.
    fn open_loaded(
        path: &Path,
        project: Project,
        retained: kt_otio::Retained,
        notices: Vec<String>,
    ) -> Result<KtApp, String> {
        crate::plugins::install();
        let base = path.parent();
        // before its first build hears anything
        listen_from(Some(path));
        let (player, audio) = Self::build_player(&project);
        let (offline, watchdog) = spawn_media_watchdog(&project, base);
        let thumbs_svc = crate::thumbs::ThumbService::start(&project, Some(path.to_path_buf()));
        let peaks = Arc::new(Mutex::new(HashMap::new()));
        let media: Vec<_> =
            project.media.iter().map(|m| (m.id, resolve_media_path(base, &m.path))).collect();
        let loudness_map: Arc<Mutex<crate::util::LoudnessMap>> =
            Arc::new(Mutex::new(Default::default()));
        let index = crate::util::IndexService::start(peaks.clone(), loudness_map.clone());
        let cache = cache_folder_of(Some(path));
        if let Some(c) = &cache {
            index.open_cache(c.clone(), path.to_path_buf());
        }
        index.enqueue(cache, media);
        let ui_state = project.ui.clone();
        let mut app = KtApp {
            model: TimelineModel::new(project),
            project_path: Some(path.to_path_buf()),
            dirty_content: false,
            dirty_ui: false,
            player,
            // the losses this app has already read (video-device-recovery D6): a fresh app starts
            // past the process's queue — other runs' losses in the same process are not its own
            video_loss_seen: kt_gpu::errors::last_loss_n(),
            video_loss_role: None,
            // the recovery machine (D2): no loss in sight, no builder until the first frame of
            // ui() (the program) or a test's seam sets one
            video_recovery: self::video_recovery::VideoRecovery::new(),
            video_builder: None,
            video_rs: None,
            last_loss_block: None,
            video_loss_count: 0,
            video_handouts: 0,
            stand_in_bad_said: false,
            audio,
            peaks,
            index,
            index_errs_said: Default::default(),
            loudness: loudness_map,
            analysis: Default::default(),
            texture: None,
            view_start: 0.0,
            ticks_per_px: 900.0,
            tl_cv: crate::canvas_view::CanvasView::default(),
            tl_wrote: None,
            selected: std::collections::BTreeSet::new(),
            sel_made: Default::default(),
            marks_since: (0, 0),
            top_window_since: None,
            sel_tool: false,
            auto_axis_linked: Self::default_axis_linked(),
            selected_morph: BTreeSet::new(),
            selected_camera: BTreeSet::new(),
            drag: None,
            base_rate: 1.0,
            shuttle_rate: None,
            shuttle_override: None,
            speed_drag_upper: None,
            speed_drag_vx: 0.0,
            speed_entry: None,
            speed_rect: egui::Rect::NOTHING,
            preview_click_at: None,
            dnd_hover: None,
            dnd_mods: (false, false),
            dnd_bin: None,
            tl_geom: None,
            geom_dump_path: std::env::var("KT_GEOM_DUMP").ok(),
            geom_dumped_at: None,
            shell_seen: Vec::new(),
            shell_esc: Vec::new(),
            pending_double: None,
            // KT_DETACH_PREVIEW=1 — start with the preview detached (debugging)
            preview_detached: std::env::var_os("KT_DETACH_PREVIEW").is_some(),
            telemetry: crate::telemetry::global(),
            update: crate::update_check::global(),
            paused_at: None,
            seen_stalls: 0,
            device_wait_since: None,
            bench_press: None,
            gutter_jump_from: None,
            target_track: None,
            marker_edge_from: 0,
            space_press: None,
            key_clock: KeyClock::default(),
            held_input: Vec::new(),
            gesture_focus: Default::default(),
            gesture_at: (egui::ViewportId::ROOT, 0),
            space_boost: None,
            space_held_s: 0.0,
            follow_playhead: false,
            last_user_scroll: None,
            pending_unmax_drag: false,
            window_was_normal: false,
            start_frames: 0,
            pending_reveal: None,
            marker_edit: None,
            marker_edit_focus: false,
            marker_note: None,
            viewer: None,
            lane_edit: None,
            area_edit: None,
            area_edit_focus: false,
            lane_edit_focus: false,
            tb_group_w: [0.0; crate::toolbar::TB_GROUPS],
            tb_scroll: 0.0,
            tc_edit: None,
            tc_edit_focus: false,
            search_open: false,
            search_focus: false,
            search_query: String::new(),
            search_sel: 0,
            tl_scroll: 0.0,
            tl_v_zoom: None,
            bin_last_good: HashMap::new(),
            bin_scrub_tc: None,
            bin_last_offline: std::collections::HashSet::new(),
            bin_free: true,
            bin_layout: BinLayout::default(),
            bin_drag: None,
            bin_group_drag: None,
            bin_press_moment: None,
            handle_drag: None,
            bin_groups: Vec::new(),
            bin_sel: Default::default(),
            bin_rubber: None,
            bin_group_edit: None,
            bin_group_focus: false,
            no_resize_rects: Vec::new(),
            window_frame: crate::window_frame::current(),
            bin_card_rects: Vec::new(),
            fader_grab: None,
            last_title: String::new(),
            title_outdated: false,
            preview_buf: Vec::new(),
            preview_display: None,
            gpu_building: None,
            preview_refused_said: false,
            preview_on_display: false,
            display_ui_only: false,
            preview_engine: None,
            glow_skip: 0,
            gpu_info: None,
            gpu_fx_lost_notified: false,
            max_src_cache: None,
            max_src_job: None,
            autosave_rx: None,
            autosave_job: None,
            saving: None,
            after_save: None,
            media_asks: Vec::new(),
            opening: None,
            clip_id_hw: std::cell::Cell::new(0),
            saved_rev: std::sync::Arc::new(std::sync::Mutex::new(0)),
            recovery_rev: std::sync::Arc::new(std::sync::Mutex::new(0)),
            project_lock: None,
            lock_ask: None,
            save_after_lock: false,
            disk_asks: Vec::new(),
            lock_holder: None,
            lock_override: false,
            ask: None,
            quit_confirmed: false,
            close_noted: false,
            bands: crate::duck_bands::Bands::new(),
            duck_counts: None,
            role_brush: None,
            role_pick: None,
            recovery_on_drop: true,
            ctx_panel: None,
            recovery_offer: Vec::new(),
            recovery_pick: 0,
            recovery_open: false,
            recovery_written: None,
            save_hint: None,
            save_from: None,
            snap_line: None,
            cut_lines: Vec::new(),
            click_anchor: None,
            click_prev: None,
            preview_gen: (0, 0),
            snap_off: false,
            play_dir_back: false,
            meters_w: 70.0,
            workspace: crate::user_store::Workspace::default(),
            workspace_file: None,
            autosave_secs: std::env::var("KT_AUTOSAVE_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .filter(|v| *v > 0)
                .unwrap_or(AUTOSAVE_SECS),
            ui_passthrough: None,
            ctx_target: None,
            ctx_row: None,
            ctx_at: None,
            live_gain: None,
            live_opacity: None,
            status: None,
            placeholder_media: Default::default(),
            clipboard: kt_model::ops::ClipBlock::default(),
            clipboard_media: Vec::new(),
            retained,
            env_read: None,
            env_fit: None,
            fx_clipboard: None,
            offline,
            watchdog: Some(watchdog),
            watch_seen: (None, false),
            meter: Default::default(),
            smooth_scaling: true,
            glow_texture: None,
            preview_rect: egui::Rect::NOTHING,
            preview_img_rect: egui::Rect::NOTHING,
            viewer2d: Default::default(),
            viewer_menu_open: false,
            compliance_cache: None,
            edit_check_open: false,
            render_found: None,
            preview_tex_smooth: true,
            bin_rect: egui::Rect::NOTHING,
            meter_glow: None,
            thumbs: thumbs_svc,
            fx_thumbs: crate::fx_thumbs::FxThumbService::start(),
            fx_editors: Vec::new(),
            transition_editors: Vec::new(),
            media_paths: HashMap::new(),
            gen_states: HashMap::new(),
            media_synced: false,
            media_synced_rev: 0,
            media_sync_builds: 0,
            font_warned: std::collections::HashSet::new(),
            camera_editors: Vec::new(),
            morph_editors: Vec::new(),
            gesture_counter: 0,
            render_job: None,
            frame_save: Default::default(),
            render_setup: Default::default(),
            last_autosave: autosave_from(),
            hover_hint: None,
            child_hint: None,
            child_probes: Default::default(),
            forwarded_keys: Vec::new(),
            source_pick: None,
            pick_arm: None,
            pick_refusal: None,
            drop_refusal: None,
            error_status: None,
            blocked: None,
            blocked_material: None,
            blocked_track: None,
            refused_obstacle: None,
            gesture_stop: None,
            press_mods: egui::Modifiers::NONE,
            last_edit: None,
            last_band: None,
            paste_names: None,
            tl_hover_row: None,
            preset_save: None,
            settings_win: None,
            program_win: false,
            program_lit: None,
            loud: Default::default(),
            track_win: None,
            seq_name: None,
            multicam_create: None,
            mc_viewer: None,
            mc_any_cache: (None, false),
            mc_piece_cache: (None, false),
            publish_dialog: None,
            published_win: None,
            nest_path: Vec::new(),
            reel_bands: std::collections::HashMap::new(),
            reel_regions: std::collections::HashMap::new(),
            shared_warned: Default::default(),
            pending_drop: None,
            presets: Default::default(),
            presets_reported: false,
            dir_sync_warned: false,
            statusbar_rect: egui::Rect::NOTHING,
            status_line_shown: (String::new(), HintKind::Idle),
            timeline_rect: egui::Rect::NOTHING,
            notices: std::collections::VecDeque::new(),
            notices_unread: 0,
            notices_open: false,
            wand_said: std::collections::HashSet::new(),
            ffmpeg_ui: Default::default(),
            sw_render: None,
            perf: PerfState::new(),
            preview_key: None,
            geom_drag: None,
            geom_ctl: Self::default_geom_mode(None),
            geom_ctl_drawn: false,
            mask_ctl: None,
            mask_ctl_drawn: false,
            wand_path_memo: None,
            wand_draw_memos: Vec::new(),
            preview_content: 0,
            preview_project: 0,
            preview_device: 0,
            incomplete_since: None,
            preview_catching_up: 0,
            last_compose_retry: std::time::Instant::now(),
            preview_asked: None,
            preview_current: false,
            compose_grace: COMPOSE_GRACE,
            compose_retry_epoch: 0,
            compose_retry_gap: COMPOSE_RETRY_MIN,
            thumb_textures: HashMap::new(),
            thumb_lru: std::collections::VecDeque::new(),
            model_rev: 0,
            coverage_cache: Default::default(),
            names_cache: Default::default(),
            uses_cache: Default::default(),
            warp_cache: Default::default(),
            tl_facts: Default::default(),
            bin_list: Default::default(),
            reel_previews: Default::default(),
            reel_textures: HashMap::new(),
            event_paint: None,
            event_passes: 0,
            hover_frame: None,
            composites: 0,
            complete_composites: 0,
            reel_hash_cache: (None, Arc::new(HashMap::new())),
            start: Default::default(),
            media_swaps: 0,
            copies_ui: Default::default(),
        };
        // loop region of a loaded project — into the player at once (previously
        // sync happened only in on_region_changed, i.e. only on an EDIT of the region —
        // a loaded loop did not loop at all)
        {
            let p = app.model.project();
            let region = p
                .region
                .filter(|_| p.loop_enabled)
                .map(|r| kt_time::TickRange::new(r.start, r.end));
            app.player.set_loop_region(region);
        }
        // import/conversion remarks — to the user (bell)
        for n in notices {
            app.note(n);
        }
        // plugins this build lacks (plugin-api-stage1, D3): kept in the file and passed through by the
        // engine — said once per id, with the places they sit on
        for (id, places) in plugin_places_text(app.model.doc().missing_plugins()) {
            app.warn(crate::tf!(k::msg::PLUGIN_MISSING, id, places));
        }
        // a setting of a newer build (found-defects 49): kept, and the picture here is without it
        for ((family, id), places) in plugin_places_text(app.model.doc().newer_settings()) {
            let name = kt_model::PluginSlot::new(family, &id).map_or(id, |p| p.manifest().ui.name.to_string());
            app.warn(crate::tf!(k::msg::NEWER_SETTINGS, name, places));
        }
        // KT_PREVIEW_SIZE=WxH — the preview's size without the menu (measurements)
        if let Some((w, h)) = std::env::var("KT_PREVIEW_SIZE")
            .ok()
            .and_then(|s| Some((s.split_once('x')?.0.parse().ok()?, s.split_once('x')?.1.parse().ok()?)))
        {
            app.player.set_preview_quality(kt_media::Quality::new(w, h));
        }
        // KT_AUTOPLAY=1 — play at once (perf debugging without input)
        if std::env::var_os("KT_AUTOPLAY").is_some() {
            app.follow_playhead = true;
            app.player.play();
        }
        // restoration of viewport/cursor (item 13, v1: fromJson)
        app.ui_passthrough = ui_state.clone();
        if let Some(ui) = ui_state {
            // first tpp (unified limits, item 17), then view_start — previously
            // view_start was clamped by the still-default tpp
            app.ticks_per_px =
                ui.ticks_per_px.clamp(crate::timeline::TPP_MIN, crate::timeline::TPP_MAX);
            app.view_start = ui.view_start.max(-40.0 * app.ticks_per_px);
            app.player.seek(Tick(ui.cursor.max(0)));
            // lane order from R.35 comes in the model; ui.lane_order is a
            // legacy input, carried over by the format reader
            app.bin_free = ui.bin_free; // item 7 round 8
            app.bin_layout =
                ui.bin_layout.iter().map(|(id, x, y)| (*id, egui::pos2(*x, *y))).collect();
            app.bin_groups = ui.bin_groups;
            // axis lock of the graphs (R.40 item 15): the file holds the INVERSE, so that
            // the serde default `false` means the lock is on
            app.auto_axis_linked = !ui.auto_axis_unlinked;
            app.geom_ctl = crate::geomctl::GeomMode::from_u32(ui.geom_controls);
            if ui.meters_w > 0.0 {
                app.meters_w = ui.meters_w.clamp(METERS_W_MIN, METERS_W_MAX);
            }
        }
        // R.49 item 360: the user’s workspace is stronger than what lies in a
        // foreign file. An empty store (first launch after the move)
        // keeps the values from the file — migration without a single line of code.
        app.workspace = crate::user_store::load_workspace();
        // showing the frame — a property of the workspace (R.67): the default is on,
        // switching it off is remembered between launches.
        app.geom_ctl = Self::default_geom_mode(app.workspace.geom_controls);
        if app.workspace.meters_w > 0.0 {
            app.meters_w = app.workspace.meters_w.clamp(METERS_W_MIN, METERS_W_MAX);
        }
        if let Some(v) = app.workspace.view_of(Some(path)) {
            app.ticks_per_px =
                v.ticks_per_px.clamp(crate::timeline::TPP_MIN, crate::timeline::TPP_MAX);
            app.view_start = v.view_start.max(-40.0 * app.ticks_per_px);
            app.player.seek(Tick(v.cursor.max(0)));
        }
        app.begin_load();
        Ok(app)
    }

    /// Remember the workspace. Called where the program already writes:
    /// on project save and on exit — it does not need its own schedule.
    pub(crate) fn save_workspace(&mut self) {
        if let Some((path, w)) = self.workspace_now() {
            crate::user_store::save_workspace_at(&path, &w);
        }
    }

    /// The workspace as it is now and the file it goes to; `None` — the file is newer than this build.
    fn workspace_now(&mut self) -> Option<(std::path::PathBuf, crate::user_store::Workspace)> {
        // a file newer than our build — we do not touch it, but we must not stay silent:
        // otherwise panel widths “are not remembered” without any explanation
        if self.workspace.is_readonly() {
            let p = self
                .workspace_file
                .clone()
                .unwrap_or_else(|| crate::user_store::store_dir().join("workspace.json"));
            self.warn(crate::tf!(k::msg::WORKSPACE_READONLY, p.display()));
            return None;
        }
        self.workspace.meters_w = self.meters_w;
        self.workspace.set_view(
            self.project_path.as_deref(),
            crate::user_store::ProjectView {
                view_start: self.view_start,
                ticks_per_px: self.ticks_per_px,
                cursor: self.player.transport.playhead().0,
            },
        );
        let path = self.workspace_file.clone().unwrap_or_else(crate::user_store::workspace_path);
        Some((path, self.workspace.clone()))
    }

    #[cfg(test)]
    pub(crate) fn ui_state_for_test(&self) -> kt_model::UiState {
        self.ui_state()
    }

    /// Individual row height (R.38 item 11). `None` — reset to the
    /// computed one. From R.62 the height lives ON THE TRACK and goes through undo
    /// together with the name: there are no longer three parallel property vectors.
    pub fn set_row_height(&mut self, key: (kt_model::LaneKind, u32), h: Option<f32>) {
        let Some(t) = self.model.project().track_at(key.0, key.1) else { return };
        let (id, mut props) = (t.id, t.props());
        props.height = h.unwrap_or(0.0);
        if props != t.props() {
            self.apply(Command::SetTrackProps { id, props });
        }
    }

    /// Row heights for the frame geometry: `(kind, number, px)`.
    pub fn row_heights(&self) -> Vec<(kt_model::LaneKind, u32, f32)> {
        let p = self.model.project();
        p.rows()
            .into_iter()
            .filter_map(|(k, l)| {
                p.track_at(k, l).filter(|t| t.height > 0.0).map(|t| (k, l, t.height))
            })
            .collect()
    }

    /// REFUSAL OF A COMMAND to the person (rule 16): impossibility is an error with a
    /// reason and an address, not a faded hint.
    ///
    /// The track lock NAMES the TRACK and the place where to remove it: before R.62
    /// such a refusal would come as English text of the model's error in a
    /// routine status line — “pressed and nothing happened”.
    pub(crate) fn refuse_command(&mut self, e: &kt_model::CommandError) {
        if let kt_model::CommandError::TrackLocked(id) = e {
            let name = self
                .model
                .project()
                .rows()
                .into_iter()
                .find(|(k, l)| self.model.project().track_at(*k, *l).map(|t| t.id) == Some(*id))
                .and_then(|(k, l)| {
                    self.model.project().track_at(k, l).map(|t| t.label(l))
                })
                .unwrap_or_default();
            self.blocked_track = Some((*id, std::time::Instant::now()));
            self.refuse(crate::tf!(k::track::LOCKED, name));
            return;
        }
        self.note(e.to_string());
    }

    /// Toggle the track badge (R.62) — ONE body for the badge, menu item
    /// and hotkey (rule 17). FX opens the chain editor:
    /// “enable the chain” without a chain is pointless.
    pub fn toggle_track_badge(&mut self, id: kt_model::TrackId, badge: crate::timeline::TrackBadge) {
        use crate::timeline::TrackBadge as B;
        let Some(t) = self.model.project().track(id) else { return };
        if badge == B::Fx {
            self.open_track_fx(id);
            return;
        }
        let mut props = t.props();
        match badge {
            B::Mute => props.mute = !props.mute,
            B::Solo => props.solo = !props.solo,
            B::Lock => props.lock = !props.lock,
            B::Fx => unreachable!("FX opens the editor above"),
        }
        self.apply(Command::SetTrackProps { id, props });
    }

    /// The track that the key looks at (R.62). We have no “selected track”:
    /// EVENTS are selected, so the target is the track of the selected event, and without
    /// a selection — the row under the pointer (the one the badges highlight).
    /// The body is one, shared with the menu and the badge:
    /// `toggle_track_badge` (UI rule 17).
    pub fn key_target_track(&self) -> Option<kt_model::TrackId> {
        let (kind, lane) = self
            .selected
            .iter()
            .copied()
            .find_map(|id| self.model.clip(id).map(kt_model::lane_key))
            .or(self.tl_hover_row)?;
        self.model.project().track_at(kind, lane).map(|t| t.id)
    }

    /// Row caption: the track name or the formula V1/A1/M1/C1.
    /// A row's label by the style's names (controls-preset-look D1): ours is the row's name or V1/A1; Prefixed puts
    /// V1/A1 before a name the person gave; Numbers counts the event rows in one sequence, 1, 2, 3, the name after it.
    /// Morph and camera rows keep their own labels in every style.
    pub fn row_label(&self, kind: kt_model::LaneKind, lane: u32) -> String {
        use crate::controls::RowNames;
        let p = self.model.project();
        let own = p.track_label(kind, lane);
        let named = p.track_at(kind, lane).is_some_and(|t| !t.name.is_empty());
        let events = matches!(kind, kt_model::LaneKind::Video | kt_model::LaneKind::Audio);
        let with_name = |head: String| if named { format!("{head} {own}") } else { head };
        match self.start.controls.choice.look.names {
            RowNames::Own => own,
            _ if !events => own,
            RowNames::Prefixed => with_name(kt_model::lane_label(kind, lane)),
            RowNames::Numbers => {
                let n = p
                    .rows()
                    .into_iter()
                    .filter(|(k, _)| matches!(k, kt_model::LaneKind::Video | kt_model::LaneKind::Audio))
                    .position(|r| r == (kind, lane))
                    .map_or(lane + 1, |i| i as u32 + 1);
                with_name(n.to_string())
            }
        }
    }

    /// Visible window of the main timeline in ticks (R.38 item 14): by it the
    /// automation graph builds its axis while the lock is not removed. One
    /// function for all windows with curves — otherwise the slot’s, the camera’s and the transition’s
    /// zoom would drift apart, as their key editors once did.
    pub fn tl_view(&self) -> (kt_time::Tick, kt_time::Tick) {
        let w =
            self.tl_geom.as_ref().map(|g| g.rect.width() as f64 * g.tpp).unwrap_or(10.0 * 90_000.0);
        let s = self.view_start;
        (kt_time::Tick(s.max(0.0) as i64), kt_time::Tick((s + w) as i64))
    }

    /// Viewport snapshot for writing into the project (item 13).
    fn ui_state(&self) -> kt_model::UiState {
        // Fields of the WORKSPACE (view and meter width) return to the file
        // as they came (R.49, item 360): their own live in user_store.
        let keep = self.ui_passthrough.clone().unwrap_or_default();
        kt_model::UiState {
            view_start: keep.view_start,
            ticks_per_px: keep.ticks_per_px,
            cursor: keep.cursor,
            lane_order: Vec::new(), // row order lives in the model (R.35)
            bin_free: self.bin_free,
            bin_layout: self.bin_layout.iter().map(|(id, p)| (*id, p.x, p.y)).collect(),
            bin_groups: self.bin_groups.clone(),
            meters_w: keep.meters_w,
            // names and heights of tracks since R.62 live on object tracks
            // (model, undo); only legacy read inputs remained in `ui`
            lane_names: Vec::new(),
            lane_heights: Vec::new(),
            auto_axis_unlinked: !self.auto_axis_linked,
            geom_controls: self.geom_ctl.as_u32(),
        }
    }

    /// Full frame drawing. Moved out of `eframe::App::ui` so that the
    /// layout harness test can call it (rule item 9 round 8: layout and
    /// interactions are checked by egui_kittest, not only by a screenshot).
    pub(crate) fn draw_all(&mut self, ui: &mut egui::Ui) {
        // the UI thread posts jobs and reads answers: a blocking call on it is counted (one-scheduler)
        kt_time::block::mark(kt_time::block::role::UI);
        // what this frame costs, by stage (ui-frame-cost): Diagnostics and the load watch read it
        let _frame_cost = crate::frame_cost::span(crate::frame_cost::Stage::Frame);
        // the device's words reach the player on this frame (video-device-recovery D6): a loss
        // at rest lands here — the wake asked this frame — not at the first click (row 1207).
        // In draw_all, not in `eframe::App::ui`: the harness draws the same body, and its
        // frames must carry the read the same way (the bench counters' own reason)
        self.note_video_losses();
        // the machine that rebuilds (video-device-recovery D2): stepped on the same body the
        // harness draws — a loss met here runs its first attempt at once, without a click
        self.step_video_recovery(ui.ctx());
        // the wand's bell (wand-follow 4.5): a wand the pass finds not followed or stopped is said
        // once here, with the way in — the person is not looking at it
        self.wand_bell_watch();
        // LIVE BENCH COUNTERS (R.68) sit here, not in `ui()`: a frame is
        // the drawing, and the harness draws it with the same body, bypassing
        // `eframe::App::ui`. Counting in `ui()` would mean “in the product there are frames,
        // in the test there are not” — the counter guard would check the wrong thing.
        crate::bench::tick();
        self.key_clock.begin_frame();
        // the cadence of a play counts from here: a wake or a repaint asked before one period is out lands on the next
        // frame (found-defects 1177)
        crate::wake::frame_began(self.key_clock.frame_at);
        if crate::bench::enabled() {
            let causes = crate::wake::note_causes(ui.ctx());
            let input = ui.ctx().input(|i| !i.events.is_empty());
            crate::wake::note_play_frame(self.key_clock.frame_at, self.player.transport.is_playing(), input, ui.ctx().current_pass_index(), &causes);
        }
        // one gesture's click count before any widget reads it (found-defects 817)
        crate::clicks::begin_frame(ui.ctx());
        if crate::bench::enabled() {
            let events = ui.ctx().input(|i| i.events.len());
            crate::bench::note_inputs(events as u64);
            if events == 0 {
                crate::bench::note_rest_frame(ui.ctx());
            }
        }
        // Telemetry through its one door (telemetry-identify-activity, D5): the first frame
        // starts the session, every later one is a few atomics. The first-start notice once —
        // it lists what is sent and what is NOT sent and says where it is switched off (rule 19).
        let playing = self.player.transport.is_playing();
        crate::telemetry::signal(crate::telemetry::Signal::Frame { ctx: ui.ctx(), playing });
        self.journal_playback(playing);
        // The bell only: no status-line headline, no window (owner, 2026-10-28).
        if self.telemetry.as_ref().is_some_and(|t| t.take_notice()) {
            let details = Some(crate::telemetry::notice_details());
            self.push_notice_with(Severity::Info, crate::telemetry::notice_text(), details);
        }
        // The daily new-version check (update-check): started once per process on the first
        // frame; the answer comes back from its thread with ONE repaint. A newer release is one
        // notice in the bell — never a window at start (the owner's words) — and the title word.
        if let Some(u) = self.update.clone() {
            if !u.has_started() {
                let ctx = ui.ctx().clone();
                let today = crate::update_check::utc_day(std::time::SystemTime::now());
                u.start(&today, Box::new(move || ctx.request_repaint()));
            }
            if let Some(new) = u.take_notice() {
                self.push_notice(Severity::Info, crate::update_check::notice_text(&new, u.own()));
            }
        }
        let ctx = ui.ctx().clone();
        // Loss of the video GPU executor in the middle of a session (DeviceLost): the notice
        // with the button, said once per loss by the recovery machine's step (item 2 R.29,
        // t185; video-device-recovery D2/D3) — the step ran at the head of this frame
        // The root Ui that eframe hands out is framed by default 8 px —
        // because of them the WHOLE interface did not reach the window edges (complaint, item 3
        // round 9, about the “meters’ indent on the right” — in fact each
        // panel was indenting). We work on the full content_rect.
        let mut root =
            ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()).layout(*ui.layout()));
        let ui = &mut root;
        // project name — in the window title (item 19 round 6), not every frame
        // name WITHOUT extension (item 5 round 12: “.ktproj” is clear anyway) and build
        // version: in debug the full vYY.MM.DD-hash, in release the short ktYY.MM; a newer
        // release adds a short word after the version (update-check, owner 2026-10-27)
        self.title_outdated = self.update.as_ref().is_some_and(|u| u.is_outdated());
        let title = format!(
            "{}{} — {}{}{}",
            self.project_path
                .as_ref()
                .and_then(|p| p.file_stem().map(|n| n.to_string_lossy().to_string()))
                .unwrap_or_else(|| tr(k::win::UNTITLED).to_string()),
            if self.dirty_content { " *" } else { "" },
            kt_version::display(),
            if self.title_outdated { " " } else { "" },
            if self.title_outdated { tr(k::update::OUTDATED) } else { "" }
        );
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        // A CLICK OUTSIDE A FIELD GIVES UP FOCUS — one rule for the whole program
        // (R.63 item 4), and it stands BEFORE the keys are read.
        //
        // egui gives up focus from a `TextEdit` only on Esc, Tab, another focusable widget,
        // or its disappearance. The timeline, the preview and the toolbar are not focusable
        // (`Sense::click_and_drag`), so a click on them did NOT drop focus, and
        // `handle_keys` entirely returned on `egui_wants_keyboard_input()`. In the owner’s words:
        // “however I poke at the rest of the interface, pressing Space does not lead to pause…
        // until I close the effect window.”
        // The rule is one for the whole program on purpose:
        // in each window separately the next agent would forget it
        // (rule 17).
        self.surrender_focus_on_outside_click(&ctx);
        // the main window's own layer over its panels, under every window (window-chrome D1): a
        // layer egui does not know as an area is painted in no promised order and hit under the panels
        egui::Area::new(under_windows().id)
            .order(under_windows().order)
            .fixed_pos(egui::Pos2::ZERO)
            .constrain(false)
            .fade_in(false)
            .sense(egui::Sense::hover())
            .show(&ctx, |_| {});
        // an area registered before the panels' root (egui's areas forgotten inside a frame, as the live
        // rig does) would stay under the panels for good: the order is said each frame
        ctx.move_to_top(under_windows());
        // the windows of the previous frame, top last: Esc picks from them (shared-window-shell)
        self.shell_seen = crate::window_shell::begin_frame(&ctx);
        // what a detached window may show moved: its OS window is asked one repaint, never one per frame
        // (detached-windows D2). Playing, the playhead is not in it: an effects window over a static chain stays still.
        {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            let playing = self.player.transport.is_playing();
            (self.model.revision(), &self.selected, self.notices.len(), playing).hash(&mut h);
            // on a pause: the playhead, and the news of background work a window may show (picker cells, thumbnails).
            // Playing, the news ticks with every composed preview frame and that work is paused anyway: in the stamp
            // it painted a detached window with every frame of the main one (found by the live `detached`)
            if !playing {
                (self.player.transport.playhead().0, crate::wake::news()).hash(&mut h);
            }
            crate::window_shell::set_stamp(&ctx, h.finish());
            // the frame the video playhead shows: a detached window that draws the playhead follows it
            let step = (90_000 / self.model.project().settings.fps.max(1) as i64).max(1);
            crate::window_shell::set_time(&ctx, (self.player.video_playhead().0 / step) as u64);
        }
        let ui_zoom = self.start.controls.ui_zoom_keys_free();
        if ctx.options(|o| o.zoom_with_keyboard) != ui_zoom {
            ctx.options_mut(|o| o.zoom_with_keyboard = ui_zoom);
        }
        self.key_clock.widen_clicks(&ctx);
        if self.sel_made.0 != self.selected {
            self.sel_made = (self.selected.clone(), self.model.project().region);
            self.marks_since.0 = ctx.cumulative_frame_nr();
        }
        // the region's own change (its hash: the frame number of its last move)
        let region_now = self.model.project().region.map_or(0, |r| (r.start.0 as u64).rotate_left(21) ^ r.end.0 as u64 ^ 1);
        if region_now != self.marks_since.1 {
            self.marks_since = (ctx.cumulative_frame_nr(), region_now);
        }
        // the detached windows' places in the live dump, while they stand out
        if crate::widgets::field_probe::on() {
            self.child_probes.retain(|id, _| crate::window_shell::window_out(&ctx, *id) == Some(true));
            for kept in self.child_probes.values() {
                crate::widgets::field_probe::note_kept(kept);
            }
        }
        self.top_window_since = self.shell_seen.last().and_then(|id| crate::window_shell::first_frame(&ctx, *id));
        self.handle_keys(&ctx);
        crate::window_shell::arm_esc(&ctx, std::mem::take(&mut self.shell_esc));
        // Speed-up by holding Space — EXACTLY once per frame (handle_keys when
        // the preview is detached is called twice, item 3 round 16).
        self.tick_space_boost(&ctx);
        self.post_stalls();
        self.post_audio_errors();
        self.handle_drops(&ctx);
        self.hover_hint = None;
        self.drop_refusal = None;
        self.no_resize_rects.clear();
        let rate = self.player.playback_rate();
        if rate.abs() > 0.01 {
            self.play_dir_back = rate < 0.0;
        }

        if self.start_frames < crate::window_frame::STARTED {
            self.start_frames += 1;
            if self.start_frames == crate::window_frame::STARTED {
                crate::window_frame::adopt_start(&ctx);
                crate::map_watch::start();
            }
            ctx.request_repaint();
        }
        self.window_was_normal |= crate::window_frame::note_normal(&ctx);
        // Item 10 round 8: the window was restored from maximized last frame —
        // now dragging may begin
        if self.pending_unmax_drag {
            self.pending_unmax_drag = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            Self::release_pointer_after_wm_grab(&ctx);
        }
        // Status bar (bottom)
        egui::Panel::bottom("status")
            .resizable(false)
            .frame(egui::Frame::new().fill(crate::theme::PANEL).inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 0,
                bottom: 1,
            }))
            .exact_size(20.0)
            .show(ui, |ui| {
                self.draw_statusbar(ui);
            });
        // The panels stand where the Layout & Controls style puts them (control-layouts). The
        // style's other arrangements add the header row: the menu and the window buttons live in
        // the bin column and the meters column, which are not at the window's top there.
        let arrangement = self.start.controls.choice.layout;
        if arrangement != Arrangement::Classic {
            self.draw_header_row(ui);
        }
        // Timeline (bottom, full width) + floating toolbar on top
        // Item 10 round 9: the timeline needs a CEILING, otherwise at small height it
        // takes everything and pushes out the header with the logo/menu and the window buttons (they
        // live inside the side columns). The smart shrinking of egui panels does not
        // break from this — only an upper limit is added.
        let tl_max = (ui.available_height() - 140.0).max(80.0);
        let timeline_frame = egui::Frame::new().fill(crate::theme::PANEL);
        match arrangement {
            Arrangement::Classic => {
                egui::Panel::bottom("timeline")
                    .frame(timeline_frame)
                    .resizable(true)
                    .default_size(300.0)
                    .max_size(tl_max)
                    .show(ui, |ui| self.draw_timeline_area(ui));
            }
            Arrangement::TimelineOnTop => {
                egui::Panel::top("timeline_top")
                    .frame(timeline_frame)
                    .resizable(true)
                    .default_size(340.0)
                    .max_size(tl_max)
                    .show(ui, |ui| self.draw_timeline_area(ui));
            }
            Arrangement::MetersBesideTimeline | Arrangement::BinBesideTimeline => {
                egui::Panel::bottom("timeline_row")
                    .frame(timeline_frame)
                    .resizable(true)
                    .default_size(340.0)
                    .max_size(tl_max)
                    .show(ui, |ui| {
                        if arrangement == Arrangement::BinBesideTimeline {
                            self.draw_bin_column(ui, false);
                        }
                        self.draw_meters_column(ui, false);
                        egui::CentralPanel::default().frame(timeline_frame).show(ui, |ui| self.draw_timeline_area(ui));
                    });
            }
        }
        // The tour's lessons (welcome-window-and-tour D2): a docked panel on the right, drawn
        // AFTER the timeline (tour-lessons-fixes D8): drawn before it, the panel narrowed the
        // timeline's toolbar row, which clipped at the panel's edge — the Loop button lesson 1
        // names was not on screen in a 1440 px window (live `lessons`, t1094)
        self.draw_lessons_panel(ui);
        // Time strip above the timeline (port of the Timeline time strip)
        // left column: media bin + performance box (port of widget_3)
        if arrangement != Arrangement::BinBesideTimeline {
            self.draw_bin_column(ui, arrangement == Arrangement::Classic);
        }
        // centre: preview + meters on the right, controls below them.
        // Frame without air: the default 8 px around the perimeter ate the space and
        // pushed the window buttons away from the corner (item 15 round 8).
        egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::theme::PANEL)).show(
            ui,
            |ui| self.draw_centre(ui, arrangement),
        );

        // ---- detached preview window (item 7 v1.4): second monitor ------------
        // show_viewport_immediate: one egui::Context for all viewports →
        // the preview texture works in a foreign window without a move; deferred is not
        // suitable (it requires Send+Sync with &mut self).
        if self.preview_detached {
            let vp = egui::ViewportId::from_hash_of("kt-preview-window");
            ctx.show_viewport_immediate(
                vp,
                egui::ViewportBuilder::default()
                    .with_title(tr(k::win::PREVIEW_TITLE))
                    .with_inner_size([960.0, 560.0]),
                |ui, _class| {
                    // input of this viewport: space/shortcuts work from the
                    // window; Esc here ONLY returns the preview (does not touch the
                    // global cascade — the main window’s region/windows do not suffer)
                    let child_ctx = ui.ctx().clone();
                    let esc = child_ctx.input(|i| i.key_pressed(egui::Key::Escape));
                    if !esc {
                        self.handle_keys(&child_ctx);
                    }
                    // without margins, black background — only the video (item 7 round 5)
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(8, 8, 10)))
                        .show(ui, |ui| {
                            self.draw_preview(ui);
                        });
                    // Esc in the preview window returns it to the main window
                    if esc || child_ctx.input(|i| i.viewport().close_requested()) {
                        self.preview_detached =
                            preview_detached_next(self.preview_detached, false, true);
                    }
                },
            );
        }

        self.sample_perf();
        let windows_cost = crate::frame_cost::span(crate::frame_cost::Stage::Windows);
        self.draw_tool_windows(&ctx);
        drop(windows_cost);
        // the static outline of the tour step's panel target, on the panels' own layer
        self.draw_lesson_outline(&ctx);
        // the poster job sleeps while something plays (invariant 6)

        // autosave (port of autosaveTimer): an unnamed project — into the
        // recovery file ~/.local/share/kinetren/ (item 20, v1).
        // item 4 round 11: it was every 4 s and on ANY edit, including region movement
        // and zoom — that is, a constant write of the whole project in the
        // UI thread. Now: once per 30 s, only from edits of CONTENT and
        // not during a gesture/playback (insurance — if quiet for more than two
        // intervals, we write anyway: losing edits is worse than a micro-freeze).
        // R.31 item 2: serialization and writing — IN THE BACKGROUND (checklist item 12
        // “background work does not get in the way”): on a big project/slow disk
        // autosave in the UI thread dropped the FPS to zero every 30 s.
        // dirty_ui/viewport shift are saved along the way too (item 5 round 11) —
        // previously this was done by a synchronous save from eframe::save every 30 s.
        // R.49 item 351: the target of the background write is the RECOVERY FILE, not the
        // user’s project (the owner’s direct decision). Only an explicit save changes the project;
        // therefore the asterisk here no longer goes out either.
        // Viewport drift (zoom/scroll) is NO LONGER a reason to write: previously it
        // rewrote the whole project every 30 seconds without a single edit.
        let due = self.autosave_rx.is_none() && self.autosave_due();
        if (self.dirty_content || self.dirty_ui) && due {
            self.last_autosave = autosave_from();
            let ui = Some(self.ui_state());
            self.model.set_ui_state(ui);
            let target = self.recovery_target();
            let project = self.model.document();
            let retained = self.retained.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            let snap_rev = self.model_rev;
            self.autosave_rx = Some((snap_rev, rx));
            let guard = self.recovery_rev.clone();
            self.recovery_written = Some(target.clone());
            let body: AutosaveBody = std::sync::Arc::new(std::sync::Mutex::new(Some(Box::new(move || {
                let out = project_text_of(&project, &retained, target.parent());
                // replacing the file — under the guard: if while we
                // were serializing a MORE RECENT snapshot landed on disk
                // (Ctrl+S), we do not write our stale one at all
                let _ = tx.send(write_project_guarded(&guard, &target, snap_rev, &out));
                crate::wake::now();
            }))));
            // on the autosave lane (one-scheduler): class `Background`, so it waits out playback; the
            // insurance write — due while playing — goes on the insurance lane, which a vote does not
            // hold (found-defects 513: it waited for the pause the insurance is there to do without)
            let lane = if self.autosave_busy() { autosave_insurance_lane() } else { autosave_lane() };
            post_autosave(lane, &body);
            self.autosave_job = Some((std::time::Instant::now(), body));
        }
        // a Background autosave held for another interval (a playback began after it was posted):
        // the insurance lane takes it; the first lane to start it writes, the other finds it taken
        if let Some((at, body)) = &self.autosave_job
            && self.autosave_rx.is_some()
            && at.elapsed().as_secs() >= self.autosave_secs
        {
            if body.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                post_autosave(autosave_insurance_lane(), body);
            }
            self.autosave_job = None;
        }
        self.poke_media_watch(ui.ctx());
        self.poll_returned_sources();
        self.poll_env_clipboard();
        // Offline analysis: take the finished, start the next one (item 372).
        // `animating` depends on `is_running()`, not on “window open” —
        // otherwise repainting would not stop after finish (repeat of t38).
        if let Some((kind, rev, res)) = self.analysis.poll(crate::analysis::spawn_default) {
            self.on_analysis_done(kind, rev, res);
        }
        // a running analysis wakes the UI itself (its progress `wake::soon`, its end `wake::now`):
        // a 120 ms repaint here held 8 frames a second through every pause of it (one-scheduler)
        // Preview of reels (R.56, item 452). Pause is not courtesy: an offline render of the
        // reel decodes files, and during playback it would take the processor
        // away from real time (invariant 6). The scheduler pauses its lane by the player's and the
        // export's votes (one-scheduler).
        if self.reel_previews.poll() {
            // a finished preview is a picture to show, NOT an edit: `dirty_ui` here made every
            // project with a reel ask "save your changes?" untouched and leave a recovery file
            // on exit (readme-shots-showcase, t1413). One repaint shows the new texture.
            ui.ctx().request_repaint();
            // Textures live exactly as long as their band: a reel evicted from the
            // LRU or made stale by an edit has no right to hold tens of megabytes in
            // video memory
            let live = &self.reel_previews;
            self.reel_textures.retain(|(k, _), _| live.get(k).is_some());
        }
        if self.reel_previews.is_running() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
        }
        // The bands of the auto-ducking (auto-ducking-by-role 3.1): the lane pauses while the
        // play or an export runs (its class); a landed curve asks for one frame to show.
        if self.bands.pump() {
            ui.ctx().request_repaint();
        }
        // Index errors — ALOUD (R.49, item 368). Four `let _ =` were silent about
        // the index not having been built, and the person saw placeholders
        // instead of waveforms without a single word about the cause. Once per address:
        // the service may retry, and the message need not be repeated.
        // a series an audio-reactive generator hears arrived: its feed holds it from now on
        // (gen-audio-reactive); the player's builder rebuilds the generators' states
        if crate::listen::service().take_fresh() {
            self.player.sync_generators(&self.model.doc_arc());
        }
        for e in self.index.take_errors() {
            if self.index_errs_said.insert(e.clone()) {
                self.warn(crate::tf!(k::msg::INDEX_FAILED, e));
            }
        }
        self.take_cache_notices();
        self.take_camera();
        self.take_saved(std::time::Duration::ZERO);
        self.take_media(std::time::Duration::ZERO);
        self.take_disk(std::time::Duration::ZERO);
        self.poll_small_files();
        self.take_lock(std::time::Duration::ZERO);
        self.take_opening(std::time::Duration::ZERO);
        if let Some((snap_rev, rx)) = &self.autosave_rx
            && let Ok(res) = rx.try_recv()
        {
            let snap_rev = *snap_rev;
            self.autosave_rx = None;
            self.autosave_job = None;
            let _ = snap_rev;
            match res {
                // The asterisk does NOT go out: the user’s work went into the recovery file,
                // while its project is still without these edits.
                Ok(SaveOutcome::Wrote { dir_synced }) => self.warn_if_dir_unsynced(dir_synced),
                // routinely and silently: so a newer snapshot has already been written
                Ok(SaveOutcome::SkippedNewerOnDisk) => {}
                Err(e) => {
                    self.recovery_written = None;
                    self.warn(crate::tf!(k::msg::AUTOSAVE_FAILED, e))
                }
            }
        }

        // offer to restore unsaved work (item 353)
        if self.recovery_open {
            let mut act: Option<u8> = None;
            let win = crate::window_shell::modal(ui.ctx(), egui::Id::new("kt_recovery"), |ui| {
                ui.set_max_width(560.0);
                crate::widgets::window_body(ui, |ui| {
                ui.heading(tr(k::ask::RECOVERY_TITLE));
                ui.add_space(6.0);
                ui.label(tr(k::ask::RECOVERY_INTRO));
                ui.add_space(6.0);
                for (i, c) in self.recovery_offer.iter().enumerate() {
                    let owner = match &c.for_project {
                        Some(p) => p.display().to_string(),
                        None => tr(k::ask::RECOVERY_UNNAMED).to_string(),
                    };
                    let label = format!("{}  —  {owner}", crate::journal::stamp_of(c.mtime));
                    if ui.radio(self.recovery_pick == i, label).clicked() {
                        self.recovery_pick = i;
                    }
                    ui.weak(c.path.display().to_string());
                }
                ui.add_space(8.0);
                // rule 19: the dialog says that the decision breaks nothing
                ui.weak(tr(k::ask::RECOVERY_NOTE));
                });
                crate::widgets::window_actions(ui, |ui| {
                ui.horizontal(|ui| {
                    // button coordinates — outward for live scenarios (R.27):
                    // the egui modal window is not searched for in the accessibility tree
                    let r = ui.button(tr(k::ask::RECOVERY_RESTORE));
                    crate::widgets::field_probe::note("ask.restore", r.rect);
                    if r.clicked() {
                        act = Some(0);
                    }
                    let r = ui.button(tr(k::ask::RECOVERY_FORGET));
                    crate::widgets::field_probe::note("ask.forget", r.rect);
                    if r.clicked() {
                        act = Some(1);
                    }
                    let r = ui.button(tr(k::ask::RECOVERY_LATER));
                    crate::widgets::field_probe::note("ask.later", r.rect);
                    if r.clicked() {
                        act = Some(2);
                    }
                });
                });
            });
            // Esc gives the safe answer: nothing is lost, the question comes back
            if win.closed() {
                act = Some(2);
            }
            match act {
                Some(0) => self.restore_recovery(self.recovery_pick),
                Some(1) => self.forget_recovery(self.recovery_pick),
                Some(2) => self.recovery_open = false,
                _ => {}
            }
        }

        // a question the program waits for an answer to (item 352). Modal window:
        // until it is answered, saving does not continue.
        if let Some(ask) = self.ask.clone() {
            let mut answer: Option<Answer> = None;
            let win = crate::window_shell::modal(ui.ctx(), egui::Id::new("kt_ask"), |ui| {
                ui.set_max_width(440.0);
                match &ask {
                    Ask::SaveOverLock { pid } => {
                        ui.heading(tr(k::ask::LOCKED_TITLE));
                        ui.add_space(6.0);
                        ui.label(match pid {
                            Some(n) => crate::tf!(k::msg::PROJECT_LOCKED_BY, n),
                            None => tr(k::msg::PROJECT_LOCKED).to_string(),
                        });
                        ui.add_space(4.0);
                        ui.weak(tr(k::ask::LOCKED_BODY));
                        // rule 19: where to replay it
                        ui.weak(tr(k::ask::LOCKED_WHERE));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button(tr(k::ask::SAVE_ANYWAY)).clicked() {
                                answer = Some(Answer::Yes);
                            }
                            if ui.button(tr(k::ask::DONT_SAVE)).clicked() {
                                answer = Some(Answer::No);
                            }
                        });
                    }
                    Ask::Unsaved(p) => {
                        ui.heading(tr(k::ask::UNSAVED_TITLE));
                        ui.add_space(6.0);
                        ui.label(tr(match p {
                            Pending::New => k::ask::UNSAVED_NEW,
                            Pending::Open | Pending::DropOpen | Pending::ImportOlder | Pending::Start => {
                                k::ask::UNSAVED_OPEN
                            }
                            Pending::Quit => k::ask::UNSAVED_QUIT,
                        }));
                        ui.add_space(4.0);
                        // rule 19: the decision commits to nothing
                        ui.weak(tr(k::ask::UNSAVED_WHERE));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let r = ui.button(tr(k::ask::SAVE_AND_GO));
                            crate::widgets::field_probe::note("ask.save_and_go", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::Yes);
                            }
                            let r = ui.button(tr(k::ask::DISCARD));
                            crate::widgets::field_probe::note("ask.discard", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::No);
                            }
                            let r = ui.button(tr(k::ask::STAY));
                            crate::widgets::field_probe::note("ask.stay", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    Ask::DropProject => {
                        ui.heading(tr(k::ask::DROP_PROJECT_TITLE));
                        ui.add_space(6.0);
                        let what = self
                            .pending_drop
                            .as_ref()
                            .map(|(p, _)| p.display().to_string())
                            .unwrap_or_default();
                        ui.label(crate::tf!(k::ask::DROP_PROJECT_BODY, what));
                        ui.add_space(4.0);
                        ui.weak(tr(k::ask::DROP_PROJECT_WHERE));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let r = ui.button(tr(k::ask::DROP_OPEN));
                            crate::widgets::field_probe::note("ask.drop_open", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::Yes);
                            }
                            let r = ui.button(tr(k::ask::DROP_INSERT));
                            crate::widgets::field_probe::note("ask.drop_insert", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::No);
                            }
                            let r = ui.button(tr(k::ask::STAY_HERE));
                            crate::widgets::field_probe::note("ask.drop_cancel", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    Ask::OverwriteRender { path } | Ask::OverwriteFrame { path } => {
                        let frame = matches!(ask, Ask::OverwriteFrame { .. });
                        ui.heading(tr(k::render::OVERWRITE_TITLE));
                        ui.add_space(6.0);
                        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        let replaces = if frame { &self.frame_save.replaces } else { &self.render_setup.replaces };
                        let (size, date) = replaces.clone().unwrap_or_default();
                        ui.label(crate::tf!(
                            k::render::OVERWRITE_BODY,
                            name,
                            crate::render_dialog::size_text(size),
                            date
                        ));
                        ui.add_space(4.0);
                        ui.weak(path.display().to_string());
                        // rule 19: where the name is chosen again
                        ui.weak(tr(if frame { k::frame::OVERWRITE_WHERE } else { k::render::OVERWRITE_WHERE }));
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let r = ui.button(tr(k::render::REPLACE));
                            crate::widgets::field_probe::note("ask.replace", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::Yes);
                            }
                            let r = ui.button(tr(k::render::OTHER_NAME));
                            crate::widgets::field_probe::note("ask.other_name", r.rect);
                            if r.clicked() {
                                answer = Some(Answer::No);
                            }
                        });
                    }
                }
            });
            // Esc gives the safe answer: nothing is lost, the question comes back
            if win.closed() {
                answer = Some(Answer::Cancel);
            }
            if let Some(a) = answer {
                self.answer_ask(a);
            }
        }

        self.draw_late_windows(&ctx);

        // ---- resize of a borderless window from the edges and corners (items 11-13 round 8) ----
        // IMPORTANT: not a widget and not at the start of the frame. A widget lost the hit test
        // to all panels (egui at equal distance gives the click to the widget registered LATER),
        // and the `drag_started` of click_and_drag came only after a shift of >6 px —
        // by then the cursor had already left the zone, and BeginResize NEVER went out.
        // Now we read the pointer directly at the end of the frame:
        // the cursor is set last
        // (it wins), and the command is sent on the press itself.
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false))
            && self.window_frame == crate::window_frame::Frame::Borderless
        {
            let win = ctx.content_rect();
            // buttons at the edges (window, menu, bell) take the press for
            // themselves — except the 2 px EDGE itself, where the resize remains,
            // including the diagonal one at the corner (item 9 round 12)
            let guarded = |slf: &Self, pos: egui::Pos2| {
                win.shrink(WIN_BORDER).contains(pos)
                    && slf.no_resize_rects.iter().any(|r| r.contains(pos))
            };
            if let Some(pos) = ctx.input(|i| i.pointer.hover_pos())
                && !guarded(self, pos)
                && !crate::eyedropper::armed()
                && let Some(dir) = resize_zone(win, pos, WIN_EDGE, WIN_CORNER)
            {
                ctx.set_cursor_icon(resize_cursor(dir));
                if ctx.input(|i| i.pointer.primary_pressed()) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                    Self::release_pointer_after_wm_grab(&ctx);
                }
            }
        }

        // the eyedropper's pick layer, over everything, and its line in the status bar
        // (chroma-key-eyedropper)
        match crate::eyedropper::overlay(&ctx) {
            Some(Err(())) => self.warn(tr(k::fx::EYEDROP_NO_SCREEN)),
            Some(Ok(())) if crate::eyedropper::armed() => {
                self.hover_hint = Some(tr(k::fx::EYEDROP_ARMED).to_string());
            }
            _ => {}
        }
        // a source dot's pick over the timeline (second-source-input D4)
        self.source_pick_frame(&ctx);
        // hint — last, over the status bar (item 1 round 9)
        self.draw_status_hint(&ctx);

        // Glow over the panels, under the windows (item 8; `v26.10` W1): the preview and the meters
        // softly “glow” beyond the borders of their panels, without hindering reading of the UI.
        if self.sw_render == Some(false) {
            let fg = ui.ctx().layer_painter(under_windows());
            // preview: a blurred texture slightly wider than the panel, very low alpha
            if let (Some(glow), true, false) =
                (self.preview_glow_id(), self.preview_rect.is_finite(), self.preview_detached)
            {
                let r = self.preview_rect.expand(28.0);
                fg.image(
                    glow,
                    r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                );
            }
            // meters: halo to the left of the panel, colour by height ZONES (item 8);
            // the right edge — exactly the left edge of the panel (item 10: previously +8 px
            // ran onto the first bar by the dB label)
            if let Some((r, _k, loud_db)) = self.meter_glow
                && loud_db > crate::meters::METER_MIN_DB + 0.5
            {
                {
                    let glow_rect = crate::meters::overlay_glow_rect(r);
                    // rows on zone boundaries: zone colour, alpha by k;
                    // above the level — fade into transparency
                    let mut mesh = egui::Mesh::default();
                    let y_of = |db: f32| -> f32 {
                        let t = (db - crate::meters::METER_MIN_DB)
                            / (crate::meters::METER_MAX_DB - crate::meters::METER_MIN_DB);
                        glow_rect.bottom() - t.clamp(0.0, 1.0) * glow_rect.height()
                    };
                    let mut push_row = |y: f32, col: egui::Color32, alpha: u8| {
                        for (x, aa) in [(glow_rect.left(), 0u8), (glow_rect.right(), alpha)] {
                            mesh.vertices.push(egui::epaint::Vertex {
                                pos: egui::pos2(x, y),
                                uv: egui::epaint::WHITE_UV,
                                color: egui::Color32::from_rgba_unmultiplied(
                                    col.r(),
                                    col.g(),
                                    col.b(),
                                    aa,
                                ),
                            });
                        }
                    };
                    // the alpha of a row — from ITS dB, not from the total loudness
                    // (item 4 round 16): a single common `k` made the whole
                    // halo flicker along the height, including the always-lit bottom
                    let stops = crate::meters::glow_stops(loud_db);
                    for &db in &stops {
                        push_row(
                            y_of(db),
                            crate::meters::zone_color(db),
                            crate::meters::glow_row_alpha(
                                db,
                                loud_db,
                                crate::meters::GLOW_OVERLAY_A,
                            ),
                        );
                    }
                    let top_col = crate::meters::zone_color(loud_db);
                    push_row((y_of(loud_db) - 30.0).max(glow_rect.top()), top_col, 0);
                    let rows = stops.len() + 1;
                    for row in 0..rows - 1 {
                        let b = (row * 2) as u32;
                        mesh.indices.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
                    }
                    fg.add(egui::Shape::mesh(mesh));
                }
            }
        }

        // Redraw ON DEMAND (item 1: unconditional 60 fps + filling the
        // texture every frame heated the system even with an empty project; egui
        // already redraws instantly on any input).
        let animating = self.player.transport.is_playing()
            || self.space_press.is_some()
            || self.space_boost.is_some()
            || self.drag.is_some()
            || self.render_job.is_some();
        // “slow down when busy” (rule 12): picker thumbnails are
        // computed in their own thread, and during playback/export it must yield
        // ...and while it has unfinished requests — we ask for frames, otherwise the
        // ready cell appears only on the next input. The gate hangs on
        // “work is ALIVE”, not on “picker is open”: an open menu has
        // no right to hold 60 fps in idle (defect t38).
        if self.fx_thumbs.pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        // At rest nothing is asked for: the tick of 4 Hz drew the whole window for nobody.
        let economy = self.start.store.start.economy_ui;
        // the meter's slow fall on a pause moves less than a pixel per step, at the decay's own
        // 25 ms: the window has no reason to redraw faster than the bar does (idle-cpu)
        let falling = self.meter.is_active().then_some(METER_FALL_STEP);
        // A gesture lands anywhere in the frame, and the panels before it have drawn already: a
        // window's Done is read after the preview under it. One more frame shows what it did; the
        // tick used to hide this. A pointer passing changes nothing a later frame would show.
        let gesture = ctx.input(|i| {
            i.events.iter().any(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)))
        });
        // what moves sets the cadence for every wake and repaint until the next frame (found-defects 1177)
        crate::wake::pace(repaint_delay(animating, economy));
        // the next frame of the cadence counts from this frame's BEGINNING (`wake::cadence`): 16 ms after its end was
        // 16 ms after the beginning plus the frame's work
        let delay = repaint_delay(animating, economy)
            .map(|_| crate::wake::cadence())
            .or(gesture.then_some(std::time::Duration::ZERO))
            .or(falling)
            .or_else(|| self.rest_wake());
        if let Some(delay) = delay {
            // as asked: egui takes its predicted frame time off a delayed request (found-defects 1177)
            crate::wake::after(&ctx, delay);
        }
        // the next frame follows this one at once: its gap is this frame's work, not a rest
        self.key_clock.animating = delay.is_some_and(|d| d <= std::time::Duration::from_millis(33));
        self.end_gestures(&ctx);
    }

    /// The window sites drawn after the panels (the effects, transitions, cameras, morpher, settings …). A
    /// detached window's child pass runs them again, and only its own draws (detached-windows D1).
    fn draw_tool_windows(&mut self, ctx: &egui::Context) {
        self.draw_search(ctx);
        self.draw_fx_editors(ctx);
        self.draw_transition_editors(ctx);
        self.draw_camera_editors(ctx);
        self.draw_morph_editors(ctx);
        self.draw_paste_names(ctx);
        self.draw_preset_save(ctx);
        self.draw_settings_window(ctx);
        self.draw_program_window(ctx);
        self.draw_prefs_window(ctx);
        self.draw_controls_window(ctx);
        self.draw_track_window(ctx);
        self.draw_seq_name(ctx);
        self.draw_multicam_create(ctx);
        // Public parameters of the composition (R.59, stage 3): name dialog,
        // the author window and the consumer windows.
        self.draw_publish_dialog(ctx);
        self.draw_published_win(ctx);
        self.draw_env_fit(ctx);
        // the field’s signal request is taken AFTER the windows are drawn — inside
        // `Window::show` the model cannot be reached (the same mechanism as
        // `hint_sink`)
        self.drain_publish_req();
        self.draw_render_dialog(ctx);
        self.draw_diagnostics(ctx);
    }

    /// The window sites drawn after the questions: the analysis, FFmpeg, welcome, Guide and notices windows.
    fn draw_late_windows(&mut self, ctx: &egui::Context) {
        // a saved frame's answer, said once (save-frame D8); the still cards' states and an automatic one's update (D13)
        self.take_saved_frame();
        self.still_frame(ctx);
        // analysis progress window (item 372). ONE for all tasks: a window for each
        // would mean a palisade of windows with a queue of a dozen files.
        if self.analysis.open {
            let mut cancel = false;
            let held = self.analysis_held();
            // a line under the bar refits the window: one that kept a smaller size from an earlier opening put the
            // line into its scroll unseen (spec-features' B2)
            let lines = self.play_measures_line().is_some() as u8
                + (self.analysis.queued() > 0) as u8
                + held.is_some() as u8;
            crate::window_shell::Shell::new(
                egui::Id::new("kt_analysis"),
                tr(k::win::ANALYSIS_TITLE),
                crate::window_shell::Kind::Progress {
                    why: "the analysis runs over a queue of files for minutes; an Esc meant for the timeline must not cancel it, and the window has its own Cancel",
                },
            )
                // above the toolbar and the status line: at -16 it covered the toolbar's right buttons (spec-features' B2)
                .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -72.0])
                .width(260.0, [200.0, 60.0])
                .refit_on(lines as u64)
                .show(ctx, |ui| {
                    // the bar spans its window: pulled wider, the progress reads finer
                    crate::widgets::window_body(ui, |ui| {
                        // the fraction written on the bar, and what holds it when it stands (UI checklist item 35, the
                        // owner's z10: "no progress bar at all… the analysis will not finish until I stop
                        // the playback... and I am not even told about it")
                        // published as SEEN: what the body's scroll clips is not there for the person (B2)
                        let r = analysis_bar(ui, self.analysis.progress(), held);
                        crate::widgets::field_probe::note("analysis.bar", r.rect.intersect(ui.clip_rect()));
                        if let Some(line) = self.play_measures_line() {
                            let r = ui.label(egui::RichText::new(line).small());
                            crate::widgets::field_probe::note("analysis.play_measures", r.rect.intersect(ui.clip_rect()));
                        }
                        if self.analysis.queued() > 0 {
                            ui.weak(crate::tf!(k::win::ANALYSIS_QUEUED, self.analysis.queued()));
                        }
                    });
                    if ui.button(tr(k::win::ANALYSIS_CANCEL)).clicked() {
                        cancel = true;
                    }
                });
            if cancel {
                self.analysis.cancel_all();
            }
        }

        // FFmpeg window (windows-build): found or not, why, Download / Locate / Rescan
        self.draw_ffmpeg_window(ctx);
        // the welcome window and the Guide (welcome-window-and-tour); the welcome window
        // waits for the FFmpeg window when FFmpeg was missing at start (D4)
        self.draw_welcome(ctx);
        self.draw_guide(ctx);

        self.draw_notices(ctx);
    }

    /// What holds the background analyses now (their lane waits while the play is short of time or a render runs): said in
    /// the window that waits on them (UI checklist item 35).
    /// While "Match the program" waits for a forward play, that play measures it too (program-loudness-levels D5).
    pub(crate) fn play_measures_line(&self) -> Option<&'static str> {
        let program = self.analysis.current() == Some(crate::analysis::AnalysisKind::Program)
            || self.analysis.waits(crate::analysis::AnalysisKind::Program);
        let forward = self.player.transport.is_playing() && self.player.playback_rate() > 0.0;
        (program && forward).then(|| tr(k::loudness::PLAY_MEASURES))
    }

    pub(crate) fn analysis_held(&self) -> Option<crate::i18n::Key> {
        // a job on the lane, waiting or working: a play alone holds it no longer, its pressure does
        // (background-during-play D3; the owner's H28: "the analysis will not finish until I stop the playback")
        self.analysis.current()?;
        if self.render_job.as_ref().is_some_and(|j| j.is_running()) {
            Some(k::win::ANALYSIS_PAUSED_RENDER)
        } else if self.player.transport.is_playing() && self.player.shared.pressure.is_up() {
            Some(k::win::ANALYSIS_PAUSED_PLAY)
        } else {
            None
        }
    }

    /// The notices window (item 18).
    fn draw_notices(&mut self, ctx: &egui::Context) {
        // notifications window (item 18)
        if self.notices_open {
            let mut open = self.notices_open;
            let win = crate::window_shell::Shell::new(
                egui::Id::new("kt_notices"),
                tr(k::win::NOTICES_TITLE),
                crate::window_shell::Kind::Tool,
            )
                .detachable("kt_notices")
                .size([460.0, 340.0], [320.0, 200.0])
                // below the title row: placed by egui in the top-right corner, its resize edge
                // (every window is resizable) covered the program's own window buttons (t129)
                .default_pos(egui::pos2(ctx.content_rect().right() - 484.0, 44.0))
                .show(ctx, |ui| crate::widgets::window_fill(ui, |ui| {
                    if self.notices.is_empty() {
                        ui.weak(tr(k::win::NOTICES_EMPTY));
                    }
                    let mut restart_asked = false;
                    let mut go_asked: Option<(kt_model::ClipId, kt_time::Tick)> = None;
                    for (i, n) in self.notices.iter().enumerate().rev() {
                        let col = match n.severity {
                            Severity::Warn => egui::Color32::from_rgb(255, 190, 120),
                            Severity::Info => egui::Color32::from_gray(200),
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.weak(&n.at);
                            ui.colored_label(col, &n.text);
                            if n.repeats > 1 {
                                ui.weak(format!("×{}", n.repeats));
                            }
                        });
                        if let Some(NoticeAction::PersistentCache) = n.action {
                            let r = ui.button(tr(k::prefs::CACHE_OPEN));
                            crate::widgets::field_probe::note("notices.persistent_cache", r.rect);
                            if r.clicked() {
                                self.start.prefs_open = true;
                                self.start.caches.show = true;
                            }
                        }
                        if let Some(NoticeAction::RestartVideoDevice) = n.action {
                            // one body with the button under the words of the preview's place
                            // (video-device-recovery D3); disabled while an attempt runs, and
                            // the hint then says why (rule 10). The loop borrows the notices:
                            // the body itself is called when it is over
                            let running = self.video_recovery.is_running();
                            let r = ui.add_enabled(
                                !running,
                                egui::Button::new(tr(k::preview::RESTART_DEVICE)),
                            );
                            crate::widgets::field_probe::note("notices.restart_device", r.rect);
                            if running {
                                crate::app::hint_into(
                                    &mut self.hover_hint,
                                    r.clone(),
                                    tr(k::preview::RESTART_HINT),
                                );
                            }
                            restart_asked |= r.clicked();
                        }
                        if let Some(NoticeAction::GoThere(clip, at)) = n.action {
                            // the wand's bell's button (task 4.5): the playhead to the frame, the
                            // event selected; the row is not opened — that is the next click's.
                            // The place's name carries the event: two findings in the bell at once
                            // (a scene of two stopped wands) are two buttons with one label
                            let r = ui.button(tr(k::win::NOTICE_GO_THERE));
                            crate::widgets::field_probe::note(&format!("notices.go_there.{}", clip.0), r.rect);
                            if r.clicked() {
                                go_asked = Some((clip, at));
                            }
                        }
                        // the rest of a long notice — collapsed until asked for
                        if let Some(d) = &n.details {
                            let r = egui::CollapsingHeader::new(tr(k::win::DETAILS))
                                .id_salt(("kt_notice_details", i, &n.at))
                                .default_open(false)
                                .show(ui, |ui| ui.label(d));
                            crate::widgets::field_probe::note("notices.details", r.header_response.rect);
                            // the open part, for the live scenario's verdict (telemetry.py)
                            if let Some(b) = &r.body_response {
                                crate::widgets::field_probe::note("notices.details_body", b.rect);
                            }
                        }
                    }
                    // the notices' borrow is over: the restart's body runs (one body with the
                    // button under the words, video-device-recovery D3)
                    if restart_asked {
                        self.restart_video_device(ui.ctx());
                    }
                    // the wand's bell's body (task 4.5): the playhead to the frame, the event selected
                    if let Some((clip, at)) = go_asked {
                        self.player.seek(at);
                        self.selected.clear();
                        self.selected.insert(clip);
                    }
                }));
            if win.closed() {
                open = false;
            }
            self.notices_open = open;
        }
    }

    /// The pass of one detached window, run by its OS window when IT asks to be painted (its input, or the stamp
    /// the main pass saw moved): the same window sites, only `target` draws (detached-windows D1, D2). The child's
    /// keys reach the program's shortcuts as the detached preview's do; whatever the main window shows changed
    /// asks it one repaint, a hover that changed nothing asks none.
    pub(crate) fn draw_detached(&mut self, ui: &mut egui::Ui, target: egui::Id, key: &str) {
        let ctx = ui.ctx().clone();
        let rev = self.model.revision();
        let playing = self.player.transport.is_playing();
        crate::clicks::begin_frame(&ctx);
        // the program's keys pressed in it go to the main window's next frame, read there as its own input (Space's
        // hold, the double press, the chords keep their one bookkeeping); its Esc and what a field takes stay here
        let typing = ctx.egui_wants_keyboard_input();
        let keys: Vec<egui::Event> = ctx.input(|i| {
            i.events
                .iter()
                .filter(|e| matches!(e, egui::Event::Key { key, .. } if *key != egui::Key::Escape) && !typing)
                .cloned()
                .collect()
        });
        let forwarded = !keys.is_empty();
        self.forwarded_keys.extend(keys);
        // its places in the main window's points: a live scenario presses them on the screen
        let shift = ctx.input(|i| {
            let root = i.raw.viewports.get(&egui::ViewportId::ROOT).and_then(|v| v.inner_rect);
            match (i.viewport().inner_rect, root) {
                (Some(me), Some(root)) => me.min - root.min,
                _ => egui::Vec2::ZERO,
            }
        });
        // the hints of what the pointer is over IN this window: `hint()` writes `hover_hint` and the shared widgets the
        // sink; both are taken after the pass and shown in the main status line (H4: the line did not change)
        let main_hint = self.hover_hint.take();
        let (news, noted) = crate::widgets::field_probe::shifted(shift, || {
            crate::window_shell::child_pass(target, || match key {
                "fx" => self.draw_fx_editors(&ctx),
                "morph" => self.draw_morph_editors(&ctx),
                "transition" => self.draw_transition_editors(&ctx),
                "camera" => self.draw_camera_editors(&ctx),
                "track_window" => self.draw_track_window(&ctx),
                "kt_program" => self.draw_program_window(&ctx),
                "kt_search" => self.draw_search(&ctx),
                "kt_notices" => self.draw_notices(&ctx),
                "kt_diag" => self.draw_diagnostics(&ctx),
                "kt_guide" => self.draw_guide(&ctx),
                "published_win" => self.draw_published_win(&ctx),
                "kt_prefs" => self.draw_prefs_window(&ctx),
                "kt_controls" => self.draw_controls_window(&ctx),
                "kt_ffmpeg" => self.draw_ffmpeg_window(&ctx),
                "project_settings" => self.draw_settings_window(&ctx),
                "kt_render_progress" => self.draw_render_dialog(&ctx),
                _ => debug_assert!(false, "a detachable window “{key}” with no site in the dispatch"),
            })
        });
        // the dump keeps this window's places between its passes (the live scenarios read them)
        if crate::widgets::field_probe::on() {
            self.child_probes.insert(target, noted);
        }
        self.drain_publish_req();
        self.end_gestures(&ctx);
        // the hint of what the pointer is over in this window stands in the main status bar (rule 10)
        let hint = crate::widgets::hint_sink::take().or_else(|| self.hover_hint.take());
        self.hover_hint = main_hint;
        let hint_moved = hint != self.child_hint;
        self.child_hint = hint;
        // under the live dump the main window writes what this pass noted
        if news || forwarded || hint_moved || rev != self.model.revision() || playing != self.player.transport.is_playing() || crate::widgets::field_probe::on() {
            crate::wake::repaint_root(&ctx);
        }
    }

    /// One gesture, one undo step (kkt-26.11.29 F6): a released button, Enter or Tab, or the focus moving to
    /// another field ends what a window's edits coalesce, AFTER this frame wrote the gesture's last value.
    fn end_gestures(&mut self, ctx: &egui::Context) {
        let vp = ctx.viewport_id();
        let rev = self.model.revision();
        if rev != self.gesture_at.1 {
            self.gesture_at = (vp, rev);
        }
        let focus = ctx.memory(|m| m.focused());
        let was = self.gesture_focus.insert(vp, focus).flatten();
        let ended = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::PointerButton { pressed: false, .. }
                        | egui::Event::Key { key: egui::Key::Enter | egui::Key::Tab, pressed: true, .. }
                )
            })
        }) || focus != was;
        if ended && self.gesture_at.0 == vp {
            self.model.end_gesture();
        }
    }

    /// When something on a clock needs a frame while nothing moves: the earliest of them. A new
    /// timed state belongs here, or it waits for the mouse. Background threads do not: they call
    /// `wake`.
    pub(crate) fn rest_wake(&self) -> Option<std::time::Duration> {
        use std::time::Duration;
        let left = |at: std::time::Instant, ttl: Duration| ttl.saturating_sub(at.elapsed());
        let ttl = Duration::from_millis(STATUS_TTL_MS);
        let plus = |d: Duration| d + Duration::from_millis(5);
        let mut wake: Vec<Duration> = Vec::new();
        wake.extend(self.status.iter().map(|(_, at)| plus(left(*at, ttl))));
        wake.extend(self.error_status.iter().map(|(_, at)| plus(left(*at, ttl))));
        wake.extend(self.blocked_track.iter().map(|(_, at)| plus(left(*at, ttl))));
        wake.extend(self.refused_obstacle.iter().map(|(_, at)| plus(left(*at, ttl))));
        // an incomplete frame: its scrim, then its next try with nothing new in the cache (with no device at all, or a
        // lost one, nothing is incomplete: nothing is asked — found-defects 1188)
        if let Some(t0) = self.incomplete_since {
            if t0.elapsed() < LOADING_SCRIM {
                wake.push(plus(left(t0, LOADING_SCRIM)));
            }
            if self.compose_retry_gap <= COMPOSE_RETRY_MAX {
                wake.push(plus(left(self.last_compose_retry, self.compose_retry_gap)));
            }
        }
        if (self.dirty_content || self.dirty_ui) && self.autosave_rx.is_none() {
            let every = Duration::from_secs(self.autosave_secs);
            wake.push(plus(left(self.last_autosave, every)));
        }
        // a held autosave's move to the insurance lane (found-defects 513)
        if let Some((at, _)) = &self.autosave_job {
            wake.push(plus(left(*at, Duration::from_secs(self.autosave_secs))));
        }
        // Diagnostics asks no frame of its own: the load watch asks one when what its graphs count moved
        // (hover-rest-2, `load_watch::diag_open`); a still program draws them once
        // the misclick guard of the FX windows ends with no input of its own
        wake.extend(self.fx_editors.iter().filter_map(|ed| {
            let left = crate::fx_thumbs::DECODE_GUARD.saturating_sub(ed.opened_at.elapsed());
            (!left.is_zero()).then(|| plus(left))
        }));
        // an automatic still waits for the rest to begin (save-frame D13)
        wake.extend(self.still_wake());
        wake.into_iter().min()
    }

    /// After a system drag/resize of the window (X11 `_NET_WM_MOVERESIZE`) the WM
    /// takes the pointer and ButtonReleased does NOT come to the application — egui
    /// forever considers the button pressed, `dragged` holds the drag widget, and the whole
    /// rest of the UI loses hovered (timeline scroll died until a click,
    /// item 28 round 7). Call right after send_viewport_cmd(StartDrag/BeginResize).
    pub(crate) fn release_pointer_after_wm_grab(ctx: &egui::Context) {
        ctx.stop_dragging();
        ctx.input_mut(|i| i.pointer = Default::default());
    }

    /// The hint line — drawn LAST in the frame, over the status bar
    /// (item 1 round 9). The status bar, drawn as a panel second, long before the buttons,
    /// so reading `hover_hint` inside it is pointless — there it is always
    /// None. A painter's layer (`under_windows` at rest, Foreground for a live line): a window drag from the status bar
    /// is not intercepted.
    fn draw_status_hint(&mut self, ctx: &egui::Context) {
        let strip = self.statusbar_rect;
        if !strip.is_finite() || strip.width() < 1.0 {
            return;
        }
        // hints of shared widgets come from the window closures (the sink
        // `widgets::hint_sink`, item 415): we take them exactly here, at the end of the
        // frame, so that the display place stays ONE (rule 10)
        if self.hover_hint.is_none() {
            self.hover_hint = crate::widgets::hint_sink::take().or_else(|| self.child_hint.clone());
        } else {
            let _ = crate::widgets::hint_sink::take();
        }
        // a project file being read says so (scheduler-followups D3): the window still shows the
        // project it had
        let opening = self.opening.as_ref().map(|o| {
            crate::tf!(k::hint::OPENING, o.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
        });
        let status =
            self.status.as_ref().map(|(m, at)| (m.as_str(), at.elapsed().as_millis() as u64));
        // an ARMED mode stands for minutes (ripple-and-trim-modes D3): its line takes the mode slot only while no message
        // is live, so a note ("Rippled events: …", the tail off the screen) wins and the line comes back when it expires
        // (spec-features B1). The gesture-bound mode lines (a drop hovering, a file being read) keep the slot over a note.
        let message_live = status.is_some_and(|(_, age)| age < STATUS_TTL_MS);
        // a mask tool armed on the preview speaks its gestures in the same slot (wand-rework D7): the words are
        // the program's state read where every mode line is read, and a hover keeps its priority over it. The
        // mask line wins the slot over the ripple's standing line: an active tool is the more present state
        let armed_mask = (!message_live)
            .then(|| {
                self.mask_ctl.as_ref().map(|e| match e.tool {
                    crate::maskctl::MaskTool::Wand => tr(k::masks::MODE_WAND),
                    crate::maskctl::MaskTool::Rect => tr(k::masks::MODE_RECT),
                    crate::maskctl::MaskTool::Ellipse => tr(k::masks::MODE_ELLIPSE),
                    crate::maskctl::MaskTool::Pen => tr(k::masks::MODE_PEN),
                    crate::maskctl::MaskTool::Edit => tr(k::masks::MODE_EDIT),
                })
            })
            .flatten();
        let armed_ripple = (!message_live && armed_mask.is_none() && self.start.ripple.on())
            .then(|| crate::tf!(k::ripple::MODE_ON, tr(self.start.ripple.name())));
        let mode = if self.dnd_hover.is_some() {
            Some(tr(k::hint::DROP_HERE))
        } else {
            opening.as_deref().or(armed_mask).or(armed_ripple.as_deref())
        };
        let blocked = self
            .gesture_stop
            .clone()
            .or_else(|| self.blocked.map(|b| self.blocked_text(b)))
            .or_else(|| {
                self.blocked_material
                    .map(|t| crate::tf!(k::tl::hint::TRIM_MATERIAL_END, format!("{:.1}", t as f64 / 90_000.0)))
            })
            .or_else(|| self.pick_refusal.clone())
            .or_else(|| self.drop_refusal.clone())
            .or_else(|| {
            self.error_status
                .as_ref()
                .filter(|(_, at)| (at.elapsed().as_millis() as u64) < STATUS_TTL_MS)
                .map(|(t, _)| t.clone())
        });
        let (text, kind) = status_line(
            blocked.as_deref(),
            self.hover_hint.as_deref(),
            mode,
            status,
            STATUS_TTL_MS,
            tr(k::hint::IDLE),
        );
        if kind != HintKind::Status
            && self
                .status
                .as_ref()
                .is_some_and(|(_, at)| at.elapsed().as_millis() as u64 >= STATUS_TTL_MS)
        {
            self.status = None;
        }
        // a refusal's line and its track's mark end by themselves too: kept past their time, the rest
        // clock gave their expiry on every frame and the window drew for good (found-defects 932)
        let expired = |at: &std::time::Instant| at.elapsed().as_millis() as u64 >= STATUS_TTL_MS;
        if self.error_status.as_ref().is_some_and(|(_, at)| expired(at)) {
            self.error_status = None;
        }
        if self.blocked_track.as_ref().is_some_and(|(_, at)| expired(at)) {
            self.blocked_track = None;
        }
        if self.refused_obstacle.as_ref().is_some_and(|(_, at)| expired(at)) {
            self.refused_obstacle = None;
        }
        let col = match kind {
            HintKind::Error => HINT_ERROR,
            HintKind::Status => egui::Color32::from_rgb(255, 210, 120),
            HintKind::Mode => egui::Color32::from_rgb(150, 215, 175),
            HintKind::Hover => egui::Color32::from_gray(205),
            HintKind::Idle => egui::Color32::from_gray(120),
        };
        // the resting line belongs to the main window, under every window; a live one answers the
        // pointer or an action, which may be inside the window that covers the strip (window-chrome D1)
        // The live line's layer is an AREA egui orders, shown every frame (kkt-26.11.29 F11): a layer it does not
        // know is painted over everything, and a menu opened down to the status bar (the toolbar's "⋯", a context
        // menu near the bottom) lay under the hint. Shown always, it never comes back to the top: a popup opened
        // later stands over it.
        egui::Area::new(egui::Id::new("status-hint"))
            .order(egui::Order::Foreground)
            .fixed_pos(strip.min)
            .interactable(false)
            .fade_in(false)
            .show(ctx, |_| {});
        let layer = if kind == HintKind::Idle {
            under_windows()
        } else {
            egui::LayerId::new(egui::Order::Foreground, egui::Id::new("status-hint"))
        };
        let painter = ctx.layer_painter(layer);
        let galley = painter.layout_no_wrap(text.clone(), egui::FontId::proportional(12.0), col);
        let x1 = strip.right() - 6.0;
        // a long hint quietly overwrites the metrics on the left — it is more important
        let plate = egui::Rect::from_min_max(
            egui::pos2((x1 - galley.size().x - 8.0).max(strip.left()), strip.top()),
            egui::pos2(x1, strip.bottom()),
        );
        painter.rect_filled(plate, 0.0, crate::theme::PANEL);
        painter.galley(
            egui::pos2(plate.left() + 4.0, strip.center().y - galley.size().y * 0.5),
            galley,
            col,
        );
        // what is ACTUALLY drawn — for the harness test (checking the internal
        // field hover_hint is useless: it is filled after the status bar)
        self.status_line_shown = (text, kind);
    }

    /// Project search palette (item 3 round 10): Ctrl+F, arrows, Enter.
    /// Esc closes it through the window shell, like every window: egui drops the field's focus
    /// on Esc at the start of the frame, so the common cascade sees the key.
    fn draw_search(&mut self, ctx: &egui::Context) {
        if !self.search_open {
            return;
        }
        let hits = search_hits(self.model.project(), &self.bin_groups, &self.search_query);
        let mut open = true;
        let mut go: Option<Hit> = None;
        let shown = crate::window_shell::Shell::new(
            egui::Id::new("kt_search"),
            tr(k::win::SEARCH_TITLE),
            crate::window_shell::Kind::Tool,
        )
            .detachable("kt_search")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, -80.0])
            // SIZED, not fitted: a fitted window measures its content when it opens — the empty
            // field — and then fills that height, so the finds that arrive with the typing were
            // laid out below its edge and never seen (readme-shots-showcase, t1414)
            .size([460.0, 320.0], [320.0, 120.0])
            .show(ctx, |ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text(tr(k::search::FIELD))
                        .desired_width(f32::INFINITY),
                );
                if !r.has_focus() && self.search_focus {
                    r.request_focus();
                    self.search_focus = false;
                }
                // every press a slow frame read moves a row (test-hygiene D2; class-walk-revision)
                let (up, down, enter) = ui.input(|i| {
                    (
                        i.num_presses(egui::Key::ArrowUp),
                        i.num_presses(egui::Key::ArrowDown),
                        i.key_pressed(egui::Key::Enter),
                    )
                });
                self.search_sel = search_step(self.search_sel, down, up, hits.len());
                ui.separator();
                // the finds fill the window: an enlarged search shows more of them (item 12)
                crate::widgets::window_fill(ui, |ui| {
                    for (i, h) in hits.iter().enumerate() {
                        let tag = match h.kind {
                            HitKind::Marker => tr(k::search::MARKER),
                            HitKind::Media => tr(k::search::MEDIA),
                            HitKind::Track => tr(k::search::TRACK),
                            HitKind::Clip => tr(k::search::CLIP),
                            HitKind::Group => tr(k::search::GROUP),
                        };
                        let sel = i == self.search_sel;
                        let text = format!("{tag}  ·  {}", h.label);
                        if ui.selectable_label(sel, text).clicked() {
                            go = Some(h.clone());
                        }
                    }
                    if hits.is_empty() && !self.search_query.trim().is_empty() {
                        ui.weak(tr(k::search::NOTHING));
                    }
                });
                if enter && let Some(h) = hits.get(self.search_sel) {
                    go = Some(h.clone());
                }
            });
        if shown.closed() {
            open = false;
        }
        // the whole window frame — the README screenshots crop by it
        if let Some(r) = &shown.response {
            crate::widgets::field_probe::note("win.search", r.rect);
        }
        if !open {
            self.search_open = false;
        }
        if let Some(h) = go {
            self.search_open = false;
            match h.kind {
                HitKind::Media => {
                    if let Some(id) = h.media {
                        self.place_media_at_cursor(id);
                    }
                }
                // group: show it in the bin — free mode and
                // the whole selection (a jump “nowhere” is useless)
                HitKind::Group => {
                    if let Some(first) = h.media
                        && let Some(gi) = self.bin_group_of(first)
                    {
                        self.bin_free = true;
                        self.bin_sel = self.bin_groups[gi].members.iter().copied().collect();
                    }
                }
                _ => {
                    self.player.seek(Tick(h.at));
                    self.pending_reveal = Some(h.at);
                    match h.clip {
                        Some(id) => self.select_only(id),
                        None => self.selected.clear(),
                    }
                }
            }
        }
    }

    /// The marker kinds the ruler shows (marker-kinds D3): the person's choice in the workspace, Speech hidden until
    /// he touches it.
    pub(crate) fn markers_shown(&self) -> Vec<kt_model::MarkerShow> {
        let hidden = |s: kt_model::MarkerShow| match &self.workspace.markers_hidden {
            Some(list) => list.iter().any(|t| t == marker_show_tag(s)),
            None => s == kt_model::MarkerShow::Speech,
        };
        kt_model::MarkerShow::ALL.into_iter().filter(|s| !hidden(*s)).collect()
    }

    /// Show or hide a kind on the ruler; remembered across projects (UI rule 23).
    pub(crate) fn set_marker_shown(&mut self, kind: kt_model::MarkerShow, on: bool) {
        let shown = self.markers_shown();
        let hidden: Vec<String> = kt_model::MarkerShow::ALL
            .into_iter()
            .filter(|s| if *s == kind { !on } else { !shown.contains(s) })
            .map(|s| marker_show_tag(s).to_string())
            .collect();
        self.workspace.markers_hidden = Some(hidden);
        self.dirty_ui = true;
    }

    /// Jump to the previous/next stop point (item 16 round 8).
    /// `far` (Shift) — at once to the start/end of the project.
    pub(crate) fn jump_stop(&mut self, forward: bool, far: bool) {
        let shown = self.markers_shown();
        let p = self.model.project();
        let pts = stop_points(p, |m| shown.contains(&m.kind.show()));
        // “end” — not only the end of the material: a marker or region boundary
        // may lie further right, and then the forward jump would drag the cursor
        // BACK (item 7 round 10)
        let end = kt_engine::export::project_range(p).0.max(pts.last().copied().unwrap_or(0));
        let cursor = self.player.transport.playhead().0;
        let at = if far {
            if forward { end } else { 0 }
        } else if forward {
            next_stop(cursor, &pts).unwrap_or(end)
        } else {
            prev_stop(cursor, &pts).unwrap_or(0)
        };
        let at = Tick(at.max(0)).align_audio_up();
        self.player.seek(at);
        // the timeline window must show the cursor (item 11 round 9); applied in
        // draw_timeline, where the current rect and zoom are known
        self.pending_reveal = Some(self.player.transport.playhead().0);
    }

    /// One frame back or forward (T11): the arrows and Ctrl+click on Back/Forward. During
    /// playback the first step pauses, then steps from where the picture stopped. The target
    /// is a frame of the fps grid: an added length from a tick between frames would give a
    /// double step, and a tick that truncated on its way through the audio frames would stick
    /// (the "Forward" of item 7 round 10).
    pub(crate) fn frame_step(&mut self, forward: bool) {
        if self.player.transport.is_playing() {
            self.player.pause();
            self.paused_at = None;
        }
        let grid = self.player.video_grid();
        let at = self.player.transport.playhead();
        // a head one audio frame short of a frame IS that frame
        let n = grid.frame_index(at + Tick(2));
        let on_grid = (grid.frame_start(n) - at).0.abs() <= 2;
        let to = match (forward, on_grid) {
            (true, _) => n + 1,
            (false, true) => n - 1,
            (false, false) => n,
        };
        self.player.seek(Tick(grid.frame_start(to).0.max(crate::timeline::CURSOR_FLOOR)).align_audio_up());
        self.pending_reveal = Some(self.player.transport.playhead().0);
    }

    /// Navigation “Back”/“Forward” with Shift = DRAG the region (item 2 round 16).
    ///
    /// Shift is the same “extend selection” modifier as in Premiere,
    /// Resolve and DAWs. Shift+A places the LEFT edge of the region at the new position,
    /// Shift+D — the right one; if there is no region yet, the second edge becomes the
    /// position BEFORE the jump, so the very first Shift+D selects the traversed
    /// stretch. The region is a “convenience”, so only `dirty_ui`.
    pub(crate) fn nav_jump(&mut self, forward: bool, far: bool, drag_region: bool) {
        let before = self.player.transport.playhead();
        self.jump_stop(forward, far);
        if drag_region {
            self.drag_region_after_step(before, forward);
        }
    }

    /// One frame back or forward, dragging the region (kkt-26.12.07 J3, F-TL-018). The first step with no region
    /// draws it from where it started; after that the edge the cursor stands on goes with it, as a text caret's
    /// selection does: a step back from the end shortens the region, a step back onto its start clears it. The
    /// jumps (Shift+A/D) keep their own rule, the edge on the step's side (t119): a jump lands far from both edges,
    /// a frame step walks one of them.
    pub(crate) fn frame_step_region(&mut self, forward: bool) {
        let before = self.player.transport.playhead();
        self.frame_step(forward);
        let at = self.player.transport.playhead();
        match self.model.project().region {
            Some(r) if r.end == before => self.model.set_region(Region::normalized(r.start, at)),
            Some(r) if r.start == before => self.model.set_region(Region::normalized(at, r.end)),
            _ => return self.drag_region_after_step(before, forward),
        }
        self.on_region_changed();
    }

    /// The region after a jump from `before`: with none, the stretch jumped over; else the edge on the step's side
    /// goes to the new position.
    fn drag_region_after_step(&mut self, before: Tick, forward: bool) {
        if self.model.project().region.is_none() {
            let at = self.player.transport.playhead();
            self.model.set_region(Region::normalized(before, at));
        }
        // the edge is placed at the NEW cursor position; the opposite edge
        // is clamped inside set_region_edge_from_cursor
        self.set_region_edge_from_cursor(!forward);
    }

    /// Zoom with buttons — anchored to the PLAYHEAD (item 26 round 7: previously it anchored
    /// the left edge of the window). The cursor stays at the same screen position; if it is outside
    /// the window — we centre it.
    pub(crate) fn zoom_at_playhead(&mut self, factor: f64) {
        let ph = self.player.transport.playhead().0 as f64;
        let w = (self.timeline_rect.width() as f64 - crate::timeline::GUTTER_W as f64).max(1.0);
        let px = (ph - self.view_start) / self.ticks_per_px; // screen position of the cursor
        let on_screen = (0.0..=w).contains(&px);
        // a manual zoom stops following (item 14 round 6) unless it is anchored at the playhead: then the view keeps it
        // where it stands, and following has nothing to undo (canvas-view D5)
        if !on_screen {
            self.follow_playhead = false;
            self.last_user_scroll = Some(std::time::Instant::now());
        }
        let px = if on_screen { px } else { w * 0.5 };
        // eased about the playhead (canvas-view D5): the timeline's frame steps it
        let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, 1.0));
        self.tl_take_view();
        self.tl_cv.zoom_by(1.0 / factor, egui::pos2(px as f32, 0.0), vp, &crate::timeline::tl_opts());
    }

    /// The timeline's canvas view takes over the view as it stands, unless it wrote it itself.
    pub(crate) fn tl_take_view(&mut self) {
        let now = (self.view_start, self.ticks_per_px);
        if self.tl_wrote != Some(now) {
            let d2 = crate::canvas_view::D2::new;
            self.tl_cv.jump_to(d2(1.0 / now.1, 1.0), d2(now.0, 0.0));
            self.tl_wrote = Some(now);
        }
    }

    /// The whole project in the view (the style's "zoom to fit"), the same limits as the wheel.
    pub(crate) fn zoom_fit(&mut self) {
        self.follow_playhead = false;
        self.last_user_scroll = Some(std::time::Instant::now());
        let end = self.model.project().clips.iter().map(|c| (c.start + c.duration).0).max().unwrap_or(0);
        let w = (self.timeline_rect.width() as f64 - crate::timeline::GUTTER_W as f64).max(1.0);
        // Frame all, eased (canvas-view D5)
        let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, 1.0));
        let d2 = crate::canvas_view::D2::new;
        let content = crate::canvas_view::DRect::new(d2(0.0, 0.0), d2(end.max(1) as f64, 1.0));
        self.tl_take_view();
        self.tl_cv.frame_all(vp, content, &crate::timeline::tl_opts(), true);
    }

    /// J, K, L (control-layouts): `dir` −1 back, 0 stop, +1 forward. A repeat in one direction
    /// doubles the speed up to the Space hold's ceiling, the other direction starts at 1×; the
    /// signed rate is the engine's own (R.57), and K gives the person's base speed back.
    fn shuttle_key(&mut self, dir: i8) {
        self.space_boost = None;
        if dir == 0 {
            self.shuttle_rate = None;
            if self.player.transport.is_playing() {
                self.player.pause();
                self.paused_at = Some(self.key_clock.frame_at);
            }
            self.player.set_playback_rate(self.base_rate);
            return;
        }
        let playing = self.player.transport.is_playing();
        let sign = dir as f32;
        let now = self.shuttle_rate.filter(|_| playing).unwrap_or(0.0);
        let next = if now * sign > 0.0 { (now.abs() * 2.0).min(SPACE_BOOST_MAX) * sign } else { sign };
        self.shuttle_rate = Some(next);
        self.player.set_playback_rate(next);
        if !playing {
            self.paused_at = None;
            self.on_play();
        }
    }

    /// Hint: a line in the bottom right of the status bar (item 16 round 7 — `hover_hint` is read by
    /// the status line; item 14 round 8: no popup). The hints go here.
    pub(crate) fn hint(&mut self, r: egui::Response, text: &str) -> egui::Response {
        if r.hovered() {
            self.hover_hint = Some(text.to_string());
        }
        // item 14 round 8: NO popups at all — the hint lives in exactly
        // one place, at the bottom right of the status line
        r
    }

    /// The hint of a control that names its key: the text is built only while hovered, the key
    /// comes from the style (rule 17: the hint says what the key really does).
    pub(crate) fn hint_key(&mut self, r: egui::Response, text: crate::i18n::Key, cmd: crate::controls::Cmd) -> egui::Response {
        if r.hovered() {
            self.hover_hint = Some(crate::tf!(text, self.start.controls.label_all(cmd)));
        }
        r
    }

    /// Transport machine Space/buttons (item 15 round 6, test 58; replaces the
    /// former rule “from pause at a region — always to the start”,
    /// by the user’s sanction):
    /// - playing → pause, cursor in place;
    /// - pause + repeat Space within DOUBLE_PAUSE_MS → “stop”:
    ///   cursor to the start of the region (or 0);
    /// - pause + Space later → resume FROM THE SAME PLACE; but with loop on and
    ///   the cursor OUTSIDE the region — from the start of the region (transport wrap
    ///   works only from inside the region).
    pub fn transport_toggle(
        playing: bool,
        pause_recent: bool,
        cursor: i64,
        region: Option<(i64, i64)>,
        loop_enabled: bool,
    ) -> TransportAction {
        if playing {
            return TransportAction::Pause;
        }
        let region = region.filter(|(s, e)| e > s);
        if pause_recent {
            return TransportAction::SeekStart(region.map(|(s, _)| s).unwrap_or(0));
        }
        match region {
            Some((s, e)) if loop_enabled && !(cursor >= s && cursor < e) => {
                TransportAction::Resume { seek: Some(s) }
            }
            // item 29 round 7: the region has been played through (auto-pause left the cursor at or past the
            // end) → Play plays the region again; otherwise resume fell into the
            // auto-pause window in the same frame and “did nothing”. Only
            // cursor >= e: playback BEFORE the region is not touched.
            Some((s, e)) if !loop_enabled && cursor >= e => {
                TransportAction::Resume { seek: Some(s) }
            }
            _ => TransportAction::Resume { seek: None },
        }
    }

    /// Speed-up by holding Space (item 3 round 16, as on YouTube): per frame dt
    /// the multiplier approaches `SPACE_BOOST_MAX`, up to a ceiling of ~2 seconds.
    ///
    /// The scheme is ANALYTIC (exponential), not explicit: `stable_dt` after an
    /// idle period comes equal to the idle redraw delay (up to 250 ms), and
    /// explicit integration overshoots the target on such steps (item 7 round 9 —
    /// exactly so the fader flew off to 400 dB).
    pub fn space_boost_step(cur: f32, dt: f32) -> f32 {
        // in SPACE_BOOST_SECS we cover 95% of the path to the ceiling
        let k = -(0.05f32.ln()) / SPACE_BOOST_SECS;
        let a = (-k * dt.clamp(0.0, 0.25)).exp();
        let next = SPACE_BOOST_MAX + (cur - SPACE_BOOST_MAX) * a;
        next.clamp(1.0, SPACE_BOOST_MAX)
    }

    /// The rise as the hold really runs it (USABILITY 3): the same exponential, whose clock
    /// starts with a smoothstep over the first second, so the speed leaves the base without
    /// a jump. Scaling dt keeps the scheme analytic: no step passes the ceiling at any dt.
    pub fn space_boost_eased(cur: f32, dt: f32, held_s: f32) -> f32 {
        let t = (held_s / SPACE_EASE_SECS).clamp(0.0, 1.0);
        Self::space_boost_step(cur, dt.clamp(0.0, 0.25) * t * t * (3.0 - 2.0 * t))
    }

    /// The fall after a release during playback: the same exponential toward the base, four
    /// times as fast as the rise ("the reset must be faster than the build-up", USABILITY 3).
    pub fn space_decay_step(cur: f32, dt: f32) -> f32 {
        let k = -(0.05f32.ln()) / (SPACE_BOOST_SECS * SPACE_DECAY_SHARE);
        let a = (-k * dt.clamp(0.0, 0.25)).exp();
        (1.0 + (cur - 1.0) * a).clamp(1.0, SPACE_BOOST_MAX)
    }

    /// The speed the held multiplier asks for: Ctrl turns the same gesture around (USABILITY 2).
    fn space_rate(&self, b: f32, reverse: bool) -> f32 {
        if reverse { -self.base_rate * b } else { self.base_rate * b }
    }

    /// Hands the multiplier to the player. Hysteresis: each set_playback_rate resets the
    /// extrapolation window of the display clock (item 14 round 14) — it must not be jerked
    /// on every hundredth.
    fn space_push_rate(&self, want: f32) {
        if boost_needs_update(want, self.player.playback_rate(), self.base_rate) {
            self.player.set_playback_rate(want);
        }
    }

    /// The speed-up frame: while space is held longer than the threshold — the speed creeps
    /// up; after a release during playback it comes back down. Called EXACTLY once per frame
    /// (not from handle_keys: that one is called twice with a detached preview and would
    /// speed up twice as fast).
    fn tick_space_boost(&mut self, ctx: &egui::Context) {
        // shuttle — a more explicit intent of the user, we do not hinder it
        if self.shuttle_override.is_some() {
            return;
        }
        // a pause by any door ends a J/L run: the next play is at the person's base speed
        if self.shuttle_rate.is_some() && (!self.player.transport.is_playing() || self.space_press.is_some()) {
            self.shuttle_rate = None;
            self.player.set_playback_rate(self.base_rate);
        }
        let dt = ctx.input(|i| i.stable_dt);
        // A HOLD IS PROVEN, never guessed (test-hygiene): this frame began SPACE_HOLD_MS after the
        // frame that read the press, and its input brought no release (`handle_keys` ran first and
        // took the press if it did). The frame's own start, not the clock now: a slow frame that
        // read a tap's press and the next one its release are 600 ms apart on a loaded machine,
        // and that tap was a "hold" which then did nothing at all.
        let past = self.space_press.is_some_and(|p| self.key_clock.frame_at.duration_since(p.at).as_millis() >= SPACE_HOLD_MS);
        if let Some(press) = self.space_press.as_mut().filter(|_| past) {
            let (reverse, steady) = (press.reverse, press.steady);
            if !press.held {
                press.held = true;
                self.space_held_s = 0.0;
                self.space_boost = Some(self.space_boost.unwrap_or(1.0));
                if !self.player.transport.is_playing() {
                    // "stood still" playback runs only while held, and the double-press
                    // window of an older pause must not catch the release's next tap
                    self.paused_at = None;
                    self.player.set_playback_rate(self.space_rate(1.0, reverse));
                    self.on_play();
                }
            }
            self.space_held_s += dt;
            // Shift at the press holds at the set speed (D1); Shift during a ramping hold keeps the speed it reached,
            // and its release ramps on from there with no new ease, the ease being the press's (D2). Shift here is the
            // frame's state: a state held over frames, not a chord
            let was = self.space_boost.unwrap_or(1.0);
            let b = if steady {
                1.0
            } else if ctx.input(|i| i.modifiers.shift) {
                was
            } else {
                Self::space_boost_eased(was, dt, self.space_held_s)
            };
            self.space_boost = Some(b);
            self.space_push_rate(self.space_rate(b, reverse));
            crate::wake::repaint(ctx);
        } else if let Some(b) = self.space_boost {
            if !self.player.transport.is_playing() {
                self.space_boost = None;
                self.player.set_playback_rate(self.base_rate);
                return;
            }
            let b = Self::space_decay_step(b, dt);
            if b - 1.0 < SPACE_DECAY_DONE {
                self.space_boost = None;
                self.player.set_playback_rate(self.base_rate);
            } else {
                self.space_boost = Some(b);
                self.space_push_rate(self.space_rate(b, false));
            }
            crate::wake::repaint(ctx);
        }
    }

    /// What to show on the LOWER (time) strip of the speed control:
    /// shuttle, and while speeding up by holding Space — the actual speed
    /// (item 3 round 16). Otherwise the speed-up goes on while the widget silently shows 1×.
    pub fn speed_temp_slider(&self) -> Option<f32> {
        if self.shuttle_override.is_some() {
            return self.shuttle_override;
        }
        if let Some(r) = self.shuttle_rate {
            return Some(rate_to_slider(r));
        }
        self.space_boost.map(|_| rate_to_slider(self.player.playback_rate()))
    }

    /// Space released (R.72). A short press = play/pause. A hold that started from pause =
    /// pause where it got to. A hold during playback = back to the base: by a decay forward,
    /// at once out of a reverse (a smooth way through zero would freeze the picture and
    /// mini-seek twice in the middle of the gesture).
    fn on_space_released(&mut self) {
        let Some(press) = self.space_press.take() else { return };
        if press.held {
            if press.from_pause {
                self.player.pause();
            }
            if press.from_pause || press.reverse {
                self.space_boost = None;
                self.player.set_playback_rate(self.base_rate);
            }
            return;
        }
        // not proven held is a tap, however late its release was read: a release read past the
        // threshold by a slow frame did nothing before, neither a tap nor a hold
        self.on_transport_toggle();
    }

    /// Single point Space/Play-Pause button (both go here).
    pub fn on_transport_toggle(&mut self) {
        let p = self.model.project();
        let region = p.region.map(|r| (r.start.0, r.end.0));
        // the two presses are read at frame starts, each up to a busy frame late: the window
        // widens by the frame this machine takes now (test-hygiene; ~16 ms on a card)
        let window = std::time::Duration::from_millis(DOUBLE_PAUSE_MS as u64) + self.key_clock.busy;
        let pause_recent = self.paused_at.is_some_and(|t| self.key_clock.frame_at.saturating_duration_since(t) < window);
        match Self::transport_toggle(
            self.player.transport.is_playing(),
            pause_recent,
            self.player.transport.playhead().0,
            region,
            p.loop_enabled,
        ) {
            TransportAction::Pause => {
                self.player.pause();
                self.paused_at = Some(self.key_clock.frame_at);
            }
            TransportAction::SeekStart(at) => {
                self.player.seek(Tick(at));
                self.paused_at = None;
            }
            TransportAction::Resume { seek } => {
                if let Some(at) = seek {
                    self.player.seek(Tick(at));
                }
                self.paused_at = None;
                self.on_play();
            }
        }
    }

    /// Every new stall episode goes to the bell with its place (M5: "if it is important it must
    /// be in notices, not somewhere in the corners"). The performance panel keeps its counter.
    fn post_stalls(&mut self) {
        let (n, head) = self.player.flight.stalls();
        if n == self.seen_stalls {
            return;
        }
        self.seen_stalls = n;
        let fps = self.model.project().settings.fps;
        let at = crate::util::format_timecode(Tick::from_audio_frames(head), fps);
        self.warn(crate::tf!(k::msg::STALL_AT, at));
    }

    /// A sound device that did not open at Play, or failed while open, goes to the bell (its
    /// thread opens it on Play, kept-mix-settle D5): the clock stands with no device, and the
    /// stall alone would not say why.
    fn post_audio_errors(&mut self) {
        if let Some(e) = self.audio.as_ref().and_then(|a| a.take_error()) {
            self.warn(crate::tf!(k::msg::AUDIO_DEVICE, e));
        }
        // a Play whose device is still opening: the time stands before its first frame by design, and past
        // DEVICE_WAIT_SAID the preview says what it waits for, where Loading is (found-defects 1176 P1)
        let waiting = self.player.transport.is_playing()
            && self.player.shared.device_waiting.load(std::sync::atomic::Ordering::Acquire);
        self.device_wait_since = waiting.then(|| self.device_wait_since.unwrap_or(self.key_clock.frame_at));
        // the play's pressure goes down a second after its last sign, also when the render thread rests (D1)
        self.player.shared.pressure.relax();
    }

    /// The preview says "Waiting for the sound device…": a Play's device has stood in its open this long.
    fn device_wait_said(&self) -> bool {
        self.device_wait_since.is_some_and(|t| self.key_clock.frame_at.saturating_duration_since(t) >= DEVICE_WAIT_SAID)
    }

    /// The Viewer on (the picture after a node) or off (fx-graph D11): the player gets the project
    /// with the event's chain cut, or the whole one again.
    pub(crate) fn set_viewer(&mut self, v: Option<crate::node_editor::Viewer>) {
        if self.viewer == v {
            return;
        }
        crate::tele_journal::record(
            crate::tele_journal::Kind::Act,
            &match &v {
                Some(v) => format!("viewer on: after {} (event {})", v.name, v.clip.0),
                None => "viewer off".to_string(),
            },
        );
        self.viewer = v;
        self.push_project_to_player();
    }

    /// Start playback from the current position (resume semantics, item 15).
    pub fn on_play(&mut self) {
        // playing is the edit's picture: the Viewer ends
        self.set_viewer(None);
        self.follow_playhead = true;
        self.player.play();
    }

    /// Region released by the mouse (end of drag). During playback the cursor
    /// is immediately moved to the start of the new region (rule “selected during
    /// play — released — we play the region”, item 4/v1-clamp).
    pub fn on_region_released(&mut self) {
        if self.player.transport.is_playing()
            && let Some(r) = self.model.project().region
            && r.end > r.start
        {
            self.player.seek(r.start);
        }
    }

    /// What names the player's project in the effect cells' keys (chain-everywhere): the model's
    /// revision and the place being edited.
    pub(crate) fn scene_rev(&self) -> u64 {
        let place = self.model.editing().map_or(0, |m| m.0.wrapping_add(1));
        (self.model.revision().wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ place).wrapping_add(self.media_swaps.rotate_left(17))
    }

    /// A media's file came back with no edit: the effect cells' scene is another one, and its sources
    /// are opened again.
    fn media_swapped(&mut self) {
        self.media_swaps += 1;
        self.fx_thumbs.forget_scene();
    }

    /// The cache folder of the current project: beside it, an untitled one's under the user's data
    /// folder (project-cache-folder D1, D4). A name only: the lanes open it.
    pub(crate) fn cache_folder(&self) -> Option<std::path::PathBuf> {
        cache_folder_of(self.project_path.as_deref())
    }

    /// The project's caches have a new place (a change of the shared folder in Preferences): the lanes and the
    /// preview go there now, what lay in `from` is carried on the index lane, as at Save As.
    pub(crate) fn rehome_caches(&mut self, from: Option<std::path::PathBuf>) {
        let (Some(p), Some(to)) = (self.project_path.clone(), self.cache_folder()) else { return };
        if from.as_ref() == Some(&to) {
            return;
        }
        if let Some(from) = from {
            self.index.carry_cache(from, to.clone(), Some(p.clone()), p.clone());
        }
        self.thumbs.set_cache(Some(to.clone()));
        if !cfg!(test) {
            self.set_persistent_cache();
        }
        let base = p.parent();
        let media = self.model.project().media.iter().map(|m| (m.id, resolve_media_path(base, &m.path))).collect();
        self.index.enqueue(Some(to), media);
    }

    /// Per-component maximum resolution over the project’s video sources
    /// (port of computeMaxSourceVideoResolution; short-lived probes).
    /// Cached variant (R.31 item 3): recomputed only on a model change.
    /// The largest video size among the project's files, as last found: finding it opens every
    /// file, so it runs on a thread when the set of files changes, and the value before answers
    /// meanwhile.
    pub fn max_source_resolution_cached(&mut self) -> Option<(u32, u32)> {
        let (key, paths, db) = self.max_source_files();
        let known = self.max_src_cache.and_then(|(_, v)| v);
        if self.max_src_cache.is_some_and(|(k, _)| k == key) {
            return known;
        }
        if let Some((k, rx)) = &self.max_src_job
            && *k == key
        {
            return match rx.try_recv() {
                Ok(v) => {
                    self.max_src_cache = Some((key, v));
                    self.max_src_job = None;
                    v
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => known,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.max_src_job = None;
                    known
                }
            };
        }
        let (tx, rx) = std::sync::mpsc::channel();
        // on the media lane (one-scheduler): it opened a thread of its own per ask
        media_lane().post(move |_| {
            let _ = tx.send(max_source_resolution_of(&paths, db.as_deref()));
            crate::wake::now();
        });
        self.max_src_job = Some((key, rx));
        known
    }

    /// The files `max_source_resolution` opens, their key and the sidecar.
    fn max_source_files(&self) -> (u64, Vec<String>, Option<std::path::PathBuf>) {
        use std::hash::{Hash, Hasher};
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        // Pseudo-sources do not take part: a generator’s “native” is the
        // reserve of detail for the decode step (GEN_NATIVE, R.52), not the
        // resolution of the material, and it has no place in “Max (by sources)”.
        let paths: Vec<String> = self
            .model
            .project()
            .media
            .iter()
            .filter(|m| !kt_model::is_pseudo_path(&m.path))
            .map(|m| resolve_media_path(base.as_deref(), &m.path))
            .collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        paths.hash(&mut h);
        (h.finish(), paths, self.cache_folder())
    }

    /// Esc cascade (item 11): windows → active drag → region+selection.
    pub fn escape_action(&mut self) {
        // 0) the Viewer: Esc gives the whole picture back first, the window stays
        if self.viewer.is_some() {
            self.set_viewer(None);
            return;
        }
        // 0) number input of speed (R.57) — it lives IN PLACE of the band, and
        // it must be closed before anything else; focus is handed over by
        // `draw_speed_control` on the next frame
        if self.speed_entry.take().is_some() {
            return;
        }
        // 0) a marker's note being typed: Esc cancels it (marker-notes), nothing else moves
        if self.marker_note.take().is_some() {
            return;
        }
        // 0) the ROLE BRUSH armed (auto-ducking-by-role D9.4, rule 38): Esc puts it down, the
        // model untouched. The brush armed later than any window or the region, so it goes first.
        if self.role_brush.take().is_some() {
            return;
        }
        // 0) an armed eyedropper: Esc puts it down, the window under it stays (chroma-key-eyedropper)
        if crate::eyedropper::cancel() {
            return;
        }
        // 0) an armed source pick: Esc puts it down, the window that armed it stays (canvas-view-and-pick D5; it read
        // Esc itself, and the cascade closed the window in the same frame)
        if self.source_pick.is_some() {
            self.cancel_source_pick();
            return;
        }
        // 0) a region or a selection made AFTER the window on top opened goes first: Esc undoes the newest state
        // (UI checklist item 36, the owner's H32). One made before it, or none, leaves the order as it was.
        let marks = self.model.project().region.is_some() || !self.selected.is_empty();
        if marks && self.top_window_since.is_some_and(|w| self.marks_since.0 > w) {
            if self.model.project().region.is_some() {
                self.clear_region_keep_loop();
            }
            self.selected.clear();
            self.selected_morph.clear();
            self.selected_camera.clear();
            return;
        }
        // 1) the window ON TOP (shared-window-shell). Not a hand-kept list: the list lost the
        // camera, transition, project settings and envelope-fit windows, and it closed by a
        // fixed priority instead of what the person sees on top. Every window is made by the
        // shell, and the shell knows which ones were drawn and in what layer order; the window
        // runs the action its kind declares (a tool closes and keeps its edits, a dialog
        // cancels). A progress window does not take Esc and is not in the list.
        if let Some(id) = self.shell_seen.pop() {
            self.shell_esc.push(id);
            return;
        }
        // 2) cancel the active drag
        if self.drag.is_some() {
            self.drag = None;
            self.snap_line = None;
            return;
        }
        // 3) clear the region and selection (loop stays armed — item 3 of round 11)
        let had = self.model.project().region.is_some()
            || !self.selected.is_empty()
            || !self.selected_morph.is_empty()
            || !self.selected_camera.is_empty();
        if self.model.project().region.is_some() {
            self.clear_region_keep_loop();
        }
        self.selected.clear();
        self.selected_morph.clear();
        self.selected_camera.clear();
        // 4) COLLAPSE THE DISCLOSURE — before leaving the reel (R.55, C5):
        // a collapsed strip costs the person less attention than leaving outward,
        // and restoring it with one gesture is cheaper.
        if !had && self.collapse_all_in_place() {
            return;
        }
        // 5) EXIT THE REEL — LAST (R.50, B3). Were it earlier,
        // “clear selection” would throw the person outward: one key
        // would do two different things, and the second one is irreversible in attention terms.
        if !had && !self.nest_path.is_empty() {
            self.leave_nest();
        }
    }

    /// Reordering of track display rows — ONE command for any kind
    /// (R.56, item 449).
    ///
    /// Before R.56 there were two: between video rows the CONTENT was moved
    /// (`reorder_lane`, batch `MoveClip`), and any other case
    /// was a “purely visual vector shift”. Because of that second branch,
    /// a video row dragged next to a morph or camera row changed
    /// its place on screen but NOT its number — that is, it stayed the same
    /// composite layer. Now the track number = the row’s rank,
    /// and the model itself renumbers the content: drag a track — you changed
    /// the edit (owner’s decision R.35), and an empty row moves
    /// just like a full one.
    pub fn reorder_rows(&mut self, from: usize, to: usize) {
        let mut rows = self.model.project().rows();
        if from == to || from >= rows.len() || to >= rows.len() {
            return;
        }
        // Rows are addressed by KEY, not by index: collapsing a band
        // (below) changes their count, and gesture indices after it would lie.
        let (a, b) = (rows[from], rows[to]);
        self.collapse_bands_for_rows();
        rows = self.model.project().rows();
        let (Some(from), Some(to)) =
            (rows.iter().position(|&k| k == a), rows.iter().position(|&k| k == b))
        else {
            // a row that belonged to a collapsed band — there is nothing left to
            // reorder, and that is more honest than moving the wrong one
            return;
        };
        let e = rows.remove(from);
        rows.insert(to, e);
        let perm = kt_model::LanePerm::from_rows(
            &rows,
            kt_model::LaneBases::of_root(self.model.project()),
        );
        if self.apply(Command::SetLaneOrder { order: rows }) {
            // names and heights live OUTSIDE undo and are addressed by the pair (kind,
            // number) — so they move with the same mapping as the content;
            // the name and height live ON THE TRACK and travel with the object —
            // there is no longer any need to move them separately (R.62)
            let _ = perm;
        }
    }

    /// Collapse the disclosure before editing ROWS, and say so
    /// (R.56, item 449).
    ///
    /// With a band open the model does not accept the order or the number of rows
    /// (`CommandError::BandsOpen`): the band lives at the tail of the numeric
    /// space, and renumbering would put its events into the wrong
    /// reels. Collapsing silently would also be wrong — the person looks for their
    /// disclosure where they left it (rule 16).
    pub fn collapse_bands_for_rows(&mut self) {
        if self.collapse_all_in_place() {
            self.note(tr(k::msg::ROWS_COLLAPSED_BAND));
        }
    }

    /// Inserting a track at a SPECIFIC place: model command, display row
    /// and NAMES at once (item 5 of round 16).
    ///
    /// Names previously did not move at all: the functions `lane_names_insert` and
    /// its adjacent ones existed and were covered by t90, but were not called
    /// from the app — after insertion the label ended up on someone else’s track.
    pub fn insert_lane_at(&mut self, kind: LaneKind, at: u32) -> bool {
        let ok = self.apply(Command::InsertTrack { kind, at, copy_props_of: None });
        ok
    }

    /// Add a track RIGHT BELOW the clicked row (item 5 of round 16: “so that
    /// the addition happens not at the very bottom, but after the track that
    /// was clicked”).
    ///
    /// The new track’s number is its RANK among the rows of its own kind (R.56,
    /// item 449). Before R.56 a row of another kind gave `at = tail`, that is
    /// the LARGEST number: the track landed at the ceiling of the screen and
    /// ended up as the BOTTOM layer of the composite — “I put video there and
    /// can’t see it” (the owner’s complaint, item 2). The order and the number are set
    /// in ONE batch, that is one undo step: there used to be two.
    pub fn insert_lane_after_row(&mut self, kind: LaneKind, after: Option<(LaneKind, u32)>) {
        self.collapse_bands_for_rows();
        let rows = self.model.project().rows();
        // rank = how many rows of this kind sit NOT BELOW the clicked one
        let at = match after.and_then(|row| rows.iter().position(|&x| x == row)) {
            Some(pos) => rows[..=pos].iter().filter(|e| e.0 == kind).count() as u32,
            None => rows.iter().filter(|e| e.0 == kind).count() as u32,
        };
        let insert = Command::InsertTrack { kind, at, copy_props_of: None };
        // The order is computed OURSELVES and put into the same batch: `lane_order_insert`
        // places the row before the next track OF ITS OWN kind, and if there is none —
        // at the very end of the list. Live check: a click on V2 with the order
        // V1,V2,A1,A2 gave V1,V2,A1,A2,V3 — exactly the “to the bottom”
        // that had been complained about.
        let mut order = rows;
        kt_model::lane_order_insert(&mut order, kind, at);
        if let Some(row) = after
            && let Some(f) = order.iter().position(|&e| e == (kind, at))
        {
            let e = order.remove(f);
            let to = order.iter().position(|&x| x == row).map(|i| i + 1).unwrap_or(order.len());
            order.insert(to, e);
        }
        self.apply_batch(vec![insert, Command::SetLaneOrder { order }]);
    }

    /// Deleting a track (item 8, the user’s decision: together with its events,
    /// one undo step). Since R.62 this is ONE model command: it removes the
    /// track’s events, shifts higher numbers down, and takes its name, height and
    /// properties with it — there are no longer three parallel tables.
    pub fn delete_lane(&mut self, kind: ClipKind, lane: u32) {
        // the model does not accept the EDIT of ROWS while a band is open (R.56)
        self.collapse_bands_for_rows();
        let lk = kt_model::lane_key_of(kind);
        if self.model.project().lanes(lk) <= 1 {
            self.note(tr(k::msg::LAST_LANE));
            return;
        }
        self.apply(Command::RemoveTrack { kind: lk, at: lane });
    }

    /// The visible timeline range in ticks (for calculating “where to look”).
    pub(crate) fn view_range_ticks(&self) -> (i64, i64) {
        let w = self.tl_geom.as_ref().map(|g| g.rect.width() as f64).unwrap_or(0.0);
        (self.view_start as i64, (self.view_start + w * self.ticks_per_px) as i64)
    }

    /// Hint text about an obstacle: inside the kind — simply “an event is in the way
    /// (highlighted)”, outside it — with the side and the distance,
    /// so that the person does not have to “scroll there by hand” (item 5 of R.28).
    pub(crate) fn blocked_text(&self, b: crate::timeline::Blocked) -> String {
        use crate::timeline::{BlockView, block_view};
        let view = self.view_range_ticks();
        let secs = |ticks: i64| format!("{:.1}", ticks as f64 / 90_000.0);
        match block_view(b.span, view) {
            BlockView::Visible => tr(k::tl::hint::CLAMPED).to_string(),
            BlockView::Left(d) => crate::tf!(k::tl::hint::CLAMPED_FAR_LEFT, secs(d)),
            BlockView::Right(d) => crate::tf!(k::tl::hint::CLAMPED_FAR_RIGHT, secs(d)),
        }
    }

    /// Dump the playback “black box” to a file next to the project
    /// (an unnamed project — into the working directory). R.28, item 10.
    pub(crate) fn save_flight_log(&mut self) {
        let path = match &self.project_path {
            Some(p) => p.with_extension("ktflight.log"),
            None => std::path::PathBuf::from("kt-flight.log"),
        };
        let text = self.player.flight.dump();
        self.disk_write(
            move || std::fs::write(&path, text).map(|()| path.display().to_string()),
            |app, done| match done {
                Ok(path) => app.note(crate::tf!(k::msg::FLIGHT_SAVED, path)),
                Err(e) => app.warn(e.to_string()),
            },
        );
    }

    pub fn note(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        // warnings and refusals reach the telemetry journal through `kt-app.log`; a plain notice here
        crate::tele_journal::record(crate::tele_journal::Kind::Log, &format!("notice: {text}"));
        self.push_notice(Severity::Info, text.clone());
        self.status = Some((text, std::time::Instant::now()));
    }

    /// Refusal: an impossible action is shown as an ERROR, not as a faded
    /// hint (rule 16) — in red in the status line, into the log and into the
    /// retrospective.
    pub fn refuse(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        crate::journal::log("REFUSE", &text);
        self.push_notice(Severity::Warn, text.clone());
        self.error_status = Some((text, std::time::Instant::now()));
    }

    /// Warning notification: to the status bar and to the retrospective (item 18).
    pub fn warn(&mut self, msg: impl Into<String>) {
        let text = msg.into();
        // to the log — so that the complaint “it said something and then vanished” has an address
        crate::journal::log("WARN", &text);
        self.push_notice(Severity::Warn, text.clone());
        self.status = Some((text, std::time::Instant::now()));
    }

    /// [`Self::warn`] for a notice with a button under it (video-device-recovery D3): the
    /// loss's and the giving-up's notices carry `NoticeAction::RestartVideoDevice`.
    fn warn_action(&mut self, msg: impl Into<String>, action: NoticeAction) {
        let text = msg.into();
        crate::journal::log("WARN", &text);
        self.push_notice_action(Severity::Warn, text.clone(), action);
        self.status = Some((text, std::time::Instant::now()));
    }

    /// Say ONCE per session that this file system’s directory is not flushed:
    /// the file is in place, but on power loss the rename itself may be lost
    /// (exFAT, network shares, non-unix).
    /// Write the recovery file RIGHT NOW, synchronously. Called where
    /// there will be no background thread anymore: `on_exit` and (item 354) `Drop`. The outcome goes
    /// to the log: there is no window, and there is no one to show it to.
    pub(crate) fn write_recovery_now(&mut self) {
        let target = self.recovery_target();
        let json = self.project_text(&self.model.document(), target.parent());
        match write_project_guarded(&self.recovery_rev, &target, self.model_rev, &json) {
            Ok(SaveOutcome::Wrote { dir_synced }) => {
                self.recovery_written = Some(target);
                if !dir_synced {
                    crate::journal::log("WARN", "recovery write: directory sync unsupported");
                }
            }
            Ok(SaveOutcome::SkippedNewerOnDisk) => {}
            Err(e) => crate::journal::log(
                "WARN",
                &format!("recovery write failed: {} ({e})", target.display()),
            ),
        }
    }

    /// Look for unsaved work and offer it. Called at startup and
    /// from the menu item: the mechanism must work AGAIN (rule 14), not
    /// only once at launch.
    pub fn offer_recovery(&mut self, quiet: bool) {
        let project = self.project_path.clone();
        self.disk_project(
            move || recovery_candidates(project.as_deref()),
            move |app, list| app.offer_recovery_list(list, quiet),
        );
    }

    pub(crate) fn offer_recovery_list(&mut self, list: Vec<RecoveryCandidate>, quiet: bool) {
        self.recovery_offer = list;
        self.recovery_pick = 0;
        self.recovery_open = !self.recovery_offer.is_empty();
        if self.recovery_offer.is_empty() && !quiet {
            self.note(tr(k::msg::RECOVERY_NONE));
        }
    }

    /// Take the work from the recovery file INTO THE EDITOR. The source file
    /// is not touched: recovery can be repeated (changed your mind, cancelled, opened
    /// the wrong candidate), and only the user has the right to destroy the source of
    /// unsaved work.
    pub fn restore_recovery(&mut self, i: usize) {
        let Some(c) = self.recovery_offer.get(i).cloned() else { return };
        // the file is read on the media lane (scheduler-followups D3)
        self.ask_open(c.path.clone(), OpenThen::Recovery(c), None);
    }

    /// The body of `restore_recovery` once its file is read.
    fn restore_recovery_text(&mut self, c: RecoveryCandidate, text: String) {
        match parse_project_text(&c.path, text) {
            Ok((project, retained, notices)) => {
                // THE EDITOR IS BUILT FROM THE RECOVERY, as an Open builds it (render-crash-and-
                // recovery D6). Swapping only the model left the player with the previous
                // document's sources at the same media numbers — the owner's restored edit played
                // the lesson's SMPTE bars and noise — and kept that document's name, lock and
                // save target (`lesson-5`).
                // the media paths are absolute already (`load_project_file`); the index lives
                // next to the project, or next to the unnamed recovery in the data directory —
                // the same body as an Open, so placeholders, the watchdog and the bell work
                crate::telemetry::signal(crate::telemetry::Signal::ProjectOpened(OpenHow::Recovery, &project));
                crate::tele_journal::project_act("project recovered", c.for_project.as_deref());
                let home = c.for_project.clone().unwrap_or_else(|| c.path.clone());
                let mut app = match Self::open_loaded(&home, project, retained, Vec::new()) {
                    Ok(a) => a,
                    Err(e) => {
                        self.warn(crate::tf!(k::msg::RECOVERY_FAILED, c.path.display(), e));
                        return;
                    }
                };
                app.project_path = c.for_project.clone();
                // the drop barrier travels (off only in the harness and the live bench)
                app.recovery_on_drop = self.recovery_on_drop;
                // the document being replaced must not write ITS recovery over the one restored
                if self.recovery_target() == c.path {
                    self.recovery_on_drop = false;
                }
                self.replace_with(app);
                if let Some(p) = c.for_project.clone() {
                    // after the swap: the replaced editor's lock on the same file is gone
                    self.claim_project_later(&p);
                }
                // the work is IN THE EDITOR and nowhere else: the asterisk stays lit until
                // the user presses Ctrl+S
                self.dirty_content = true;
                for n in notices {
                    self.warn(n);
                }
                self.note(crate::tf!(k::msg::RECOVERY_RESTORED, c.path.display()));
            }
            Err(e) => self.warn(crate::tf!(k::msg::RECOVERY_FAILED, c.path.display(), e)),
        }
    }

    /// Discard the recovery file: the work from it is not needed.
    pub fn forget_recovery(&mut self, i: usize) {
        if i >= self.recovery_offer.len() {
            return;
        }
        let c = self.recovery_offer.remove(i);
        self.remove_recovery(c.path.clone());
        if self.recovery_written.as_deref() == Some(c.path.as_path()) {
            self.recovery_written = None;
        }
        self.recovery_pick = self.recovery_pick.min(self.recovery_offer.len().saturating_sub(1));
        self.recovery_open = !self.recovery_offer.is_empty();
        self.note(crate::tf!(k::msg::RECOVERY_FORGOTTEN, c.path.display()));
    }

    /// Sync two selected events by sound (R.49, item 375).
    ///
    /// ONE BODY for both paths — the event menu item and the main menu item
    /// (rule 17: paired ways behave the same). Impossibility is shown as an ERROR,
    /// not as a faded hint (rule 16): “the index is still being built” and
    /// “the records do not match” are different causes, and both are
    /// named aloud.
    pub fn sync_selected_by_audio(&mut self) {
        let ids: Vec<kt_model::ClipId> = self.selected.iter().copied().collect();
        if ids.len() != 2 {
            self.warn(tr(k::msg::SYNC_NEED_TWO));
            return;
        }
        let (a, b) = (ids[0], ids[1]);
        let (Some(ca), Some(cb)) = (self.model.clip(a).cloned(), self.model.clip(b).cloned())
        else {
            return;
        };
        // The peak pyramids of both files must be ready. “Not ready yet” is an
        // honest refusal, not a “zero shift”: zero is indistinguishable from “they
        // already match anyway”, and the editor would believe it.
        let peaks = self.peaks.lock().unwrap();
        let (Some(pa), Some(pb)) = (peaks.get(&ca.media), peaks.get(&cb.media)) else {
            drop(peaks);
            self.warn(tr(k::msg::SYNC_PENDING));
            return;
        };
        let la: Vec<Vec<(i16, i16)>> = pa.iter().map(|(l, _)| l.clone()).collect();
        let lb: Vec<Vec<(i16, i16)>> = pb.iter().map(|(l, _)| l.clone()).collect();
        drop(peaks);
        let Some(off) = kt_media::sync::offset_from_pyramids(&la, &lb, kt_media::PEAK_BLOCK_FRAMES)
        else {
            self.warn(tr(k::msg::SYNC_NO_MATCH));
            return;
        };
        let cmds =
            match kt_model::ops::sync_by_audio_commands(self.model.project(), a, b, off.ticks) {
                kt_model::ops::SyncPlan::Move(c) => c,
                kt_model::ops::SyncPlan::AlreadyAligned => {
                    self.note(crate::tf!(k::msg::SYNC_DONE, 0, (off.confidence * 100.0).round()));
                    return;
                }
                kt_model::ops::SyncPlan::OutOfRange => {
                    self.warn(tr(k::msg::SYNC_OUT_OF_RANGE));
                    return;
                }
            };
        if self.apply_batch(cmds) {
            self.note(crate::tf!(
                k::msg::SYNC_DONE,
                off.ticks.as_ms(),
                (off.confidence * 100.0).round()
            ));
        }
    }

    // ---- nested reels (R.50, item 381) ------------------------------------

    /// Collapse the selection into a reel. ONE BODY for all call paths (rule 17):
    /// the event menu, the main menu.
    pub fn collapse_selection(&mut self) {
        let ids = self.selected_with_groups();
        if ids.is_empty() {
            self.warn(tr(k::msg::NEST_NEED_SELECTION));
            return;
        }
        let mut n = kt_model::ops::NestCounters::of(self.model.project());
        let taken: Vec<String> =
            self.model.project().sequences.iter().map(|s| s.name.clone()).collect();
        let name = kt_model::unique_name(&taken, tr(k::msg::NEST_DEFAULT_NAME), "copy");
        let (cmds, rep) =
            kt_model::ops::collapse_into_sequence(self.model.project(), &ids, &name, n.ids());
        if cmds.is_empty() {
            self.warn(tr(k::msg::NEST_NEED_SELECTION));
            return;
        }
        // Material is NOT cut: the events moved into the reel whole, so there must be
        // no handle restore (apply_batch_restoring) here — it would
        // hand the material back to clips that are no longer at the root.
        if !self.apply_batch(cmds) {
            return;
        }
        if let Some(seq) = rep.seq
            && let Some(inst) = self.model.project().clips.iter().find(|c| c.media == seq)
        {
            let id = inst.id;
            self.select_only(id);
        }
        self.note(crate::tf!(k::msg::NEST_COLLAPSED, name.clone()));
        // A morpher layer that covered the collapsed material FROM OUTSIDE now hits
        // the assembled picture, not each piece: the picture has legitimately
        // changed, and the person must learn of it IMMEDIATELY, not go looking
        // for the cause later.
        if rep.outer_layers > 0 {
            self.warn(crate::tf!(k::msg::NEST_OUTER_LAYERS, rep.outer_layers));
        }
        // What MOVED INSIDE must also be named (rule 16):
        // the person looks for their layer or camera where they used to be, and they are
        // no longer there. Before R.55 the layer moved and silently died inside (the order
        // of the reel’s rows was the default, and nothing ended up
        // under the morph row), and the camera did not move at all.
        if rep.moved_layers > 0 || rep.moved_cameras > 0 {
            self.note(crate::tf!(k::msg::NEST_MOVED_EXTRAS, rep.moved_layers, rep.moved_cameras));
        }
        if rep.kept_ref_layers > 0 {
            self.warn(crate::tf!(k::msg::NEST_REF_LAYERS_STAY, rep.kept_ref_layers));
        }
    }

    /// Unfold the instance back onto tracks.
    pub fn expand_nest(&mut self, id: ClipId) {
        let mut n = kt_model::ops::NestCounters::of(self.model.project());
        let (cmds, rep) = kt_model::ops::expand_instance(self.model.project(), id, n.ids());
        if cmds.is_empty() {
            self.warn(tr(k::msg::NEST_NOT_A_NEST));
            return;
        }
        if !self.apply_batch(cmds) {
            return;
        }
        // rule 16: what was removed must be NAMED, not discovered later
        if rep.chain_dropped || rep.level_dropped {
            self.warn(tr(k::msg::NEST_EXPAND_DROPPED));
        }
        // a fade of the sum with more than one piece at its edge (spec-engine's F1 of the J6 review)
        if rep.fade_dropped {
            self.warn(tr(k::msg::NEST_EXPAND_FADE_DROPPED));
        }
        if !(rep.chain_dropped || rep.level_dropped || rep.fade_dropped) {
            self.note(tr(k::msg::NEST_EXPANDED));
        }
    }

    /// Detach the instance from the other places: the content is copied into its own reel.
    pub fn nest_make_independent(&mut self, id: ClipId) {
        let p = self.model.project();
        let Some(seq) = p.clips.iter().find(|c| c.id == id).and_then(|c| p.sequence(c.media))
        else {
            self.warn(tr(k::msg::NEST_NOT_A_NEST));
            return;
        };
        let taken: Vec<String> = p.sequences.iter().map(|s| s.name.clone()).collect();
        let name = kt_model::unique_name(&taken, &seq.name, "copy");
        let mut n = kt_model::ops::NestCounters::of(p);
        let cmds = kt_model::ops::make_independent(self.model.project(), id, &name, n.ids());
        if self.apply_batch(cmds) {
            self.note(crate::tf!(k::msg::NEST_INDEPENDENT, crate::i18n::reel_display_name(&name)));
        }
    }

    /// Jump to the NEXT place where the same reel stands (R.50, B3).
    ///
    /// The “×N” badge says there are several places; without this verb it would be
    /// a message without a continuation — “there are three, find them yourself”.
    pub fn goto_next_place(&mut self, id: ClipId) {
        let Some(c) = self.model.clip(id).cloned() else { return };
        let here = c.start;
        let mut places: Vec<kt_model::ClipEvent> =
            self.model.project().clips.iter().filter(|x| x.media == c.media).cloned().collect();
        if places.len() < 2 {
            self.warn(tr(k::msg::NEST_ONE_PLACE));
            return;
        }
        places.sort_by_key(|x| (x.start, x.id));
        // in a cycle: after the last one — the first, otherwise the verb would hit
        // a dead end exactly where it is most needed
        let next =
            places.iter().find(|x| x.start > here).or_else(|| places.first()).cloned().unwrap();
        self.select_only(next.id);
        self.player.seek(next.start);
        self.center_view_on(next.start);
    }

    /// Bring the moment into view (a crumb of common arithmetic: we do not create
    /// our own scroll formula at the call sites).
    pub(crate) fn center_view_on(&mut self, t: Tick) {
        let half = self.timeline_rect.width().max(1.0) as f64 * self.ticks_per_px / 2.0;
        self.view_start = (t.0 as f64 - half).max(self.view_floor(self.ticks_per_px));
    }

    /// LOWER TIME BOUND FOR GESTURES over events (R.58, item 462; owner’s decision):
    /// at the root zero is a wall; inside a full entry the screen axis = the reel’s
    /// axis, and its zero is NOT a wall — an event legitimately moves
    /// left of zero (there its instance window does not play anyway). The cursor and
    /// playback do not go here: they have their own floor,
    /// `timeline::CURSOR_FLOOR`. One function for all gestures; guard over the
    /// codebase — t637c.
    pub fn time_floor(&self) -> i64 {
        if self.model.editing().is_some() { -(i64::MAX / 4) } else { 0 }
    }

    /// Lower bound of SCROLLING (`view_start`), in ticks: at the root the old
    /// −40 px, inside a reel — up to the earliest event of the content (it
    /// may stand left of zero), and the same −40 px margin.
    pub fn view_floor(&self, tpp: f64) -> f64 {
        let earliest = if self.model.editing().is_some() {
            self.model.project().clips.iter().map(|c| c.start.0).min().unwrap_or(0).min(0)
        } else {
            0
        };
        earliest as f64 - 40.0 * tpp
    }

    /// Create an EMPTY reel (R.55, C6).
    ///
    /// It is immediately visible in the bin, and you can already work with it: put it
    /// on the timeline, unfold it, rename it, remove it. Until this round
    /// `AddSequence` was constructed only inside collapsing and detaching — there was
    /// nothing to create a composition from scratch with.
    pub fn create_empty_reel(&mut self) {
        let taken: Vec<String> =
            self.model.document().sequences.iter().map(|s| s.name.clone()).collect();
        let name = kt_model::unique_name(&taken, tr(k::msg::NEST_DEFAULT_NAME), "copy");
        let id = kt_model::MediaId(kt_model::ops::NestCounters::of(&self.model.document()).media);
        if self.apply(Command::AddSequence { id, name: name.clone() }) {
            self.note(crate::tf!(k::msg::NEST_CREATED, name));
        }
    }

    /// Remove reels that nobody is looking at any more.
    pub fn remove_unused_seqs(&mut self) {
        let cmds = kt_model::ops::remove_unused_sequences(self.model.project());
        let n = cmds.len();
        if n == 0 {
            self.note(tr(k::msg::NEST_NONE_UNUSED));
            return;
        }
        if self.apply_batch(cmds) {
            self.note(crate::tf!(k::msg::NEST_REMOVED_UNUSED, n));
        }
    }

    /// Unfold an event’s reel IN PLACE (R.55, C5) — the default mode.
    ///
    /// We do NOT leave the root: the whole program plays, the cursor is on its
    /// axis, neighbours and transitions stay in place. This is exactly what the owner asked for —
    /// “the main timeline gives playback and the composition
    /// plays at the same time”. The price: there are two coordinate systems on screen, and
    /// the band’s rows must be visibly distinguishable.
    ///
    /// It also works INSIDE a full entry (R.58, item 460): the band is counted from
    /// the canon, and after `swap_reel` the canon is the current reel — its bases are
    /// its own, and the application has nothing to do here. The earlier guard
    /// “can unfold only at the root” was an error in thinking, not in the model.
    pub fn expand_in_place(&mut self, id: ClipId) {
        if self.model.bands().iter().any(|b| b.inst == id) {
            self.collapse_in_place(id);
            return; // the gesture works AGAIN (rule 14): the second time it collapses
        }
        if !self.is_nest(id) {
            self.warn(tr(k::msg::NEST_NOT_A_NEST));
            return;
        }
        // ONE band at a time (R.55, C5). The limit stands as a constant, not
        // scattered: at a depth of four unfoldings these would be four interdependent
        // offsets for each lane command and four dimming levels across two dozen rows —
        // unreadable. It is lifted by one line plus a test.
        let had = !self.model.bands().is_empty();
        self.model.collapse_all_bands();
        if !self.model.expand_band(id) {
            self.warn(tr(k::msg::NEST_NOT_A_NEST));
            return;
        }
        if had {
            self.note(tr(k::msg::NEST_ONE_BAND));
        }
        // the instance stays SELECTED: the next Enter must find the target
        self.after_bands_changed(Some(id));
    }

    /// Collapse the disclosure back. No history step and no trace in the file:
    /// a disclosure is a workplace, not work.
    pub fn collapse_in_place(&mut self, id: ClipId) {
        if self.model.collapse_band(id) {
            self.after_bands_changed(Some(id));
        }
    }

    pub fn collapse_all_in_place(&mut self) -> bool {
        if self.model.bands().is_empty() {
            return false;
        }
        self.model.collapse_all_bands();
        self.after_bands_changed(None);
        true
    }

    /// Common to expanding and collapsing: the project has NOT changed (the same document
    /// goes to the player and to the file), but the view, the selection and the row caches have.
    ///
    /// `keep` — the instance whose selection survives a change of rows. It is a ROOT
    /// event, and the rule “the selection lives in exactly one reel” protects against
    /// addresses of the BAND; holding it is legitimate and necessary: without this,
    /// the second Enter found no target and hit empty space (R.56, item 451).
    fn after_bands_changed(&mut self, keep: Option<ClipId>) {
        // the selection lives in EXACTLY ONE reel: after the set of rows changes,
        // keeping foreign addresses in it means promising a gesture that will not come
        self.selected.retain(|id| Some(*id) == keep);
        self.selected_morph.clear();
        self.selected_camera.clear();
        self.model_rev += 1;
        self.dirty_ui = true;
    }

    /// What Enter does on the selected nested item (R.56, item 451).
    ///
    /// Owner’s decision: the quick gesture gives the NEXT mode, not a toggle.
    /// The first Enter unfolds in place (the default mode), the second one on an already
    /// unfolded item — full entry. Collapsing is still done by a repeated double
    /// click and Esc: the key has one direction, the mouse has another, and both are
    /// named in the menu.
    pub fn enter_pressed_on_nest(&self, id: ClipId) -> EnterOnNest {
        if !self.is_nest(id) {
            return EnterOnNest::NotANest;
        }
        // decided ONLY by the band, the context is irrelevant (R.58, item 460):
        // inside a reel the cascade is the same — the first Enter unfolds, the second enters
        if self.model.bands().iter().any(|b| b.inst == id) {
            EnterOnNest::Enter
        } else {
            EnterOnNest::Expand
        }
    }

    /// Enter the reel of event `id` (R.50, B1).
    ///
    /// The cursor is TRANSLATED, not reset: `t_inner = source_in + (t_outer −
    /// start)`. The person entered rather than jumped — the preview shows the same
    /// frame, and this is the only sign that they landed where they
    /// had been aiming.
    pub fn enter_nest(&mut self, id: ClipId) {
        let Some(c) = self.model.clip(id).cloned() else { return };
        let Some(seq) = self.model.project().sequence(c.media).map(|s| (s.id, s.name.clone()))
        else {
            self.warn(tr(k::msg::NEST_NOT_A_NEST));
            return;
        };
        if self.nest_path.len() >= kt_model::MAX_NEST_DEPTH {
            self.warn(crate::tf!(k::msg::NEST_TOO_DEEP, kt_model::MAX_NEST_DEPTH));
            return;
        }
        let here = self.player.transport.playhead();
        // the band of the context being left is remembered BEFORE `set_editing`: it
        // clears the bands unconditionally (a model invariant), and restoring it on exit
        // is the application’s job (R.58, item 461)
        let band = self.model.bands().first().map(|b| b.inst);
        self.nest_path.push(NestStep {
            parent: self.model.editing(),
            inst: id,
            name: seq.1,
            view_start: self.view_start,
            ticks_per_px: self.ticks_per_px,
            tl_scroll: self.tl_scroll,
            cursor: here,
            region: self.model.project().region,
            loop_on: self.model.project().loop_enabled,
            selected: std::mem::take(&mut self.selected),
            selected_morph: std::mem::take(&mut self.selected_morph),
            selected_camera: std::mem::take(&mut self.selected_camera),
            band,
        });
        self.model.set_editing(Some(seq.0));
        // returned to the reel where the disclosure was already — it is in place (R.58)
        if let Some(inst) = self.reel_bands.get(&seq.0).copied() {
            self.model.expand_band(inst);
        }
        // the region and the loop live in the TIME AXIS of the reel: a region outside that crosses the instance comes in
        // TRANSLATED by the cursor's rule and cut to the instance, with its loop (the owner's kkt-26.12.05 H24: "the
        // region is not selected inside the composition"); one that does not cross it leaves the reel's own. The player
        // is told (found-defects 987). Leaving brings the outer region and loop back from the step
        // a reversed instance's ends swap, a stretched one's follow its speed: the one rule of the instance's time
        // (`clip_inner_edge`, found-defects 1178), as the cursor's below
        let outer = self.model.project().region.and_then(|r| {
            let (s, e) = (r.start.max(c.start), r.end.min(c.start + c.duration));
            kt_model::Region::normalized(kt_model::clip_inner_edge(&c, s), kt_model::clip_inner_edge(&c, e)).filter(|_| e > s)
        });
        let outer_loop = self.model.project().loop_enabled;
        let (region, loop_on) = match outer {
            Some(r) => (Some(r), outer_loop),
            None => self.reel_regions.get(&seq.0).copied().unwrap_or((None, false)),
        };
        self.model.set_region(region);
        self.model.set_loop_enabled(loop_on);
        self.on_region_changed();
        // a selection outside, inside is meaningless: there are other events there
        // (the sets themselves are already taken into the snapshot above)
        self.selected.clear();
        // The cursor is TRANSLATED, not reset — but only while there is somewhere
        // to translate it to. If it stood OUTSIDE the instance body (the person entered
        // from the menu without placing the cursor), the translated position ends up
        // beyond the reel’s content, and “entered” would mean “staring at the void”.
        // Then the cursor settles at the nearest edge of the material: that is the
        // nearest frame the reel shows.
        // The end of the content is taken AFTER the swap: `set_editing` has already
        // swapped the root and the reel, and `sequence(c.media)` now gives the record
        // that holds the ROOT’s content, not the reel’s.
        let end = self
            .model
            .project()
            .clips
            .iter()
            .map(|x| x.start + x.duration)
            .max()
            .unwrap_or(c.duration);
        // the frame the instance shows under the cursor, reversed or stretched as it plays (found-defects 1178)
        let step = 90_000 / self.model.project().settings.fps.max(1) as i64;
        let inner = kt_model::clip_inner_at(&c, step, here).clamp(Tick::ZERO, end.max(Tick::ZERO));
        self.on_context_changed(inner);
        // The VIEW is brought to the translated cursor. Without this the scroll
        // stayed in the ROOT’s axis: entering a nested item sitting at the tenth
        // minute, the person saw an empty screen, because the reel’s content
        // lies near its zero. Exiting does not touch the view — there it is RESTORED
        // from the snapshot as a whole (t456).
        self.center_view_on(inner);
    }

    /// Go up one level. `None` in the path — we are already at the root.
    pub fn leave_nest(&mut self) {
        let Some(step) = self.nest_path.pop() else { return };
        let inner = self.player.transport.playhead();
        // the disclosure of THIS reel is remembered before exit: `set_editing` would
        // wipe it, and the person may come back here (R.58, item 461)
        if let Some(cur) = self.model.editing() {
            let p = self.model.project();
            self.reel_regions.insert(cur, (p.region, p.loop_enabled));
            match self.model.bands().first().map(|b| b.inst) {
                Some(inst) => {
                    self.reel_bands.insert(cur, inst);
                }
                None => {
                    self.reel_bands.remove(&cur);
                }
            }
        }
        self.model.set_editing(step.parent);
        self.model.set_region(step.region);
        self.model.set_loop_enabled(step.loop_on);
        self.on_region_changed();
        self.view_start = step.view_start;
        self.ticks_per_px = step.ticks_per_px;
        self.tl_scroll = step.tl_scroll;
        self.selected = step.selected;
        self.selected_morph = step.selected_morph;
        self.selected_camera = step.selected_camera;
        // the cursor is translated back by the SAME rule; the event could have
        // moved or vanished under undo — then we return to where they stood
        // before entering
        let step_cursor = step.cursor;
        let back = match self.model.clip(step.inst).cloned() {
            // the inverse of the rule the cursor came in by: a reversed or stretched instance too (found-defects 1178)
            Some(c) => {
                let step = 90_000 / self.model.project().settings.fps.max(1) as i64;
                // near where it went in: a signed speed may show the moment at several places (spec-engine's N1)
                kt_model::clip_outer_at(&c, step, inner, step_cursor).max(Tick::ZERO)
            }
            None => step.cursor,
        };
        self.on_context_changed(back);
        // THE BAND IS RESTORED (R.58, item 461; owner’s decision — a revision of
        // R.56 item 5): a disclosure is a workplace, and leaving the reel does not
        // take it away, including the band entered via the second Enter.
        // It is recalculated afresh: the content could have changed inside.
        // If the instance vanished or stopped being a nested item — silently, without a band.
        // The selection has already returned from the snapshot — `after_bands_changed`
        // holds exactly it, if it is a single one (the instance).
        if let Some(inst) = step.band
            && self.model.expand_band(inst)
        {
            let keep = (self.selected.len() == 1).then(|| *self.selected.iter().next().unwrap());
            self.after_bands_changed(keep);
        }
    }

    /// Common to entry and exit: the frame caches are rebuilt, the cursor lands on
    /// the translated spot, and the player gets what it must play HERE
    /// (`player_project`: at the root — the document, inside a reel — the reel itself).
    fn on_context_changed(&mut self, cursor: Tick) {
        self.player.seek(cursor);
        self.blocked = None;
        // revision — what the frame caches hang on (coverage, names, paths) and
        // the renderer build: a context change alters EVERYTHING they hold
        self.model_rev += 1;
        self.push_project_to_player();
        self.sync_media_sources();
    }

    /// Path crumbs: the root and each reel on the way inside.
    pub fn nest_crumbs(&self) -> Vec<String> {
        self.nest_path.iter().map(|s| crate::i18n::reel_display_name(&s.name).into_owned()).collect()
    }

    /// Reel name window (reference — the preset name window, t345).
    fn draw_seq_name(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.seq_name.take() else { return };
        let mut go = false;
        let mut cancel = false;
        let mut open = true;
        // both forms of every other reel's name are taken: a name the program chose is SHOWN
        // in the current language (i18n-gaps, D3), and "Reel" next to a stored «Лента» would
        // read as two reels with one name
        let taken: Vec<String> = self
            .model
            .project()
            .sequences
            .iter()
            .filter(|s| s.id != d.seq)
            .flat_map(|s| [s.name.clone(), crate::i18n::reel_display_name(&s.name).into_owned()])
            .collect();
        let win = crate::window_shell::Shell::new(
            egui::Id::new("seq_name"),
            tr(k::msg::NEST_RENAME_TITLE),
            crate::window_shell::Kind::Dialog,
        )
            .show(ctx, |ui| {
                // the body fills the window; the buttons stay at its bottom (windows-fill-their-area)
                crate::widgets::window_body(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(k::msg::NEST_NAME_LABEL));
                    let resp = ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(f32::INFINITY));
                    if d.focus {
                        resp.request_focus();
                        d.focus = false;
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                });
                // how many places change together with this — our only answer to the common
                // affliction of Premiere/FCP/VEGAS, and it is free
                ui.label(
                    egui::RichText::new(crate::tf!(k::msg::NEST_USES, self.nest_uses(d.seq)))
                        .weak()
                        .small(),
                );
                });
                ui.horizontal(|ui| {
                    if ui.button(tr(k::msg::NEST_RENAME_DO)).clicked() {
                        go = true;
                    }
                    if ui.button(tr(k::fx::CANCEL)).clicked() {
                        cancel = true;
                    }
                });
            });
        if win.closed() {
            open = false;
        }
        if go && !d.name.trim().is_empty() {
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("seq_name")));
            let name = kt_model::unique_name(&taken, d.name.trim(), "copy");
            self.apply(Command::RenameSequence { id: d.seq, name });
            return;
        }
        if cancel || !open {
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("seq_name")));
            return;
        }
        self.seq_name = Some(d);
    }

    /// Is the event a NESTED item? (R.50)
    /// The rectangle of the media card in the bin (frame back) — where the person
    /// acts. The list of this frame is short (the bin’s cards), a linear search is cheaper
    /// than a map. It is called by the harness tests and live scenarios: the product path
    /// does not need the card’s coordinate.
    #[allow(dead_code)]
    pub fn bin_card_rect(&self, id: MediaId) -> Option<egui::Rect> {
        self.bin_card_rects.iter().find(|(m, _)| *m == id).map(|(_, r)| *r)
    }

    pub fn is_nest(&self, id: ClipId) -> bool {
        self.model.clip(id).is_some_and(|c| self.model.project().sequence(c.media).is_some())
    }

    /// How many places in the tree look at this reel.
    pub fn nest_uses(&self, seq: kt_model::MediaId) -> usize {
        self.model.project().sequence_uses(seq)
    }

    /// Answer the given question. Moved out of drawing so that the test
    /// answers with exactly the same code as the button (rule 17).
    pub fn answer_ask(&mut self, ans: Answer) {
        let Some(a) = self.ask.take() else { return };
        match (a, ans) {
            // the save goes on, and so does whatever waited for it (`after_save`)
            (Ask::SaveOverLock { .. }, Answer::Yes) => {
                self.lock_override = true;
                self.save();
            }
            // not written: what waited for the write must not go on without it
            (Ask::SaveOverLock { .. }, _) => self.after_save = None,
            (Ask::Unsaved(_), Answer::Cancel) => {}
            (Ask::Unsaved(p), Answer::Yes) => {
                // the action runs when the write LANDS (`take_saved`), not after `save()` returns:
                // the write is on the save lane (one-scheduler), and right after posting it the
                // flags are still up — "Save and continue" then silently stayed (t2306). A save
                // that does not happen (Save-As cancelled, the write refused, the busy project
                // declined) drops the action: exactly this is how "save and exit" differs from "exit"
                self.save_then(p);
            }
            // ABANDONED PROJECT: three answers, and all three DIFFERENT in meaning —
            // exactly why `Answer` has three of them rather than a `bool`
            (Ask::DropProject, Answer::Yes) => {
                // “Open as project” — through the same door as the menu item:
                // the question about unsaved work and the lock on the file (R.49).
                if self.guard_unsaved(Pending::DropOpen) {
                    self.open_dropped_now();
                }
            }
            (Ask::DropProject, Answer::No) => self.insert_dropped_as_sequence(),
            (Ask::DropProject, Answer::Cancel) => {
                self.pending_drop = None;
            }
            // Replace — the render starts into the same path; another name — the save step again
            // with the same default name; closing — back to the settings, every setting kept
            (Ask::OverwriteRender { path }, Answer::Yes) => self.start_render_to(path),
            (Ask::OverwriteRender { .. }, Answer::No) => self.launch_render(),
            (Ask::OverwriteRender { .. }, Answer::Cancel) => self.render_setup.open = true,
            // the same for a saved frame: Replace writes the pressed frame, another name opens the save step again
            (Ask::OverwriteFrame { path }, Answer::Yes) => self.write_frame(path),
            (Ask::OverwriteFrame { .. }, Answer::No) => self.pick_frame_file(),
            (Ask::OverwriteFrame { .. }, Answer::Cancel) => {}
            (Ask::Unsaved(p), Answer::No) => {
                // the work is declared unneeded: we clear the flags BEFORE the transition, otherwise
                // `Drop` would revive it from the recovery file
                self.dirty_content = false;
                self.dirty_ui = false;
                self.drop_own_recovery();
                self.proceed(p);
            }
        }
    }

    /// Do what the question was asked for.
    fn proceed(&mut self, p: Pending) {
        match p {
            Pending::New => self.replace_with(Self::new_empty(None)),
            Pending::Open => self.open_project_dialog_now(),
            Pending::ImportOlder => self.import_older_dialog_now(),
            Pending::Quit => self.quit_confirmed = true,
            Pending::DropOpen => self.open_dropped_now(),
            Pending::Start => self.start_go_now(),
        }
    }

    /// Open the abandoned project — by the SAME path as the “Open” menu item
    /// (R.55, C6).
    ///
    /// Before this round the drop did `*self = app` bypassing both the question about
    /// unsaved work and the file lock: the work disappeared without a single question, and
    /// a second copy of the program on the same file was not detected.
    fn open_dropped_now(&mut self) {
        let Some((path, _)) = self.pending_drop.take() else { return };
        self.ask_open(path, OpenThen::Open, None);
    }

    /// Read a project file on the media lane and land it as `then` says (scheduler-followups D3,
    /// row 270): the file, a lesson's copy written first (`write`: fresh, text) and nothing else
    /// stand there; the window keeps the project it shows and says what it opens. A newer open
    /// replaces one in flight. A small file lands in this frame.
    pub(crate) fn ask_open(&mut self, path: PathBuf, then: OpenThen, write: Option<(bool, String)>) {
        let p = path.clone();
        let (answer, reply) = kt_time::sched::Answer::new();
        media_lane().post(move |_| {
            // a lesson's copy is the program's own: its text is on its way to the disk and nobody waits
            // for it there (found-defects 842: an fsync of one stood 31.8 s on a busy disk)
            let text = match write {
                Some((fresh, text)) if fresh || !crate::later::exists(&p) => {
                    crate::later::write(&p, text.clone());
                    Ok(text)
                }
                Some(_) => crate::later::read(&p).map_err(|e| e.to_string()),
                None => read_project_text(&p),
            };
            reply.send(text);
            crate::wake::now();
        });
        self.opening = Some(Opening { path, then, answer });
        self.take_opening(media_grace());
    }

    /// The project file in flight, when it answered within `grace`: parsed and landed.
    pub(crate) fn take_opening(&mut self, grace: std::time::Duration) {
        let Some(o) = &self.opening else { return };
        let Some(done) = o.answer.take_within(grace) else {
            if o.answer.abandoned() {
                self.opening = None;
            }
            return;
        };
        let Some(Opening { path, then, .. }) = self.opening.take() else { return };
        let text = match done {
            Ok(t) => t,
            Err(e) => {
                return match then {
                    OpenThen::Insert(_) => self.warn(format!("{}: {e}", path.display())),
                    OpenThen::Recovery(c) => self.warn(crate::tf!(k::msg::RECOVERY_FAILED, c.path.display(), e)),
                    OpenThen::Open => self.warn(format!("{}: {e}", path.display())),
                    _ => self.note(crate::tf!(k::msg::OPEN_FAILED, e)),
                };
            }
        };
        match then {
            OpenThen::Import => match Self::import_text(&path, &text) {
                Ok(app) => self.replace_with(app),
                Err(e) => self.note(crate::tf!(k::msg::OPEN_FAILED, e)),
            },
            OpenThen::Insert(target) => match parse_project_text(&path, text) {
                Ok((p, _, notices)) => self.insert_project_as_sequence(&path, target, p, notices),
                Err(e) => self.warn(format!("{}: {e}", path.display())),
            },
            OpenThen::Recovery(c) => self.restore_recovery_text(c, text),
            // a recent row of the former extension imports in one click (project-extension-ktren D3)
            OpenThen::Recent if kt_model::project_file::is_former_name(&path) => match Self::import_text(&path, &text) {
                Ok(app) => {
                    self.replace_with(app);
                    self.start.welcome.open = false;
                }
                Err(e) => self.note(crate::tf!(k::msg::OPEN_FAILED, e)),
            },
            then => match Self::open_text(&path, text) {
                Ok(app) => {
                    if matches!(then, OpenThen::Rig) {
                        self.recovery_on_drop = false;
                        self.drop_own_recovery();
                    }
                    self.replace_with(app);
                    self.claim_project_later(&path);
                    match then {
                        OpenThen::Recent => self.start.welcome.open = false,
                        OpenThen::Lesson(n) => self.lesson_opened(n),
                        _ => {}
                    }
                }
                Err(e) if matches!(then, OpenThen::Open) => self.warn(format!("{}: {e}", path.display())),
                Err(e) => self.note(crate::tf!(k::msg::OPEN_FAILED, e)),
            },
        }
    }

    /// Insert the abandoned project as a COMPOSITION into the current edit (R.55, C6): its file is
    /// read on the media lane.
    fn insert_dropped_as_sequence(&mut self) {
        let Some((path, target)) = self.pending_drop.take() else { return };
        self.ask_open(path, OpenThen::Insert(target), None);
    }

    /// The body of the insert once the dropped file is read.
    fn insert_project_as_sequence(
        &mut self,
        path: &Path,
        target: Option<(Tick, (ClipKind, u32))>,
        src: Project,
        notices: Vec<String>,
    ) {
        for n in notices {
            self.warn(n);
        }
        let name = kt_model::unique_name(
            &self.model.project().sequences.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default().trim(),
            "copy",
        );
        let (at, lane) = match target {
            Some((at, (_, lane))) => (at, lane),
            None => (self.player.transport.playhead(), 0),
        };
        let doc = self.model.document();
        let mut n = kt_model::ops::NestCounters::of(&doc);
        let (cmds, rep) = kt_model::ops::import_as_sequences(
            self.model.project(),
            &src,
            &name,
            at,
            lane,
            n.ids(),
        );
        if cmds.is_empty() {
            self.warn(tr(k::msg::IMPORT_EMPTY));
            return;
        }
        if !self.apply_batch(cmds) {
            return;
        }
        self.note(crate::tf!(k::msg::IMPORT_DONE, name.clone(), rep.media_added));
        // What did NOT arrive must be NAMED (rule 16): the areas,
        // markers and settings of the other project belong to the DOCUMENT, not the
        // edit, and they must not replace one’s own.
        if rep.dropped_extras > 0 {
            self.warn(crate::tf!(k::msg::IMPORT_DROPPED, rep.dropped_extras));
        }
    }

    /// Ask if there is something to lose. `true` — one may act at once.
    ///
    /// Before R.49 the program asked NOTHING, and that was a legitimate choice
    /// (verdict F-RES-005): the background autosave wrote straight into the user’s file,
    /// so there was nothing to lose. The owner removed this (item 351) — together with
    /// the right not to ask.
    /// The close goes on: once, a journal line and a trace record (close-while-busy).
    pub(crate) fn note_close_asked(&mut self) {
        if std::mem::replace(&mut self.close_noted, true) {
            return;
        }
        let playing = self.player.transport.is_playing();
        crate::tele_journal::record(
            crate::tele_journal::Kind::Act,
            if playing { "close asked (playing)" } else { "close asked" },
        );
        kt_time::shutdown::mark(kt_time::trace::shutdown::ASKED, if playing { "playing" } else { "paused" });
    }

    pub fn guard_unsaved(&mut self, p: Pending) -> bool {
        // a save that waits for its file's lock is a save in flight: a Save As of a document nobody edited
        // is clean, and the file the person chose is not there yet
        if self.save_after_lock {
            self.after_save = Some(p);
            return false;
        }
        if !self.dirty_content && !self.dirty_ui {
            return true;
        }
        // a Ctrl+S of exactly this revision is still writing: the work is not lost, it is landing.
        // The action waits for the write instead of asking about work already being saved (t2307);
        // a failed write drops it with its warning, and the asterisk stays
        if self.saving.as_ref().is_some_and(|sv| sv.rev == self.model_rev) {
            self.after_save = Some(p);
            return false;
        }
        self.ask = Some(Ask::Unsaved(p));
        false
    }

    /// Take the project (item 352). A second copy is not forbidden — it degrades
    /// honestly: a warning with the number of the other process, its own
    /// recovery, its own temporary file and a question at the first save.
    ///
    /// Claimed on a lane of its own (found-defects 911): the lock file opens and is written there, behind
    /// nothing else, and its state lands in `take_lock`; a Save As waits for it (`LOCK_WAIT`).
    pub(crate) fn claim_project_later(&mut self, path: &Path) {
        // the old lock is released BEFORE taking the new one: otherwise “Save as…”
        // to the same file would refuse against itself
        self.project_lock = None;
        // an earlier claim's answer is another file's: it is dropped, and the lock in it with it
        self.lock_ask = None;
        self.save_after_lock = false;
        // whoever held the former file does not hold this one
        self.lock_holder = None;
        self.lock_override = false;
        let p = path.to_path_buf();
        let (answer, reply) = kt_time::sched::Answer::new();
        claim_lane().post(move |_| {
            reply.send(crate::project_lock::acquire(&p));
            crate::wake::now();
        });
        self.lock_ask = Some(LockAsk {
            answer,
            path: path.to_path_buf(),
            since: std::time::Instant::now(),
            waived: false,
            #[cfg(test)]
            past_bound: false,
        });
        self.take_lock(media_grace());
    }

    /// The lock's answer when it came within `grace`. Past `LOCK_WAIT` a save waiting for it goes on as the
    /// owner's, and the ask stays: a late answer is the state like any other.
    pub(crate) fn take_lock(&mut self, grace: std::time::Duration) {
        let Some(ask) = &self.lock_ask else { return };
        let state = match ask.answer.take_within(grace) {
            Some(s) => s,
            // failing to take the lock at all — silently behave as the owner:
            // refusing to work because the data directory is missing is not allowed
            None if ask.answer.abandoned() => crate::project_lock::LockState::Unavailable,
            None => {
                let left = lock_left(ask);
                if !self.save_after_lock {
                } else if left.is_zero() {
                    self.waive_lock();
                } else {
                    crate::wake::later(left);
                }
                return;
            }
        };
        let Some(ask) = self.lock_ask.take() else { return };
        // a claim of a file that is this project's no more
        if self.project_path.as_deref() != Some(ask.path.as_path()) {
            self.save_after_lock = false;
            return;
        }
        self.project_lock = None;
        self.lock_holder = None;
        self.lock_override = false;
        match state {
            crate::project_lock::LockState::Owned(l) => self.project_lock = Some(l),
            crate::project_lock::LockState::Busy { pid } => {
                self.lock_holder = Some(pid);
                match pid {
                    Some(n) => self.warn(crate::tf!(k::msg::PROJECT_LOCKED_BY, n)),
                    None => self.warn(tr(k::msg::PROJECT_LOCKED)),
                }
            }
            crate::project_lock::LockState::Unavailable => {}
        }
        if std::mem::take(&mut self.save_after_lock) {
            self.save();
        }
    }

    /// The bound ran out: the save goes on without the lock's answer.
    fn waive_lock(&mut self) {
        if let Some(a) = &mut self.lock_ask {
            a.waived = true;
        }
        if std::mem::take(&mut self.save_after_lock) {
            self.save();
        }
    }

    /// The address of its own recovery file. The second copy’s has the process number:
    /// otherwise two copies of one project would write to one file and
    /// overwrite each other’s unsaved work — exactly what this whole
    /// wave is about.
    pub(crate) fn recovery_target(&self) -> PathBuf {
        let base = recovery_path_for(self.project_path.as_deref());
        match self.lock_holder {
            None => base,
            Some(_) => {
                let name =
                    base.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                base.with_file_name(format!(
                    "{name}.{}.{}",
                    std::process::id(),
                    kt_model::project_file::EXTENSION
                ))
            }
        }
    }

    /// Leave the program's own lesson copy (found-defects 842): its edits are kept, with no fsync and no
    /// wait; a re-read of the copy sees them on their way (`later`).
    pub(crate) fn keep_sandbox(&mut self, path: &Path) {
        let ui = self.ui_state();
        self.model.set_ui_state(Some(ui));
        crate::later::write(path, project_text_of(&self.model.document(), &self.retained, path.parent()));
        (self.dirty_content, self.dirty_ui) = (false, false);
        self.drop_own_recovery();
    }

    /// Remove the recovery file written by THIS copy.
    pub(crate) fn drop_own_recovery(&mut self) {
        if let Some(p) = self.recovery_written.take() {
            self.remove_recovery(p);
        }
    }

    fn warn_if_dir_unsynced(&mut self, dir_synced: bool) {
        if !dir_synced && !self.dir_sync_warned {
            self.dir_sync_warned = true;
            self.warn(tr(k::msg::DIR_SYNC_UNSUPPORTED));
        }
    }

    fn push_notice(&mut self, severity: Severity, text: String) {
        self.push_notice_with(severity, text, None);
    }

    /// [`Self::push_notice_with`] for a notice with a button under it (video-device-recovery
    /// D3): the loss's notice and the giving-up's carry `NoticeAction::RestartVideoDevice`.
    fn push_notice_action(&mut self, severity: Severity, text: String, action: NoticeAction) {
        self.push_notice_action_details(severity, text, None, Some(action));
    }

    fn push_notice_with(&mut self, severity: Severity, text: String, details: Option<String>) {
        self.push_notice_action_details(severity, text, details, None);
    }

    fn push_notice_action_details(
        &mut self,
        severity: Severity,
        text: String,
        details: Option<String>,
        action: Option<NoticeAction>,
    ) {
        let at = chrono_like_now();
        // Consecutive duplicates collapse into “text ×N”, but the counter of
        // unread items ALWAYS grows (R.49, item 350): earlier the early return
        // suppressed it too, and a second “save failed” in a row did not colour
        // the bell — the only channel for reporting a write error
        // died exactly when the error repeated.
        if let Some(last) = self.notices.back_mut()
            && last.text == text
        {
            last.repeats += 1;
            last.at = at;
            last.severity = severity;
            last.action = action;
            self.notices_unread += 1;
            return;
        }
        self.notices.push_back(Notice { at, severity, text, repeats: 1, details, action });
        if self.notices.len() > 200 {
            self.notices.pop_front();
        }
        self.notices_unread += 1;
    }

    /// The wand's bell (wand-follow D10's place 4, task 4.5): ONE Warn when the pass finds a wand not
    /// followed or stopped — the place for a wand the person is NOT looking at. Said once per finding
    /// (`wand_said`, by event, mask and cause) and again when it comes back after it was GONE — gone
    /// in the design's table's own terms ("stands until … laid"): the span laid again, or the wand
    /// off the map — never on a re-look's transient tracking frame, which is the pass re-trying the
    /// SAME facts, not the finding going (a look that ends given up again says nothing new). A loss
    /// is not noticed (the normal end of a track — the picture and the row say it where the person
    /// looks). Nothing of a wand's state in the status line: the notice is the bell's alone. ONE
    /// snapshot of the published map a frame (the door the corner line walks too); no wake of its own.
    fn wand_bell_watch(&mut self) {
        let snapshot = self.player.wand_follow().states();
        if snapshot.is_empty() {
            // a wand off the map is forgotten (the retain below) — also when the WHOLE map is
            // empty: the early return used to keep every key, and the wand back with the same
            // finding (an undo away) was never said again (the review of the branch, t5421)
            self.wand_said.clear();
            return;
        }
        let fps = self.model.doc().settings.fps;
        let mut said = std::mem::take(&mut self.wand_said);
        for (at, st) in &snapshot {
            let cause = if let Some(why) = st.unfollowed {
                let sentence = match why {
                    kt_engine::wand_follow::Unfollowed::Composition => tr(k::masks::FOLLOW_OFF_COMPOSITION),
                    kt_engine::wand_follow::Unfollowed::Executor => tr(k::masks::FOLLOW_OFF_EXECUTOR),
                };
                let start = self
                    .model
                    .doc()
                    .clips
                    .iter()
                    .find(|c| c.id == at.0)
                    .map(|c| c.start)
                    .unwrap_or_default();
                Some((1u8, crate::tf!(k::notice::WAND_NOT_FOLLOWED, self.event_name(at.0), sentence), start))
            } else if st.given_up || st.stopped_at.is_some() {
                let t = st.stopped_at.unwrap_or_default();
                Some((
                    0u8,
                    crate::tf!(k::notice::WAND_STOPPED, self.event_name(at.0), crate::util::format_timecode(t, fps)),
                    t,
                ))
            } else {
                None
            };
            match cause {
                // the finding GONE: the wand laid again and following (the table's "tracks"), not a
                // frame of a re-look that may end in the same cause
                None if st.laid && !st.given_up => {
                    said.remove(&(at.0, at.1, at.2, 0));
                    said.remove(&(at.0, at.1, at.2, 1));
                }
                None => {}
                Some((c, text, go_to)) => {
                    // the finding must belong to the CURRENT project: a look in flight for a wand
                    // the person has since taken off publishes its stale state once — not said
                    let still = self.model.doc().clips.iter().any(|c| {
                        c.id == at.0 && c.masks.list(at.1).iter().any(|m| m.id == at.2)
                    });
                    if still && said.insert((at.0, at.1, at.2, c)) {
                        self.push_notice_action(Severity::Warn, text, NoticeAction::GoThere(at.0, go_to));
                    }
                }
            }
        }
        // a wand off the map (its mask or event went, the project changed) is forgotten: its finding,
        // met again later, is a new one
        said.retain(|k| snapshot.iter().any(|(at, _)| (at.0, at.1, at.2) == (k.0, k.1, k.2)));
        self.wand_said = said;
    }

    /// The project that the PLAYER plays is the ONLY place where it is decided
    /// what exactly is heard and seen (R.55, C1).
    ///
    /// Standing at the root, the document plays. Standing INSIDE a reel, the REEL ITSELF plays
    /// from its own zero: before R.55 `document()` always went here, and the person,
    /// having entered the composition, saw its events on the timeline, but heard and saw
    /// the ROOT, taken at the moment numerically equal to the reel’s local time.
    /// This coincided exactly when the instance stood at zero — which is why
    /// no test and no live scenario ever saw the defect.
    ///
    /// The FILE and the EXPORT still take `document()`: a mismatch there would mean
    /// writing to disk something other than what the person edited (t456b).
    pub(crate) fn player_project(&self) -> kt_model::Project {
        match self.model.editing() {
            Some(_) => self.model.reel_document(),
            None => self.model.document(),
        }
    }

    /// Give the player what it must play. There must be no `set_project` of its own
    /// in the application: there were eight of them, and the first edit
    /// inside a reel returned the root to the player (guard — t456c).
    pub(crate) fn push_project_to_player(&mut self) {
        // the model's shared snapshot of this state at the root (edit-without-rebuild): the windows
        // that publish from it and the player hold one copy, not one each; the player builds it on
        // its own thread
        let mut p = match self.model.editing() {
            Some(_) => std::sync::Arc::new(self.model.reel_document()),
            None => self.model.doc_arc(),
        };
        // the Viewer (fx-graph D11): the player holds the project with one event's chain cut
        if let Some(v) = &self.viewer {
            let mut q = (*p).clone();
            v.cut(&mut q);
            p = std::sync::Arc::new(q);
        }
        self.player.set_project_at(p, self.model.revision());
    }

    pub fn apply(&mut self, cmd: Command) -> bool {
        // through `apply_batch`, not `apply`: the kinship of born events
        // arrives by ONE path (item 357), and a single cut is no exception
        crate::telemetry::signal(crate::telemetry::Signal::Command(&cmd, &self.model));
        let was = self.model.revision();
        match self.model.apply_batch(vec![cmd]) {
            // a command that changed nothing is no edit: nothing to redraw, rebuild or save
            // (input-without-work)
            Ok(_) if self.model.revision() == was => true,
            Ok(births) => {
                self.model_rev += 1;
                kt_time::work::bump(kt_time::work::Work::ModelEdit);
                self.push_project_to_player();
                self.sync_media_sources();
                self.dirty_content = true;
                self.bump_clip_hw();
                self.inherit_extras(&births);
                true
            }
            Err(e) => {
                self.refuse_command(&e);
                false
            }
        }
    }

    // ---- event selection (R.33 item 7) ---------------------------------------

    /// Whose reel this is: `None` — the root, `Some` — an unfolded band (R.55, C5).
    pub fn reel_of_clip(&self, id: ClipId) -> Option<kt_model::MediaId> {
        let c = self.model.clip(id)?;
        self.model.band_of_row(kt_model::lane_key(c).0, c.lane).map(|b| b.seq)
    }

    /// Select exactly this event (a plain click).
    pub fn select_only(&mut self, id: ClipId) {
        self.selected.clear();
        self.selected.insert(id);
    }

    /// Ctrl+click: add to / remove from the selection.
    ///
    /// **The selection lives in EXACTLY ONE reel** (R.55, C5). A mixed
    /// selection would look ordinary, and a gesture on it would go only
    /// halfway: `selected_with_groups` collects groups within one
    /// space, and commands on events of different reels cannot both survive a single batch
    /// together. So a click in another band REPLACES the selection and
    /// says so — silently dropping half would be worse.
    pub fn toggle_selected(&mut self, id: ClipId) {
        if self.selected.remove(&id) {
            return;
        }
        let here = self.reel_of_clip(id);
        if self.selected.iter().any(|o| self.reel_of_clip(*o) != here) {
            self.selected.clear();
            self.note(tr(k::msg::NEST_SELECTION_MOVED));
        }
        self.selected.insert(id);
    }

    pub fn is_selected(&self, id: ClipId) -> bool {
        self.selected.contains(&id)
    }

    /// The single selected event — for operations for which a set has no defined
    /// meaning (A/V magnet, breaking a link,
    /// moving to the adjacent track, trim to the cursor).
    pub fn selected_one(&self) -> Option<ClipId> {
        (self.selected.len() == 1).then(|| self.selected.iter().copied().next()).flatten()
    }

    /// The same, but the silence is replaced by a clear message: “choose an event”
    /// (item 16 of the checklist — an impossible action is visible, not swallowed).
    fn require_one_selected(&mut self) -> Option<ClipId> {
        match self.selected_one() {
            Some(id) => Some(id),
            None => {
                self.note(tr(k::msg::PICK_CLIP));
                None
            }
        }
    }

    /// The selected events together with their link groups (move, delete,
    /// copy, morpher targets — everything works on this set).
    pub fn selected_with_groups(&self) -> Vec<ClipId> {
        let p = self.model.project();
        let groups: Vec<GroupId> = p
            .clips
            .iter()
            .filter(|c| self.selected.contains(&c.id))
            .filter_map(|c| c.link_group)
            .collect();
        let mut ids: Vec<ClipId> = p
            .clips
            .iter()
            .filter(|c| {
                self.selected.contains(&c.id) || c.link_group.is_some_and(|g| groups.contains(&g))
            })
            .map(|c| c.id)
            .collect();
        ids.sort_by_key(|i| i.0);
        ids.dedup();
        ids
    }

    /// A live edit INSIDE a gesture: commands with one `gesture` collapse into
    /// one undo step (dragging a transition edge, a session of the FX/morpher window).
    ///
    /// All such edits must go through this wrapper. While each one called
    /// `model.apply_coalesced` itself, `model_rev` did not grow — and the background autosave,
    /// whose gate was “`model_rev` == the captured revision”, cleared the asterisk, although
    /// the edits were made AFTER the snapshot: the changes looked saved and
    /// were lost on exit (item 200).
    ///
    /// We do not show an error: the path is live, the command is sent every drag frame, and
    /// a badge on every frame would be noise — the gesture simply does not move further.
    pub fn apply_coalesced(&mut self, cmd: Command, gesture: u64) -> bool {
        self.coalesced(vec![cmd], gesture).is_ok()
    }

    /// `apply_coalesced` of commands that only make sense together (a chain edit that moves slots, their
    /// lists and their addresses); a refusal is said: it is one press, not a drag's frame.
    pub fn apply_batch_coalesced(&mut self, cmds: Vec<Command>, gesture: u64) -> bool {
        self.warn_shared_band(&cmds);
        match self.coalesced(cmds, gesture) {
            Err(e) => {
                self.refuse_command(&e);
                false
            }
            Ok(edited) => {
                if edited {
                    self.bump_clip_hw();
                }
                true
            }
        }
    }

    fn coalesced(&mut self, cmds: Vec<Command>, gesture: u64) -> Result<bool, kt_model::CommandError> {
        // Law P (R.53, item 412): a command that does not touch the plan has no
        // right to clone the project and rebuild the graphs. An edit of
        // generator parameters is `SetMediaPath`, whose addressee is the worker
        // of this media, not the renderers (otherwise every keypress in the
        // title field would stop the audio-render thread).
        let touches_plan = cmds.iter().any(|c| c.touches_render_plan());
        for cmd in &cmds {
            crate::telemetry::signal(crate::telemetry::Signal::Gesture(cmd, gesture, &self.model));
        }
        // an equal value written again (a window's frame re-sending what the model holds)
        // is no edit: no revision, no project swap, no dirty mark (input-without-work)
        if !self.model.apply_batch_coalesced(cmds, gesture)? {
            return Ok(false);
        }
        self.model_rev += 1;
        kt_time::work::bump(kt_time::work::Work::ModelEdit);
        if touches_plan {
            self.push_project_to_player();
        }
        self.sync_media_sources();
        self.dirty_content = true;
        Ok(true)
    }

    /// A command batch + restoration of the crossfade “handles” that this gesture kills
    /// (R.26): pulled clips apart or deleted a neighbour — the material cut off by an overlap
    /// is restored by the same undo step. All new paths for deleting and
    /// moving clips must go through this wrapper, not through
    /// apply_batch, otherwise material will again start to be silently lost.
    pub fn apply_batch_restoring(&mut self, mut cmds: Vec<Command>) -> bool {
        if let Ok(after) = self.model.preview(&cmds) {
            cmds.extend(kt_model::ops::restore_handles(self.model.project(), &after));
        }
        self.apply_batch(cmds)
    }

    /// A reel stands in SEVERAL places, and the person edits it in the unfolded view —
    /// say so once (R.55, C5, owner’s decision).
    ///
    /// The edit changes ALL places: it is a reference, which is why one creates it. But
    /// it looks like an ordinary drag on the timeline, and staying silent means
    /// letting the person change three places while thinking they changed one
    /// (rule 16). Beyond this we stay silent: a warning on every edit
    /// would turn into noise that people stop reading.
    fn warn_shared_band(&mut self, cmds: &[Command]) {
        let touched: Vec<kt_model::MediaId> = cmds
            .iter()
            .filter_map(|c| c.target_clip())
            .filter_map(|id| self.reel_of_clip(id))
            .collect();
        for seq in touched {
            if self.shared_warned.contains(&seq) {
                continue;
            }
            let uses = self.model.doc().sequence_uses(seq);
            if uses > 1 {
                self.shared_warned.insert(seq);
                self.warn(crate::tf!(k::msg::NEST_SHARED_EDIT, uses));
            }
        }
    }

    /// A command batch = one undo snapshot per gesture (atomic).
    pub fn apply_batch(&mut self, cmds: Vec<Command>) -> bool {
        self.apply_batch_as(cmds, None)
    }

    /// `apply_batch`, or with `amend` the batch joins the undo step of the edit made at that revision
    /// (`TimelineModel::amend_batch`: the post-edit ripple, ripple-and-trim-modes D2).
    pub(crate) fn apply_batch_as(&mut self, cmds: Vec<Command>, amend: Option<u64>) -> bool {
        self.warn_shared_band(&cmds);
        crate::telemetry::signal(crate::telemetry::Signal::Commands(&cmds, &self.model));
        let was = self.model.revision();
        let result = match amend {
            Some(rev) => self.model.amend_batch(cmds, rev),
            None => self.model.apply_batch(cmds),
        };
        match result {
            Ok(_) if self.model.revision() == was => true,
            Ok(births) => {
                self.model_rev += 1;
                kt_time::work::bump(kt_time::work::Work::ModelEdit);
                self.push_project_to_player();
                self.sync_media_sources();
                self.dirty_content = true;
                self.bump_clip_hw();
                self.inherit_extras(&births);
                true
            }
            Err(e) => {
                self.refuse_command(&e);
                false
            }
        }
    }

    // ---- parity operations (region/markers/clipboard/tracks) ----------------

    pub fn marker_toggle_at_cursor(&mut self) {
        let at = self.player.transport.playhead();
        self.marker_here(at);
    }

    /// The region by the span of an event’s link group — ONE body for Shift+double
    /// click and the menu item (item 17 of the checklist: paired ways behave the
    /// same).
    pub fn region_from_event(&mut self, id: ClipId) {
        let span = {
            let p = self.model.project();
            let group = p.clips.iter().find(|c| c.id == id).and_then(|c| c.link_group);
            let members: Vec<&ClipEvent> = p
                .clips
                .iter()
                .filter(|c| c.id == id || (group.is_some() && c.link_group == group))
                .collect();
            members
                .iter()
                .map(|c| c.start)
                .min()
                .zip(members.iter().map(|c| c.start + c.duration).max())
        };
        if let Some((start, end)) = span {
            self.model.set_region(Region::normalized(start, end));
            self.on_region_changed();
        }
    }

    /// A source file that came back to disk replaces its placeholder (R.33 item 10).
    /// The watchdog already watches whether files exist, so here there is only the reaction:
    /// the file is no longer offline, and a placeholder stands in its place —
    /// we reopen it IN THE BACKGROUND and swap the player’s source. The position,
    /// transport and the cache of other sources are not touched.
    /// The player’s sources catch up with the model (R.52): the diff of paths
    /// `document().media` against the snapshot of the last sync. A path change
    /// (generator window, undo/redo) = recreating the source via the factory
    /// (`replace_media` stops the worker and clears its cache); a disappearance of
    /// media = `remove_media` (at the same time an old debt is closed: “Remove from
    /// project” used to leave the worker alive); appearance WITHOUT manual registration
    /// (redo of an addition) = raising the source. Called from all edit wrappers
    /// and from undo/redo — otherwise an undo of a colour change would not reach
    /// the picture: the source lives outside the project→player sync.
    /// A substituted title font is a VISIBLE notification (R.52 C4).
    ///
    /// R.59, stage 2: the family lives on the EVENT, not in the media path —
    /// so it is asked here with the ready view, not with the path.
    fn note_missing_title_font(&mut self, kind: &kt_model::GeneratorKind) {
        let kt_model::GeneratorKind::Text { family, .. } = kind else { return };
        // about each family we speak ONCE per session (item 413): a title
        // changes on every character, and without dedup this is a storm
        if self.font_warned.contains(family) {
            return;
        }
        let kt_model::GeneratorKind::Text { bold, .. } = kind else { return };
        // known already: there is nothing to ask the disk
        if kt_text::peek_family(family, *bold).is_some_and(|f| f != kt_text::FontResolve::MissingFallback) {
            return;
        }
        let (family, bold) = (family.clone(), *bold);
        self.disk_program(
            {
                let family = family.clone();
                move || kt_text::resolve_family(&family, bold)
            },
            move |app, found| {
                if found == kt_text::FontResolve::MissingFallback && app.font_warned.insert(family.clone()) {
                    app.note(crate::tf!(k::titlew::FONT_MISSING, family));
                }
            },
        );
    }

    /// GENERATOR VALUES reach the live sources (R.59, stage 2).
    ///
    /// Structural edits (an event was born, died, or changed kind) travel
    /// by themselves: their commands touch the plan, so `set_project` has already called
    /// `Player::sync_generators`. What remains here is exactly what the plan does NOT
    /// touch (law P) — the values and curves: their addressee is the worker of this
    /// event, not the renderers. Otherwise every keypress in a title
    /// would stop the audio-render thread, and this is exactly the owner’s complaint
    /// for which the `retune` lane was set up in R.53.
    fn sync_gen_sources(&mut self) {
        let mut cur: HashMap<ClipId, kt_model::GenState> = HashMap::new();
        {
            let doc = self.model.doc_arc();
            for c in doc.clips.iter().chain(doc.sequences.iter().flat_map(|s| s.clips.iter())) {
                if let Some(k) = &c.r#gen {
                    cur.insert(
                        c.id,
                        kt_model::GenState::of(k.clone(), c.gen_auto.clone()),
                    );
                }
            }
        }
        if cur == self.gen_states {
            return;
        }
        // the source’s passport may have changed (SMPTE with tone on —
        // is already SOUNDING media, a different set of clips): then the
        // retune honestly refuses, and the source is recreated
        let mut respawn = false;
        let mut fonts: Vec<kt_model::GeneratorKind> = Vec::new();
        for (id, st) in &cur {
            let old = self.gen_states.get(id);
            if old == Some(st) {
                continue;
            }
            fonts.push(st.kind.clone());
            let addr = kt_engine::gen_source_addr(*id);
            // Thumbnails of the event: the thumbnail service has ITS OWN source, and it needs
            // a frame, not an address — so the path is complete, with values.
            let path = kt_model::format_gen_path(&st.kind);
            match old {
                Some(prev) => {
                    if !self.player.update_gen(*id, st.kind.clone(), st.auto.clone()) {
                        respawn = true;
                    }
                    let prev_path = kt_model::format_gen_path(&prev.kind);
                    if kt_media::factory::can_retune(&prev_path, &path) {
                        self.thumbs.retune_media(addr, path);
                    } else {
                        self.thumbs.add_media(addr, path);
                        self.thumbs.invalidate_media(addr);
                    }
                }
                None => self.thumbs.add_media(addr, path),
            }
        }
        if respawn {
            let p = self.player_project();
            self.player.sync_generators(&p);
        }
        for k in fonts {
            self.note_missing_title_font(&k);
        }
        self.gen_states = cur;
    }

    /// Dragging a title DIRECTLY IN THE PREVIEW (R.52 C6): the frame of the text block from the same
    /// layout that draws the frame; dragging writes pos_x/pos_y with THE SAME
    /// command and the same gesture as the window — both ways behave
    /// identically by construction (rule 17). The grab zone is wider than the frame
    /// (rule 1); click-to-play outside the frame still works.
    fn title_drag_in_preview(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        img: egui::Rect,
        fit: egui::Rect,
    ) {
        let Some((clip, gesture)) = self.edited_title() else { return };
        let Some(mut kind) = self.model.clip(clip).and_then(|c| c.r#gen.clone()) else { return };
        let before = kind.clone();
        // laid out at Fit's size and scaled to the canvas: at 400 % a layout at the canvas's size cost 16× a
        // frame (preview-canvas-and-gizmos D2)
        let (iw, ih) = (fit.width().max(1.0) as u32, fit.height().max(1.0) as u32);
        let k = img.width() / fit.width().max(1.0);
        // the family's file is read beside the window (ui-disk-calls)
        if !crate::fonts::ready(&kind) {
            return;
        }
        let Some(info) = kt_media::generator::title_layout(&kind, iw, ih) else { return };
        let b = info.block;
        let frame = egui::Rect::from_min_size(
            img.min + egui::vec2(b.x as f32, b.y as f32) * k,
            egui::vec2(b.w.max(8.0) as f32, b.h.max(8.0) as f32) * k,
        )
        .intersect(self.preview_rect);
        painter.rect(
            frame,
            0.0,
            egui::Color32::TRANSPARENT,
            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(120, 190, 255, 200)),
            egui::StrokeKind::Outside,
        );
        let resp =
            ui.interact(frame.expand(8.0), ui.id().with(("title-drag", clip)), egui::Sense::drag());
        // the primary button only: a middle drag pans the preview (preview-canvas-and-gizmos D1)
        if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            if d != egui::Vec2::ZERO
                && let kt_model::GeneratorKind::Text { pos_x, pos_y, .. } = &mut kind
            {
                *pos_x = (*pos_x + d.x as f64 / img.width().max(1.0) as f64).clamp(0.0, 1.0);
                *pos_y = (*pos_y + d.y as f64 / img.height().max(1.0) as f64).clamp(0.0, 1.0);
                // THE SAME command and the same gesture as the form in the window
                // (rule 17 by construction); the values live on the EVENT
                if kind != before {
                    self.apply_coalesced(
                        kt_model::Command::SetClipGen { id: clip, kind: Some(kind) },
                        gesture,
                    );
                }
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }

    /// An event whose TITLE is being edited now (R.59, stage 2): the open effects window
    /// in which the HEAD of the band is selected, and the event’s source is
    /// the text. A title no longer has its own window, so both the drag frame and
    /// the safe zones ask the same place.
    pub(crate) fn edited_title(&self) -> Option<(ClipId, u64)> {
        for ed in self.fx_editors.iter().rev().filter(|e| e.open) {
            for id in &ed.members {
                if ed.selected.get(id) != Some(&crate::widgets::ChainSel::Head) {
                    continue;
                }
                let is_text = self
                    .model
                    .clip(*id)
                    .and_then(|c| c.r#gen.as_ref())
                    .is_some_and(|g| matches!(g, kt_model::GeneratorKind::Text { .. }));
                if is_text {
                    return Some((*id, ed.gesture));
                }
            }
        }
        None
    }

    /// Safe zones are drawn while the title is being edited (R.52 C3).
    pub(crate) fn show_safe_zones(&self) -> bool {
        self.edited_title().is_some()
    }

    /// Ask the series of the files the audio-reactive generators hear (gen-audio-reactive): after an
    /// edit and at the first sync of an opening; nothing when no generator listens.
    fn ask_listened(&self) {
        listen_from(self.project_path.as_deref());
        let heard = kt_engine::listen::heard_paths(self.model.doc());
        if heard.is_empty() {
            return;
        }
        let base = self.project_path.as_deref().and_then(|p| p.parent());
        let files = heard.into_iter().map(|k| resolve_media_path(base, &k));
        crate::listen::service().ask(self.cache_folder(), files.collect());
    }

    pub(crate) fn sync_media_sources(&mut self) {
        // A cheap check BEFORE building the map (R.53, item 413): sync is called from
        // every edit wrapper, that is, on EVERY frame of any
        // coalesced gesture (dragging a transition edge, a level, an eyedropper). While
        // the model revision has not moved, the media set could not have changed —
        // and building a HashMap with a clone of each path per frame is forbidden by
        // invariant 12 (no allocations in the frame paths).
        if self.media_synced && self.media_synced_rev == self.model_rev {
            return;
        }
        self.media_synced_rev = self.model_rev;
        self.media_sync_builds += 1;
        self.ask_listened();
        let cur: HashMap<MediaId, String> =
            self.model.doc().media.iter().map(|m| (m.id, m.path.clone())).collect();
        if !self.media_synced {
            // first call: the sources have already been raised by build_player
            self.media_paths = cur;
            self.media_synced = true;
            self.sync_gen_sources();
            return;
        }
        if self.media_paths == cur {
            // the media set is the same, but the generator VALUES could have
            // changed: they live on the events (R.59, stage 2)
            self.sync_gen_sources();
            return;
        }
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let db = self.cache_folder();
        let mut opens = Vec::new();
        for (id, path) in &cur {
            let known = self.media_paths.get(id).cloned();
            if known.as_deref() == Some(path.as_str()) {
                continue;
            }
            let resolved = resolve_media_path(base.as_deref(), path);
            // RETUNING IN PLACE (R.53, item 412): for a generator, a change of
            // parameters is not a file substitution. The decoder thread remains
            // alive, the renderers are intact; the frames of the old parameters are discarded
            // by the worker itself. The source’s passport cannot change in this case —
            // the factory predicate watches over this (t499).
            if let Some(old) = known.as_deref()
                && kt_media::factory::can_retune(old, path)
                && self.player.retune_media(*id, path)
            {
                self.player.set_media_path(*id, path);
                self.thumbs.retune_media(*id, resolved);
                continue;
            }
            // the file's open and the decoder's swap on the media lane (one-scheduler, row 148)
            opens.push((*id, resolved.clone(), crate::util::media_label(path), known.is_some()));
            if known.is_some() {
                // the SAME media with another file (a still's update, a relink): its ready thumbnails, poster and the
                // bin's textures are of the old picture — the key `ThumbKey{media, t}` does not see the path
                // (save-frame C3; the same as a generator's retune)
                self.thumbs.retune_media(*id, resolved);
                self.thumb_textures.retain(|k, _| k.media != *id);
                self.bin_last_good.remove(id);
                continue;
            }
            self.thumbs.add_media(*id, resolved);
            self.thumbs.invalidate_media(*id);
        }
        let gone: Vec<MediaId> =
            self.media_paths.keys().filter(|id| !cur.contains_key(id)).copied().collect();
        if !opens.is_empty() || !gone.is_empty() {
            let sources = self.player.sources();
            let (answer, reply) = kt_time::sched::Answer::new();
            media_lane().post(move |_| {
                let mut done = Vec::new();
                for (id, resolved, label, known) in opens {
                    let (src, err) = crate::util::open_source_or_placeholder(&resolved, db.as_deref(), &label, crate::util::Purpose::Preview);
                    // MATERIAL LENGTH — comes from whoever opened the source (R.63 item 2).
                    // A placeholder does not know its own length — its passport is empty.
                    let len = if err.is_none() { Some(src.info().duration).filter(|d| d.0 > 0) } else { None };
                    if known {
                        sources.replace_media(id, src);
                    } else {
                        sources.add_media(id, src);
                    }
                    done.push((id, len, err));
                }
                for id in gone {
                    sources.remove_media(id);
                }
                reply.send(MediaDone::Synced(done));
                crate::wake::now();
            });
            self.media_asks.push(MediaAsk { answer, then: MediaThen::Sync });
            self.take_media(media_grace());
        }
        self.media_paths = cur;
        self.sync_gen_sources();
    }

    /// “Create generator” from the bin menu (R.52): media + source +
    /// card + the parameters window at once. The clip is NOT placed — the card is
    /// dragged to the timeline or “Place at cursor” is pressed, as for a file.
    /// New generator: the media AND the CLIP under the cursor — in one batch, one
    /// history step (R.53, item 416).
    ///
    /// Before this item the menu entry created only the media in the bin: the window
    /// of parameters opened, but there was nothing in the preview — a title had to be typed
    /// blind, then go to the bin and place the card by hand.
    /// Ctrl+Z returns everything at once, because the batch is one.
    /// Create a generator of `kind` at the cursor on track 1 of its streams: the tests' and the
    /// harness's shortcut (the person's entries go through `create_generator_by_selection`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn create_generator(&mut self, kind: kt_model::GeneratorKind) {
        self.create_generator_at(kind, self.player.transport.playhead(), None);
    }

    /// A generator's kind changed — in its window's gallery or from its bin card — as ONE history
    /// step: the media path, and every picture event's sound pair kept in step with the new kind
    /// (generator-menu-one-item D2). The window's gallery is the one way to a kind since kkt-26.11.20 A1.
    pub(crate) fn gen_kind_switch_cmds(&self, media: MediaId, kind: &kt_model::GeneratorKind) -> Vec<Command> {
        let set = Command::SetMediaPath { id: media, path: kt_model::gen_kind_path(kind) };
        self.with_gen_sound(media, None, kind, set)
    }

    /// A value edit of one generator event, as commands: the values, and its sound event brought or
    /// taken when the edit switches its sound on or off (SMPTE's tone, Sync flash's beep — found-defects
    /// 1000). `None` — the sound stays as it was: a plain `SetClipGen`.
    pub(crate) fn gen_value_cmds(&self, id: ClipId, kind: &kt_model::GeneratorKind) -> Option<Vec<Command>> {
        let sounds = |k: &kt_model::GeneratorKind| kt_media::generator::GeneratorSource::info_for(k).has_audio;
        let c = self.model.clip(id)?;
        if c.r#gen.as_ref().is_some_and(sounds) == sounds(kind) {
            return None;
        }
        // edited through its sound half, which may be the one that goes: the picture takes the values
        let picture = self
            .model
            .project()
            .clips
            .iter()
            .find(|p| p.kind == ClipKind::Video && p.media == c.media && (p.id == id || (p.link_group.is_some() && p.link_group == c.link_group)))?
            .id;
        let set = Command::SetClipGen { id: picture, kind: Some(kind.clone()) };
        Some(self.with_gen_sound(c.media, Some(picture), kind, set))
    }

    /// `set`, which gives `kind` to a generator's events — of one picture event (`only`: values live on
    /// the event) or of every one of the media, in every reel (a kind change, "apply to all") — with
    /// their sound events kept in step in the same step of history.
    pub(crate) fn with_gen_sound(
        &self,
        media: MediaId,
        only: Option<ClipId>,
        kind: &kt_model::GeneratorKind,
        set: Command,
    ) -> Vec<Command> {
        let sounds = kt_media::generator::GeneratorSource::info_for(kind).has_audio;
        let sound = Command::SetGenSound {
            media,
            only,
            sounds,
            first_id: self.next_clip_id(),
            first_group: self.next_group_id(),
            strips: self
                .model
                .bands()
                .iter()
                .map(|b| (b.base.get(LaneKind::Video), b.len.get(LaneKind::Video), b.base.get(LaneKind::Audio)))
                .collect(),
        };
        // a sound half goes before the values that silence it, and comes after the ones it copies
        if sounds { vec![set, sound] } else { vec![sound, set] }
    }

    /// "Create a generator…" from Edit or the bin (kkt-26.11.20 A1: one item, by the track): the
    /// kind by the selected track — the track of the earliest selected event (a solid colour on
    /// video, a tone on audio), created there at the cursor; nothing selected → a solid colour on
    /// video track 1. The window it opens changes the kind.
    pub fn create_generator_by_selection(&mut self) {
        let lane = self
            .selected
            .iter()
            .filter_map(|id| self.model.clip(*id))
            .min_by_key(|c| (c.start, c.id))
            .map(|c| (c.kind, c.lane));
        let stream = lane.map_or(ClipKind::Video, |(kind, _)| kind);
        if let Some(kd) = crate::gen_ui::first_kind_for(stream) {
            self.create_generator_at(kd, self.player.transport.playhead(), lane);
        }
    }

    /// Create a generator at `at` (generators-placement-and-audio D1): Edit and the bin pass the
    /// cursor and no track (track 1 of each stream), a track's right-click menu the clicked place.
    pub fn create_generator_at(
        &mut self,
        kind: kt_model::GeneratorKind,
        at: Tick,
        lane: Option<(ClipKind, u32)>,
    ) {
        // R.59, stage 2: in the media path — the KIND; values travel to the EVENT.
        let path = kt_model::gen_kind_path(&kind);
        let id = MediaId(self.next_media_id());
        // the source is raised by us (the sync snapshot — BEFORE apply); it also gives
        // the passport by which the set of clips is computed
        let src = match crate::util::open_source(&path) {
            Ok(s) => s,
            Err(e) => {
                self.note(e);
                return;
            }
        };
        let info = src.info().clone();
        self.media_paths.insert(id, path.clone());
        let mut cmds = vec![Command::AddMedia { id, path: path.clone() }];
        cmds.extend(self.clip_cmds_for(id, &info, at, lane));
        // the values chosen in the menu — onto the events of this same batch: in one
        // history step, like all the rest of the creation (R.53, item 416)
        for c in cmds.iter_mut() {
            if let Command::AddClip(ev) = c {
                ev.r#gen = Some(kind.clone());
            }
        }
        if !self.apply_batch(cmds) {
            self.media_paths.remove(&id);
            return;
        }
        self.player.add_media(id, src);
        self.thumbs.add_media(id, path);
        self.open_generator_editor(id);
    }

    /// The media watch looks at the files on events (one-scheduler): the window gets or loses
    /// focus, playback starts or stops. Nothing at rest, nothing on a pointer move.
    fn poke_media_watch(&mut self, ctx: &egui::Context) {
        let Some(w) = &self.watchdog else { return };
        let seen = (ctx.input(|i| i.viewport().focused), self.player.transport.is_playing());
        if seen != self.watch_seen {
            self.watch_seen = seen;
            w.poke();
        }
    }

    pub(crate) fn poll_returned_sources(&mut self) {
        // one look at a time: a look in flight answers through `take_media`
        if self.placeholder_media.is_empty()
            || self.media_asks.iter().any(|a| matches!(a.then, MediaThen::Returned))
        {
            return;
        }
        let offline = self.offline.lock().unwrap().clone();
        let base = self.project_path.as_deref().and_then(|p| p.parent());
        let db = self.cache_folder();
        let back: Vec<(MediaId, String, String)> = self
            .model
            .project()
            .media
            .iter()
            .filter(|m| self.placeholder_media.contains(&m.id) && !offline.contains(&m.id))
            .map(|m| (m.id, crate::util::media_label(&m.path), resolve_media_path(base, &m.path)))
            .collect();
        if back.is_empty() {
            return;
        }
        // the file opens and its placeholder's decoder is swapped (a join) on the media lane
        // (one-scheduler, row 148); it had a thread of its own and swapped on the UI thread
        let sources = self.player.sources();
        let (answer, reply) = kt_time::sched::Answer::new();
        media_lane().post(move |_| {
            let mut ok = Vec::new();
            for (id, label, path) in back {
                // did not open again — the placeholder stays, there is nothing to complain about
                if let Ok(src) = crate::util::open_source_for(&path, db.as_deref(), crate::util::Purpose::Preview) {
                    sources.replace_media(id, src);
                    ok.push((id, label, path));
                }
            }
            reply.send(MediaDone::Returned(ok));
            crate::wake::now();
        });
        self.media_asks.push(MediaAsk { answer, then: MediaThen::Returned });
    }

    /// "Decode video on the card" was ticked or unticked (device-decode-sources D11): the sources opened from
    /// now on follow it, and the player's are opened anew. No frame changes.
    pub(crate) fn decode_choice_changed(&mut self) {
        kt_ffmpeg::set_decode_device(self.start.store.start.decode_on_card);
        // (the environment's word is the last)
        if kt_ffmpeg::decode_device_env().is_some() {
            return;
        }
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let db = self.cache_folder();
        let files: Vec<(MediaId, String)> = self
            .model
            .doc()
            .media
            .iter()
            .filter(|m| !self.placeholder_media.contains(&m.id) && !kt_model::is_pseudo_path(&m.path))
            .map(|m| (m.id, resolve_media_path(base.as_deref(), &m.path)))
            .collect();
        if files.is_empty() {
            return;
        }
        let sources = self.player.sources();
        let (answer, reply) = kt_time::sched::Answer::new();
        media_lane().post(move |_| {
            for (id, path) in files {
                // one that does not open now goes on as it is
                if let Ok(src) = crate::util::open_source_for(&path, db.as_deref(), crate::util::Purpose::Preview) {
                    sources.replace_media(id, src);
                }
            }
            reply.send(MediaDone::Synced(Vec::new()));
            crate::wake::now();
        });
        self.media_asks.push(MediaAsk { answer, then: MediaThen::Sync });
    }

    /// Region by a range marker + selection of its events (R.33 item 8): ONE
    /// body for a double click on the reel and any future menu item.
    pub fn region_from_marked_range(&mut self, marker_start: i64) {
        let Some(m) =
            self.model.project().markers.iter().find(|m| m.t.0 == marker_start && m.is_range())
        else {
            return;
        };
        let Some(r) = Region::normalized(m.t, m.end()) else { return };
        let ids: Vec<ClipId> = self
            .model
            .project()
            .clips
            .iter()
            .filter(|c| r.intersects_clip(c))
            .map(|c| c.id)
            .collect();
        self.model.set_region(Some(r));
        self.on_region_changed();
        self.selected.clear();
        self.selected.extend(ids);
        if !self.selected.is_empty() {
            self.selected_morph.clear();
            self.selected_camera.clear();
        }
    }

    /// A marker at point `at` — ONE body for the M gesture and the “Marker
    /// here” menu item (item 11 from the user: “marker here with a selected region
    /// must produce a region marker… obviously there are paired ways to do something”).
    /// Paired ways must take the context into account identically —
    /// item 17 of the checklist in apps/kt-app/AGENTS.md.
    pub fn marker_here(&mut self, at: Tick) {
        // R.24 (the user’s gesture, verbatim): “with a selected region and
        // the cursor inside it — m gives marked_range, with the cursor outside the region —
        // a single marker at the cursor”. A repeated M on the same region is a toggle.
        // The region’s edges count as “inside”: a right click on the edge is
        // a click ON the region, not beside it.
        if let Some(r) = self.model.project().region
            && (r.contains(at) || at == r.start || at == r.end)
        {
            let dur = r.end - r.start;
            let at_start = self.model.project().markers.iter().find(|m| m.t == r.start).cloned();
            match at_start {
                Some(m) if m.duration == dur => {
                    self.apply(Command::RemoveMarker { at: r.start });
                }
                Some(_) => {
                    // a point marker at the start of a region — stretch it into a range
                    self.apply(Command::SetMarkerDuration { at: r.start, duration: dur });
                }
                None => {
                    if self.apply(Command::AddMarker { at: r.start, duration: dur }) {
                        self.marker_edit =
                            Some(MarkerEdit { at: r.start.0, buf: String::new(), is_new: true });
                        self.marker_edit_focus = true;
                    }
                }
            }
            return;
        }
        // magnet as in the old one: remove the nearest within the threshold, otherwise add
        let threshold = ((crate::timeline::SNAP_PX * self.ticks_per_px) as i64).max(900);
        let near = self
            .model
            .project()
            .markers
            .iter()
            .map(|m| m.t)
            .min_by_key(|t| (t.0 - at.0).abs())
            .filter(|t| (t.0 - at.0).abs() <= threshold);
        match near {
            Some(t) => {
                self.apply(Command::RemoveMarker { at: t });
            }
            None => {
                // new marker: immediately open the name field (item 1 of round 10);
                // a click elsewhere / Esc leaves the marker without a name
                if self.apply(Command::AddMarker { at, duration: Tick::ZERO }) {
                    self.marker_edit =
                        Some(MarkerEdit { at: at.0, buf: String::new(), is_new: true });
                    self.marker_edit_focus = true;
                }
            }
        };
    }

    /// "Marker over the region" (the region-edge menu, marker-region-split): ALWAYS a new range
    /// marker over the region, never a change of the one there. An equal range is removed — the
    /// toggle M has; a different marker at the region's start stays as it is, and the refusal names
    /// the item that changes it (rule 16). One marker per tick is the model's rule.
    pub fn marker_over_region_new(&mut self, r: Region) {
        let dur = r.end - r.start;
        match self.model.project().markers.iter().find(|m| m.t == r.start) {
            Some(m) if m.duration == dur => {
                self.apply(Command::RemoveMarker { at: r.start });
            }
            Some(_) => self.note(tr(k::msg::MARKER_REGION_TAKEN)),
            None => {
                if self.apply(Command::AddMarker { at: r.start, duration: dur }) {
                    self.marker_edit = Some(MarkerEdit { at: r.start.0, buf: String::new(), is_new: true });
                    self.marker_edit_focus = true;
                }
            }
        }
    }

    /// The marker "Stretch the marker over the region" would change: the one at the region's start
    /// whose length is not the region's (`None` — the item is not offered).
    pub fn marker_to_stretch(&self, r: Region) -> Option<Tick> {
        let dur = r.end - r.start;
        self.model.project().markers.iter().find(|m| m.t == r.start && m.duration != dur).map(|m| m.t)
    }

    /// "Stretch the marker over the region": the marker at the region's start takes the region's
    /// length, its name kept (what "Marker over the region" did before the split).
    pub fn stretch_marker_over_region(&mut self, r: Region) {
        if let Some(at) = self.marker_to_stretch(r) {
            self.apply(Command::SetMarkerDuration { at, duration: r.end - r.start });
        }
    }

    /// The marking gesture (auto-ducking-by-role D9): ONE `SetRole` over the given things —
    /// one undo step — and the status line says what was marked. `None` takes the role away.
    /// Every door (the header chip, the Role menu, "Mark the region as", the brush, the
    /// named area's Role submenu) lands here.
    pub(crate) fn mark_things(
        &mut self,
        clips: Vec<kt_model::ClipId>,
        tracks: Vec<kt_model::TrackId>,
        markers: Vec<Tick>,
        areas: Vec<String>,
        role: Option<String>,
    ) -> bool {
        if clips.is_empty() && tracks.is_empty() && markers.is_empty() && areas.is_empty() {
            return false;
        }
        let n = clips.len() + tracks.len() + markers.len() + areas.len();
        let named = role.as_deref().map(crate::roles_ui::display).unwrap_or_default();
        let ok = self.apply(Command::SetRole { clips, tracks, markers, areas, role });
        if ok {
            if named.is_empty() {
                self.note(tr(k::roles::REMOVE).to_string());
            } else {
                self.note(crate::tf!(k::roles::MARKED_N, named, n.to_string()));
            }
        }
        ok
    }

    /// The SELECTION marked with a built-in role (the `Role 1…5` commands): the selected events
    /// only — the selection is a set of clips.
    pub(crate) fn mark_selection(&mut self, role: &str) {
        let clips: Vec<kt_model::ClipId> = self.selected.iter().copied().collect();
        if clips.is_empty() {
            return;
        }
        if self.apply(Command::SetRole {
            clips,
            tracks: vec![],
            markers: vec![],
            areas: vec![],
            role: Some(role.to_string()),
        }) {
            let n = self.selected.len();
            self.note(crate::tf!(
                k::roles::MARKED_N,
                crate::roles_ui::display(role),
                n.to_string()
            ));
        }
    }

    /// "Mark the region as" (D9.3): a range marker over the region with the role — a batch of
    /// [AddMarker, SetRole] is one undo step. A marker that already spans the region takes the
    /// role from its own row; one that spans something else refuses by name.
    pub(crate) fn mark_region_as(&mut self, r: Region, role: &str) {
        let dur = r.end - r.start;
        let existing = self.model.project().markers.iter().find(|m| m.t == r.start).map(|m| m.duration);
        match existing {
            Some(d) if d == dur => {
                if self.apply(Command::SetRole {
                    clips: vec![],
                    tracks: vec![],
                    markers: vec![r.start],
                    areas: vec![],
                    role: Some(role.to_string()),
                }) {
                    self.note(crate::tf!(
                        k::roles::MARKED_N,
                        crate::roles_ui::display(role),
                        1usize.to_string()
                    ));
                }
            }
            Some(_) => self.note(tr(k::msg::MARKER_REGION_TAKEN)),
            None => {
                if self.apply_batch(vec![
                    Command::AddMarker { at: r.start, duration: dur },
                    Command::SetRole {
                        clips: vec![],
                        tracks: vec![],
                        markers: vec![r.start],
                        areas: vec![],
                        role: Some(role.to_string()),
                    },
                ]) {
                    self.note(crate::tf!(
                        k::roles::MARKED_N,
                        crate::roles_ui::display(role),
                        1usize.to_string()
                    ));
                }
            }
        }
    }

    /// Region in/out from the cursor; without a region — a seed [cursor, cursor+1 s].
    pub fn set_region_edge_from_cursor(&mut self, set_start: bool) {
        let at = self.player.transport.playhead();
        let cur =
            self.model.project().region.unwrap_or(Region { start: at, end: Tick(at.0 + 90_000) });
        let r = if set_start {
            Region::normalized(at, cur.end.max(Tick(at.0 + 90)))
        } else {
            Region::normalized(cur.start.min(at), at)
        };
        self.model.set_region(r);
        self.on_region_changed();
    }

    /// Is it time to autosave: every 30 s, not during a gesture and not while
    /// playing — but if there is no quiet moment for longer than two intervals, we write
    /// anyway (losing edits is worse than a one-off flicker, item 4 of round 11).
    pub fn autosave_due(&self) -> bool {
        let idle = self.last_autosave.elapsed().as_secs();
        if idle < self.autosave_secs {
            return false;
        }
        !self.autosave_busy() || idle >= self.autosave_secs * 2
    }

    /// A gesture or playback: an autosave waits for it, at most two intervals (`autosave_due`).
    fn autosave_busy(&self) -> bool {
        self.drag.is_some() || self.bin_drag.is_some() || self.player.transport.is_playing()
    }

    pub fn clear_region(&mut self) {
        self.model.set_region(None);
        // item 16 of round 6: without a region an armed loop — “the lamp is on,
        // it does not loop” (and survived a restart) — we switch it off along with it
        self.model.set_loop_enabled(false);
        self.on_region_changed();
    }

    /// Esc: clear the region, WITHOUT touching the loop (item 3 of round 11). The loop is a
    /// separate intent of the user; only the explicit “Clear region” command used to switch it
    /// off, and Esc switched it off as well.
    pub fn clear_region_keep_loop(&mut self) {
        self.model.set_region(None);
        self.on_region_changed();
    }

    pub fn toggle_loop(&mut self) {
        let on = !self.model.project().loop_enabled;
        self.model.set_loop_enabled(on);
        self.on_region_changed();
    }

    /// Syncing the region/loop with the player.
    ///
    /// `set_project` is NOT called here (R.43, item 296): the region and `loop_enabled`
    /// live in the “convenience” state; the engine does not read them from the project
    /// at all — the loop arrives via a separate `set_loop_region`.
    /// And `set_project` is a clone of the whole project plus a rebuild of both
    /// renderers: on the user’s edit (1961 events) every shift of the region border
    /// and every press of Loop stopped the audio-render thread, the ring emptied,
    /// and callback underruns began — “the region is somehow broken during playback”.
    /// Edits of the CONTENT go through `apply`/`apply_batch`, and they are what bring
    /// the project to the player.
    pub fn on_region_changed(&mut self) {
        let p = self.model.project();
        let region =
            p.region.filter(|_| p.loop_enabled).map(|r| kt_time::TickRange::new(r.start, r.end));
        self.player.set_loop_region(region);
        self.dirty_ui = true;
    }

    /// Cut (kkt-26.11.29 F3, found-defects 1010): Copy, then what it took goes — a region's interior on every
    /// track, an event's part under the region, or the selected events whole — as one undo step. Nothing moves
    /// up to close the gap (a lift, as the region's cut-out does).
    pub fn cut_selection(&mut self) {
        let Some(took) = self.copy_selection() else { return };
        let mut next = self.next_clip_id();
        // the region and the part free their span, the events theirs (ripple-and-trim-modes D2, D3)
        let landed = match took {
            Took::Region(r) => self.apply_region_cut(r),
            Took::Part(ids, r) => {
                let cmds = kt_model::ops::punch_out_of(self.model.project(), r, &ids, &mut next);
                let rows = self.rows_of(&ids);
                !cmds.is_empty() && self.apply_freeing(cmds, vec![(r.start, r.end)], rows)
            }
            Took::Events => return self.delete_selected(),
        };
        if landed {
            self.selected.clear();
        }
    }

    pub fn copy_selection(&mut self) -> Option<Took> {
        // WHAT COPY TAKES (selection-copy-target, ktprompts 26.10.18 item 4: "if I selected one
        // event, copy-paste must take it, not the region I selected"). Three rules, in order:
        // exactly ONE event selected (link partners count as one — a click on a video event
        // selects an A/V pair) → that event whole, or its part under a region that crops it (B10),
        // the region is left as it is; otherwise a region
        // → the region block, as before; otherwise → the selected events. Several selected events
        // keep the region first: the range marker's double-click selects the events it crosses
        // AND sets the region, and its copy must stay cropped to the marker.
        let ids = self.selected_with_groups();
        let one_event = {
            let p = self.model.project();
            let mut units: Vec<(bool, u64)> = ids
                .iter()
                .filter_map(|id| p.clips.iter().find(|c| c.id == *id))
                .map(|c| match c.link_group {
                    Some(g) => (true, g.0),
                    None => (false, c.id.0),
                })
                .collect();
            units.sort();
            units.dedup();
            units.len() == 1
        };
        // kkt-26.11.01b B10 (the owner's rule as taken 2026-11-01): a region that CROPS the one
        // selected event copies that event's part under the region and nothing of the other tracks.
        let crops = |p: &kt_model::Project, r: Region| {
            ids.iter().filter_map(|id| p.clips.iter().find(|c| c.id == *id)).any(|c| {
                r.intersects_clip(c) && (r.start > c.start || r.end < c.start + c.duration)
            })
        };
        // kkt-26.11.29 F2 (found-defects 1009, his B10 again): what was done LAST is what is copied. A region set
        // after the selection is what the person points at now (the event stayed selected from an earlier
        // click) and copies itself with its events, cropped; a click on an event after the region is his
        // v26.10.18 item 4, the event. A double click on a range marker and a triple click set both at once.
        let region = self.model.project().region;
        let region_after = region.is_some() && region != self.sel_made.1;
        let ((mut block, what), took) = match region {
            Some(r) if region_after => {
                ((kt_model::ops::copy_region_block(self.model.project(), r), k::msg::COPIED_REGION), Took::Region(r))
            }
            Some(r) if one_event && crops(self.model.project(), r) => (
                (kt_model::ops::copy_clips_in(self.model.project(), &ids, r), k::msg::COPIED_EVENT_PART),
                Took::Part(ids.clone(), r),
            ),
            _ if one_event => ((kt_model::ops::copy_clips(self.model.project(), &ids), k::msg::COPIED_EVENT), Took::Events),
            Some(r) => ((kt_model::ops::copy_region_block(self.model.project(), r), k::msg::COPIED_REGION), Took::Region(r)),
            // without a region — everything selected (each with its own link group)
            None => ((kt_model::ops::copy_clips(self.model.project(), &ids), k::msg::COPIED_EVENTS), Took::Events),
        };
        // THE CLIPBOARD LIVES IN THE COORDINATES OF THE OWNING REEL (R.56, item 450).
        // We copy FROM the WORKING view, and in it the unfolded band sits with an offset
        // `base[kind]`, and the offsets of video, audio and morph rows are DIFFERENT.
        // A repeated paste would put these numbers as they are — video would land at the
        // ceiling, audio at the bottom, and the morpher at the very bottom, where a new row
        // would be started for it. This is exactly what the owner complained about.
        // The block’s reel is decided by the FIRST event, not by “at least one band found”:
        // a region touching both the root and a band, otherwise
        // it would be localised into the reel and throw out the root majority.
        let band = block
            .clips
            .first()
            .and_then(|c| self.model.band_of_row(kt_model::lane_key(c).0, c.lane))
            .map(|b| (b.base, b.len));
        let root = kt_model::LaneBases::default();
        let (base, len) = band.unwrap_or((
            root,
            // root: “own” = everything BELOW the start of any band
            kt_model::LaneBases::of_root(self.model.project()),
        ));
        let dropped = block.localize(base, len);
        if dropped > 0 {
            self.note(crate::tf!(k::msg::COPY_ONE_REEL, dropped));
        }
        if block.clips.is_empty() {
            self.note(tr(k::msg::NOTHING_TO_COPY));
            None
        } else {
            // the status line names WHICH rule fired: three branches are told apart only so
            // (rule 16 of the checklist: an action says what it did)
            self.note(crate::tf!(what, block.clips.len()));
            self.clipboard = block;
            self.clipboard_media = self.media_of_clipboard();
            Some(took)
        }
    }

    /// The paste prefix window (R.35 item 4). Non-blocking: the paste position is
    /// frozen, Enter pastes, Esc cancels (it is also in the Esc cascade),
    /// on closing focus is RETURNED — otherwise hotkeys would die until
    /// a click elsewhere (rule 14, defect of item 8 of round 12).
    fn draw_paste_names(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.paste_names.take() else { return };
        let mut go = false;
        let mut cancel = false;
        let mut open = true;
        let win = crate::window_shell::Shell::new(
            egui::Id::new("paste_names"),
            tr(k::msg::PASTE_PREFIX_TITLE),
            crate::window_shell::Kind::Dialog,
        )
            .show(ctx, |ui| {
                // the body fills the window; the buttons stay at its bottom (windows-fill-their-area)
                crate::widgets::window_body(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(k::msg::PASTE_PREFIX_LABEL));
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut d.affix)
                            .desired_width(180.0)
                            .hint_text(tr(k::msg::PASTE_AFFIX_DEFAULT)),
                    );
                    if d.focus {
                        resp.request_focus();
                        d.focus = false;
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                    // the side — a toggle next to the field, not a second window:
                    // it is the same choice, not a separate setting
                    if ui.selectable_label(d.before, tr(k::msg::PASTE_AFFIX_BEFORE)).clicked() {
                        d.before = !d.before;
                    }
                });
                // live preview: the user sees the name BEFORE pasting
                let sample = self
                    .clipboard
                    .areas
                    .first()
                    .map(|a| a.name.clone())
                    .or_else(|| {
                        self.clipboard
                            .markers
                            .iter()
                            .find(|m| !m.name.is_empty())
                            .map(|m| m.name.clone())
                    })
                    .unwrap_or_default();
                if !sample.is_empty() {
                    let a = d.affix.trim();
                    let shown = if a.is_empty() {
                        sample.clone()
                    } else if d.before {
                        format!("{a} {sample}")
                    } else {
                        format!("{sample} {a}")
                    };
                    ui.label(
                        egui::RichText::new(kt_model::unique_name(
                            &self.model.project().taken_names(),
                            &shown,
                            "copy",
                        ))
                        .strong(),
                    );
                }
                ui.label(egui::RichText::new(tr(k::msg::PASTE_PREFIX_NOTE)).weak().small());
                });
                ui.horizontal(|ui| {
                    if ui.button(tr(k::msg::PASTE_DO)).clicked() {
                        go = true;
                    }
                    if ui.button(tr(k::fx::CANCEL)).clicked() {
                        cancel = true;
                    }
                });
            });
        if win.closed() {
            open = false;
        }
        if go {
            let (at, row, affix, before) = (d.at, d.row, d.affix.trim().to_string(), d.before);
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("paste_names")));
            self.paste_here(at, row, affix, before);
            return;
        }
        if cancel || !open {
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("paste_names")));
            return;
        }
        self.paste_names = Some(d);
    }

    /// Preset name window (reference — the paste prefix window, t250):
    /// live preview of the final name, Enter/Esc, focus is returned on
    /// closing. The model is NOT touched — this is a write to the user’s file.
    fn draw_preset_save(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.preset_save.take() else { return };
        let mut go = false;
        let mut cancel = false;
        let mut open = true;
        let taken = self.presets.taken_names();
        let win = crate::window_shell::Shell::new(
            egui::Id::new("preset_save"),
            tr(k::msg::PRESET_SAVE_TITLE),
            crate::window_shell::Kind::Dialog,
        )
            .show(ctx, |ui| {
                // the body fills the window; the buttons stay at its bottom (windows-fill-their-area)
                crate::widgets::window_body(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr(k::msg::PRESET_NAME_LABEL));
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut d.name)
                            .desired_width(f32::INFINITY)
                            .hint_text(tr(k::msg::PRESET_NAME_HINT)),
                    );
                    if d.focus {
                        resp.request_focus();
                        d.focus = false;
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                });
                // live preview: the user sees the FINAL name before saving
                // (a taken one gets a suffix)
                let wanted = d.name.trim();
                if !wanted.is_empty() {
                    let taken_now: Vec<String> = taken
                        .iter()
                        .filter(|n| Some(n.as_str()) != d.rename_of.as_deref())
                        .cloned()
                        .collect();
                    let shown = kt_model::unique_name(&taken_now, wanted, "copy");
                    ui.label(egui::RichText::new(shown).strong());
                }
                ui.label(egui::RichText::new(tr(k::msg::PRESET_SAVE_NOTE)).weak().small());
                });
                ui.horizontal(|ui| {
                    if ui.button(tr(k::msg::PRESET_SAVE_DO)).clicked() {
                        go = true;
                    }
                    if ui.button(tr(k::fx::CANCEL)).clicked() {
                        cancel = true;
                    }
                });
            });
        if win.closed() {
            open = false;
        }
        if go && !d.name.trim().is_empty() {
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("preset_save")));
            let taken_now: Vec<String> = taken
                .iter()
                .filter(|n| Some(n.as_str()) != d.rename_of.as_deref())
                .cloned()
                .collect();
            let name = kt_model::unique_name(&taken_now, d.name.trim(), "copy");
            let res = match &d.rename_of {
                Some(old) => self.presets.rename(old, &name),
                None => self.presets.add(&name, &d.block),
            };
            match res {
                Ok(()) => self.note(format!("{} {name}", tr(k::msg::PRESET_SAVED))),
                Err(e) => self.note(format!("{}: {e}", tr(k::msg::PRESET_SAVE_FAILED))),
            }
            return;
        }
        if cancel || !open {
            ctx.memory_mut(|m| m.surrender_focus(egui::Id::new("preset_save")));
            return;
        }
        self.preset_save = Some(d);
    }
    /// Measure the media loudness by direct request (R.49, item 373).
    ///
    /// Exactly ON REQUEST: the display itself starts nothing (invariant 8),
    /// and the index service measures only what it already indexes.
    pub fn measure_loudness(&mut self, id: MediaId) {
        let Some(m) = self.model.project().file(id).cloned() else {
            return;
        };
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let index = self.cache_folder();
        let path = resolve_media_path(base.as_deref(), &m.path);
        let rev = self.model_rev;
        let kind = crate::analysis::AnalysisKind::Loudness(id);
        // “try again” is exactly the direct request: the negative cache
        // is cleared only here
        let retry = self.analysis.failure(kind).is_some();
        self.analysis.request_with(
            kind,
            rev,
            retry,
            move |ctl: crate::bg::BgCtl, send: crate::bg::BgSend<f32>| {
                let mut src = open_source_indexed(&path, index.as_deref())?;
                let total =
                    src.info().duration.to_audio_frames() / kt_time::AUDIO_BURST_FRAMES as i64;
                let mut meter = kt_fx::audio::loudness::LoudnessMeter::new();
                for b in 0..total.max(1) {
                    if ctl.should_stop() {
                        return Err("cancelled".into());
                    }
                    let Ok(burst) = src.read_audio_burst(b) else { break };
                    meter.feed(burst.data.as_slice());
                    if b % 64 == 0 {
                        send.send(b as f32 / total.max(1) as f32);
                    }
                }
                let l = meter.finish();
                Ok(crate::analysis::AnalysisOut::Loudness {
                    media: id,
                    lufs: l.lufs,
                    dbtp: l.dbtp,
                    lra: l.lra,
                })
            },
        );
    }

    /// The analysis task result has arrived.
    ///
    /// Stale protection by revision: while the task was computing, the user could
    /// have swapped the source or rebuilt the edit — a number computed on the old
    /// model must not be applied to the other one.
    fn on_analysis_done(
        &mut self,
        kind: crate::analysis::AnalysisKind,
        rev: u64,
        res: Result<crate::analysis::AnalysisOut, String>,
    ) {
        use crate::analysis::AnalysisOut as O;
        let out = match res {
            Ok(o) => o,
            Err(e) => {
                if e != "cancelled" {
                    self.warn(crate::tf!(k::msg::ANALYSIS_FAILED, e));
                }
                return;
            }
        };
        // stale protection: the revision AND the presence of the media. If the source was swapped —
        // a number computed on the previous file does not apply to it.
        let alive = |m: MediaId| self.model.project().file(m).is_some();
        let stale = self.model_rev != rev || !kind.media().into_iter().all(alive);
        match (kind, out) {
            (_, O::Loudness { media, lufs, dbtp, lra }) => {
                // a number for a vanished or swapped media does not belong to
                // this project: applying it would be lying about the material
                if stale {
                    return;
                }
                if let Some(l) = lufs {
                    self.loudness.lock().unwrap().insert(media, (l, dbtp, lra));
                }
            }
            (_, O::Program(found)) => self.on_program_matched(found),
            (_, O::Reading { scope, range, lufs, dbtp }) => self.on_reading(scope, range, lufs, dbtp),
            (_, O::Key { owner, found, rev }) => self.on_key_found(owner, found, rev),
        }
    }

    /// The same result trick as in the frame — for the stale-protection test.
    #[cfg(test)]
    pub(crate) fn on_analysis_done_for_test(
        &mut self,
        kind: crate::analysis::AnalysisKind,
        rev: u64,
        res: Result<crate::analysis::AnalysisOut, String>,
    ) {
        self.on_analysis_done(kind, rev, res);
    }

    /// Is there a NAMED item in the buffer — only then do we ask for the prefix
    /// (otherwise the paste goes silently, as before).
    pub(crate) fn clipboard_has_names(&self) -> bool {
        !self.clipboard.areas.is_empty()
            || self.clipboard.markers.iter().any(|m| !m.name.is_empty())
    }

    /// Ctrl+V: the time is the CURSOR, the row is under the mouse, if the mouse is over
    /// the timeline (R.56, item 450).
    pub fn paste_at_cursor(&mut self) {
        let (at, row) = (self.player.transport.playhead(), self.tl_hover_row);
        self.paste_at(at, row)
    }

    /// The “Paste” item of the right-hand menu: TIME AND ROW OF THE CLICK (R.56, item 450,
    /// the owner’s decision). By clicking on a specific place, the person names the
    /// place — they need not search for the cursor.
    pub fn paste_at_click(&mut self) {
        let at = self.ctx_at.unwrap_or_else(|| self.player.transport.playhead());
        let row = self.ctx_row;
        self.paste_at(at, row)
    }

    /// Paste into a NAMED place: the time and row of the click (the “Paste”
    /// item of the right menu) or the cursor and the row under the mouse (Ctrl+V).
    pub fn paste_at(&mut self, at: Tick, row: Option<(LaneKind, u32)>) {
        if self.clipboard.clips.is_empty() {
            self.note(tr(k::msg::CLIPBOARD_EMPTY));
            return;
        }
        // a named item in the buffer — we ask for the prefix with a window (R.35 item 4);
        // the paste PLACE is FROZEN, so that the cursor and the mouse under the window
        // do not move it away.
        if self.clipboard_has_names() && self.paste_names.is_none() {
            self.paste_names = Some(crate::app::PasteNamesDialog {
                at,
                row,
                affix: tr(k::msg::PASTE_AFFIX_DEFAULT).to_string(),
                before: false,
                focus: true,
            });
            return;
        }
        let (at, row) = match self.paste_names.take() {
            Some(d) => (d.at, d.row),
            None => (at, row),
        };
        self.paste_here(at, row, String::new(), false)
    }

    /// The media records the clipboard's events name, as the document holds them now.
    pub(crate) fn media_of_clipboard(&self) -> Vec<kt_model::MediaRef> {
        let doc = self.model.doc();
        let mut out: Vec<kt_model::MediaRef> = Vec::new();
        for c in self.clipboard.clips.iter() {
            if let Some(kt_model::Source::File(m)) = doc.source(c.media)
                && !out.iter().any(|o| o.id == m.id)
            {
                out.push(m.clone());
            }
        }
        out
    }

    /// The clipboard's media against the document now (found-defects 943): an id that still names the file it named
    /// when copied stays; one that names another file or nothing goes to the record of that file still in the
    /// document, else the file comes back as a new media (its still origin too) in the paste's own batch. A copied
    /// composition that no longer exists refuses the paste with the reason. Returns the commands and the id map.
    pub(crate) fn clipboard_media_now(&self) -> Result<MediaFix, String> {
        let doc = self.model.doc();
        let mut cmds = Vec::new();
        let mut remap = Vec::new();
        let mut next = self.next_media_id();
        let mut ids: Vec<MediaId> = self.clipboard.clips.iter().map(|c| c.media).collect();
        ids.sort();
        ids.dedup();
        for id in ids {
            let Some(was) = self.clipboard_media.iter().find(|m| m.id == id) else {
                // a composition (not a media record): it must still be there
                if doc.source(id).is_none() {
                    return Err(tr(k::msg::PASTE_MEDIA_GONE).to_string());
                }
                continue;
            };
            if matches!(doc.source(id), Some(kt_model::Source::File(m)) if m.path == was.path) {
                continue;
            }
            match doc.media.iter().find(|m| m.path == was.path) {
                Some(m) => remap.push((id, m.id)),
                None => {
                    let fresh = MediaId(next);
                    next += 1;
                    cmds.push(Command::AddMedia { id: fresh, path: was.path.clone() });
                    if was.still_of.is_some() {
                        cmds.push(Command::SetStillOrigin { id: fresh, origin: was.still_of });
                    }
                    remap.push((id, fresh));
                }
            }
        }
        Ok((cmds, remap))
    }

    /// The paste itself: ONE `paste_block` → ONE `apply_batch`.
    ///
    /// `row` — the row of the WORKING VIEW that was clicked. The block is stored in its own
    /// reel’s coordinates (see `copy_selection`), so here it is first brought to the row,
    /// and then, if the target row belongs to an unfolded band, it is translated
    /// into that band’s coordinates.
    pub(crate) fn paste_here(
        &mut self,
        at: Tick,
        row: Option<(LaneKind, u32)>,
        affix: String,
        before: bool,
    ) {
        // the media the copied events named: an id an undo freed and another file took is no longer theirs
        let (fixed, remap) = match self.clipboard_media_now() {
            Ok(x) => x,
            Err(why) => {
                self.refuse(why);
                return;
            }
        };
        let target = row.and_then(|(k, l)| self.model.band_of_row(k, l)).map(|b| (b.base, b.len));
        let local_row = row.map(|(k, l)| (k, l - target.map_or(0, |(b, _)| b.get(k))));
        let mut source = self.clipboard.clone();
        for c in source.clips.iter_mut() {
            if let Some((_, to)) = remap.iter().find(|(from, _)| *from == c.media) {
                c.media = *to;
            }
        }
        let (block, clamped) = source.shifted_to_row(local_row);
        if !clamped.is_empty() {
            self.note(tr(k::msg::PASTE_LANES_CLAMPED));
        }
        let mut block = block;
        // A PASTE INTO THE ROOT DOES NOT CLIMB INTO AN UNFOLDED BAND (R.62). Before change B
        // the band lay at the TAIL of the numeric space, and low numbers
        // always belonged to the root; now the band’s rows stand UNDER their own
        // instance, that is in the middle, and half of a pair (audio to the
        // clicked video) could silently move inside the reel. The row is
        // clicked for ONE kind — the other kinds step over the band.
        if target.is_none() && !self.model.bands().is_empty() {
            let mut push = kt_model::LaneBases::default();
            for k in [LaneKind::Video, LaneKind::Audio, LaneKind::Morph, LaneKind::Camera] {
                let Some((first, _)) = block.lane_span(k) else { continue };
                if let Some(b) = self.model.band_of_row(k, first) {
                    *push.get_mut(k) = b.base.get(k) + b.len.get(k) - first;
                }
            }
            block.offset_lanes(push);
        }
        // Tracks for the block are created EXPLICITLY. A silent growth in `AddClip`
        // with an unfolded band would put the event into the wrong reel: the number
        // `base` belongs to the band, and `base + len` — to nobody any more.
        let need = block.lanes_needed();
        let mut grow = Vec::new();
        let have = match target {
            Some((_, len)) => len,
            None => kt_model::LaneBases::of_root(self.model.project()),
        };
        for k in [LaneKind::Video, LaneKind::Audio, LaneKind::Morph, LaneKind::Camera] {
            let tail = match target {
                Some((base, len)) => base.get(k) + len.get(k),
                None => have.get(k),
            };
            for i in have.get(k)..need.get(k) {
                let at = tail + (i - have.get(k));
                grow.push(Command::InsertTrack { kind: k, at, copy_props_of: None });
            }
        }
        if let Some((base, _)) = target {
            block.offset_lanes(base);
        }
        let mut next_clip = self.next_clip_id();
        let mut next_group = self.next_group_id();
        let mut next_transition = self.next_transition_id();
        let mut next_morph = self.next_morph_id();
        let mut next_camera = self.next_camera_id();
        let names =
            kt_model::ops::PasteNames { affix, before, taken: self.model.project().taken_names() };
        let (cmds, end, skipped) = kt_model::ops::paste_block(
            &block,
            at,
            kt_model::ops::PasteIds {
                clip: &mut next_clip,
                group: &mut next_group,
                transition: &mut next_transition,
                morph: &mut next_morph,
                camera: &mut next_camera,
            },
            &names,
        );
        if skipped.morphers > 0 {
            self.note(crate::tf!(k::msg::PASTE_SKIPPED_MORPHERS, skipped.morphers));
        }
        if skipped.markers > 0 {
            self.note(crate::tf!(k::msg::PASTE_SKIPPED_MARKERS, skipped.markers));
        }
        let first = cmds.iter().find_map(|c| match c {
            Command::AddClip(ev) => Some(ev.id),
            _ => None,
        });
        // what the paste takes (ripple-and-trim-modes D3, D4: an insert): with the mode on the tail opens by the
        // block's length first, in the same batch; off, the footprint for the post-edit ripple
        let placed: Vec<(ClipId, (LaneKind, u32))> = cmds
            .iter()
            .filter_map(|c| match c {
                Command::AddClip(ev) => Some((ev.id, (kt_model::lane_key_of(ev.kind), ev.lane))),
                _ => None,
            })
            .collect();
        let mut rows: Vec<(LaneKind, u32)> = placed.iter().map(|p| p.1).collect();
        rows.sort_by_key(|r| (r.0 as u8, r.1));
        rows.dedup();
        let len = end - at;
        let ripple = match self.auto_ripple(&rows) {
            Some((scope, band)) => {
                match kt_model::ripple_plan(self.model.project(), at, len, &scope, band.as_ref(), self.model.bands()) {
                    Ok(plan) => Some(plan),
                    Err(r) => return self.ripple_refused(&r),
                }
            }
            None => None,
        };
        let said = ripple.as_ref().filter(|p| p.moved > 0).map(|p| self.ripple_said(p));
        // tracks are created BEFORE the content and in the same batch — one history
        // step for the whole paste
        let opened = ripple.map(|p| p.cmds).unwrap_or_default();
        let cmds = fixed.into_iter().chain(grow).chain(opened).chain(cmds).collect::<Vec<_>>();
        if self.apply_batch(cmds) {
            match said {
                Some(said) => self.note(said),
                None if !self.start.ripple.on() => {
                    self.mark_edit(
                        crate::ripple_ui::Freed::Took { at, len, placed: placed.iter().map(|p| p.0).collect() },
                        rows,
                    )
                }
                None => {}
            }
            match first {
                Some(id) => self.select_only(id),
                None => self.selected.clear(),
            }
            // the cursor to the end of the block — chain-paste (semantics of the old one)
            self.player.seek(end);
        }
    }

    /// S: ALWAYS a cut at the cursor (item 5): the selection + group; without a
    /// selection — all events under the cursor. Cutting out a region — only from the
    /// context menu (punch_out_action).
    pub fn cut_action(&mut self) {
        if !self.selected.is_empty() {
            self.split_selected();
        } else {
            self.split_all_at_cursor();
        }
    }

    /// Cut ALL clips crossing the cursor (S without a selection).
    pub fn split_all_at_cursor(&mut self) {
        let at = self.player.transport.playhead();
        let targets: Vec<ClipId> = self
            .model
            .project()
            .clips
            .iter()
            .filter(|c| {
                c.start + MIN_CLIP_DURATION <= at && at + MIN_CLIP_DURATION <= c.start + c.duration
            })
            .map(|c| c.id)
            .collect();
        if targets.is_empty() {
            self.note(tr(k::msg::NO_EVENTS_HERE));
            return;
        }
        let mut next_id = self.next_clip_id();
        let mut next_group = self.next_group_id();
        // one new group per old one (the right halves of pairs remain pairs)
        let mut group_map: std::collections::HashMap<GroupId, GroupId> =
            std::collections::HashMap::new();
        let mut cmds = Vec::new();
        #[allow(clippy::explicit_counter_loop)]
        for id in targets {
            let old_group = self.model.clip(id).and_then(|c| c.link_group);
            let new_group = old_group.map(|g| {
                *group_map.entry(g).or_insert_with(|| {
                    let ng = GroupId(next_group);
                    next_group += 1;
                    ng
                })
            });
            cmds.push(Command::Split { id, at, new_id: ClipId(next_id), new_group });
            next_id += 1;
        }
        self.apply_batch(cmds);
    }

    /// Cutting the interior of a region: the empty-space menu, Edit and its key (one body, rule 17).
    /// Without a region it says so instead of doing nothing (rule 16).
    pub fn punch_out_action(&mut self) {
        if self.model.project().region.is_none() {
            self.note(tr(k::msg::PUNCH_OUT_NO_REGION));
            return;
        }
        if let Some(r) = self.model.project().region
            && self.apply_region_cut(r)
        {
            self.selected.clear();
        }
    }

    /// Del: with a region = delete the crossing ones (+ partners), without — the selection.
    pub fn delete_action(&mut self) {
        // a selected morph block — priority (fix D6 of v1: with a drawn region
        // the morpher could not be deleted from the keyboard)
        if !self.selected_morph.is_empty() || !self.selected_camera.is_empty() {
            // in bulk: the frame now catches service blocks, and deletion must
            // remove EXACTLY what is highlighted (R.40)
            let cmds: Vec<Command> = self
                .selected_morph
                .iter()
                .map(|id| Command::RemoveMorpher { id: *id })
                .chain(self.selected_camera.iter().map(|id| Command::RemoveCamera { id: *id }))
                .collect();
            if self.apply_batch(cmds) {
                self.selected_morph.clear();
                self.selected_camera.clear();
            }
            return;
        }
        if let Some(r) = self.model.project().region {
            let cmds = kt_model::ops::delete_region(self.model.project(), r);
            if cmds.is_empty() {
                self.note(tr(k::msg::REGION_MISSES));
            } else {
                let ids: Vec<ClipId> =
                    cmds.iter().filter_map(|c| if let Command::RemoveClip { id } = c { Some(*id) } else { None }).collect();
                let (spans, rows) = (self.spans_of(&ids), self.rows_of(&ids));
                if self.apply_freeing(cmds, spans, rows) {
                    self.selected.clear();
                }
            }
        } else {
            self.delete_selected();
        }
    }

    pub fn trim_selected_start_to_cursor(&mut self) {
        // a selection of several: every selected event the playhead crosses (mass-edge-edits D4)
        if self.selected_one().is_none() && !self.selected.is_empty() {
            return self.edges_to_playhead(crate::mass_edges::EdgeWhich::Start);
        }
        let Some(sel) = self.require_one_selected() else { return };
        let at = self.player.transport.playhead();
        let cmds = kt_model::ops::trim_group_start_to(self.model.project(), sel, at);
        // one trim of the group (the model's command trims the partners): the edge trim's body, so it ripples too
        match cmds.as_slice() {
            [] => self.note(tr(k::msg::CURSOR_OUTSIDE)),
            [Command::TrimStart { id, new_start }] => {
                let (id, to) = (*id, *new_start);
                self.apply_trim(id, true, to);
            }
            _ => {
                self.apply_batch(cmds);
            }
        }
    }

    pub fn trim_selected_end_to_cursor(&mut self) {
        // a selection of several: every selected event the playhead crosses (mass-edge-edits D4)
        if self.selected_one().is_none() && !self.selected.is_empty() {
            return self.edges_to_playhead(crate::mass_edges::EdgeWhich::End);
        }
        let Some(sel) = self.require_one_selected() else { return };
        let at = self.player.transport.playhead();
        let cmds = kt_model::ops::trim_group_end_to(self.model.project(), sel, at);
        // one trim of the group (the model's command trims the partners): the edge trim's body, so it ripples too
        match cmds.as_slice() {
            [] => self.note(tr(k::msg::CURSOR_OUTSIDE)),
            [Command::TrimEnd { id, new_end }] => {
                let (id, to) = (*id, *new_end);
                self.apply_trim(id, false, to);
            }
            _ => {
                self.apply_batch(cmds);
            }
        }
    }

    /// Move the selection to the adjacent track of its own kind (the partner stays in place).
    pub fn move_selected_lane(&mut self, delta: i32) {
        let Some(sel) = self.require_one_selected() else { return };
        let Some(c) = self.model.clip(sel).cloned() else { return };
        let lanes = match c.kind {
            ClipKind::Video => self.model.project().lanes(kt_model::LaneKind::Video),
            ClipKind::Audio => self.model.project().lanes(kt_model::LaneKind::Audio),
        };
        let new_lane = (c.lane as i64 + delta as i64).clamp(0, lanes.saturating_sub(1) as i64);
        if new_lane as u32 != c.lane {
            // MoveClip moves the whole group in time; here the time does not change,
            // and the lane changes only for the selected one — semantics of the old one
            self.apply(Command::MoveClip {
                id: sel,
                new_start: c.start,
                new_lane: new_lane as u32,
            });
        }
    }

    /// “Add track” from the menu: to the end of its own kind. Goes through the same
    /// point as the paste from the context menu — otherwise the names and the
    /// display order diverge (item 5 of round 16).
    pub fn add_track(&mut self, kind: ClipKind) {
        let lk = match kind {
            ClipKind::Video => LaneKind::Video,
            ClipKind::Audio => LaneKind::Audio,
        };
        self.insert_lane_after_row(lk, None);
    }

    /// A/V magnet: the nearest clip of the opposite type of the same media
    /// within 2×threshold → common start/duration/link (the old magnetize).
    pub fn magnetize_selected(&mut self) {
        let Some(sel) = self.require_one_selected() else { return };
        let mut next_group = self.next_group_id();
        match kt_model::ops::magnetize_commands(
            self.model.project(),
            sel,
            Tick(90_000 * 5), // partner within 5 s
            &mut next_group,
        ) {
            None => self.note(tr(k::msg::NO_OTHER_KIND)),
            Some(cmds) if cmds.is_empty() => self.note(tr(k::msg::ALREADY_LINKED)),
            Some(cmds) => {
                if self.apply_batch(cmds) {
                    self.note(tr(k::msg::AV_LINKED));
                }
            }
        }
    }

    pub fn unlink_selected(&mut self) {
        let Some(sel) = self.require_one_selected() else { return };
        let group = self.model.clip(sel).and_then(|c| c.link_group);
        let ids: Vec<ClipId> = self
            .model
            .project()
            .clips
            .iter()
            .filter(|c| c.id == sel || (group.is_some() && c.link_group == group))
            .map(|c| c.id)
            .collect();
        self.apply_batch(ids.into_iter().map(|id| Command::UnlinkClip { id }).collect());
    }

    /// A held speed drag sets the rate only when it moves (input-without-work): each set resets the
    /// display clock's extrapolation, and it ran on every frame the button was down.
    fn set_rate_if_changed(&mut self, rate: f32) {
        let m = kt_engine::player::ENGINE_RATE_MAX;
        if rate.clamp(-m, m) != self.player.playback_rate() {
            self.player.set_playback_rate(rate);
        }
    }

    pub fn undo(&mut self) {
        if self.model.undo().is_ok() {
            self.model_rev += 1;
            kt_time::work::bump(kt_time::work::Work::ModelEdit);
            crate::telemetry::signal(crate::telemetry::Signal::Undo);
            self.push_project_to_player();
            self.sync_media_sources();
            self.dirty_content = true;
            self.bump_clip_hw();
        }
    }

    /// The band curve of the track's auto-ducking (auto-ducking-by-role 3.1): the automatic gain
    /// per burst over the covered range, when the analysis has landed. `None` — nothing yet (the
    /// job runs on the analysis lane once per content key; at rest nothing re-runs).
    pub(crate) fn band_curve_of(&self, track: kt_model::TrackId) -> Option<std::sync::Arc<[f32]>> {
        self.bands.curve_of(track)
    }

    /// The marked counts per role (auto-ducking-by-role 3.3): the section's list asks per
    /// frame while the window stands — the counts are per-revision content (a walk over the
    /// whole track content per role would follow the project into the frame, the t1914
    /// class), so they are computed ONCE per (instance, revision) and lent out. The roles
    /// not in the map have nothing marked.
    pub(crate) fn duck_counts(
        &mut self,
    ) -> std::sync::Arc<std::collections::HashMap<String, usize>> {
        let stamp = (self.model.instance(), self.model.revision());
        if self.duck_counts.as_ref().is_some_and(|(s, _)| *s == stamp) {
            if let Some((_, m)) = &self.duck_counts {
                return m.clone();
            }
        }
        let doc = self.model.doc();
        let mut m: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for role in crate::roles_ui::offered(&doc) {
            let count = kt_model::marked_count(&doc, &role);
            m.insert(role, count);
        }
        let arc = std::sync::Arc::new(m);
        self.duck_counts = Some((stamp, arc.clone()));
        arc
    }

    pub fn redo(&mut self) {
        if self.model.redo().is_ok() {
            self.model_rev += 1;
            kt_time::work::bump(kt_time::work::Work::ModelEdit);
            crate::telemetry::signal(crate::telemetry::Signal::Redo);
            self.push_project_to_player();
            self.sync_media_sources();
            self.dirty_content = true;
            self.bump_clip_hw();
        }
    }

    /// Rebuild the application in place (File → New/Open, a start tile, a lesson): the state that
    /// lives between projects (`start`) is carried across, the project being closed queues its
    /// poster, and a named project of the person's goes to the top of the recent list
    /// (welcome-window-and-tour D5).
    pub(crate) fn replace_with(&mut self, mut app: KtApp) {
        self.queue_poster();
        std::mem::swap(&mut app.start, &mut self.start);
        // read at the program's start; a new project reads no file for them (found-defects 911)
        std::mem::swap(&mut app.presets, &mut self.presets);
        std::mem::swap(&mut app.render_setup.presets, &mut self.render_setup.presets);
        // an answer about the project that goes is nobody's; what the person asked to be written goes on
        app.disk_asks = std::mem::take(&mut self.disk_asks).into_iter().filter(|a| a.whose != crate::disk::Whose::Project).collect();
        // the switch came with the store: the load above had none yet
        if !cfg!(test) && app.cache_mode() != Default::default() {
            app.set_persistent_cache();
        }
        let mut old = std::mem::replace(self, app);
        // its lock goes at once (a close): the new project's claim, posted after the swap, must
        // not meet the closed one's on the same file
        old.project_lock = None;
        release(old);
        self.note_recent();
    }

    /// The current named project goes to the top of the recent list (not a lesson sandbox).
    pub(crate) fn note_recent(&mut self) {
        if let Some(p) = self.project_path.clone()
            && !crate::lessons::is_sandbox(&p)
        {
            let made = self.start.made_from.take();
            self.start.store.touch_recent(&p, made.as_deref());
        }
    }

    /// File → New menu (item 3 of round 7): a fresh unnamed project in place.
    /// The old state (player/streams/watchdog) is dropped correctly AFTER the
    /// construction of the new one.
    pub fn new_project(&mut self) {
        if self.guard_unsaved(Pending::New) {
            self.replace_with(Self::new_empty(None));
        }
    }

    /// File → Open…: a dialog + recreation of the application in place.
    pub fn open_project_dialog(&mut self) {
        if self.guard_unsaved(Pending::Open) {
            self.open_project_dialog_now();
        }
    }

    /// Open a project at the request of the LIVE RIG (R.68).
    ///
    /// The same code as `File → Open`, but without a dialog and without the question about
    /// unsaved work: the rig opens projects one after another, and the modal window
    /// of the previous scenario would break the next one. The rig does not leave its own
    /// recovery behind it — otherwise the recovery file of scenario A would surface as a
    /// question for scenario B, which starts in its own process.
    fn bench_open(&mut self, ctx: &egui::Context, path: &Path) {
        // The egui MEMORY LIVES OUTSIDE KtApp. `*self = Self::open(..)` rebuilds the
        // program’s state from scratch, but the state of the WIDGETS (scroll positions,
        // collapses, window positions, focus and an unfinished drag) lies in
        // `egui::Context`, which belongs to eframe. Without a reset the scenario
        // inherited the previous one’s leftovers: on the third scenario in a row
        // a drag of an event simply did not start.
        // This is the “reset workplace” from the rig’s contract.
        ctx.memory_mut(|m| {
            m.data.clear();
            m.reset_areas();
        });
        ctx.stop_dragging();
        self.ask_open(path.to_path_buf(), OpenThen::Rig, None);
    }

    fn open_project_dialog_now(&mut self) {
        let Some(p) = pick_file(
            tr(k::dialog::OPEN_PROJECT),
            "Kinetren project",
            &[kt_model::project_file::EXTENSION],
        ) else {
            return;
        };
        self.ask_open(p, OpenThen::Open, None);
    }

    /// Menu File → Save As…: the dialog is forced (save() without
    /// project_path opens it itself); cancel returns the old path.
    pub fn save_as(&mut self) {
        let old = self.project_path.take();
        self.save_from = old.clone();
        self.save();
        self.save_from = None;
        if self.project_path.is_none() {
            self.project_path = old; // the user changed their mind
        }
    }

    pub fn save(&mut self) {
        let path = match self.project_path.clone() {
            Some(p) => p,
            // an unnamed project: Save-As dialog (item 12 — refusal here was
            // “this must not be a problem”)
            None => {
                let Some(p) = pick_save(
                    tr(k::dialog::SAVE_PROJECT),
                    "Kinetren project",
                    &[kt_model::project_file::EXTENSION],
                    self.save_hint.as_deref(),
                    UNTITLED_PROJECT,
                ) else {
                    // the user changed their mind: nothing was written, so nothing waiting goes on
                    self.after_save = None;
                    return;
                };
                // a name of the former extension is saved as `.ktren` (project-extension-ktren): a `.kt` written now
                // would be refused by this build's own Open
                let p = if p.extension().is_none() || kt_model::project_file::is_former_name(&p) {
                    p.with_extension(kt_model::project_file::EXTENSION)
                } else {
                    p
                };
                self.project_path = Some(p.clone());
                self.claim_project_later(&p);
                // the index DB and thumbnails can now live next to the project
                // the caches follow the project (project-cache-folder D4, D6): the lanes and the preview
                // go to the new folder now, what lies in the old one is carried on the index lane
                let was = self.save_from.take();
                let to = kt_media::cache_folder::of_project(&p);
                if let Some(from) = cache_folder_of(was.as_deref()) {
                    self.index.carry_cache(from, to.clone(), was, p.clone());
                }
                self.thumbs.set_cache(Some(to.clone()));
                if !cfg!(test) {
                    self.set_persistent_cache();
                }
                self.index.enqueue(Some(to), {
                    let base = p.parent();
                    self.model
                        .project()
                        .media
                        .iter()
                        .map(|m| (m.id, resolve_media_path(base, &m.path)))
                        .collect()
                });
                p
            }
        };
        // whose file it is is not known yet: the save goes on when the lock answers, and says it waits
        if self.lock_ask.as_ref().is_some_and(|a| !a.waived) {
            self.save_after_lock = true;
            self.note(tr(k::msg::WAITING_FOR_LOCK));
            return;
        }
        // The project is occupied by another copy — we ask ONCE per session (item 352).
        // We do not forbid it: a second copy is legitimate, and its work lies in its own
        // recovery file. But the program has no right to silently overwrite someone else’s Ctrl+S.
        if let Some(pid) = self.lock_holder
            && !self.lock_override
        {
            self.ask = Some(Ask::SaveOverLock { pid });
            return;
        }
        let ui = self.ui_state();
        self.model.set_ui_state(Some(ui.clone()));
        // the text and the write — with its two fsyncs — on the save lane (one-scheduler, row 98:
        // 6.7 s of a frozen interface on a busy disk); the newest Ctrl+S replaces a queued one
        let project = self.model.document();
        let retained = self.retained.clone();
        let guard = self.saved_rev.clone();
        let rev = self.model_rev;
        let (answer, reply) = kt_time::sched::Answer::new();
        let target = path.clone();
        // the newest save of the SAME file replaces a queued one; another file's save is its own
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            path.hash(&mut h);
            h.finish() | 1
        };
        save_lane().post_keyed(key, kt_time::sched::Token::new(), move |_| {
            let out = project_text_of(&project, &retained, target.parent());
            // under the watchdog: the background autosave must not overwrite our record
            // with its older snapshot (R.32)
            reply.send(write_project_guarded(&guard, &target, rev, &out));
            crate::wake::now();
        });
        self.saving = Some(Saving { path, rev, ui, answer });
        self.take_saved(save_grace());
    }

    /// Save, then do `p` once the write has LANDED (save-then-act). Every path that saves and then
    /// leaves the project goes through here: the write runs on the save lane, so `save()` returns
    /// with the unsaved flags still up. A failed or cancelled save drops `p` — the work stays.
    pub(crate) fn save_then(&mut self, p: Pending) {
        self.after_save = Some(p);
        self.save();
    }

    /// The outcome of a Ctrl+S, if it came within `grace`.
    pub(crate) fn take_saved(&mut self, grace: std::time::Duration) {
        let Some(sv) = &self.saving else { return };
        let res = match sv.answer.take_within(grace) {
            Some(r) => r,
            None if sv.answer.abandoned() => Err(std::io::Error::other("the save job ended")),
            None => return,
        };
        let Some(Saving { path, rev, ui, .. }) = self.saving.take() else { return };
        match res {
            Ok(SaveOutcome::Wrote { dir_synced }) => {
                crate::telemetry::signal(crate::telemetry::Signal::Saved);
                crate::tele_journal::project_act("project saved", Some(&path));
                // an edit made while the file was written is not in it: its asterisk stays
                if self.model_rev == rev {
                    self.dirty_content = false;
                    self.dirty_ui = self.dirty_ui && self.ui_state() != ui;
                }
                self.note(crate::tf!(k::msg::SAVED, path.display()));
                self.warn_if_dir_unsynced(dir_synced);
                self.save_workspace();
                // the welcome window's list and poster (D5): outside the project's folder
                self.note_recent();
                self.queue_poster();
                // the work went into the project — OUR OWN recovery is no longer
                // needed. We remove exactly our own (R.49, item 351): someone else’s nearby —
                // is the unsaved work of another copy of the program.
                if self.model_rev == rev {
                    self.drop_own_recovery();
                }
                // the updated stills' old pictures nothing names any more (save-frame A6)
                self.collect_stills_after_save();
                // what waited for this write goes on now. Through the guard again: an edit
                // made while the file was written is unsaved, and that is asked about
                if let Some(p) = self.after_save.take()
                    && self.guard_unsaved(p)
                {
                    self.proceed(p);
                    crate::wake::now();
                }
            }
            // NOT written: the asterisk stays, the recovery file is intact —
            // otherwise the person would consider the work saved (item 350).
            // What waited for the write does not go on
            Ok(SaveOutcome::SkippedNewerOnDisk) => {
                self.after_save = None;
                self.note(tr(k::msg::SAVE_SKIPPED_NEWER));
            }
            Err(e) => {
                self.after_save = None;
                self.warn(crate::tf!(k::msg::SAVE_FAILED, e));
            }
        }
    }

    pub fn next_morph_id(&self) -> u64 {
        self.model.project().max_morph_id() + 1
    }

    pub fn next_camera_id(&self) -> u64 {
        self.model.project().max_camera_id() + 1
    }

    /// The camera under the playback cursor (R.29): default “50 mm”,
    /// 5 seconds. Parameters and curves — in the camera window (double click on the
    /// block; before R.34 this comment lied — there was no window at all).
    pub fn add_camera_at_playhead(&mut self, lane: u32) {
        let id = kt_model::CameraId(
            self.model.project().cameras.iter().map(|c| c.id.0).max().unwrap_or(0) + 1,
        );
        let start = self.player.transport.playhead();
        let cam = kt_model::CameraEvent {
            id,
            lane,
            start,
            duration: Tick(5 * 90_000),
            name: String::new(),
            cam: kt_model::CameraParams::default(),
            keyframes: vec![],
            auto: vec![],
            ease: true,
        };
        if self.apply(Command::AddCamera(cam)) {
            self.dirty_content = true;
        }
    }

    /// The FIRST FREE service row of kind `kind` over the interval
    /// (R.40 item 4). Order — display, top to bottom: a layer acts “on everything
    /// below”, and the topmost free row covers the most.
    /// `None` — no free row; the caller creates a new one.
    ///
    /// One function for the morpher and the camera: “put it on top of what is already there”
    /// is one defect, not two (rule “a remark = a CLASS of problems”).
    pub fn free_service_lane(&self, kind: LaneKind, start: Tick, duration: Tick) -> Option<u32> {
        let (s0, e0) = (start.0, (start + duration).0);
        let p = self.model.project();
        p.rows().into_iter().filter(|(k, _)| *k == kind).map(|(_, l)| l).find(|lane| match kind {
            LaneKind::Morph => !p
                .morphers
                .iter()
                .any(|m| m.lane == *lane && m.start.0 < e0 && (m.start + m.duration).0 > s0),
            LaneKind::Camera => !p
                .cameras
                .iter()
                .any(|c| c.lane == *lane && c.start.0 < e0 && (c.start + c.duration).0 > s0),
            _ => false,
        })
    }

    /// “+C”: camera into the project (R.40 item 5, verbatim: “I do not understand how
    /// to add something to the camera track — what is it for?????”).
    ///
    /// Before this round the only entry was RMB on the HEADER of the camera row — a strip
    /// 34 px wide — and the row itself could be absent altogether: there was nothing to create it
    /// with, except the same menu of another row.
    /// Symmetric with “+M” (rule 17: paired ways of one action).
    pub fn add_camera_layer(&mut self) {
        let start = Tick(self.player.transport.playhead().0.max(0));
        let duration = Tick(5 * 90_000);
        if let Some(lane) = self.free_service_lane(LaneKind::Camera, start, duration) {
            self.add_camera_at_playhead(lane);
            return;
        }
        // there is no free row — we create a new one. The place in the display order
        // is chosen by `InsertCameraLane` itself (`lane_order_insert`): next to
        // the other camera rows. We do not compute our own layout here —
        // it would diverge from the row’s menu, which calls the same command.
        let lane = self.model.project().lanes(kt_model::LaneKind::Camera);
        if self.apply(Command::InsertTrack { kind: LaneKind::Camera, at: lane , copy_props_of: None }) {
            self.add_camera_at_playhead(lane);
        }
    }

    /// Select EXACTLY this morpher (and deselect everything else). A separate
    /// function, because “select” is three fields, and a forgotten fourth place
    /// has already cost a round.
    pub fn select_morph_only(&mut self, id: MorphId) {
        self.selected.clear();
        self.selected_camera.clear();
        self.selected_morph.clear();
        self.selected_morph.insert(id);
    }

    /// The same for a camera.
    pub fn select_camera_only(&mut self, id: kt_model::CameraId) {
        self.selected.clear();
        self.selected_morph.clear();
        self.selected_camera.clear();
        self.selected_camera.insert(id);
    }

    /// The default of the axis lock: ENGAGED (rule 4 of the checklist — a useful
    /// mode by default; the user should not have to configure the program for normal
    /// behaviour). One place per product, and a test.
    pub fn default_axis_linked() -> bool {
        true
    }

    /// Apply the automation graph’s requests about the AXIS (R.40 item 15).
    ///
    /// The lock is one for the whole program, and there are several graph windows — so
    /// ONE place must apply it, not each window in its own way.
    /// `set_view` arrives while the lock is ON: the wheel over a graph zooms the
    /// main timeline, and the axes stay in sync.
    pub fn apply_axis_req(&mut self, req: crate::automation::AxisReq) {
        if let Some(v) = req.set_linked {
            self.auto_axis_linked = v;
            self.dirty_ui = true;
        }
        if let Some((a, b)) = req.set_view {
            let w = (b.0 - a.0).max(1) as f64;
            // the width of the track band — from the frame geometry; we do not create our own
            let px = self.tl_geom.as_ref().map(|g| g.rect.width() as f64).unwrap_or(800.0).max(1.0);
            self.ticks_per_px = (w / px).clamp(crate::timeline::TPP_MIN, crate::timeline::TPP_MAX);
            self.view_start = (a.0 as f64).max(self.view_floor(self.ticks_per_px));
            self.dirty_ui = true;
        }
    }

    /// Collecting the morpher targets (port of collectMorpherTargetClipIds v1): the region
    /// takes priority over the selection (clips of all tracks crossing the region),
    /// otherwise the selected clip; in both cases the targets are widened by link groups.
    pub fn morph_target_ids(&self) -> Vec<ClipId> {
        let p = self.model.project();
        let mut ids: Vec<ClipId> = match p.region {
            Some(r) => p.clips.iter().filter(|c| r.intersects_clip(c)).map(|c| c.id).collect(),
            None => self.selected.iter().copied().collect(),
        };
        let groups: Vec<GroupId> =
            p.clips.iter().filter(|c| ids.contains(&c.id)).filter_map(|c| c.link_group).collect();
        for c in &p.clips {
            if let Some(g) = c.link_group
                && groups.contains(&g)
                && !ids.contains(&c.id)
            {
                ids.push(c.id);
            }
        }
        ids.sort_by_key(|i| i.0);
        ids.dedup();
        ids
    }

    /// Add a morpher LAYER (R.35 items 3 and 5). Four menu items (“Add
    /// morpher”, “Add FX batch”, the same by region) collapsed into one, and
    /// it asks neither for the kind (there are no kinds any more) nor for targets:
    /// the layer acts on everything BELOW.
    ///
    /// Two things are done here in ONE history step, because separately
    /// they make no sense: a morph track is created AND raised to row 0.
    /// The default `normalize_lane_order` puts morph rows UNDER video and
    /// audio, that is, “everything below” would be empty — while the user
    /// asked for exactly the opposite: “we create morpher tracks
    /// by default above all of them.”
    /// Where the new morph block will land: IF THERE IS A REGION — by the region; if not — from
    /// the cursor, 1.5 s (decision of item 3 of R.38, verbatim: “if there is a region — by the
    /// region; if not — from the cursor”). One rule for all creation methods,
    /// otherwise the menu and the button would diverge, like the M gesture with the “Marker here” item
    /// (rule 17 of the checklist).
    pub fn morph_span(&self) -> (Tick, Tick) {
        match self.model.project().region {
            Some(r) if (r.end - r.start).0 >= kt_model::MIN_CLIP_DURATION.0 => {
                (r.start, r.end - r.start)
            }
            _ => (Tick(self.player.transport.playhead().0.max(0)), Tick(90 * 1500)),
        }
    }

    /// A morpher on an ALREADY EXISTING morph track — symmetric to
    /// `add_camera_at_playhead` (the claim of item 2 of R.38: “I cannot add a morpher
    /// event onto a morpher track in any way”).
    pub fn add_morpher_at(&mut self, lane: u32) {
        let id = MorphId(self.next_morph_id());
        let (start, duration) = self.morph_span();
        let ev = MorpherEvent {
            id,
            lane,
            start,
            duration,
            targets: kt_model::MorphTargets::Below,
            patch: kt_model::MorphPatch::default(),
            timed: true,
            strength: 1.0,
            fade_in: Tick::ZERO,
            fade_out: Tick::ZERO,
            enabled: true,
        };
        if self.apply(Command::AddMorpher(ev)) {
            self.select_morph_only(id);
            self.selected.clear();
            self.open_morph_editor(id);
        }
    }

    /// “+M”: morph layer into the project.
    ///
    /// The track is REUSED (R.38 item 4, verbatim: “if I press the same
    /// add morpher layer in another area — it creates one more
    /// track”), but only a track FREE IN THIS INTERVAL (R.40, verbatim:
    /// “you can add a morpher layer a hundred times, and it will each time create it
    /// on the same track — so there may end up being a heap of
    /// morphers hidden behind one and the same place”). R.38 always reused
    /// the FIRST row — and put the block on top of what already lay there, where
    /// there was nothing to grab it with.
    ///
    /// The search order is top to bottom over the display rows: a layer acts
    /// “on everything below”, and the topmost free row covers the most.
    /// If none is free, a new one is created at the top.
    pub fn add_morph_layer(&mut self) {
        let (start, duration) = self.morph_span();
        let reuse = self.free_service_lane(LaneKind::Morph, start, duration);
        if let Some(lane) = reuse {
            self.add_morpher_at(lane);
            return;
        }
        let id = MorphId(self.next_morph_id());
        let mut cmds = vec![Command::InsertTrack { kind: LaneKind::Morph, at: 0 , copy_props_of: None }];
        // order of rows: the new morph row goes to the top, the others stay as they were
        let mut order: Vec<(LaneKind, u32)> = self
            .model
            .project()
            .rows()
            .into_iter()
            .map(|(k, l)| if k == LaneKind::Morph { (k, l + 1) } else { (k, l) })
            .collect();
        order.insert(0, (LaneKind::Morph, 0));
        cmds.push(Command::SetLaneOrder { order });
        cmds.push(Command::AddMorpher(MorpherEvent {
            id,
            lane: 0,
            start,
            duration,
            targets: kt_model::MorphTargets::Below,
            patch: kt_model::MorphPatch::default(),
            timed: true,
            strength: 1.0,
            fade_in: Tick::ZERO,
            fade_out: Tick::ZERO,
            enabled: true,
        }));
        if self.apply_batch(cmds) {
            self.select_morph_only(id);
            self.selected.clear();
            // v1: the editor window opens immediately after placement
            self.open_morph_editor(id);
        }
    }

    /// Save the area (R.35 item 2). ONE function for all three ways — releasing the frame,
    /// the menu item, the toolbar button (rule 17): otherwise
    /// they would diverge on what exactly falls into the area.
    ///
    /// The geometry is taken from the last selection frame, and if there was none
    /// — from the region on all tracks. The name is generated unique RIGHT HERE,
    /// so that the user sees a ready name, not a refusal.
    pub fn save_marked_area(&mut self) {
        let p = self.model.project();
        let (start, end, lanes) = match self.last_band.clone() {
            Some((a, b, lanes)) if b.0 > a.0 => (a, b, lanes),
            _ => match p.region {
                Some(r) => (r.start, r.end, Vec::new()),
                None => {
                    self.note(tr(k::msg::AREA_NEEDS_BAND));
                    return;
                }
            },
        };
        if (end - start).0 < kt_model::MIN_CLIP_DURATION.0 {
            self.note(tr(k::msg::AREA_NEEDS_BAND));
            return;
        }
        let name = kt_model::unique_name(&p.taken_names(), "", tr(k::msg::AREA_STEM));
        let area = kt_model::MarkedArea {
            role: None,
            name: name.clone(),
            start,
            duration: end - start,
            lanes,
            color: None,
        };
        if self.apply(Command::AddArea(area)) {
            self.note(crate::tf!(k::msg::AREA_SAVED, name));
        }
    }

    /// A free event number. Numbers are NOT REUSED within the
    /// session (R.49, item 356): the earlier formula “maximum over current clips + 1”
    /// after deleting the last event gave its very number again, and
    /// the newborn clip inherited a FOREIGN envelope from `Retained.clips` —
    /// the name, markers and material links of the deleted one. The same number
    /// is used by link groups and morpher links.
    ///
    /// The file format does NOT TOUCH this: the class lives inside the session — on reopening
    /// the file, the envelopes are rebuilt from it. The variant “clean `Retained`
    /// on deletion” was rejected: deletion is rolled back via undo, and
    /// a cleaned envelope is not.
    pub fn next_clip_id(&self) -> u64 {
        let live = self.model.project().max_clip_id();
        let hw = self.clip_id_hw.get().max(live);
        self.clip_id_hw.set(hw);
        hw + 1
    }

    /// A derived event inherits its parent’s envelope (R.49, item 357).
    ///
    /// Half of a cut, the remainder of a crop, an inserted copy, a piece of bake — all of it
    /// is “the same event, only shorter”. Before R.49 they lost the NAME,
    /// foreign effects (including unrecognised time warps), markers and foreign
    /// metadata: the file received a nameless clip without anything that a foreign
    /// editor had put there.
    ///
    /// Markers are copied WHOLE, and the WRITER distributes them between the halves by
    /// intersection with the material window. To distribute them here would mean losing
    /// them on undo: an undone cut would return the parent without markers that had
    /// moved to the children.
    fn inherit_extras(&mut self, births: &kt_model::Births) {
        for (child, parent) in &births.pairs {
            if self.retained.clips.contains_key(child) {
                continue; // a child already has its own envelope — we do not touch it
            }
            if let Some(ex) = self.retained.clips.get(parent).cloned() {
                self.retained.clips.insert(*child, ex);
            }
        }
    }

    /// Remember the numbers that have already been born. Called AFTER each edit
    /// of the model: only there are the new clips already in the project, and
    /// they could not yet have been deleted.
    fn bump_clip_hw(&mut self) {
        let live = self.model.project().clips.iter().map(|c| c.id.0).max().unwrap_or(0);
        self.clip_id_hw.set(self.clip_id_hw.get().max(live));
    }

    /// Commit the fade handle gesture (R.28, item 12). A length below the minimum
    /// of the window — there is no fade: the corner is pushed back, and the transition is removed. Otherwise
    /// we create/edit a fade lying ENTIRELY INSIDE the event (external offset
    /// zero) — exactly as in Vegas, with no second event next to it.
    /// A fade drag's release: the fade on `id`'s edge, and on a selected event the same fade length on every selected
    /// event's same edge (mass-edge-edits 4.1, D6), each within its own body; one batch, one undo step.
    pub(crate) fn commit_fade_handle(&mut self, id: ClipId, left: bool, len: i64) {
        let mut ids = vec![id];
        if self.is_selected(id) {
            ids.extend(self.edge_carried(id));
        }
        let mut next = self.next_transition_id();
        let mut cmds = Vec::new();
        for i in ids {
            let body = self.model.clip(i).map_or(len, |c| c.duration.0);
            cmds.extend(self.fade_cmds(i, left, len.min(body), &mut next));
        }
        if !cmds.is_empty() {
            self.apply_batch(cmds);
        }
    }

    /// The commands that set `id`'s fade at its `left` or right edge to `len` (none, or a removal, below the minimum).
    fn fade_cmds(&self, id: ClipId, left: bool, len: i64, next_tid: &mut u64) -> Vec<Command> {
        let existing = self
            .model
            .project()
            .transitions
            .iter()
            .find(|t| {
                t.is_fade()
                    && match (left, t.a, t.b) {
                        (true, None, Some(b)) => b == id,
                        (false, Some(a), None) => a == id,
                        _ => false,
                    }
            })
            .cloned();
        if len < kt_model::MIN_TRANSITION_DURATION.0 {
            return existing.map(|t| Command::RemoveTransition { id: t.id }).into_iter().collect();
        }
        let (a, b) = if left { (None, Some(id)) } else { (Some(id), None) };
        let (in_offset, out_offset) =
            if left { (Tick::ZERO, Tick(len)) } else { (Tick(len), Tick::ZERO) };
        let had = existing.is_some();
        let ev = match existing {
            // a repeated drag of the corner edits ONLY the window length: the selected
            // kind, the curves and the audio curve are not switched off by themselves (rule 20,
            // item 397 — before, a fresh Crossfade was assembled here and
            // silently erased the fade settings)
            Some(mut t) => {
                t.in_offset = in_offset;
                t.out_offset = out_offset;
                t
            }
            None => TransitionEvent {
                id: TransitionId({
                    *next_tid += 1;
                    *next_tid - 1
                }),
                a,
                b,
                in_offset,
                out_offset,
                kind: TransitionKind::Crossfade,
                audio: Default::default(),
                auto: vec![],
                invert: false,
            },
        };
        vec![if had { Command::SetTransition(ev) } else { Command::AddTransition(ev) }]
    }

    pub fn next_transition_id(&self) -> u64 {
        self.model.project().max_transition_id() + 1
    }

    pub fn next_group_id(&self) -> u64 {
        self.model.project().max_group_id() + 1
    }

    /// The fresh media address — across the WHOLE space (R.50): the reels live in
    /// one address space with the files.
    pub fn next_media_id(&self) -> u64 {
        let p = self.model.project();
        p.media.iter().map(|m| m.id.0).chain(p.sequences.iter().map(|s| s.id.0)).max().unwrap_or(0)
            + 1
    }

    /// The hold's key at the playhead (checklist 41): the selected events the playhead crosses, as the split key takes
    /// them.
    pub fn hold_frame_action(&mut self) {
        if self.selected.is_empty() {
            self.note(tr(k::msg::NOTHING_TO_HOLD));
            return;
        }
        let ids: Vec<ClipId> = self.selected.iter().copied().collect();
        self.hold_frame(&ids);
    }

    pub fn split_selected(&mut self) {
        if self.selected.is_empty() {
            self.note(tr(k::msg::NOTHING_TO_CUT));
            return;
        }
        let at = self.player.transport.playhead();
        // all selected ones (and their link partners) are cut, which the cursor really
        // crosses; we do not impose a cut on those it does not cross
        let targets: Vec<ClipId> = {
            let ids = self.selected_with_groups();
            self.model
                .project()
                .clips
                .iter()
                .filter(|c| ids.contains(&c.id) && c.start < at && at < c.start + c.duration)
                .map(|c| c.id)
                .collect()
        };
        if targets.is_empty() {
            self.note(tr(k::msg::CURSOR_OUTSIDE));
            return;
        }
        let mut next_id = self.next_clip_id();
        let mut next_group = self.next_group_id();
        // one new group per old one — the right halves of pairs remain
        // pairs (the same scheme as the cut without a selection)
        let mut group_map: std::collections::HashMap<GroupId, GroupId> =
            std::collections::HashMap::new();
        let mut cmds = Vec::new();
        #[allow(clippy::explicit_counter_loop)]
        for id in targets {
            let new_group = self.model.clip(id).and_then(|c| c.link_group).map(|g| {
                *group_map.entry(g).or_insert_with(|| {
                    let ng = GroupId(next_group);
                    next_group += 1;
                    ng
                })
            });
            cmds.push(Command::Split { id, at, new_id: ClipId(next_id), new_group });
            next_id += 1;
        }
        self.apply_batch(cmds);
    }

    pub fn delete_selected(&mut self) {
        // we delete the selection together with link groups (as Del on an A/V pair
        // in the old editor, only now in bulk)
        let ids = self.selected_with_groups();
        if ids.is_empty() {
            return;
        }
        let ids: Vec<ClipId> = ids.into_iter().collect();
        let (spans, rows) = (self.spans_of(&ids), self.rows_of(&ids));
        if self.apply_freeing(ids.iter().map(|id| Command::RemoveClip { id: *id }).collect(), spans, rows) {
            self.selected.clear();
        }
    }

    pub fn add_media_clip(&mut self, path: &str) {
        let at = self.player.transport.playhead();
        self.add_media_clip_at(path, at, None);
    }

    /// Media + clip(s) at a concrete position (drop at the mouse position, item 2 of v1.4).
    /// The path of the ADDED media is absolute (R.67).
    ///
    /// The model has no relative file paths: relativity appears only on WRITE, and only
    /// relative to the project file.
    /// Otherwise `sources/logo.jpg`, given relative to the launch directory,
    /// on saving to `sources/p.otio` turned into
    /// `sources/sources/logo.jpg` — the file “vanished” without moving from its
    /// place (exactly what happened with the owner’s picture). Pseudo-paths
    /// (`synth:`, `gen:`) remain as they are — they are not files.
    pub(crate) fn absolute_media_path(path: &str) -> String {
        if kt_model::is_pseudo_path(path) {
            return path.to_string();
        }
        let p = std::path::Path::new(path);
        if p.is_absolute() {
            return path.to_string();
        }
        std::path::absolute(p)
            .map(|a| a.to_string_lossy().into_owned())
            .unwrap_or_else(|_| path.to_string())
    }

    pub fn add_media_clip_at(&mut self, path: &str, at: Tick, lane_hint: Option<(ClipKind, u32)>) {
        self.add_media_clip_anchored(path, at, lane_hint, false);
    }

    /// `add_media_clip_at` with the clip's END at `at` when `ends` (a drop with Alt+Shift: the end at the playhead).
    pub fn add_media_clip_anchored(&mut self, path: &str, at: Tick, lane_hint: Option<(ClipKind, u32)>, ends: bool) {
        let path = Self::absolute_media_path(path);
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let resolved = resolve_media_path(base.as_deref(), &path);
        // the file opens on the media lane (one-scheduler, row 148: FFmpeg's probe and the sidecar
        // stood on the UI thread, twice — once for the clip's length, once for the player); the
        // gesture lands when it answers (`take_media`)
        let db = self.cache_folder();
        let (answer, reply) = kt_time::sched::Answer::new();
        let r = resolved.clone();
        media_lane().post(move |_| {
            reply.send(MediaDone::Opened(crate::util::open_source_for(&r, db.as_deref(), crate::util::Purpose::Preview)));
            crate::wake::now();
        });
        self.media_asks.push(MediaAsk { answer, then: MediaThen::AddClip { path, resolved, at, lane_hint, ends } });
        self.take_media(media_grace());
    }

    /// The second half of `add_media_clip_at`: the file opened.
    fn add_media_clip_opened(
        &mut self,
        path: String,
        resolved: String,
        at: Tick,
        lane_hint: Option<(ClipKind, u32)>,
        ends: bool,
        opened: Result<Box<dyn kt_media::MediaSource>, String>,
    ) {
        let src = match opened {
            Ok(s) => s,
            Err(e) => {
                self.note(format!("{path}: {e}"));
                return;
            }
        };
        let media_id = MediaId(self.next_media_id());
        let info = src.info().clone();
        // its end at `at`: the start is the length before it (the same length `clip_cmds_for` gives the clip)
        let at = if ends {
            let len = if info.duration.0 > 0 { info.duration } else { Tick(90_000 * 5) };
            Tick((at.0 - len.0).max(self.time_floor()))
        } else {
            at
        };
        // the sync snapshot — BEFORE apply: we raise the source ourselves below (R.52)
        self.media_paths.insert(media_id, path.clone());
        let mut cmds = vec![Command::AddMedia { id: media_id, path: path.clone() }];
        cmds.extend(self.clip_cmds_for(media_id, &info, at, lane_hint));
        if !self.apply_batch(cmds) {
            self.media_paths.remove(&media_id);
            return;
        }
        // Incrementally: a new worker on the shared cache. Recreating the player
        // here reset the WHOLE warmed cache (item 27) and broke the deltas of the
        // perf counters (item 24: “10^19 evictions/s”). A new id: no decoder to join.
        self.player.add_media(media_id, src);
        self.thumbs.add_media(media_id, resolved.clone());
        // in the index DB — the resolved path (item 150: a raw relative path
        // gave the file a SECOND media_id in the cache next to the resolved one)
        self.index.enqueue(
            self.cache_folder(),
            vec![(media_id, resolved.clone())],
        );
        self.note(crate::tf!(k::msg::ADDED, path));
    }

    /// Media gestures whose file answered within `grace` land now (one-scheduler).
    pub(crate) fn take_media(&mut self, grace: std::time::Duration) {
        if self.media_asks.is_empty() {
            return;
        }
        let asks = std::mem::take(&mut self.media_asks);
        let mut left = Vec::new();
        for ask in asks {
            let done = match ask.answer.take_within(grace) {
                Some(d) => d,
                None if ask.answer.abandoned() => continue,
                None => {
                    left.push(ask);
                    continue;
                }
            };
            match (ask.then, done) {
                (MediaThen::Sync, MediaDone::Synced(done)) => {
                    for (id, len, err) in done {
                        if let Some(e) = err {
                            self.note(e);
                        }
                        if let Some(d) = len {
                            self.model.note_media_length(id, d);
                        }
                    }
                }
                (MediaThen::AddClip { path, resolved, at, lane_hint, ends }, MediaDone::Opened(o)) => {
                    self.add_media_clip_opened(path, resolved, at, lane_hint, ends, o)
                }
                (MediaThen::Place { media_id, path, at, lane_hint, how }, MediaDone::Info(info)) => match info {
                    Ok(info) => {
                        let cmds = self.clip_cmds_for(media_id, &info, at, lane_hint);
                        self.finish_place(cmds, at, how);
                    }
                    Err(e) => self.note(format!("{path}: {e}")),
                },
                (MediaThen::Load, MediaDone::Loaded(done)) => {
                    // unavailable sources: EACH on a separate line in the bell and a counter in
                    // the status. The project is open meanwhile, the edit is intact; instead of
                    // frames there are placeholders with file names (R.33 item 10)
                    let mut missing = 0;
                    for (id, label, err, len) in done {
                        if let Some(e) = err {
                            self.placeholder_media.insert(id);
                            self.warn(crate::tf!(k::msg::MEDIA_MISSING, label, e));
                            missing += 1;
                        }
                        // measured media lengths — INTO THE MODEL (R.63 item 2): the trim’s stop
                        // and the tail hatching depend on them. Outside undo and without an
                        // asterisk: this is a fact about the file, not an edit.
                        self.model.note_media_length(id, len);
                    }
                    if missing > 0 {
                        self.note(crate::tf!(k::msg::MEDIA_MISSING_COUNT, missing));
                    }
                }
                (MediaThen::Returned, MediaDone::Returned(back)) => {
                    let mut index = Vec::new();
                    for (id, label, path) in back {
                        self.placeholder_media.remove(&id);
                        // what failed while the file was away is asked again: the index asks every
                        // media once, at opening, so the waveform of a file away then was never
                        // built (t2541); the thumbnails forget their probe of it too
                        self.thumbs.invalidate_media(id);
                        index.push((id, path));
                        self.note(crate::tf!(k::msg::MEDIA_ONLINE, label));
                    }
                    // what an audio-reactive generator hears of it, and the effect cells that show it
                    // (found-defects 976, 977)
                    for (id, _) in &index {
                        if let Some(m) = self.model.doc().file(*id) {
                            let base = self.project_path.as_deref().and_then(|p| p.parent());
                            crate::listen::service().forget(&resolve_media_path(base, &m.path));
                        }
                    }
                    self.ask_listened();
                    self.media_swapped();
                    self.index.enqueue(self.cache_folder(), index);
                }
                _ => {}
            }
        }
        left.append(&mut self.media_asks);
        self.media_asks = left;
    }

    /// Clip(s) of existing media at the cursor (a click in the bin), on the selected track where the style's habit
    /// says so (controls-preset-look D2).
    pub fn place_media_at_cursor(&mut self, media_id: MediaId) {
        let at = self.player.transport.playhead();
        let hint = self.place_track();
        self.place_media_at(media_id, at, hint);
    }

    /// The row a header click targeted, while it exists (`None` under a style that places on the first track).
    pub(crate) fn target_row(&self) -> Option<(kt_model::LaneKind, u32)> {
        if !self.start.controls.choice.habits.place_on_selected {
            return None;
        }
        let id = self.target_track?;
        let p = self.model.project();
        let kind = p.track(id)?.kind;
        let lane = p.tracks.iter().filter(|t| t.kind == kind).position(|t| t.id == id)?;
        Some((kind, lane as u32))
    }

    /// Where a place command puts a file: the targeted track, else the track of the last selected event, else none
    /// (the first track). Ours always places on the first (controls-preset-look D2).
    pub(crate) fn place_track(&self) -> Option<(ClipKind, u32)> {
        if !self.start.controls.choice.habits.place_on_selected {
            return None;
        }
        match self.target_row() {
            Some((kt_model::LaneKind::Video, l)) => return Some((ClipKind::Video, l)),
            Some((kt_model::LaneKind::Audio, l)) => return Some((ClipKind::Audio, l)),
            _ => {}
        }
        let id = self.click_anchor.filter(|id| self.selected.contains(id))?;
        self.model.clip(id).map(|c| (c.kind, c.lane))
    }

    /// An instance of a REEL at position `at` (R.55, C6).
    ///
    /// A video+audio pair in one link group — as in collapsing
    /// (`collapse_into_sequence`): then “placed it, then slowed the whole thing down”
    /// comes for free via `sync_warp_to_link_group`.
    fn place_reel_at(&mut self, seq: MediaId, at: Tick, lane_hint: Option<(ClipKind, u32)>, how: crate::place_ui::PlaceHow) {
        let doc = self.model.document();
        let Some(s) = doc.sequence(seq) else { return };
        let len = s.end().max(kt_model::MIN_CLIP_DURATION);
        let kinds: Vec<ClipKind> = [ClipKind::Video, ClipKind::Audio]
            .into_iter()
            .filter(|k| s.clips.iter().any(|c| c.kind == *k))
            .collect();
        if kinds.is_empty() {
            self.warn(tr(k::msg::NEST_EMPTY_REEL));
            return;
        }
        let mut next_clip = self.next_clip_id();
        let group = (kinds.len() > 1).then(|| {
            let g = kt_model::GroupId(self.next_group_id());
            g
        });
        let mut cmds = Vec::new();
        let mut first = None;
        for k in kinds {
            let id = ClipId(next_clip);
            next_clip += 1;
            first.get_or_insert(id);
            cmds.push(Command::AddClip(kt_model::ClipEvent {
                role: None, holds: Vec::new(),
        trackers: Vec::new(),
                r#gen: None,
                gen_auto: Vec::new(),
                gen_source: None,
                overrides: Vec::new(),
                geometry: Default::default(),
                geometry_pos: 0,
                geometry_auto: Vec::new(),
                masks: Default::default(),
                id,
                link_group: group,
                kind: k,
                lane: match lane_hint {
                    Some((hk, l)) if hk == k => l,
                    _ => 0,
                },
                start: at,
                duration: len,
                source_in: Tick::ZERO,
                media: seq,
                gain_db: 0.0,
                reversed: false,
                fx: Vec::new(),
                fx_bypass: Vec::new(),
                fx_auto: Vec::new(),
                opacity: 1.0,
                fx_off: false,
                fx_in: Vec::new(),
            }));
        }
        if self.finish_place(cmds, at, how)
            && let Some(id) = first
        {
            self.select_only(id);
        }
    }

    /// Clip(s) of media at position `at`; `lane_hint` — the track under the mouse on
    /// the drop (item 2 of v1.4): its kind gets this lane, the paired half — lane 0.
    pub fn place_media_at(
        &mut self,
        media_id: MediaId,
        at: Tick,
        lane_hint: Option<(ClipKind, u32)>,
    ) {
        self.place_media_how(media_id, at, lane_hint, crate::place_ui::PlaceHow::At);
    }

    /// `place_media_at` met by a place command's way (controls-preset-look D2).
    pub fn place_media_how(
        &mut self,
        media_id: MediaId,
        at: Tick,
        lane_hint: Option<(ClipKind, u32)>,
        how: crate::place_ui::PlaceHow,
    ) {
        // A REEL is placed as an INSTANCE (R.55, C6): it has neither a file nor
        // a duration from a source — the length is taken from its content.
        // Before, a reel could be placed in a second place ONLY
        // by copy-pasting an already placed instance.
        if self.model.doc().sequence(media_id).is_some() {
            self.place_reel_at(media_id, at, lane_hint, how);
            return;
        }
        let Some(path) =
            self.model.project().file(media_id).map(|m| m.path.clone())
        else {
            return;
        };
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(|b| b.to_path_buf()));
        let resolved = resolve_media_path(base.as_deref(), &path);
        // the file's passport from the media lane (one-scheduler, row 148); the clips land when it
        // answers
        let db = self.cache_folder();
        let (answer, reply) = kt_time::sched::Answer::new();
        media_lane().post(move |_| {
            let info = open_source_indexed(&resolved, db.as_deref()).map(|s| s.info().clone());
            reply.send(MediaDone::Info(info));
            crate::wake::now();
        });
        self.media_asks.push(MediaAsk { answer, then: MediaThen::Place { media_id, path, at, lane_hint, how } });
        self.take_media(media_grace());
    }

    /// Commands “put clip(s) of this media at the point”. Moved out of
    /// `place_media_at` (R.53, item 416): creating a generator must put the
    /// clip in THE SAME batch as the media — otherwise the new kind appears
    /// only in the bin, and the user types the title blind (rule 4:
    /// a useful default).
    pub(crate) fn clip_cmds_for(
        &mut self,
        media_id: MediaId,
        info: &kt_media::MediaInfo,
        at: Tick,
        lane_hint: Option<(ClipKind, u32)>,
    ) -> Vec<Command> {
        let dur = if info.duration.0 > 0 { info.duration } else { Tick(90_000 * 5) };
        let group = (info.has_video && info.has_audio).then(|| GroupId(self.next_group_id()));
        let mut next_id = self.next_clip_id();
        let mut cmds = Vec::new();
        // R.62: the FIRST clip into an empty project with implicit settings sets
        // the raster and fps (as in Premiere: “change the settings to match the clip”); after that
        // a mismatch of proportions does NOT ask (rule 4), but reports, with
        // an address of “where to change it” (rules 16, 19). Procedural sources
        // (fps = None) have no proportions and do not set the project.
        if info.has_video && info.fps.is_some() {
            let settings = self.model.doc().settings.clone();
            let (vw, vh) = info.view_size();
            let even = |v: f64| ((v.round() as u32).max(16)) & !1;
            let (w, h) = (even(vw), even(vh));
            let empty_root =
                self.model.editing().is_none() && self.model.project().clips.is_empty();
            if empty_root && !settings.settings_explicit {
                let fps = info
                    .fps
                    .filter(|(n, d)| *d > 0 && n % d == 0)
                    .map(|(n, d)| n / d)
                    .filter(|f| (1..=120).contains(f) && 90_000 % f == 0);
                let mut st = settings.clone();
                st.width = w;
                st.height = h;
                if let Some(f) = fps {
                    st.fps = f;
                }
                if st != settings {
                    // the preview share is kept (item 20 of round 7)
                    let pq = self.player.preview_quality();
                    let frac = pq.width as f32 / settings.width.max(1) as f32;
                    self.player.set_preview_quality(preview_quality_for(w, h, frac));
                    cmds.push(Command::SetSettings { settings: st });
                }
                match fps {
                    Some(f) => self.note(crate::tf!(k::msg::FIRST_CLIP_SET_PROJECT, w, h, f)),
                    None => {
                        let (n, d) = info.fps.unwrap_or((0, 1));
                        let shown = format!("{:.3}", n as f64 / d.max(1) as f64);
                        self.note(crate::tf!(
                            k::msg::FIRST_CLIP_FPS_KEPT,
                            w,
                            h,
                            shown,
                            settings.fps
                        ));
                    }
                }
            } else {
                let pa = settings.width as f64 / settings.height.max(1) as f64;
                let va = vw / vh.max(1.0);
                if ((va - pa) / pa).abs() > 0.01 {
                    let name = self
                        .model
                        .project()
                        .media
                        .iter()
                        .find(|m| m.id == media_id)
                        .map(|m| {
                            std::path::Path::new(&m.path)
                                .file_name()
                                .map(|f| f.to_string_lossy().to_string())
                                .unwrap_or_else(|| m.path.clone())
                        })
                        .unwrap_or_default();
                    let rule = crate::settings_window::rule_label(settings.conform);
                    self.note(crate::tf!(
                        k::msg::CONFORM_MISMATCH,
                        name,
                        w,
                        h,
                        settings.width,
                        settings.height,
                        rule
                    ));
                }
            }
        }
        for (kind, present) in
            [(ClipKind::Video, info.has_video), (ClipKind::Audio, info.has_audio)]
        {
            if !present {
                continue;
            }
            let lane = match lane_hint {
                Some((k, l)) if k == kind => l,
                _ => 0,
            };
            cmds.push(Command::AddClip(ClipEvent {
                role: None, holds: Vec::new(),
        trackers: Vec::new(),
                r#gen: None,
                gen_auto: Vec::new(),
                gen_source: None,
                overrides: Vec::new(),
                geometry: Default::default(),
                geometry_pos: 0,
                geometry_auto: Vec::new(),
                masks: Default::default(),
                id: ClipId(next_id),
                link_group: group,
                kind,
                lane,
                start: at,
                duration: dur,
                source_in: Tick(0),
                media: media_id,
                gain_db: 0.0,
                reversed: false,
                fx_bypass: vec![],
                fx_auto: vec![],
                fx: vec![],
                opacity: 1.0,
                fx_off: false,
                fx_in: Vec::new(),
            }));
            next_id += 1;
        }
        cmds
    }

    // -- snap ---------------------------------------------------------------

    /// The answer to the last ask, if it is there or comes within `compose_grace`. An answer to an
    /// older ask is a frame too, and playback shows it.
    fn take_composed(&mut self) -> Option<kt_engine::compose_queue::Composed> {
        let (seq, _) = self.preview_asked?;
        let deadline = std::time::Instant::now() + self.compose_grace;
        let mut got: Option<kt_engine::compose_queue::Composed> = None;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let Some(done) = self.player.take_composed(left) else { break };
            let last = done.seq == seq;
            if let Some(old) = got.replace(done) {
                self.player.give_back_preview_buffer(old.rgba);
            }
            if last {
                self.preview_asked = None;
                break;
            }
            if left.is_zero() {
                break;
            }
        }
        got
    }

    /// Has what the incomplete frame at `key_tick` lacked arrived?
    fn compose_news(&self, key_tick: i64) -> bool {
        self.player.cache.epoch() != self.compose_retry_epoch
            && self.player.missing_layers(Tick(key_tick)).is_empty()
    }

    fn compose_retry_timed_out(&self) -> bool {
        self.compose_retry_gap <= COMPOSE_RETRY_MAX
            && self.last_compose_retry.elapsed() >= self.compose_retry_gap
    }

    /// The preview stands (a test's wait, found-defects 939): the picture shown is the COMPLETE one of the playhead's
    /// key, nothing is asked, and a V-fps second passed after it with no new picture. Not "nothing asked" alone: that
    /// holds before the first ask and between an incomplete answer and its retry (spec-features' B1).
    #[cfg(test)]
    pub(crate) fn preview_stands(&self) -> bool {
        let key = preview_key_tick(self.player.video_grid(), self.player.video_playhead_lap().0);
        self.preview_key.is_some_and(|k| k.2 && k.0 == key) && self.preview_asked.is_none() && self.perf.video_still()
    }

    /// The frame on screen waits for a following wand's path (wand-follow D10's place 2, task 4.2, the owner's K2):
    /// a frame the scrim covers whose wait a TRACKING wand explains — its event holds the frame, the pass is still
    /// laying it (no refusal, not laid, not given up). ONE snapshot of the published map per repaint (D10's walk);
    /// the percentage is the pass's own. `None` — no wand explains the wait, and Loading's own word stands.
    fn wand_wait_pct(&mut self, at: i64) -> Option<u32> {
        let follow = self.player.wand_follow();
        let states = follow.states();
        if states.is_empty() {
            return None;
        }
        let doc = self.model.doc();
        // `at` is the shown frame's key; the event "holds" it when it takes part in the frame — its
        // span intersects the key's cell [at, at+step). A seek quantizes to the audio grid and can
        // land a couple of ticks before an event whose first frame straddles the cell: the word must
        // not blink there (the corner line's walk holds the same rule)
        let step = self.player.video_grid().frame_step().max(1);
        let waiting = states.iter().any(|(m_at, s)| {
            s.unfollowed.is_none()
                && !s.laid
                && !s.given_up
                && doc
                    .clips
                    .iter()
                    .any(|c| c.id == m_at.0 && c.start.0 < at + step && at < (c.start + c.duration).0)
        });
        waiting.then(|| {
            let p = follow.progress();
            (p.done * 100 / p.of.max(1)) as u32
        })
    }

    fn draw_preview(&mut self, ui: &mut egui::Ui) {
        let (t, display_lap) = self.player.video_playhead_lap();
        let q = self.player.preview_quality();
        // The key is a tick, ALIGNED to the fps grid (test 39): previously the key
        // was the raw tick — during playback it changed every UI frame and the texture
        // was re-uploaded to the GPU 60 times/s regardless of the project fps
        // (up to ~500 MB/s at 1080p — the main source of “visually <30 fps”).
        let grid = self.player.video_grid();
        let raw_key = preview_key_tick(grid, t);
        // The key does NOT go back AT ALL, except on seek/loop-wrap (item 14 of round 14):
        // the earlier tolerance “rollback up to 2 cells” was blind to speed and at
        // 0.25× let through picture rollbacks by a couple of frames back.
        // The wrap is the SHOWN frame's fold (the display lap), not the head's: under an
        // output latency the head wraps that much earlier, the release landed on a
        // continuous frame and the real fold was refused — the picture froze until a
        // click (loop-play-latency-hold, kkt 2026-10-27 item 1).
        let tgen = (self.player.transport.generation(), display_lap);
        let reanchor = !self.player.transport.is_playing() || tgen != self.preview_gen;
        let (key_tick, skipped, rolled) = kt_engine::player::preview_key_step(
            self.preview_asked.map(|a| a.1.0).or(self.preview_key.map(|k| k.0)),
            raw_key,
            grid.frame_step(),
            if self.play_dir_back { -1 } else { 1 },
            reanchor,
        );
        self.preview_gen = tgen;
        self.perf.video_cells_skipped += skipped;
        // a skipped frame is the play short of time: its pressure holds the background a while (background-during-play D1)
        if skipped > 0 && self.player.transport.is_playing() {
            self.player.shared.pressure.raise(kt_engine::player::press_sign::SKIP);
        }
        if rolled {
            self.perf.video_rollbacks += 1;
        }
        let key_now = (key_tick, (q.width, q.height));
        // The CONTENT of the sources is part of the preview key (R.53, item 412).
        //
        // An edit of generator parameters moves neither the cursor, nor the quality,
        // nor the plan: the key stays the same, the composite counts as “already computed”,
        // and the OLD frame hangs on screen —
        // until the first movement of the playhead.
        // The harness did not see this: t478 asks the player’s cache directly,
        // bypassing the preview memoisation, and it was green on a program where a colour edit
        // did not reach the picture (the live scenario `generator` showed a black
        // preview at an orange value in the model).
        let content = self.player.content_version();
        // …and the PROJECT is part of the key too (R.62, t722b): a change of the conform
        // rule in the settings window while paused touches none of the above, and the composite
        // counted as “already computed”
        let project = self.player.project_version();
        // …and the executor (found-defects 990): a frame asked before the preview's device stood came out with no
        // picture, and its arrival moves nothing in the cache. On a loaded llvmpipe the device stood 42 s after the
        // opening, the retries had passed their limit, and the preview stayed empty until a click
        let device = self.player.video_gpu_epoch();
        let changed = match self.preview_key {
            Some((pt, pq, _)) => {
                pt != key_now.0
                    || pq != key_now.1
                    || self.preview_content != content
                    || self.preview_project != project
                    || self.preview_device != device
            }
            None => true,
        };
        // An incomplete frame is composed again when what it lacked has arrived, or, on a growing
        // pause, in case it never reports. Retrying on every frame put the whole chain of a slow
        // effect on each move of the mouse (idle-cpu, t1832).
        let retry = !changed
            && self.preview_key.is_some_and(|k| !k.2)
            && (self.compose_news(key_tick) || self.compose_retry_timed_out());
        // A device on its way is asked as ever: a compose asks the frames' decodes before it looks for an executor, so
        // they are decoded by the time the device stands, and the place under Loading is the truth until then
        // (found-defects 990). With no device at all, or a lost one, every ask is answered with no picture, and each
        // answer was read as a frame still loading: the scrim said Loading for ever, and its clock and the retries woke
        // the program after every change (found-defects 1188). Nothing is asked then until an executor stands; the key's
        // device asks the frame anew (found-defects 990).
        let compose = self.player.video_executor_ready() || self.gpu_building.is_some();
        let need = (changed || retry) && compose;
        self.preview_content = content;
        self.preview_project = project;
        self.preview_device = device;
        let asked_now = (key_now.0, key_now.1, content, project);
        // what the UI itself spends on the picture: the ask and the take, never the composite
        let composite_cost = crate::frame_cost::span(crate::frame_cost::Stage::Composite);
        if need && self.preview_asked.map(|a| a.1) != Some(asked_now) {
            self.last_compose_retry = std::time::Instant::now();
            // before the composite: what lands during it is news for the next look
            let epoch = self.player.cache.epoch();
            self.compose_retry_gap = if retry && epoch == self.compose_retry_epoch {
                self.compose_retry_gap * 2
            } else {
                COMPOSE_RETRY_MIN
            };
            self.compose_retry_epoch = epoch;
            // composition by the ratcheted key, not the raw t:
            // otherwise on a retry (the frame is still loading) the picture was rebuilt
            // for a position 1–2 cells behind the key, and an earlier frame
            // went on screen (item 14 of round 14)
            //
            // On the device when it can: the frame is not waited for, read back, converted
            // and uploaded again on this thread (preview-throughput D2). And never here: the
            // composite has a thread of its own, and a slow chain costs frames, not the Undo
            // (idle-cpu, stage 2). An incomplete frame is never drawn, not even the first one
            // (no-partial-picture, kkt-26.11.14 M1): the place stays empty under Loading.
            let present = self.preview_display.as_ref().map(|_| kt_engine::PresentOptions {
                glow: self.sw_render == Some(false) && self.glow_skip.wrapping_add(1) % 4 == 1,
            });
            let seq = self.player.ask_preview(Tick(key_tick), present);
            self.preview_asked = Some((seq, asked_now));
        }
        let mut complete = self.preview_key.map(|k| k.2).unwrap_or(true);
        if let Some(done) = self.take_composed() {
            // the display texture (and its glow) may hold a new picture under the same vertices: the next frame draws
            // what shows them again (the vendored eframe skips an unchanged frame and draws only a frame's damage;
            // found-defects 847, partial-repaint D4)
            if let Some(d) = self.preview_display.as_ref() {
                for id in [d.id(), d.glow_id()].into_iter().flatten() {
                    eframe::still_frame::touch_texture(id);
                }
            }
            // a NEW picture of the moment asked: complete, and of another moment than the one on
            // screen (found-defects 393: V-fps counted every tick change)
            let new_frame = self.perf.take_composite(self.preview_key.map(|k| k.0) != Some(done.t.0), done.complete);
            self.preview_catching_up = done.catching_up;
            let (cq, c, on_display) = (done.quality, done.complete, done.on_display);
            complete = c;
            drop(composite_cost);
            let cost = self.player.video_cost();
            self.perf.compose_ms_last = cost.compose_ns as f32 / 1e6;
            self.perf.compose_sum_ns += cost.compose_ns;
            self.perf.compose_n += 1;
            self.composites += 1;
            self.complete_composites += u64::from(done.complete);
            let rgba = done.rgba;
            // we hold the last FULL frame: an incomplete composite does not overwrite the
            // picture (the flicker “black frame ↔ Loading”, item 14/15), and with none shown yet
            // the place stays empty under Loading (no-partial-picture): an incomplete composite
            // has no bytes and drew nothing on the display target
            if on_display && c {
                self.glow_skip = self.glow_skip.wrapping_add(1);
                let smooth = self.viewer2d.zoom().smooth(self.smooth_scaling);
                if let Some(d) = &mut self.preview_display {
                    d.sync(smooth);
                }
                self.preview_on_display = true;
                if new_frame {
                    self.perf.video_frames_shown += 1;
                }
            } else if !on_display && c && !rgba.is_empty() {
                self.preview_on_display = false;
                // glow mip: a coarse box downscale 32×18; during playback — every 4th new frame
                // (ambient glow flicker will not notice)
                self.glow_skip = self.glow_skip.wrapping_add(1);
                if self.sw_render == Some(false) && self.glow_skip % 4 == 1 {
                    let (gw, gh) = (32usize, 18usize);
                    let mut small = vec![0u8; gw * gh * 4];
                    let (sw, sh) = (cq.width as usize, cq.height as usize);
                    for gy in 0..gh {
                        let sy = gy * sh / gh;
                        for gx in 0..gw {
                            let sx = gx * sw / gw;
                            let si = (sy * sw + sx) * 4;
                            let di = (gy * gw + gx) * 4;
                            small[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                        }
                    }
                    let gimg = egui::ColorImage::from_rgba_unmultiplied([gw, gh], &small);
                    match &mut self.glow_texture {
                        Some(t) => t.set(gimg, egui::TextureOptions::LINEAR),
                        None => {
                            self.glow_texture = Some(ui.ctx().load_texture(
                                "preview-glow",
                                gimg,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                }
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [cq.width as usize, cq.height as usize],
                    &rgba,
                );
                self.preview_tex_smooth = self.viewer2d.zoom().smooth(self.smooth_scaling);
                let opts = if self.preview_tex_smooth {
                    egui::TextureOptions::LINEAR
                } else {
                    egui::TextureOptions::NEAREST
                };
                match &mut self.texture {
                    Some(tex) => tex.set(image, opts),
                    None => {
                        self.texture = Some(ui.ctx().load_texture("preview", image, opts));
                    }
                }
                // honest V-fps metric: real displays of NEW frames
                if new_frame {
                    self.perf.video_frames_shown += 1;
                }
            }
            self.preview_key = Some((done.t.0, (cq.width, cq.height), c));
            {
                use kt_time::trace::{self, show};
                let flags = if c { show::COMPLETE } else { 0 }
                    | if new_frame { show::NEW } else { 0 }
                    | if on_display { show::ON_DISPLAY } else { 0 };
                trace::ev(trace::Ev::FrameShow).id(done.seq).a(done.t.0 as u64).aux(flags).emit();
            }
            // the last composite's bytes stay readable; the buffer before them goes back for reuse
            let old = std::mem::replace(&mut self.preview_buf, rgba);
            self.player.give_back_preview_buffer(old);
        }
        if !compose {
            // nothing is asked, so nothing is waited for. An ask made before the executor went is answered and taken above:
            // it is not a picture, and not a frame still loading either
            self.preview_asked = None;
            self.preview_catching_up = 0;
            complete = true;
            // lost-device-words (the owner's C29; found-defects 1188): the last picture does not stay while none
            // can come. Not drawn, and forgotten here, so both doors of the picture answer none without a second
            // thought — the docked place, the detached window, the glow under the panels, the geometry dump. The
            // display's registrations are freed by its Drop; the bytes of the last frame go back once (the lines
            // run every frame under this branch, and the composer keeps one spare: an empty Vec would replace it)
            self.texture = None;
            self.glow_texture = None;
            self.preview_display = None;
            self.preview_on_display = false;
            if !self.preview_buf.is_empty() {
                let old = std::mem::take(&mut self.preview_buf);
                self.player.give_back_preview_buffer(old);
            }
            self.preview_key = None;
            // its rect goes with it (found-defects 1209): `preview_img_rect` is written only while a picture is
            // drawn (below, under the texture), and kept it went on answering where a picture that is gone stood
            self.preview_img_rect = egui::Rect::NOTHING;
        }
        self.preview_current = self.preview_asked.is_none() && self.preview_key == Some((key_now.0, key_now.1, true));
        if !compose {
            // no device at all, or a lost one, is no load: nothing is waited for, so no scrim and no clock stand over
            // the empty place — which says why itself; the panel's line and the notice say it too
            self.incomplete_since = None;
        } else if complete {
            self.incomplete_since = None;
        } else {
            if self.incomplete_since.is_none() {
                self.incomplete_since = Some(std::time::Instant::now());
            }
            // the next insertion wakes this frame; one that landed before the arming is seen here
            self.player.cache.on_next_insert("preview", Box::new(crate::wake::soon));
            if self.player.cache.epoch() != self.compose_retry_epoch {
                crate::wake::soon();
            }
        }
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        self.preview_rect = rect;
        // the picture is drawn from the very top of the window, and clicks are accepted
        // BELOW the window-drag strip: otherwise a press at the edge would be
        // at once a resize, a window move and play/pause (item 1 of round 11)
        let hit =
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + TOP_DRAG_H), rect.max);
        let resp = ui.interact(hit, ui.id().with("preview-click"), egui::Sense::click());
        let resp = self.hint(resp, tr(k::hint::PREVIEW_CLICK));
        // Right click on the preview (R.49, item 365). A double click already knows how to
        // detach and re-attach the window, but this could be learned only
        // from a hint — the preview was silent on the right button. The item is exactly one
        // and exactly the one the gesture performs: zero new keys.
        {
            // ONE menu body for the picture and for the frame over it (`preview_menu_ui`):
            // with the R.64 frame on, a right click over the picture lands on the frame
            let mut pick = self.preview_pick();
            let (detached, mode_now) = (self.preview_detached, self.geom_ctl);
            resp.clone().context_menu(|ui| Self::preview_menu_ui(ui, detached, mode_now, &mut pick));
            self.apply_preview_pick(pick);
        }
        // items 10–11 of round 7: a single click (deferred for the double-click window) =
        // play/pause; a double = detach/attach. It also works in the separate preview
        // window (a double click there returns the preview back).
        {
            // judged by frame starts and egui's widened double-click window (test-hygiene D3/D4;
            // class-walk-revision): a busy frame no longer fires the single before the double lands
            let at = self.key_clock.frame_at;
            let delay = preview_click_delay_ms(&self.key_clock);
            let pending_ms = self.preview_click_at.map(|t| at.saturating_duration_since(t).as_millis());
            let (action, op) = preview_click_step(pending_ms, resp.clicked(), crate::clicks::double(&resp), delay);
            match op {
                PendingOp::Arm => self.preview_click_at = Some(at),
                PendingOp::Clear => self.preview_click_at = None,
                PendingOp::Keep => {}
            }
            match action {
                PreviewClick::TogglePlay => self.on_transport_toggle(),
                PreviewClick::ToggleDetach => {
                    self.preview_detached =
                        preview_detached_next(self.preview_detached, true, false);
                }
                PreviewClick::None => {}
            }
            if let Some(t0) = self.preview_click_at {
                // wait for the window to expire without input
                let left = delay.saturating_sub(t0.elapsed().as_millis());
                crate::wake::after(ui.ctx(), std::time::Duration::from_millis(left as u64 + 5));
            }
        }
        let painter = ui.painter_at(rect);
        // the frame's place: the picture's, and Loading's when there is none yet (no-partial-picture);
        // at a zoom the canvas, from the one function every control takes it from (preview-canvas-and-gizmos D1)
        let view_frame = {
            let proj = &self.model.project().settings;
            crate::viewer::Frame {
                rect,
                raster: (q.width, q.height),
                project: (proj.width, proj.height),
                ppp: ui.ctx().pixels_per_point(),
            }
        };
        self.viewer_gestures(ui, &view_frame);
        let zoomed = self.viewer2d.zoom() != crate::viewer::Zoom::Fit;
        let img_rect = self.viewer2d.canvas_rect(&view_frame);
        // the picture's place on screen: a live scenario judges the preview's zoom by it (canvas-view D3)
        crate::widgets::field_probe::note("preview.picture", img_rect);
        // the pasteboard (D2): neutral grey around the canvas, no glow over it
        let bg = if zoomed { egui::Color32::from_gray(38) } else { egui::Color32::from_rgb(10, 10, 12) };
        painter.rect_filled(rect, 4.0, bg);
        self.sync_preview_filter(ui.ctx());
        if let Some(tex_id) = self.preview_texture_id() {
            // ambient glow as on YouTube (item 18): a BLURRED mini-copy
            // (32×18, LINEAR stretch = strong blur) + vignette to the background
            if self.sw_render == Some(false)
                && !zoomed
                && let Some(glow) = self.preview_glow_id()
            {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                for (expand, alpha) in [(0.35f32, 40u8), (0.18, 60)] {
                    let glow_rect = egui::Rect::from_center_size(
                        img_rect.center(),
                        img_rect.size() * (1.0 + expand),
                    )
                    .intersect(rect);
                    painter.image(
                        glow,
                        glow_rect,
                        uv,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                    );
                }
                // vignette: the edges of the area fade into the background colour
                let bg = egui::Color32::from_rgb(10, 10, 12);
                let fade = 36.0f32;
                let mut vin = egui::Mesh::default();
                let mut quad = |a: egui::Pos2,
                                b: egui::Pos2,
                                ca: egui::Color32,
                                cb: egui::Color32,
                                horiz: bool| {
                    let i = vin.vertices.len() as u32;
                    let pts = if horiz {
                        [
                            (egui::pos2(a.x, a.y), ca),
                            (egui::pos2(b.x, a.y), cb),
                            (egui::pos2(b.x, b.y), cb),
                            (egui::pos2(a.x, b.y), ca),
                        ]
                    } else {
                        [
                            (egui::pos2(a.x, a.y), ca),
                            (egui::pos2(b.x, a.y), ca),
                            (egui::pos2(b.x, b.y), cb),
                            (egui::pos2(a.x, b.y), cb),
                        ]
                    };
                    for (p, c) in pts {
                        vin.vertices.push(egui::epaint::Vertex {
                            pos: p,
                            uv: egui::epaint::WHITE_UV,
                            color: c,
                        });
                    }
                    vin.indices.extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
                };
                let t = egui::Color32::from_rgba_unmultiplied(10, 10, 12, 0);
                quad(rect.left_top(), egui::pos2(rect.left() + fade, rect.bottom()), bg, t, true);
                quad(egui::pos2(rect.right() - fade, rect.top()), rect.right_bottom(), t, bg, true);
                quad(rect.left_top(), egui::pos2(rect.right(), rect.top() + fade), bg, t, false);
                quad(
                    egui::pos2(rect.left(), rect.bottom() - fade),
                    rect.right_bottom(),
                    t,
                    bg,
                    false,
                );
                painter.add(egui::Shape::mesh(vin));
            }
            painter.image(
                tex_id,
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            // a thin frame outline
            painter.rect(
                img_rect,
                2.0,
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
                egui::StrokeKind::Outside,
            );
            // safe zones (R.52 C3, F-TXT-001): while the title window is open —
            // action 5% and title 10% (a legacy of CRT televisions, still alive today)
            if self.show_safe_zones() {
                for r in safe_zone_rects(img_rect) {
                    painter.rect(
                        r,
                        0.0,
                        egui::Color32::TRANSPARENT,
                        egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 70),
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            // GEOMETRY CONTROLS — before the title drag: the smaller and more specific
            // target (the title block) has priority, egui gives the pointer to the
            // last registered interactor
            self.preview_img_rect = img_rect;
            // the picture itself — the README's before/after crops use it
            crate::widgets::field_probe::note("preview.frame", img_rect);
            // MASKS (shape-masks) take the picture while they are edited — one set of
            // handles at a time; otherwise the frame, from this same single place
            if !self.mask_controls(ui, &painter, img_rect, (q.width, q.height)) {
                self.geometry_controls(ui, &painter, img_rect, (q.width, q.height));
                // an effect's handles over the frame, after it: the smaller target wins the pointer (preview-canvas-and-gizmos D4)
                self.handle_controls(ui, &painter, img_rect, (q.width, q.height));
            }
            // the show button — AFTER the frame: egui gives the pointer to the last
            // registered interactor, and the frame body (moving) covers the whole frame —
            // register the button earlier, and a click on it would go to the move
            // (caught by the live scenario `geomctl`)
            self.geom_toggle_button(ui, img_rect.intersect(rect));
            self.mc_corner_button(ui, img_rect.intersect(rect));
            self.draw_multicam_viewer(ui, img_rect.intersect(rect));
            self.title_drag_in_preview(ui, &painter, img_rect, view_frame.fit());
        }
        self.viewer_corner(ui, &view_frame, zoomed);
        // what of the canvas is on screen: the badge and Loading stand there (D2)
        let shown = img_rect.intersect(rect);
        {
            // scrim — only if the incompleteness lasts >180 ms (v1); over the picture held, or over
            // the empty place when no complete frame has come yet: an incomplete one is never drawn
            // (no-partial-picture, kkt-26.11.14 M1)
            let show_overlay = self
                .incomplete_since
                .map(|t0| t0.elapsed() > LOADING_SCRIM)
                .unwrap_or(false);
            // the scrim's coming and going in the trace: `kt-cli trace loading` asks exactly this
            if LOADING_TRACED.swap(show_overlay, std::sync::atomic::Ordering::Relaxed) != show_overlay {
                let at = self.preview_key.map_or(0, |k| k.0);
                kt_time::trace::ev(kt_time::trace::Ev::Loading).aux(show_overlay as u32).a(at as u64).b(self.preview_catching_up).emit();
            }
            let mut view_pick = None;
            // the Viewer's badge: the picture is the one after a node, not the edit's
            if let Some(v) = &self.viewer {
                let text = crate::tf!(k::fx::graph::VIEWER, v.name);
                let at = shown.left_top() + egui::vec2(10.0, 14.0);
                let galley = painter.layout_no_wrap(text, egui::FontId::proportional(14.0), egui::Color32::from_gray(240));
                painter.rect_filled(egui::Rect::from_min_size(at, galley.size()).expand(4.0), 3.0, crate::theme::ACCENT);
                let (left, mut y) = (at.x, at.y);
                let after_badge = at.x + galley.size().x + 12.0;
                painter.galley(at, galley, egui::Color32::from_gray(240));
                crate::widgets::field_probe::note("preview.viewer", shown);
                // what is looked at (chroma-key-upgrade D6): the picture, its matte, the matte's status
                let (views, on) = (v.views, v.view);
                // at the picture's right, before the frame's button: the effects window opens over its left
                let font = egui::FontId::proportional(13.0);
                let wide: f32 = views
                    .iter()
                    .map(|m| painter.layout_no_wrap(m.label().to_string(), font.clone(), egui::Color32::WHITE).size().x + 16.0)
                    .sum();
                let mut x = after_badge.max(shown.right() - 44.0 - wide);
                for mode in views {
                    let grey = egui::Color32::from_gray(240);
                    let text = painter.layout_no_wrap(mode.label().to_string(), egui::FontId::proportional(13.0), grey);
                    // a narrow preview takes the rest to the next row
                    if x + text.size().x + 6.0 > shown.right() && x > left {
                        (x, y) = (left, y + text.size().y + 14.0);
                    }
                    let rect = egui::Rect::from_min_size(egui::pos2(x, y), text.size()).expand2(egui::vec2(6.0, 4.0));
                    let r = ui.interact(rect, egui::Id::new(("viewer-view", mode.probe())), egui::Sense::click());
                    let fill = if *mode == on { crate::theme::ACCENT } else { egui::Color32::from_black_alpha(if r.hovered() { 220 } else { 170 }) };
                    painter.rect_filled(rect, 3.0, fill);
                    painter.galley(egui::pos2(x, y), text, grey);
                    crate::widgets::field_probe::note(mode.probe(), rect);
                    if r.clicked() {
                        view_pick = Some(*mode);
                    }
                    x = rect.right() + 10.0;
                }
            }
            if let Some(view) = view_pick
                && let Some(mut v) = self.viewer.clone()
            {
                v.view = view;
                self.set_viewer(Some(v));
            }
            // a running "Save frame as image", over the picture it saves (save-frame, checklist 35); the wand's
            // corner line beside it (wand-follow 4.4's place): the states the frame on screen carries, the wand's
            // lines stacked ABOVE the save's chip while both stand
            let save_chip = self.draw_frame_saving(ui, &painter, shown);
            self.draw_wand_corner(ui, &painter, shown, save_chip);
            let device_wait = self.device_wait_said();
            if show_overlay || device_wait {
                // the README's hero waits for a frame without it (a picture mid-load is not one)
                crate::widgets::field_probe::note("preview.loading", shown);
                painter.rect_filled(shown, 2.0, egui::Color32::from_black_alpha(140));
                // a stream stage behind the frame: the catch-up is written where Loading is, in its
                // place and style (kkt-26.11.10b K2: "written in the same place as loading"); so is the
                // sound device a Play still waits for (P1)
                let text = if device_wait {
                    crate::widgets::field_probe::note("preview.device_wait", shown);
                    tr(k::perf::WAITING_SOUND_DEVICE).to_string()
                } else if self.preview_catching_up > 0 {
                    crate::widgets::field_probe::note("preview.catching_up", shown);
                    crate::tf!(k::perf::LOADING_CATCHING_UP, self.preview_catching_up)
                } else if let Some(pct) = self.wand_wait_pct(self.preview_key.map_or(t.0, |k| k.0)) {
                    // the frame waits for a following wand's path: it says what it waits for, in
                    // Loading's own place (wand-follow 4.2, K2)
                    crate::widgets::field_probe::note("preview.wand_tracking", shown);
                    crate::tf!(k::preview::WAND_TRACKING, pct)
                } else {
                    tr(k::perf::LOADING).to_string()
                };
                painter.text(
                    shown.center(),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional(16.0),
                    egui::Color32::from_gray(230),
                );
            } else if !compose && shown.is_positive() {
                // lost-device-words (the owner's C29; found-defects 1188) + video-device-recovery
                // D2/D3/D7: no picture can come — the device is being restarted, or it is lost
                // and the machine gave up, or there is none — and the place says so, as the LAST
                // choice of this one chain: the sound device's wait is said first (a Play may
                // wait for it with no video device), and Loading never stands under `!compose`.
                // Where Loading is written and in its style, no scrim; one line inside the
                // canvas, cut with an ellipsis when the whole text is wider (checklist 7: the
                // helper is one for all places) — the cause keeps its place before the dash. THE
                // BUTTON under the words (D3), inside the canvas too: one body for the docked
                // place, the detached window and the notice; Tab reaches it, Enter presses it.
                // Nothing while a fresh project's canvas is not on screen yet
                let color = egui::Color32::from_gray(230);
                let (probe, text) = match self.player.video_backend() {
                    kt_engine::VideoBackendStatus::Poisoned { reason, .. } => {
                        match self.video_recovery.attempt_words() {
                            // an attempt runs, or its pause holds: the words count the attempts
                            Some(n) => (
                                "preview.restarting",
                                crate::tf!(k::preview::RESTARTING, n, self::video_recovery::ATTEMPTS),
                            ),
                            // given up (or the machine has not seen it): the cause's own words
                            None => match self::video_recovery::source_of(&reason) {
                                self::video_recovery::Source::Refused => (
                                    "preview.device_refused",
                                    tr(k::preview::DEVICE_REFUSED).to_string(),
                                ),
                                _ => ("preview.device_lost", tr(k::preview::DEVICE_LOST).to_string()),
                            },
                        }
                    }
                    _ => ("preview.no_device", tr(k::preview::NO_DEVICE).to_string()),
                };
                let galley = crate::widgets::elide_galley(
                    &painter,
                    text,
                    egui::FontId::proportional(16.0),
                    color,
                    shown.width() - 48.0,
                );
                // the probe is the text's own rect: a live scenario judges the words against the canvas by it
                let pos = shown.center() - galley.size() / 2.0;
                let words_rect = egui::Rect::from_min_size(pos, galley.size());
                crate::widgets::field_probe::note(probe, words_rect);
                painter.galley(pos, galley, color);
                // THE BUTTON (D3): under the words, clamped inside the canvas — the smallest
                // window keeps it in the canvas, though over the elided line's tail
                let running = self.video_recovery.is_running();
                let label = tr(k::preview::RESTART_DEVICE).to_string();
                let font = ui
                    .style()
                    .text_styles
                    .get(&egui::TextStyle::Button)
                    .cloned()
                    .unwrap_or_else(|| egui::FontId::proportional(14.0));
                let measure = ui.ctx().fonts_mut(|f| f.layout_no_wrap(label.clone(), font, color));
                let btn_size = egui::vec2((measure.size().x + 24.0).max(64.0), 26.0);
                let btn_y = (words_rect.bottom() + 10.0).min(shown.bottom() - btn_size.y - 4.0);
                let btn_rect =
                    egui::Rect::from_min_size(egui::pos2(shown.center().x - btn_size.x / 2.0, btn_y), btn_size);
                // the place's own put, with the enabled state: the greyed look and no click
                // while an attempt runs (D3)
                let mut b = egui::UiBuilder::new()
                    .max_rect(btn_rect)
                    .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown));
                if running {
                    b = b.disabled();
                }
                let resp = ui.scope_builder(b, |ui| ui.add(egui::Button::new(label))).inner;
                crate::widgets::field_probe::note("preview.restart", resp.rect);
                if running {
                    // the greyed control's hint is the one that says why it is greyed (rule 10)
                    crate::app::hint_into(&mut self.hover_hint, resp.clone(), tr(k::preview::RESTART_HINT));
                }
                if resp.clicked() {
                    self.restart_video_device(ui.ctx());
                }
            }
        }
    }
    /// Compact speed control (items 4–5 of round 5): an exact field for the main
    /// speed + ONE strip — dragging on it = shuttle (springy: released, it returns
    /// to the main speed, Vegas), double-click = 1×; the main speed marker is
    /// visible on the strip. The strip mapping is slider_to_rate (test 46).
    /// Speed control (items 18–19 of round 7, the user’s decision): TWO
    /// parallel strips in the former 170×20 footprint — the upper one moves the
    /// CONSTANT speed (it stays), the lower one is a shuttle with auto-return.
    /// The value while dragging — an overlay at the cursor; the input field and the
    /// right-hand label “+1.00×” are removed (we do not make obvious labels).
    pub(crate) fn draw_speed_control(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(170.0, 20.0), egui::Sense::click_and_drag());
        self.speed_rect = rect;
        crate::widgets::field_probe::note("speed", rect);
        // Numeric input lives IN THE SAME rectangle (R.57): no window, no
        // extra strip — rules 3, 8 and 13.
        if self.speed_entry.is_some() {
            self.draw_speed_entry(ui, rect, resp);
            return;
        }
        // the field was closed FROM THE OUTSIDE (Esc cascade) — focus must still
        // return, otherwise the hotkeys are dead until a click elsewhere (rule 14)
        if resp.has_focus() {
            ui.memory_mut(|m| m.surrender_focus(resp.id));
        }
        let p = ui.painter_at(rect);
        // the temporary speed on the lower strip is the shuttle OR acceleration by
        // holding space: without this, during acceleration the widget lied “1×”
        // (item 3 of round 16, found by a live check)
        let temp_t = self.speed_temp_slider();
        let overriding = temp_t.is_some();
        let mid = rect.center().y;
        let upper = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), mid));
        let lower = egui::Rect::from_min_max(egui::pos2(rect.left(), mid), rect.max);
        p.rect_filled(rect, 2.0, egui::Color32::from_gray(24));
        p.line_segment(
            [egui::pos2(rect.left(), mid), egui::pos2(rect.right(), mid)],
            egui::Stroke::new(1.0, crate::theme::SEAM),
        );
        let to_x = |t: f32| rect.left() + (t + 1.0) * 0.5 * rect.width();
        // notches: centre (0/stop) and ±1×, ±2× — across the full height
        for (t, strong) in [
            (0.0f32, true),
            (rate_to_slider(1.0), true),
            (rate_to_slider(-1.0), true),
            (1.0, false),
            (-1.0, false),
        ] {
            let x = to_x(t);
            p.line_segment(
                [
                    egui::pos2(x, rect.top() + if strong { 2.0 } else { 5.0 }),
                    egui::pos2(x, rect.bottom() - if strong { 2.0 } else { 5.0 }),
                ],
                egui::Stroke::new(1.0, egui::Color32::from_gray(if strong { 70 } else { 48 })),
            );
        }
        // the strip is selected in the frame of the press and held until the end of the drag (the primary button's: a
        // middle drag changes no speed, canvas-view D7)
        let primary = egui::PointerButton::Primary;
        if resp.drag_started_by(primary)
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.speed_drag_upper = Some(pos.y < mid);
            self.speed_drag_vx = pos.x - rect.left();
        } else if resp.dragged_by(primary) {
            // Shift — FINE adjustment (R.57): we accumulate INCREMENTS into our own
            // virtual cursor. The absolute pointer position must not be divided —
            // Shift pressed in the middle of a gesture would drag the value
            // to the centre with a jump.
            let fine = ui.input(|i| i.modifiers.shift);
            self.speed_drag_vx = drag_advance(self.speed_drag_vx, resp.drag_delta().x, fine);
        }
        if resp.dragged_by(primary) {
            let raw = self.speed_drag_vx / rect.width() * 2.0 - 1.0;
            let t = raw.clamp(-1.0, 1.0);
            // went beyond the widget — a “second wind” (item 4 of round 8)
            let over_px = ((raw.abs() - 1.0) * rect.width() * 0.5).max(0.0);
            let rate_of =
                |t: f32| overshoot_rate(slider_to_rate(t), over_px, OVERSHOOT_PX_PER_DOUBLE);
            if self.speed_drag_upper == Some(true) {
                // upper strip: constant speed (it stays)
                self.base_rate = rate_of(t);
                if self.shuttle_override.is_none() {
                    self.set_rate_if_changed(self.base_rate);
                }
            } else {
                // lower: temporary shuttle with auto-return
                self.shuttle_override = Some(t);
                self.set_rate_if_changed(rate_of(t));
            }
        }
        if resp.drag_stopped() {
            self.speed_drag_upper = None;
            if self.shuttle_override.take().is_some() {
                self.player.set_playback_rate(self.base_rate);
            }
        }
        if crate::clicks::double(&resp) {
            self.base_rate = 1.0;
            self.shuttle_override = None;
            self.player.set_playback_rate(1.0);
        }
        let base_t = rate_to_slider(self.base_rate);
        let cur_t = temp_t.unwrap_or(base_t);
        // upper strip: fill from the centre to base + marker
        p.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(to_x(0.0).min(to_x(base_t)), upper.top() + 3.0),
                egui::pos2(to_x(0.0).max(to_x(base_t)), upper.bottom() - 1.0),
            ),
            1.0,
            egui::Color32::from_rgba_unmultiplied(120, 160, 255, 70),
        );
        p.line_segment(
            [egui::pos2(to_x(base_t), upper.top() + 1.0), egui::pos2(to_x(base_t), upper.bottom())],
            egui::Stroke::new(2.0, egui::Color32::from_rgba_unmultiplied(150, 180, 255, 220)),
        );
        // lower strip: shuttle fill + a dot of the current speed
        let (x0, x1) = (to_x(0.0).min(to_x(cur_t)), to_x(0.0).max(to_x(cur_t)));
        if overriding {
            p.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(x0, lower.top() + 1.0),
                    egui::pos2(x1, lower.bottom() - 3.0),
                ),
                1.0,
                egui::Color32::from_rgba_unmultiplied(255, 190, 90, 90),
            );
        }
        p.circle_filled(
            egui::pos2(to_x(cur_t), lower.center().y),
            4.5,
            if overriding {
                egui::Color32::from_rgb(255, 200, 100)
            } else {
                egui::Color32::from_gray(210)
            },
        );
        // value — overlay at the cursor ONLY while dragging (item 19 of round 7)
        if self.speed_drag_upper.is_some()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let cur = self.player.playback_rate();
            let shown = if self.speed_drag_upper == Some(true) { self.base_rate } else { cur };
            egui::Area::new(egui::Id::new("speed-drag-overlay"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos + egui::vec2(14.0, -26.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.monospace(format_rate(shown));
                    });
                });
        }
        // NUMERIC INPUT (R.57, the owner’s request “must be able to
        // set 0.05”): right click or Ctrl+click on the strip. Both entries
        // lead into one body (rule 17).
        if resp.secondary_clicked() || (resp.clicked() && ui.input(|i| i.modifiers.command)) {
            self.speed_entry = Some(SpeedEntry { text: String::new(), focus: true, bad: false });
        }
        self.hint(resp, tr(k::hint::SPEED));
    }

    /// The speed input field IN PLACE of the strip (R.57). The form is the same as the
    /// timecode mask in the toolbar (`toolbar.rs`): the same rectangle, the
    /// same monospaced font, an accent underline; events are consumed so that
    /// digits and Enter do not leak into the hotkeys. A bluntly inserted
    /// `TextEdit` is forbidden here by rule 8.
    fn draw_speed_entry(&mut self, ui: &mut egui::Ui, rect: egui::Rect, resp: egui::Response) {
        let Some(mut st) = self.speed_entry.clone() else { return };
        if st.focus {
            resp.request_focus();
            st.focus = false;
        }
        // arrows/Tab must not move the focus out of the field
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                resp.id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: false,
                },
            )
        });
        let mut apply = false;
        let mut cancel = false;
        ui.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Text(t)
                    if t.chars().all(|c| {
                        c.is_ascii_digit()
                            || matches!(c, '.' | ',' | '-' | '+' | '\u{2212}' | 'x' | '\u{00d7}')
                    }) =>
                {
                    st.text.push_str(t);
                    st.bad = false;
                    false
                }
                egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                    st.text.pop();
                    st.bad = false;
                    false
                }
                egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => {
                    apply = true;
                    false
                }
                egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => {
                    cancel = true;
                    false
                }
                _ => true,
            })
        });
        let font = egui::FontId::monospace(13.0);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(22, 24, 28));
        painter.line_segment(
            [
                egui::pos2(rect.left() + 2.0, rect.bottom() - 1.0),
                egui::pos2(rect.right() - 2.0, rect.bottom() - 1.0),
            ],
            egui::Stroke::new(
                1.0,
                // rule 16: an unreadable value — an ERROR, not a faded hint; the field
                // stays open in this case
                if st.bad { HINT_ERROR } else { crate::theme::ACCENT },
            ),
        );
        // empty — we show the current speed muted: the first digit replaces it
        // entirely (the same as “opened with everything selected”)
        let (txt, col) = if st.text.is_empty() {
            (format_rate(self.base_rate), egui::Color32::from_gray(120))
        } else {
            (st.text.clone(), egui::Color32::from_rgb(235, 235, 240))
        };
        painter.text(
            egui::pos2(rect.left() + 5.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            txt,
            font,
            col,
        );
        if apply {
            match parse_rate_text(&st.text).map(normalize_rate) {
                Some(r) => {
                    self.base_rate = r;
                    if self.shuttle_override.is_none() {
                        self.player.set_playback_rate(r);
                    }
                    self.speed_entry = None;
                }
                None => {
                    st.bad = true;
                    self.speed_entry = Some(st);
                }
            }
        } else if cancel || (resp.lost_focus() && !resp.has_focus()) {
            self.speed_entry = None;
        } else {
            self.speed_entry = Some(st);
        }
        // FOCUS MUST RETURN (rule 14). The guard stands on EVERY closing path
        // at once — including the external one (the Esc cascade clears `speed_entry`
        // without our knowledge): the widget lives every frame with the same id, and
        // “simply close” is not enough — egui would consider it focused, and
        // `handle_keys` is gated by `egui_wants_keyboard_input()`.
        if self.speed_entry.is_none() {
            ui.memory_mut(|m| m.surrender_focus(resp.id));
        }
        self.hint(resp, tr(k::hint::SPEED_ENTRY));
    }

    /// Does the frame on screen live on the device (the geometry dump tells a scenario)?
    pub(crate) fn preview_on_display_now(&self) -> bool {
        self.preview_on_display
    }

    /// The texture of the frame on screen: the device's, or the uploaded bytes'.
    pub(crate) fn preview_texture_id(&self) -> Option<egui::TextureId> {
        match (&self.preview_display, self.preview_on_display) {
            (Some(d), true) => d.id(),
            _ => self.texture.as_ref().map(|t| t.id()),
        }
    }

    /// The picture's filter follows the zoom on a pause too (preview-canvas-and-gizmos D1): the device's
    /// target is registered again only when the filter changed (one comparison a frame), the bytes texture is
    /// set again from the frame held when its filter is not the one wanted.
    fn sync_preview_filter(&mut self, ctx: &egui::Context) {
        let smooth = self.viewer2d.zoom().smooth(self.smooth_scaling);
        if self.preview_on_display {
            if let Some(d) = &mut self.preview_display {
                d.sync(smooth);
            }
            return;
        }
        if smooth == self.preview_tex_smooth {
            return;
        }
        let Some((_, (w, h), true)) = self.preview_key else { return };
        if self.preview_buf.len() != w as usize * h as usize * 4 {
            return;
        }
        let Some(tex) = &mut self.texture else { return };
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &self.preview_buf);
        tex.set(image, if smooth { egui::TextureOptions::LINEAR } else { egui::TextureOptions::NEAREST });
        self.preview_tex_smooth = smooth;
        crate::wake::repaint(ctx);
    }

    fn preview_glow_id(&self) -> Option<egui::TextureId> {
        match (&self.preview_display, self.preview_on_display) {
            (Some(d), true) => d.glow_id(),
            _ => self.glow_texture.as_ref().map(|t| t.id()),
        }
    }

    /// Preview controls (item 17 of round 7: without obvious labels — the values
    /// are self-sufficient; item 20: Resolution BEFORE Quality — quality is the
    /// fraction of the project resolution, the preview engine sees only the product).
    fn draw_preview_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let proj = self.model.project().settings.clone();
            let cur_q = self.player.preview_quality();
            let fracs = [1.0f32 / 16.0, 1.0 / 8.0, 1.0 / 4.0, 1.0 / 2.0, 1.0];
            let mut frac_idx = {
                let ratio = cur_q.width as f32 / proj.width.max(1) as f32;
                fracs
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (a.1 - ratio).abs().partial_cmp(&(b.1 - ratio).abs()).unwrap())
                    .map(|(i, _)| i)
                    .unwrap_or(2)
            };
            // the fraction size — SIMILAR to the project frame (R.64)
            let q_for = preview_quality_for;
            let mut fps = proj.fps;
            let before_fps = fps;
            let r = egui::ComboBox::from_id_salt("fps")
                .selected_text(fps.to_string())
                .show_ui(ui, |ui| {
                    for f in [24u32, 25, 30, 60] {
                        ui.selectable_value(&mut fps, f, f.to_string());
                    }
                })
                .response;
            self.hint(r, tr(k::hint::FPS));
            if fps != before_fps {
                let mut st = proj.clone();
                st.fps = fps;
                self.apply(Command::SetSettings { settings: st });
            }
            ui.separator();
            let mut res = (proj.width, proj.height);
            let before_res = res;
            let res_resp = egui::ComboBox::from_id_salt("res")
                .selected_text(format!("{}×{}", res.0, res.1))
                .show_ui(ui, |ui| {
                    for r in
                        [(640u32, 360u32), (1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)]
                    {
                        ui.selectable_value(&mut res, r, format!("{}×{}", r.0, r.1));
                    }
                    // “Max (W×H)” — component-wise maximum over the sources (v1)
                    if let Some((mw, mh)) = self.max_source_resolution_cached() {
                        ui.selectable_value(&mut res, (mw, mh), format!("Max ({mw}×{mh})"));
                    }
                })
                .response;
            self.hint(res_resp, tr(k::hint::RESOLUTION));
            if res != before_res {
                let mut st = proj.clone();
                st.width = res.0;
                st.height = res.1;
                self.apply(Command::SetSettings { settings: st });
                // quality — a fraction of the resolution: keep the fraction, not the pixels
                // (previously the shown fraction silently drifted, item 20 of round 7)
                self.player.set_preview_quality(q_for(res.0, res.1, fracs[frac_idx]));
            }
            ui.separator();
            // The pitch engine — a PROJECT setting (R.48): one choice for the whole
            // edit, so it sits next to fps and the resolution, not in the
            // parameters of the effect.
            let mut engine = proj.pitch_engine;
            let before_engine = engine;
            let eng_resp = egui::ComboBox::from_id_salt("pitch_engine")
                .selected_text(match engine {
                    kt_model::PitchEngine::Wsola => tr(k::fx::PITCH_WSOLA),
                    kt_model::PitchEngine::Vocoder => tr(k::fx::PITCH_VOCODER),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut engine,
                        kt_model::PitchEngine::Wsola,
                        tr(k::fx::PITCH_WSOLA),
                    );
                    ui.selectable_value(
                        &mut engine,
                        kt_model::PitchEngine::Vocoder,
                        tr(k::fx::PITCH_VOCODER),
                    );
                })
                .response;
            self.hint(eng_resp, tr(k::hint::PITCH_ENGINE));
            if engine != before_engine {
                let mut st = proj.clone();
                st.pitch_engine = engine;
                self.apply(Command::SetSettings { settings: st });
            }
            ui.separator();
            let labels = ["1/16", "1/8", "1/4", "1/2", "1/1"];
            let before = frac_idx;
            let q_resp = egui::ComboBox::from_id_salt("quality")
                .selected_text(labels[frac_idx])
                .show_ui(ui, |ui| {
                    for (i, l) in labels.iter().enumerate() {
                        ui.selectable_value(&mut frac_idx, i, *l);
                    }
                })
                .response;
            self.hint(q_resp, tr(k::hint::PREVIEW_QUALITY));
            if frac_idx != before {
                self.player.set_preview_quality(q_for(proj.width, proj.height, fracs[frac_idx]));
            }
            ui.separator();
            self.draw_cache_switch(ui);
            ui.separator();
            let sm = ui.checkbox(&mut self.smooth_scaling, tr(k::perf::SMOOTHING));
            self.hint(sm, tr(k::hint::SMOOTHING));
        });
    }

    /// The "Performance" section of the Diagnostics window — the former box of the left column
    /// (diagnostics-three-graphs; its graphs are drawn by `draw_diagnostics` below the section).
    fn draw_perf_section(&mut self, ui: &mut egui::Ui) {
        // long lines must not set the minimum width of the window (item 18 of round 6)
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        ui.label(egui::RichText::new(tr(k::perf::TITLE)).strong());
        ui.add_space(2.0);
        let ord = std::sync::atomic::Ordering::Relaxed;
        let q = self.player.preview_quality();
        // the largest decode step on the edit (R.46, item 322)
        let max_stage = self
            .player
            .video_decode_qualities()
            .into_iter()
            .map(|(_, dq)| (dq.width / q.width.max(1)).max(1))
            .max()
            .unwrap_or(1);
        // item 15 of round 7: short metrics in two columns (saving height)
        let s = self.model.project().settings.clone();
        let rows: [(String, String); 5] = [
            (
                // the whole program and what no cache counts (frames-cache-growth, found-defects
                // 397): "Cache A/V" here was audio/video, read as used/limit, and the decoded
                // frames against their bound are the occupancy line under the rows
                {
                    let caches: u64 = kt_time::mem::snapshot().used.iter().sum();
                    let rss = self.perf.resident();
                    crate::tf!(
                        k::perf::CACHE_MB,
                        rss.map_or("?".to_string(), |r| format!("{}", r >> 20)),
                        rss.map_or("?".to_string(), |r| format!("{}", r.saturating_sub(caches) >> 20))
                    )
                },
                // WHAT THESE TWO NUMBERS ARE (R.43, item 289): the left — misses of the
                // RENDERER (the cache did not give a burst), the right — starvation of the
                // CALLBACK (the ring is empty). The user read them as
                // “left/right channel” — and was entitled to: there was no caption.
                crate::tf!(
                    k::perf::UNDERRUNS,
                    self.player.underruns.load(ord),
                    self.player.shared.callback_underruns.load(ord)
                ),
            ),
            (
                crate::tf!(k::perf::PREVIEW_RES, q.width, q.height),
                // decode step (R.46): shown only when there is one — on an ordinary edit the
                // line takes no space
                if max_stage > 1 {
                    crate::tf!(k::perf::DECODE_SCALE, max_stage)
                } else {
                    format!("{} fps, {}×{}", s.fps, s.width, s.height)
                },
            ),
            (
                crate::tf!(k::perf::CLIPS_N, self.model.project().clips.len()),
                crate::tf!(k::perf::MEDIA_N, self.model.project().media.len()),
            ),
            // the output edge as the display clock sees it (loop-play-latency-hold): under
            // wine/WASAPI the latency is a whole device buffer, on PipeWire below a quantum
            (
                crate::tf!(
                    k::perf::OUT_LATENCY,
                    self.player.shared.latency_smooth.load(ord) * 1000 / 48_000
                ),
                crate::tf!(k::perf::CALLBACK_FRAMES, self.player.shared.callback_frames.load(ord)),
            ),
            (
                crate::tf!(k::perf::V_SHOWN, self.perf.video_frames_shown),
                // short caption: in a narrow column the long line was cut with an ellipsis
                // and the rollback counter could not be seen
                crate::tf!(
                    k::perf::V_SKIPPED,
                    self.perf.video_cells_skipped,
                    self.perf.video_rollbacks
                ),
            ),
        ];
        // ui.columns divides the AVAILABLE width in half and requires no minimum —
        // Grid with Extend inflated the panel by content and ate the preview
        // (a regression of item 3 of round 7.1; the same defect that item 18 of round 6 fixed)
        let mut program: Option<egui::Response> = None;
        ui.columns(2, |cols| {
            for c in cols.iter_mut() {
                c.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                c.spacing_mut().item_spacing.y = 1.0;
            }
            for (i, (a, b)) in rows.into_iter().enumerate() {
                let r = cols[0].weak(a);
                if i == 0 {
                    program = Some(r);
                }
                cols[1].weak(b);
            }
        });
        // a layer that reads its source more than once names its own cost (fx-graph-dag D2)
        let reads: Vec<String> = self
            .player
            .video_read_rows()
            .iter()
            .map(|r| format!("#{} {}", kt_model::slice_origin(r.clip).unwrap_or(r.clip).0, crate::fx_editor::fx_display_name(&r.opens)))
            .collect();
        if !reads.is_empty() {
            let r = ui.weak(crate::tf!(k::perf::READS, reads.len(), reads.join(", ")));
            crate::widgets::field_probe::note("diag.reads", r.rect);
            self.hint(r, tr(k::perf::READS_HINT));
        }
        if let Some(r) = program {
            crate::widgets::field_probe::note("diag.memory", r.rect);
            self.hint(r, tr(k::perf::PROGRAM_HINT));
        }
        if let Some(g) = &self.gpu_info {
            ui.weak(format!("GPU: {g}"));
        }
        // the video device (R.29; video-device-recovery D7): the line names the truth of the
        // moment — the machine's attempt counts while it runs, the source when it gave up
        match self.player.video_backend() {
            kt_engine::VideoBackendStatus::Gpu(info) => {
                ui.weak(crate::tf!(k::perf::VIDEO_FX_GPU, info.name));
            }
            // the line names WHY (morpher-event-grid-cost): a lost GPU is not "no GPU"
            kt_engine::VideoBackendStatus::Poisoned { reason, .. } => {
                match self.video_recovery.attempt_words() {
                    Some(n) => {
                        ui.weak(crate::tf!(
                            k::perf::VIDEO_FX_RESTARTING,
                            n,
                            self::video_recovery::ATTEMPTS
                        ));
                    }
                    None => {
                        let src = self::video_recovery::one_line(&reason);
                        match self::video_recovery::source_of(&reason) {
                            self::video_recovery::Source::Refused => {
                                ui.weak(crate::tf!(k::perf::VIDEO_FX_REFUSED, src));
                            }
                            _ => {
                                ui.weak(crate::tf!(k::perf::VIDEO_FX_LOST, src));
                            }
                        }
                    }
                }
            }
            kt_engine::VideoBackendStatus::Missing => {
                ui.weak(tr(k::perf::VIDEO_FX_NONE));
            }
        }
        self.draw_cache_figures(ui);
        // what composing the preview costs (morpher-event-grid-cost, D1): the last frame and
        // the average of the last second — the number behind "the fps drops here"
        ui.weak(crate::tf!(
            k::perf::COMPOSE,
            format!("{:.1}", self.perf.compose_ms_last),
            format!("{:.1}", self.perf.compose_ms_avg)
        ));
        // what one UI frame costs the UI thread, by stage (ui-frame-cost): the number behind "the
        // mouse over a still picture takes a quarter of the processor"
        if let Some(ms) = self.perf.frame_ms {
            let f = |v: f32| format!("{v:.1}");
            let r = ui.weak(crate::tf!(k::perf::UI_FRAME, f(ms[0])));
            crate::widgets::field_probe::note("diag.ui_frame", r.rect);
            ui.weak(crate::tf!(k::perf::UI_STAGES, f(ms[1]), f(ms[2]), f(ms[3]), f(ms[4]), f(ms[5]), f(ms[6])));
        }
        // "Economy UI" is not repeated here: the one switch lives in View (D4 — the owner's
        // item 13 forbids the same checkbox in two places)
        // “Black box” of playback (R.28, item 10): the ring of transport events
        // and counters lives always, the button dumps it to a file — floating bugs are
        // caught by it without making the user catch the moment. A sticking is visible
        // right here.
        {
            let recs = self.player.flight.records();
            let stalls = recs.iter().filter(|r| r.kind == kt_engine::flight::Ev::Stall).count();
            let btn = ui.button(tr(k::perf::FLIGHT_SAVE));
            let btn = self.hint(btn, tr(k::hint::FLIGHT));
            if btn.clicked() {
                self.save_flight_log();
            }
            if stalls > 0 {
                ui.colored_label(
                    egui::Color32::from_rgb(255, 105, 97),
                    crate::tf!(k::perf::FLIGHT_STALLS, stalls),
                );
            }
        }
        // cumulative counters of the FFmpeg layer (port of the avcpp open/read/vdec/adec line v1)
        let (opens, reads) = kt_media::ffmpeg::io_stats();
        ui.weak(format!(
            "FFmpeg: open {opens} | read {reads} | vdec {} | adec {}",
            self.player.decode_stats.video_decodes.load(ord),
            self.player.decode_stats.audio_decodes.load(ord)
        ));
    }

    fn draw_statusbar(&mut self, ui: &mut egui::Ui) {
        // item 5 of round 7: the window is DRAGGABLE by the status bar (widgets on top will catch
        // their own clicks; empty zones — drag)
        let strip = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(ui.available_width(), 22.0),
        );
        // the status line rectangle is needed at the END of the frame: the hint is drawn
        // there (item 1 of round 9 — otherwise the status bar sees the hover_hint of the previous
        // frame, or rather nothing at all: it is drawn BEFORE all buttons)
        self.statusbar_rect = strip;
        // the hint widgets measure their "<name>: <hint>" line against the strip's room
        // (widgets::status_strip, dot-memo-popups D2)
        crate::widgets::status_strip::set(strip.width());
        let bg = ui.interact(strip, ui.id().with("status-drag"), egui::Sense::click_and_drag());
        if bg.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            Self::release_pointer_after_wm_grab(ui.ctx());
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let ord = std::sync::atomic::Ordering::Relaxed;
            ui.add_space(6.0); // item 6 of round 7: the bell does not stick to the edge
            // notification bell (item 18): badge = unread count
            let bell = if self.notices_unread > 0 {
                format!("{} {}", crate::icons::BELL, self.notices_unread)
            } else {
                crate::icons::BELL.to_string()
            };
            let has_warn = self
                .notices
                .iter()
                .rev()
                .take(self.notices_unread)
                .any(|n| n.severity == Severity::Warn);
            let bell_btn = egui::Button::new(egui::RichText::new(bell).color(if has_warn {
                egui::Color32::from_rgb(255, 170, 80)
            } else if self.notices_unread > 0 {
                egui::Color32::from_rgb(160, 200, 255)
            } else {
                egui::Color32::from_gray(140)
            }))
            .frame(false);
            let bell_resp = ui.add(bell_btn);
            crate::widgets::field_probe::note("bell", bell_resp.rect);
            self.no_resize_rects.push(bell_resp.rect.expand(2.0));
            if self.hint(bell_resp, tr(k::win::NOTICES_TITLE)).clicked() {
                self.notices_open = !self.notices_open;
                if self.notices_open {
                    self.notices_unread = 0;
                }
            }
            ui.separator();
            // items 21, 24, 25 of round 7: “zoom:” erased (a value with a unit explains itself),
            // “layers” removed, “(loop)” is not written — the button lights up
            ui.weak(format!("{:.0} px/s", 90_000.0 / self.ticks_per_px));
            if let Some(r) = self.model.project().region {
                ui.separator();
                ui.weak(crate::tf!(
                    k::perf::REGION_S,
                    format!("{:.2}", r.start.as_secs_f64()),
                    format!("{:.2}", r.end.as_secs_f64()),
                ));
            }
            // item 22 of round 7: cache/underruns after the region
            ui.separator();
            // what they count, said (frames-cache-growth, found-defects 397): the decoded frames
            // held against the bound the ledger grants them now, then all the program holds — the
            // "39/535" before was audio/video and read as used/limit
            let frames = ui.weak(crate::tf!(
                k::perf::CACHE_SHORT,
                format!("{}", self.player.cache.video_bytes() >> 20),
                format!("{}", self.player.cache.max_video_bytes() >> 20),
            ));
            crate::widgets::field_probe::note("status.frames", frames.rect);
            self.hint(frames, tr(k::perf::CACHE_HINT));
            // always there ("?" while unknown), so the bar's items never shift when the probe answers
            ui.separator();
            let rss = self.perf.resident().map_or("?".to_string(), |r| format!("{}", r >> 20));
            let mem = ui.weak(crate::tf!(k::perf::MEM_SHORT, rss));
            crate::widgets::field_probe::note("status.memory", mem.rect);
            self.hint(mem, tr(k::perf::CACHE_HINT));
            ui.separator();
            // callback starvation — these are FRAMES that were not there at the output;
            // in milliseconds one can see how much silence accumulated (R.43 item 290)
            let cu = self.player.shared.callback_underruns.load(ord);
            ui.weak(crate::tf!(
                k::perf::UNDERRUNS_SHORT,
                self.player.underruns.load(ord),
                cu,
                cu / (kt_time::AUDIO_SAMPLE_RATE as u64 / 1000).max(1)
            ));
            ui.separator();
            // item 1 of round 7.1: V-fps (the new frames shown) — here, not in the toolbar
            ui.weak(format!("{:.0} vfps", self.perf.vfps));
        });
    }

    /// Take the focus off the input field if the press fell OUTSIDE its
    /// rectangle (R.63 item 4). The rectangle is taken from egui itself
    /// (`read_response`) — we do not keep our own registry of fields: it would diverge
    /// from the real layout at the first new window.
    fn surrender_focus_on_outside_click(&mut self, ctx: &egui::Context) {
        let Some(id) = ctx.memory(|m| m.focused()) else { return };
        let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else { return };
        if !ctx.input(|i| i.pointer.primary_pressed() || i.pointer.secondary_pressed()) {
            return;
        }
        // no rectangle (the widget disappeared) — the focus has all the less reason
        // to hold on
        let inside = ctx.read_response(id).is_some_and(|r| r.rect.contains(pos));
        if !inside {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
    }

    /// The key table's commands that act on the effect graph under the pointer (fx-graph v1c):
    /// Delete removes its selected node, the mute key switches it, zoom to fit is Frame all, zoom
    /// in/out the detailed nodes or the chips. The graph said where it stood in the frame before
    /// (`node_editor::hover_slot`); a key pressed over it is taken from the timeline and left for
    /// the graph's next draw — the same scoping as the mask keys on the preview.
    fn graph_keys(&mut self, ctx: &egui::Context, k: &mut crate::controls::Pressed) {
        use crate::controls::Cmd;
        use crate::node_editor::GraphKey;
        let Some((vid, rect, frame)) = ctx.data(|d| d.get_temp::<(egui::Id, egui::Rect, u64)>(crate::node_editor::hover_slot())) else {
            return;
        };
        let fresh = frame + 1 >= ctx.cumulative_frame_nr();
        let over = ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| rect.contains(p));
        if !fresh || !over {
            return;
        }
        add_plus_minus(ctx, k);
        for (cmd, key) in [
            (Cmd::Delete, GraphKey::Remove),
            (Cmd::TrackMute, GraphKey::Mute),
            (Cmd::ZoomFit, GraphKey::Fit),
            (Cmd::ZoomIn, GraphKey::ZoomIn),
            (Cmd::ZoomOut, GraphKey::ZoomOut),
        ] {
            if k.iter().any(|c| c == cmd) {
                k.remove(cmd);
                ctx.data_mut(|d| d.insert_temp(crate::node_editor::key_slot(), (vid, key)));
                ctx.request_repaint();
            }
        }
    }

    /// The zoom keys over the preview act on it (canvas-view D1.6): `ZoomIn`/`ZoomOut` to the next or previous step about
    /// the pointer, eased; `ZoomFit` is its Frame all. The '+'/'−' keys, the numpad's included, zoom over a canvas too.
    fn preview_keys(&mut self, ctx: &egui::Context, k: &mut crate::controls::Pressed) {
        use crate::controls::Cmd;
        // over the preview itself: a window standing over it takes the keys (hover-rest-2's walk, as the title's hint)
        let Some(p) = ctx
            .input(|i| i.pointer.latest_pos())
            .filter(|p| self.preview_rect.contains(*p) && ctx.layer_id_at(*p).is_none_or(|l| l.order < egui::Order::Middle))
        else {
            return;
        };
        add_plus_minus(ctx, k);
        for (cmd, act) in [(Cmd::ZoomIn, 1), (Cmd::ZoomOut, -1), (Cmd::ZoomFit, 0)] {
            if k.iter().any(|c| c == cmd) {
                k.remove(cmd);
                if act == 0 {
                    self.viewer2d.fit();
                } else {
                    self.viewer2d.step_at(act, p);
                }
                ctx.request_repaint();
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        // GATE — TEXT INPUT, not “something is focused” (R.63 item 4).
        //
        // `egui_wants_keyboard_input()` is true when ANY widget has focus, and in egui
        // buttons, checkboxes and sliders are all focusable. One click on a button
        // in the effects window — and all hotkeys are dead until the window is closed:
        // “however I poke at the rest of the interface, space does not pause… probably it
        // is the same with all other fields and buttons” (the owner, R.63 item 4).
        // Only TEXT ENTRY takes the keyboard from us.
        // Our own masks (the timecode in the toolbar, the speed on the strip) are drawn NOT
        // by a `TextEdit`, but by a field in place of the value (rule 8), and egui knows
        // nothing about them — we name them one by one. A new text field must appear
        // in this list;
        // the guards are t98 and t627.
        self.key_clock.gated = ctx.text_edit_focused()
            || self.tc_edit.is_some()
            || self.speed_entry.is_some()
            // the key list is listening: the press is the key being assigned (control-layouts)
            || self.start.controls_ui.capture.is_some();
        if self.key_clock.gated {
            return;
        }
        // THE MULTICAM DIGITS (multicam-convenience 3.3): bare d cuts-and-switches,
        // Shift+d switches the piece under the playhead; INSIDE the gate the switch
        // wins over a style's Shift+digit binding (the AE style's Shift+8 Marker,
        // controls.rs:771), outside the gate every style binding stands. The
        // physical digit, the numpad included (kkt-26.12.05 line 26's rule).
        {
            let mut mc_dig: Option<(u32, bool)> = None;
            ctx.input(|i| {
                for e in &i.events {
                    if let egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } = e
                    {
                        let k = crate::controls::numpad_digit(*key, *physical_key);
                        let d = match k {
                            egui::Key::Num1 => Some(1),
                            egui::Key::Num2 => Some(2),
                            egui::Key::Num3 => Some(3),
                            egui::Key::Num4 => Some(4),
                            egui::Key::Num5 => Some(5),
                            egui::Key::Num6 => Some(6),
                            egui::Key::Num7 => Some(7),
                            egui::Key::Num8 => Some(8),
                            egui::Key::Num9 => Some(9),
                            _ => None,
                        };
                        if let Some(d) = d {
                            mc_dig = Some((d, modifiers.shift));
                        }
                    }
                }
            });
            if let Some((d, shift)) = mc_dig {
                let at = kt_time::Tick(self.player.video_playhead().0);
                if self.multicam_pic_at(at).is_some() {
                    self.mc_digit(d, shift);
                    return;
                }
            }
        }
        // We read SPACE from EVENTS, not key_pressed: the latter turns on
        // keyboard auto-repeat, and a held space sent a series of play/pause
        // (item 3 of round 16). We only remember the press — the decision is made on
        // RELEASE: a short press = play/pause, a long one = acceleration.
        // The key is the style's (control-layouts): the machine itself stays one in every style.
        //
        // IN THE ORDER PRESSED (test-hygiene, found-defects 99/166): a slow frame reads two quick
        // presses at once, down-up-down-up, and they were one press, so the double press that
        // stops was a plain pause. Each press and release is handled where it stands.
        let play_key = self.start.controls.play_key();
        let mut space = [None::<SpaceEdge>; 8];
        let mut n = 0;
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Key { key, pressed, repeat, modifiers, .. } = e
                    && Some(*key) == play_key
                    && !*repeat
                    && n < space.len()
                {
                    space[n] = Some(if *pressed {
                        SpaceEdge::Down { ctrl: modifiers.ctrl || modifiers.command, shift: modifiers.shift }
                    } else {
                        SpaceEdge::Up
                    });
                    n += 1;
                }
            }
        });
        for edge in space.into_iter().flatten() {
            match edge {
                SpaceEdge::Down { ctrl, shift } if self.space_press.is_none() => {
                    self.space_press = Some(SpacePress {
                        at: self.key_clock.frame_at,
                        from_pause: !self.player.transport.is_playing(),
                        reverse: ctrl,
                        held: false,
                        steady: shift,
                    });
                }
                SpaceEdge::Down { .. } => {}
                SpaceEdge::Up => self.on_space_released(),
            }
        }
        // MASK EDITING takes Enter, Backspace and Delete on the preview first (shape-masks)
        let (mask_del, mask_enter) = self.mask_keys(ctx);
        // WHICH key means what is the table of `controls.rs` (control-layouts): each binding of
        // the old literals stands there, with the reasons that set it. Esc and Enter are not in
        // it: they answer in every window and field. Ctrl+C/Ctrl+V do NOT arrive as key_pressed
        // (regression of item 21): `Controls::pressed` reads their events.
        use crate::controls::Cmd;
        let mut k = ctx.input(|i| self.start.controls.pressed(i));
        // Esc and Enter as many times as pressed: two Esc close two windows
        let (esc_n, enter_n) = ctx.input(|i| {
            let enter = if i.modifiers.any() { 0 } else { i.num_presses(egui::Key::Enter) };
            (i.num_presses(egui::Key::Escape), enter)
        });
        if mask_del {
            k.remove(Cmd::Delete);
        }
        // THE EFFECT GRAPH under the pointer takes the table's Delete, mute and zoom keys first
        self.graph_keys(ctx, &mut k);
        self.preview_keys(ctx, &mut k);
        // EVERY PRESS, IN ORDER (test-hygiene, found-defects 99/166): a slow frame reads several
        // keys at once, and a set of the frame's commands made → → → ← no step at all. A command
        // that opens a window or writes the file runs once a frame; one that opens a text field
        // ends the frame's keys, as the presses after it would have been typed into the field.
        let mut once = [false; crate::controls::CMD_COUNT];
        for cmd in k.iter() {
            let window_like = matches!(
                cmd,
                Cmd::GotoTimecode | Cmd::Find | Cmd::Save | Cmd::SaveAs | Cmd::NewProject | Cmd::OpenProject | Cmd::Render
            );
            if window_like && std::mem::replace(&mut once[cmd as usize], true) {
                continue;
            }
            match cmd {
                // item 9 of round 11: it also works during playback (seek on the fly
                // the player can do; the “only on pause” gate was over-caution)
                Cmd::GotoTimecode => {
                    self.tc_edit = Some(String::new());
                    self.tc_edit_focus = true;
                    break;
                }
                Cmd::Find => {
                    self.search_open = true;
                    self.search_focus = true;
                    break;
                }
                Cmd::FramePrev => self.frame_step(false),
                Cmd::FrameNext => self.frame_step(true),
                Cmd::FrameRegionPrev => self.frame_step_region(false),
                Cmd::FrameRegionNext => self.frame_step_region(true),
                // item 16 of round 8: to the stop points; item 2 of round 16: the jump that DRAGS the
                // region edge. Three commands of one function: `nav_jump` is one body for the buttons too.
                Cmd::NavPrev => self.nav_jump(false, false, false),
                Cmd::NavNext => self.nav_jump(true, false, false),
                Cmd::ProjectStart => self.nav_jump(false, true, false),
                Cmd::ProjectEnd => self.nav_jump(true, true, false),
                Cmd::RegionPrev => self.nav_jump(false, false, true),
                Cmd::RegionNext => self.nav_jump(true, false, true),
                Cmd::ShuttleBack => self.shuttle_key(-1),
                Cmd::ShuttleStop => self.shuttle_key(0),
                Cmd::ShuttleForward => self.shuttle_key(1),
                Cmd::Split => self.cut_action(),
                Cmd::Delete => self.delete_action(),
                Cmd::Undo => self.undo(),
                Cmd::Redo => self.redo(),
                Cmd::Save => self.save(),
                Cmd::Marker => self.marker_toggle_at_cursor(),
                Cmd::TrackMute => {
                    if let Some(id) = self.key_target_track() {
                        self.toggle_track_badge(id, crate::timeline::TrackBadge::Mute);
                    }
                }
                Cmd::TrackSolo => {
                    if let Some(id) = self.key_target_track() {
                        self.toggle_track_badge(id, crate::timeline::TrackBadge::Solo);
                    }
                }
                Cmd::RegionIn => self.set_region_edge_from_cursor(true),
                Cmd::RegionOut => self.set_region_edge_from_cursor(false),
                Cmd::Loop => self.toggle_loop(),
                Cmd::MarkMoment => self.mark_moment(""),
                Cmd::Copy => {
                    self.copy_selection();
                }
                Cmd::Cut => self.cut_selection(),
                Cmd::Paste => self.paste_at_cursor(),
                Cmd::RegionClear => self.clear_region(),
                Cmd::PunchOut => self.punch_out_action(),
                Cmd::RippleTracks | Cmd::RippleTracksRefs | Cmd::RippleAll => {
                    self.ripple_after_edit(crate::ripple_ui::post_edit_mode(cmd))
                }
                Cmd::AutoRipple => self.cycle_ripple_mode(),
                Cmd::CloseGaps => self.close_gaps_action(),
                Cmd::ExtendToPlayhead => self.edges_to_playhead(crate::mass_edges::EdgeWhich::Nearest),
                Cmd::PlaceAt => self.place_selected_card(crate::place_ui::PlaceHow::At),
                Cmd::PlaceEnding => self.place_selected_card(crate::place_ui::PlaceHow::Ending),
                Cmd::PlaceInsert => self.place_selected_card(crate::place_ui::PlaceHow::Insert),
                Cmd::PlaceOverwrite => self.place_selected_card(crate::place_ui::PlaceHow::Overwrite),
                Cmd::PlaceOnTop => self.place_selected_card(crate::place_ui::PlaceHow::OnTop),
                Cmd::SaveFrame => self.save_frame(self.last_frame_size()),
                Cmd::HoldFrame => self.hold_frame_action(),
                Cmd::CopyFrame => self.copy_frame(),
                // the marking commands (auto-ducking-by-role D9.2): the built-in roles in the
                // table's order; unbound until the person binds them
                Cmd::Role1 => self.mark_selection(kt_model::ROLE_DIALOGUE),
                Cmd::Role2 => self.mark_selection(kt_model::ROLE_MUSIC),
                Cmd::Role3 => self.mark_selection(kt_model::ROLE_EFFECTS),
                Cmd::Role4 => self.mark_selection(kt_model::ROLE_AMBIENCE),
                Cmd::Role5 => self.mark_selection(kt_model::ROLE_TITLE),
                Cmd::ZoomIn => self.zoom_at_playhead(0.8),
                Cmd::ZoomOut => self.zoom_at_playhead(1.25),
                Cmd::ZoomFit => self.zoom_fit(),
                // egui scales on its own keys at the frame's end while they are free; here only
                // when the style moved them (controls-vegas-tile D4)
                Cmd::ScaleUp if !self.start.controls.ui_zoom_keys_free() => egui::gui_zoom::zoom_in(ctx),
                Cmd::ScaleDown if !self.start.controls.ui_zoom_keys_free() => egui::gui_zoom::zoom_out(ctx),
                Cmd::ScaleReset if !self.start.controls.ui_zoom_keys_free() => ctx.set_zoom_factor(1.0),
                Cmd::ScaleUp | Cmd::ScaleDown | Cmd::ScaleReset => {}
                Cmd::PreviewFit => self.viewer2d.fit(),
                Cmd::SelectTool => self.sel_tool = !self.sel_tool,
                Cmd::SaveAs => self.save_as(),
                Cmd::NewProject => self.new_project(),
                Cmd::OpenProject => self.open_project_dialog(),
                Cmd::Render => self.start_render(),
                // the play key is read as press and release above; the rest are not keys of the
                // timeline (UI zoom is egui's)
                _ => {}
            }
        }
        for _ in 0..esc_n {
            if !self.mask_escape(ctx) {
                self.escape_action();
            }
        }
        // Enter — a CASCADE on the selected nested item (R.56, item 451): the first
        // unfolds in place (the default mode, the keyboard twin
        // of a double click), the second on an already unfolded one — FULL ENTRY.
        // The quick gesture leads DEEPER, not a toggle: back — Esc,
        // which already cascades in the reverse direction anyway.
        for _ in 0..if mask_enter { 0 } else { enter_n } {
            if let Some(id) = self.selected.iter().copied().find(|id| self.is_nest(*id)) {
                match self.enter_pressed_on_nest(id) {
                    EnterOnNest::Expand => self.expand_in_place(id),
                    EnterOnNest::Enter => self.enter_nest(id),
                    EnterOnNest::NotANest => {}
                }
            }
        }
    }

    fn handle_drops(&mut self, ctx: &egui::Context) {
        // during DnD-hover winit/X11 does not send mouse movement (the coordinates
        // of XdndPosition are discarded in winit) — we read the pointer directly;
        // on Wayland it returns None → an honest fallback to the playhead
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if hovering && let Some(p) = dnd_pointer_pos(ctx) {
            self.dnd_hover = Some(p);
        }
        if hovering || !dropped.is_empty() {
            self.dnd_mods = dnd_modifiers(ctx);
        }
        if hovering {
            ctx.request_repaint(); // mouse movement during DnD is not sent — polling
        }
        // The position lives WHILE the hover goes on, and is taken ONLY on drop
        // (dnd_keep_hover, test 47): the earlier take() on every frame erased the
        // position in the very frame where it was set — by the drop it was always None
        // (the drop fell to the playhead) and the silhouette was not drawn at all.
        if !dnd_keep_hover(hovering, !dropped.is_empty()) {
            self.dnd_hover = None;
        }
        // the drop position is needed both by the morpher’s source field and by the timeline:
        // we take it BEFORE the target computation on the track takes it
        let drop_pos = if dropped.is_empty() { None } else { self.dnd_hover };
        let target = if dropped.is_empty() {
            None
        } else {
            self.dnd_hover.take().and_then(|pos| {
                let g = self.tl_geom.clone()?;
                if !g.in_lanes(pos) {
                    return None;
                }
                let lane = g.lane_at_y(pos.y)?;
                // Alt: the clip starts at the playhead, Alt+Shift: it ends there; the track follows the mouse (I1)
                let at = match crate::timeline::BinLanding::of(self.dnd_mods.0, self.dnd_mods.1) {
                    crate::timeline::BinLanding::Moment => self.snap(g.x_to_tick(pos.x).max(0), None),
                    _ => self.player.transport.playhead().0,
                };
                Some((Tick(at), lane))
            })
        };
        for path in dropped {
            self.route_dropped(path, target, drop_pos);
        }
    }

    /// Where a DROPPED file leads (R.70): a project file — the question “open or
    /// insert”, an exchange file and legacy — a hint about the import door (each
    /// with its own text), the rest — material for the edit. Separate from reading
    /// the input, so that the three outcomes are checked without a real drop (t821).
    pub(crate) fn route_dropped(
        &mut self,
        path: PathBuf,
        target: Option<(Tick, (ClipKind, u32))>,
        drop_pos: Option<egui::Pos2>,
    ) {
        {
            let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
            if ext.as_deref() == Some("ktproj") {
                // R.24 item 12: .ktproj does not open as a project — the import door
                self.note(crate::tf!(k::msg::KTPROJ_IMPORT_ONLY, tr(k::menu::file::IMPORT_OLDER)));
            } else if ext.as_deref() == Some(kt_model::project_file::FORMER_EXTENSION) {
                // project-extension-ktren D1: a project of the former extension goes through the import door
                self.note(crate::tf!(k::msg::KT_IMPORT_ONLY, tr(k::menu::file::IMPORT_OLDER)));
            } else if ext.as_deref() == Some("otio") {
                // R.70: an exchange file is not a project; its door is import, and
                // the notification names it by the menu item name (rule 19)
                self.note(crate::tf!(
                    k::msg::OTIO_IMPORT_ONLY,
                    path.display().to_string(),
                    tr(k::menu::file::IMPORT_OLDER)
                ));
            } else if ext.as_deref() == Some(kt_model::project_file::EXTENSION) {
                // A PROJECT WAS DROPPED — WE ASK (R.55, C6). Before this round
                // here stood `*self = app`: no choice of “open or
                // insert”, no question about unsaved work, no lock
                // on the file. The work disappeared silently — bypassing everything
                // built in R.49.
                self.pending_drop = Some((path.clone(), target));
                self.ask = Some(Ask::DropProject);
            } else if let Some(id) = self.morph_editors.iter().find_map(|e| {
                let r = e.src_rect?;
                let pos = drop_pos?;
                (e.open && r.contains(pos)).then_some(e.id)
            }) {
                // the file was dropped ON THE SOURCE FIELD of an open morpher (R.33
                // item 2): it becomes the new source, not a new
                // clip on the timeline
                self.set_morph_source_file(id, &path.to_string_lossy());
            } else if let Some((at, lane)) = target {
                let ends = crate::timeline::BinLanding::of(self.dnd_mods.0, self.dnd_mods.1) == crate::timeline::BinLanding::End;
                self.add_media_clip_anchored(&path.to_string_lossy(), at, Some(lane), ends);
            } else {
                self.add_media_clip(&path.to_string_lossy());
            }
        }
    }
}
/// A background analysis's bar: its percentage, and what holds it when it stands (UI checklist item 35).
pub(crate) fn analysis_bar(ui: &mut egui::Ui, progress: f32, held: Option<crate::i18n::Key>) -> egui::Response {
    let pct = format!("{}%", (progress * 100.0).round() as u32);
    let r = ui.add(egui::ProgressBar::new(progress).text(pct));
    // what holds it, wrapped under the bar: written on the bar it was cut mid-word in a narrow window (checklist 7,
    // spec-features' advisory on 1c2a2559)
    if let Some(why) = held {
        ui.label(tr(why));
    }
    r
}

/// The action of the Space transport machine (item 15 of round 6, test 58).
#[derive(Debug, PartialEq, Eq)]
pub enum TransportAction {
    Pause,
    Resume { seek: Option<i64> },
    SeekStart(i64),
}

/// The “double Space” window = stop (ms).
/// The autosave interval (item 4 of round 11): it was 4 s — a constant write of the whole
/// project on the UI thread at any sneeze, like moving a region.
pub const AUTOSAVE_SECS: u64 = 30;

/// Where the autosave's interval counts from: now in the program; a day ahead under test (found-defects 1040), where
/// the 30 s wall-clock timer fired in a loaded run and wrote the view state into the document between a test's
/// snapshot of the project and its comparison ("the view reached the model", t3563, t3564). A test of the autosave
/// sets `last_autosave` back itself, as it did.
fn autosave_from() -> std::time::Instant {
    let now = std::time::Instant::now();
    if cfg!(test) { now + std::time::Duration::from_secs(86_400) } else { now }
}
pub const STATUS_TTL_MS: u64 = 6000;
pub const DOUBLE_PAUSE_MS: u128 = 400;
/// How long to hold space before it becomes “acceleration”, not
/// play/pause (item 3 of round 16). Noticeably less than the double-press window, so
/// “stop at the region start” with two quick presses does not suffer. 300 ms is the owner's
/// choice ("a threshold ~0.3 s", question 7 of R.71); the former 220 was not his number.
pub const SPACE_HOLD_MS: u128 = 300;
/// The acceleration ceiling by holding (the user’s answer of round 16: “up to 4×”).
pub const SPACE_BOOST_MAX: f32 = 4.0;
/// How many seconds of holding it takes acceleration to reach the ceiling. 5 s by
/// the direct request of item 3 of round 17 (“it must be 5, not 2, otherwise it is very fast”) —
/// do NOT speed it up without a new request.
pub const SPACE_BOOST_SECS: f32 = 5.0;
/// How long “Insert frame hold” stands (S1, R.72): the owner gave no number, 2 s is the design's.
pub const FRAME_HOLD: Tick = Tick(2 * 90_000);
/// The first second of a hold eases into the rise (USABILITY 3, R.72).
pub const SPACE_EASE_SECS: f32 = 1.0;
/// The fall's time constant as a share of the rise's (design of r72): 95 % of the way in 1.25 s.
pub const SPACE_DECAY_SHARE: f32 = 0.25;
/// Below this distance from the base the fall hands the exact base back to the player.
pub const SPACE_DECAY_DONE: f32 = 0.005;

/// One edge of the play key in a frame's input, in order.
#[derive(Clone, Copy)]
enum SpaceEdge {
    Down { ctrl: bool, shift: bool },
    Up,
}

/// The clock key gestures are judged on (test-hygiene, found-defects 99/166). egui hands a frame's
/// events without their moments: a press read in a frame happened during the frame before it, so a
/// gesture's length is known to a busy frame. `frame_at` is the start of this frame, `busy` the
/// smoothed gap before a frame that the one before it asked for at once (playback, a held key, the
/// frame after a gesture): the program's work, with no idle wait for input hidden in it.
#[derive(Clone, Copy)]
pub struct KeyClock {
    pub frame_at: std::time::Instant,
    pub busy: std::time::Duration,
    /// The frame that ends asked for the next one at once.
    pub animating: bool,
    /// The last frame's hotkeys were gated by a text field (the live dump's `keys_gated`): a
    /// Ctrl+S that writes nothing names it (found-defects 47).
    pub gated: bool,
    /// Widen egui's click windows (`widen_clicks`). Off in the harness: its frames step egui's
    /// clock by a fixed `step_dt` while `busy` is the wall clock, so the two would not agree.
    pub widen: bool,
    /// egui's double-click window as last set (the live dump's `double_click_s`): a scenario's next
    /// double click waits out twice it after the click before, or it is egui's triple.
    pub double_s: f64,
}

impl Default for KeyClock {
    fn default() -> KeyClock {
        KeyClock {
            frame_at: std::time::Instant::now(),
            busy: std::time::Duration::ZERO,
            animating: false,
            gated: false,
            widen: !cfg!(test),
            double_s: DOUBLE_CLICK_S,
        }
    }
}

impl KeyClock {
    /// The ceiling of the widening: a frame longer than this is a stall, not a frame time.
    const BUSY_MAX: std::time::Duration = std::time::Duration::from_millis(1000);

    /// A frame begins.
    pub fn begin_frame(&mut self) {
        let now = std::time::Instant::now();
        if self.animating {
            let gap = now.duration_since(self.frame_at).min(Self::BUSY_MAX);
            self.busy = (self.busy + gap) / 2;
        }
        self.frame_at = now;
    }

    /// egui judges a click and a double click by the frames that read them, too: two clicks a busy
    /// frame apart were two single clicks, and a press and release two frames apart no click
    /// (found-defects 166, `formula` and `lessons` under the full live run). Its windows widen
    /// by the busy frame, as the double Space does; on a card that is ~16 ms.
    pub fn widen_clicks(&mut self, ctx: &egui::Context) {
        self.widen_by(ctx, self.busy);
    }

    /// Before egui reads a frame's input (`raw_input_hook`): the gap since the last frame began
    /// widens the windows too when that frame asked for this one at once. egui judges the click
    /// read NOW with the windows set a frame ago, so a frame slower than the ones before it (the
    /// frame that read a double click's first click, 155 ms under load, then its present) split
    /// the two clicks past a window that did not know it yet (found-defects 817).
    pub fn widen_before_input(&mut self, ctx: &egui::Context) {
        let gap = if self.animating {
            std::time::Instant::now().duration_since(self.frame_at).min(Self::BUSY_MAX)
        } else {
            std::time::Duration::ZERO
        };
        self.widen_by(ctx, self.busy.max(gap));
    }

    fn widen_by(&mut self, ctx: &egui::Context, busy: std::time::Duration) {
        if !self.widen {
            return;
        }
        let busy = busy.as_secs_f64();
        let (double, click) = (DOUBLE_CLICK_S + busy, CLICK_HOLD_S + busy);
        self.double_s = double;
        if ctx.options(|o| (o.input_options.max_double_click_delay - double).abs() > 0.002) {
            ctx.options_mut(|o| {
                o.input_options.max_double_click_delay = double;
                o.input_options.max_click_duration = click;
            });
        }
    }
}

/// egui's own windows of a double click and of a click (`InputOptions::default`).
pub const DOUBLE_CLICK_S: f64 = 0.3;
pub const CLICK_HOLD_S: f64 = 0.8;

/// A Space press in progress (R.72). Read at the press and held for the whole gesture, so
/// letting Ctrl go early does not turn the picture around.
#[derive(Clone, Copy, Debug)]
pub struct SpacePress {
    /// The start of the frame that read the press.
    pub at: std::time::Instant,
    /// Started while paused: the release pauses again.
    pub from_pause: bool,
    /// Ctrl was down at the press: the hold plays backward.
    pub reverse: bool,
    /// Past the threshold: no more a tap.
    pub held: bool,
    /// Shift was down at the press (space-hold-steady D1, kkt-26.12.07 J5): the hold plays at the set speed,
    /// with no speed-up.
    pub steady: bool,
}

/// State of the perf panel: rolling graphs, counter deltas, the problem log.
/// (cache epoch, model version, preview quality, the view's ticks, the kept-moments stamp, the
/// engine build the decode qualities come from — it lands after the edit, edit-without-rebuild)
type CoverageStamp = (u64, u64, (u32, u32), (i64, i64), u64, u64);

/// The coverage-poll cache of the timeline (item 1).
#[derive(Default)]
pub struct CoverageCache {
    stamp: Option<CoverageStamp>,
    /// Arc: a snapshot per frame — a clone of the pointer, not of the maps (item 1 of v1.4).
    pub per_clip: Arc<HashMap<ClipId, Vec<std::ops::Range<i64>>>>,
    /// A row per read an event makes beyond its own (fx-graph-dag D2: a time kind in an arm), in
    /// TIMELINE ticks: what is warm of the material that read walks over the event.
    pub per_read: Arc<HashMap<ClipId, Vec<Vec<std::ops::Range<i64>>>>>,
    /// What plays without work (cached-range-plays), in timeline ticks: the moments whose final
    /// composite the executor keeps (`video`) and the frames whose final mix the audio render
    /// thread keeps (`audio`). The strips draw it bright over the decoded ranges.
    pub final_runs: Arc<FinalRuns>,
    /// Moments presented before an edit are still being checked against the new plan.
    pub final_pending: bool,
    /// Throttling during playback (item 1 of round 5): the cache epoch changes on EVERY
    /// insert → recalculation ran 60 times/s with the cache mutex (contention with
    /// the decoders and the audio render). The strips are refreshed no more often than 4 Hz.
    last_refresh: Option<std::time::Instant>,
}

/// What plays without work, in timeline ticks (cached-range-plays).
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct FinalRuns {
    pub video: Vec<std::ops::Range<i64>>,
    pub audio: Vec<std::ops::Range<i64>>,
    /// The part of `video` the disk tier holds: it survives a restart (cache-graphs D3, the darker band).
    pub disk: Vec<std::ops::Range<i64>>,
}

/// Clip-name cache (item 1: the HashMaps and the O(n²) suppress were rebuilt every frame).
/// Time stretches of clips, computed once per model version.
#[derive(Default)]
pub struct WarpCache {
    /// The key — (model version, number of clips): the model can be swapped
    /// WHOLESALE without bumping `model_rev` (opening a project, harness tests),
    /// and then the second number saves — the same safeguard as for `names_cache`.
    rev: Option<(u64, usize)>,
    /// Only clips WITH a warp: for the rest the mapping is linear, and there is
    /// nothing to store about them.
    maps: Arc<HashMap<ClipId, kt_engine::ClipWarp>>,
}

/// What the timeline needs per event and cannot change between two frames of one state
/// (ui-frame-cost). Each frame walked all the events: for the hatching of a tail past the material,
/// building every event's speed map from its curves on the way (on the owner's 1974 events a sixth
/// of every frame, whatever the view showed), for the coverage strip, for the hit test under the
/// pointer, and to cull the events themselves. Looking an event up by id walked the list for each
/// transition. A frame asks this index what lies in its view instead.
#[derive(Default)]
pub struct TlFacts {
    /// (model version, number of events, the media lengths): a length is learned when a source
    /// opens, outside history, and the model can be swapped wholesale without a revision
    stamp: Option<(u64, usize, u64)>,
    pub events: Arc<EventIndex>,
}

/// The free bin's kept card places with a revision every change moves (bin-card-names B1): where the cards are DRAWN
/// is laid out once per revision and column, not per frame.
#[derive(Default, Clone, Debug)]
pub struct BinLayout {
    map: std::collections::HashMap<MediaId, egui::Pos2>,
    rev: u64,
}

impl BinLayout {
    pub fn insert(&mut self, id: MediaId, at: egui::Pos2) -> Option<egui::Pos2> {
        self.rev = next_layout_rev();
        self.map.insert(id, at)
    }

    pub fn remove(&mut self, id: &MediaId) -> Option<egui::Pos2> {
        self.rev = next_layout_rev();
        self.map.remove(id)
    }

    pub fn get(&self, id: &MediaId) -> Option<&egui::Pos2> {
        self.map.get(id)
    }

    pub fn contains_key(&self, id: &MediaId) -> bool {
        self.map.contains_key(id)
    }

    pub fn values(&self) -> impl Iterator<Item = &egui::Pos2> {
        self.map.values()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&MediaId, &egui::Pos2)> {
        self.map.iter()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }
}

impl std::ops::Index<&MediaId> for BinLayout {
    type Output = egui::Pos2;
    fn index(&self, id: &MediaId) -> &egui::Pos2 {
        &self.map[id]
    }
}

impl FromIterator<(MediaId, egui::Pos2)> for BinLayout {
    fn from_iter<I: IntoIterator<Item = (MediaId, egui::Pos2)>>(it: I) -> Self {
        BinLayout { map: it.into_iter().collect(), rev: next_layout_rev() }
    }
}

/// A layout revision no other layout of this process holds: a layout read from a file or built anew never shares one
/// with the layout it replaces, so the drawn places laid out for that one are not read for it (spec-features' edge on
/// bin-card-names: a collected layout began at 0 again).
fn next_layout_rev() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The media bin's cards of one state (`KtApp::bin_list`).
#[derive(Default)]
pub struct BinList {
    pub(crate) stamp: Option<(u64, usize, usize, crate::i18n::Lang)>,
    pub media: Arc<Vec<(MediaId, String)>>,
    pub reels: Arc<std::collections::HashSet<MediaId>>,
    /// (state, number of cards, number of placed cards) the free layout last placed new cards in
    pub(crate) placed: Option<(u64, usize, usize)>,
    /// Where each card of the free layout is DRAWN, and the height they need, for (layout revision, the list's
    /// state, number of cards, column width, card width): a frame that changes none of them reads it (bin-card-names
    /// B1 — it was laid out anew every frame, a quadratic search for a clamped bin)
    pub(crate) drawn: Arc<Vec<(MediaId, egui::Pos2)>>,
    pub(crate) drawn_h: f32,
    pub(crate) drawn_key: Option<(u64, u64, usize, u32, u32)>,
    /// How many times the drawn places were laid out (a test counts them)
    pub(crate) drawn_layouts: u64,
}

/// The events of one state by time (`TlFacts`).
#[derive(Default)]
pub struct EventIndex {
    /// per event (index in `clips`): where its material ends, when its body runs past it
    pub tails: Vec<Option<i64>>,
    /// event id → index in `clips`
    pub by_id: HashMap<ClipId, usize>,
    /// (start, end, index) sorted by start
    by_start: Vec<(i64, i64, usize)>,
    /// the latest end among `by_start[..=i]`: never falls, so it can be halved too
    reach: Vec<i64>,
    /// per event: its place in the composition's draw order (a later one lies on top)
    rank: Vec<u32>,
    /// per media: the material ticks where any event of it starts or ends, in the root and every reel, sorted (the
    /// material cuts an edge drag snaps to, mass-edge-edits D2)
    pub cuts: HashMap<MediaId, Vec<i64>>,
}

impl EventIndex {
    fn of(p: &kt_model::Project, draw_order: &[usize]) -> EventIndex {
        // the durations by media, once: asked per event, a scan of the media list per event
        // (builder-cost-guard); the same answer as `media_duration`
        let mut durations: HashMap<MediaId, Option<Tick>> = HashMap::new();
        for m in &p.media {
            durations.entry(m.id).or_insert_with(|| p.media_duration(m.id));
        }
        let tails = p
            .clips
            .iter()
            .map(|c| {
                let end = kt_model::material_end_on_timeline(c, durations.get(&c.media).copied().flatten())?;
                (end < (c.start + c.duration).0).then_some(end)
            })
            .collect();
        let by_id = p.clips.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        let mut by_start: Vec<(i64, i64, usize)> =
            p.clips.iter().enumerate().map(|(i, c)| (c.start.0, (c.start + c.duration).0, i)).collect();
        by_start.sort_unstable();
        let reach = by_start
            .iter()
            .scan(i64::MIN, |m, s| {
                *m = (*m).max(s.1);
                Some(*m)
            })
            .collect();
        let mut rank = vec![u32::MAX; p.clips.len()];
        for (r, &i) in draw_order.iter().enumerate() {
            if let Some(x) = rank.get_mut(i) {
                *x = r as u32;
            }
        }
        let mut cuts: HashMap<MediaId, Vec<i64>> = HashMap::new();
        for c in p.clips.iter().chain(p.sequences.iter().flat_map(|s| s.clips.iter())) {
            let (a, b) = crate::mass_edges::edge_material(c);
            cuts.entry(c.media).or_default().extend([a, b]);
        }
        for v in cuts.values_mut() {
            v.sort_unstable();
            v.dedup();
        }
        EventIndex { tails, by_id, by_start, reach, rank, cuts }
    }

    /// The events whose body meets the ticks `t0..=t1`, in no order.
    pub fn hits(&self, t0: i64, t1: i64) -> impl Iterator<Item = usize> + '_ {
        let hi = self.by_start.partition_point(|s| s.0 <= t1);
        let lo = self.reach.partition_point(|&e| e < t0).min(hi);
        self.by_start[lo..hi].iter().filter(move |s| s.1 >= t0).map(|s| s.2)
    }

    /// The same, plus `extra`, in the composition's draw order: what lies on top comes last.
    pub fn in_draw_order(&self, t0: i64, t1: i64, extra: impl Iterator<Item = usize>) -> Vec<usize> {
        let mut v: Vec<usize> = self.hits(t0, t1).chain(extra).collect();
        v.sort_unstable_by_key(|&i| (self.rank.get(i).copied().unwrap_or(u32::MAX), i));
        v.dedup();
        v
    }
}

/// The media caption for the user: for a file — the file name, for a generator —
/// the KIND NAME (R.53, item 416). Until this item the clip-generator was captioned
/// with the raw path `gen:solid:c=ff8800`, which moreover changed on every
/// keypress in the parameters window: the caption jerked under one’s hands. There is one place —
/// the bin card calls the same one.
pub fn media_display_name(path: &str) -> String {
    if let Some(kd) = kt_model::parse_gen_path(path) {
        return crate::gen_ui::kind_name(&kd).to_string();
    }
    std::path::Path::new(path)
        .file_name()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

impl KtApp {
    /// What an event's window calls it (`v26.10` W3): a title's first words, a generator's kind, a
    /// reel's name, a file's name — cut to fit a window's title.
    pub(crate) fn event_name(&self, id: ClipId) -> String {
        let p = self.model.project();
        let Some(c) = self.model.clip(id) else { return String::new() };
        let text = match &c.r#gen {
            // a counter draws its time, not the typed text
            Some(kt_model::GeneratorKind::Text { text, source: kt_model::TextSource::Static, .. }) => {
                text.split_whitespace().collect::<Vec<_>>().join(" ")
            }
            _ => String::new(),
        };
        let name = if !text.is_empty() {
            return crate::toolbar::cut_name(&text, 24);
        } else if let Some(k) = &c.r#gen {
            crate::gen_ui::kind_name(k).to_string()
        } else {
            match p.source(c.media) {
                Some(kt_model::Source::Seq(s)) => crate::i18n::reel_display_name(&s.name).into_owned(),
                Some(kt_model::Source::File(m)) => media_display_name(&m.path),
                None => String::new(),
            }
        };
        crate::toolbar::cut_name(&name, 40)
    }
}

#[derive(Default)]
pub struct NamesCache {
    rev: Option<u64>,
    /// The language in which the names were computed (R.53, item 416). The caption
    /// of a generator clip is the KIND NAME, that is, a catalogue string; a change of language
    /// does not touch the model, and without this stamp the timeline would stay in the old
    /// language until the first edit of the montage.
    lang: Option<crate::i18n::Lang>,
    /// The clip drawing order (indices into `project().clips`) — the same
    /// back-to-front as the engine’s composition: the rear track first, and
    /// inside a track the one that started earlier first, so that a later one lands ON TOP
    /// (Vegas rule, item 177). It is computed once per model version: per frame
    /// sorting thousands of clips is not allowed (item 1 of v1.4).
    pub draw_order: Arc<Vec<usize>>,
    /// Arc: snapshots per frame — a clone of the pointer, not of structures (item 1 of v1.4).
    pub names: Arc<HashMap<ClipId, String>>,
    pub suppress: Arc<std::collections::HashSet<ClipId>>,
    pub media_paths: Arc<HashMap<MediaId, String>>,
    /// Zones of BARE overlaps (R.51, item 399): overlaps of pairs of the same
    /// (kind, lane) that have no transition. The strip marks them with hatching —
    /// the target of the RMB gesture “Transition from…” must be visible (rule 16;
    /// the minus of “overlapped and did not notice” from F-TL-010).
    pub overlaps: Arc<Vec<(ClipKind, u32, i64, i64)>>,
}

impl KtApp {
    /// Time-stretch maps of clips (R.37 item 3): the preview computes the position
    /// of the material with THE SAME map as the render. Recalculation — once per model
    /// version; a clone of the pointer is handed out per frame.
    pub fn warp_maps(&mut self) -> Arc<HashMap<ClipId, kt_engine::ClipWarp>> {
        let stamp = (self.model_rev, self.model.project().clips.len());
        if self.warp_cache.rev != Some(stamp) {
            self.warp_cache.rev = Some(stamp);
            let maps: HashMap<ClipId, kt_engine::ClipWarp> = self
                .model
                .project()
                .clips
                .iter()
                .filter_map(|c| kt_engine::clip_warp_map(c).map(|w| (c.id, w)))
                .collect();
            self.warp_cache.maps = Arc::new(maps);
        }
        self.warp_cache.maps.clone()
    }

    /// The timeline's facts of this state, built once (`TlFacts`).
    pub fn tl_facts(&mut self) -> Arc<EventIndex> {
        let draw_order = self.names().3;
        let p = self.model.project();
        let lengths = p.media.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, m| {
            let d = m.duration.map_or(u64::MAX, |d| d.0 as u64);
            (h ^ m.id.0 ^ d.rotate_left(17)).wrapping_mul(0x0100_0000_01b3)
        });
        let stamp = (self.model_rev, p.clips.len(), lengths);
        if self.tl_facts.stamp != Some(stamp) {
            self.tl_facts.stamp = Some(stamp);
            self.tl_facts.events = Arc::new(EventIndex::of(p, &draw_order));
        }
        self.tl_facts.events.clone()
    }

    /// Preview keys per INSTANCE: `ClipId` → (reel, revision)
    /// (R.56 item 452, rewritten in R.59 stage 3 — t680).
    ///
    /// The reel’s revision has become a function of the PAIR (reel, the set of
    /// instance overrides), so the preview key is also per instance: two releases with
    /// different titles must show THEIR OWN frames on the timeline, not the frames
    /// of the template. For an instance without overrides
    /// `instance_content` EQUALS `content_hash`, so earlier keys, the disk tier and
    /// all projects without publications do not move by a single bit.
    ///
    /// Computed by `model_rev`, like the warp maps: the hash walks all the reel’s
    /// content, and there is no point doing that on every UI frame.
    pub fn reel_keys(&mut self) -> Arc<HashMap<ClipId, crate::reel_preview::ReelKey>> {
        if self.reel_hash_cache.0 != Some(self.model_rev) {
            let doc = self.model.doc_arc();
            let mut map: HashMap<ClipId, crate::reel_preview::ReelKey> = HashMap::new();
            // A SINGLE reel now has SEVERAL live revisions at once, and
            // invalidation must keep them all: if it threw out “someone else’s”,
            // two instances would recalculate each other in a circle.
            let mut live: HashMap<MediaId, std::collections::HashSet<u64>> = HashMap::new();
            for s in &doc.sequences {
                live.entry(s.id).or_default();
            }
            // the angle viewer's cells are what the view SHOWS (R.67's own rule):
            // their keys are live while the viewer is open — a placement's
            // reel_keys pass must not evict them (multicam-convenience 3.4)
            if let Some(v) = &self.mc_viewer {
                let set = live.entry(v.seq).or_default();
                for h in &v.hashes {
                    set.insert(*h);
                }
            }
            // one revision per reel, not per placement (builder-cost-guard): each placement
            // hashed its whole reel's text again
            kt_engine::revisions_scope(|| {
                for c in &self.model.project().clips {
                    if !live.contains_key(&c.media) {
                        continue;
                    }
                    let hash = kt_engine::instance_content(&doc, c.media, &c.overrides);
                    map.insert(c.id, crate::reel_preview::ReelKey { seq: c.media, hash });
                    live.entry(c.media).or_default().insert(hash);
                }
            });
            for (id, hs) in &live {
                self.reel_previews.invalidate_seq(*id, hs);
            }
            // the service's view of what is on the timeline: what it may not evict, and which
            // sidecar row each release has
            let by_id: HashMap<ClipId, &kt_model::ClipEvent> =
                self.model.project().clips.iter().rev().map(|c| (c.id, c)).collect();
            let rows = map
                .iter()
                .filter_map(|(id, key)| {
                    let c = *by_id.get(id)?;
                    Some((*key, crate::reel_preview::reel_row(key.seq, &c.overrides)))
                })
                .collect();
            let keep: Vec<i64> = doc
                .clips
                .iter()
                .chain(doc.sequences.iter().flat_map(|s| s.clips.iter()))
                .filter(|c| live.contains_key(&c.media) && !c.overrides.is_empty())
                .map(|c| crate::reel_preview::reel_row(c.media, &c.overrides))
                .collect();
            self.reel_previews.set_live(rows, Arc::new(keep));
            self.reel_hash_cache = (Some(self.model_rev), Arc::new(map));
        }
        self.reel_hash_cache.1.clone()
    }

    /// The preview request for a reel — the ONLY entry (called from drawing).
    ///
    /// The key does not depend on zoom or scrolling, so scrolling and zooming
    /// do not generate requests (invariant 8): a repeated request for the same
    /// key is discarded by dedup.
    pub fn request_reel_preview(
        &mut self,
        key: crate::reel_preview::ReelKey,
        overrides: &[kt_model::Override],
    ) {
        if !self.reel_previews.wants(&key) {
            return;
        }
        // A multicam composition's reserved handles are taken BEFORE
        // `reel_as_root`: `swap_reel` moves the content, not the composition
        // (multicam-convenience D1), and the bake below needs them.
        let doc = self.model.document();
        let mc = doc.sequence(key.seq).and_then(|s| s.multicam.clone());
        let Some(mut p) = doc.reel_as_root(key.seq) else { return };
        // Overrides are BAKED into the document that the preview counts:
        // the key is already per instance, and if we counted the template, the strip
        // would show someone else’s title under its own key (t680).
        // The rule is one for the program: the set lands BEFORE the morpher layers, by
        // the same `apply_overrides` that `resolve_reel` calls.
        if !overrides.is_empty() || mc.is_some() {
            // `swap_reel` has already put the reel’s set into the root’s `published`
            let mut published = p.published.clone();
            // the multicam's reserved handles bake with the rest, so the strip
            // shows the angle the piece shows (the one body with resolve_reel)
            if let Some(mc) = mc.as_ref() {
                let first = p.clips.iter().map(|c| c.id).next();
                published.splice(0..0, mc.handles(first));
            }
            let frame_step = 90_000 / p.settings.fps.max(1) as i64;
            let mut clips = std::mem::take(&mut p.clips);
            let mut trans = std::mem::take(&mut p.transitions);
            let mut cams = std::mem::take(&mut p.cameras);
            kt_model::apply_overrides(
                &published,
                overrides,
                &mut clips,
                &mut trans,
                &mut cams,
                frame_step,
                &|m| p.default_gen_for(m),
                kt_model::Canvas { size: (p.settings.width as f64, p.settings.height as f64), rule: p.settings.conform },
                None,
                mc.as_ref(),
                &p.tracks,
            );
            p.clips = clips;
            p.transitions = trans;
            p.cameras = cams;
        }
        let base = self.project_path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf());
        let db = self.cache_folder();
        self.reel_previews.set_project(self.project_path.clone());
        self.reel_previews.request(key, p, db, base);
    }

    /// Runs of coverage per clip IN VIEW (`view`, ticks); recalculation only when the cache epoch,
    /// the model version, the preview quality or the view changes. All the events were asked
    /// on every insertion into the cache (ui-frame-cost): a query under the cache's lock per event
    /// of the project, and the decode qualities searched once per event.
    pub fn coverage_runs(
        &mut self,
        events: &EventIndex,
        view: (i64, i64),
    ) -> Arc<HashMap<ClipId, Vec<std::ops::Range<i64>>>> {
        use kt_time::AUDIO_BURST_FRAMES;
        let q = self.player.preview_quality();
        let stamp =
            (self.player.cache.epoch(), self.model_rev, (q.width, q.height), view, self.player.final_stamp(), self.player.built_seq());
        let throttled = self.player.transport.is_playing()
            && self
                .coverage_cache
                .last_refresh
                .map(|t| t.elapsed().as_millis() < 250)
                .unwrap_or(false);
        if self.coverage_cache.stamp != Some(stamp) && !throttled {
            self.coverage_cache.stamp = Some(stamp);
            self.coverage_cache.last_refresh = Some(std::time::Instant::now());
            // The clip DECODE quality (R.46, item 322): a clip with a zooming chain
            // warms up larger than Quality, and coverage by Quality would show a
            // warm clip as cold. A morpher layer could cut a clip into
            // pieces with different chains — we take the union of their qualities.
            // by the event a piece was cut from: one look per event, not a search
            let mut decode_q: HashMap<ClipId, Vec<kt_media::Quality>> = HashMap::new();
            for (id, dq) in self.player.video_decode_qualities() {
                if let Some(o) = kt_model::slice_origin(id).filter(|o| *o != id) {
                    decode_q.entry(o).or_default().push(dq);
                }
                decode_q.entry(id).or_default().push(dq);
            }
            // A nested item: the source reel has none, and the strip asks about its
            // CONTENT — the intersection of the children’s warmth (R.50, B6).
            let nest_cov: HashMap<ClipId, Vec<std::ops::Range<i64>>> =
                self.player.nest_coverage().into_iter().collect();
            let mut per_clip = HashMap::new();
            let clips = &self.model.project().clips;
            for c in events.hits(view.0, view.1).filter_map(|i| clips.get(i)) {
                // the ADDRESS of the event’s SOURCE (R.59, stage 2): for a generator the values
                // live on the event, and its own source is what warms up.
                // One rule for the program — the request, the read and the strip must
                // all ask `clip_source_addr` (invariant 4).
                let src = kt_engine::clip_source_addr(c);
                // the material the event reads, and each warm run of it put where the event SHOWS it: a reversed event
                // mirrors it, a stretched one spreads it (found-defects 1180). The runs are kept in timeline ticks
                let (m0, m1) = kt_model::clip_material_window(c);
                let on_timeline = |a: Tick, b: Tick| {
                    let (t0, t1) = kt_model::clip_timeline_span(c, a, b);
                    t0.0..t1.0
                };
                let runs: Vec<std::ops::Range<i64>> = match c.kind {
                    ClipKind::Audio => {
                        let f0 = m0.to_audio_frames();
                        let f1 = m1.to_audio_frames();
                        let burst = |k: i64| Tick::from_audio_frames(k * AUDIO_BURST_FRAMES as i64);
                        self.player
                            .cache
                            .coverage(
                                kt_engine::source_id(src),
                                kt_cache::BurstKind::Audio,
                                f0.div_euclid(AUDIO_BURST_FRAMES as i64)
                                    ..((f1 - 1).div_euclid(AUDIO_BURST_FRAMES as i64) + 1),
                            )
                            .into_iter()
                            .map(|r| on_timeline(burst(r.start), burst(r.end)))
                            .collect()
                    }
                    ClipKind::Video if nest_cov.contains_key(&c.id) => {
                        // a nested item's content runs, in the reel's time from its `source_in`
                        nest_cov.get(&c.id).into_iter().flatten().map(|r| on_timeline(Tick(r.start), Tick(r.end))).collect()
                    }
                    ClipKind::Video => {
                        let (b0, b1) = (m0.0, m1.0);
                        let mut qs: Vec<kt_media::Quality> = decode_q.get(&c.id).cloned().unwrap_or_default();
                        qs.sort();
                        qs.dedup();
                        if qs.is_empty() {
                            qs.push(q);
                        }
                        let mut runs: Vec<std::ops::Range<i64>> = Vec::new();
                        for dq in qs {
                            runs.extend(self.player.cache.coverage(
                                kt_engine::source_id(src),
                                kt_cache::BurstKind::video(Some(dq)),
                                b0..b1.max(b0 + 1),
                            ));
                        }
                        merge_runs(runs).into_iter().map(|r| on_timeline(Tick(r.start), Tick(r.end))).collect()
                    }
                };
                per_clip.insert(c.id, runs);
            }
            self.coverage_cache.per_clip = Arc::new(per_clip);
            let per_read = self.read_coverage(view);
            if *self.coverage_cache.per_read != per_read {
                self.coverage_cache.per_read = Arc::new(per_read);
            }
            let (video, pending) = self.player.final_video_runs();
            let fin = FinalRuns { video, audio: self.player.final_audio_runs(), disk: self.player.disk_video_runs() };
            if *self.coverage_cache.final_runs != fin {
                self.coverage_cache.final_runs = Arc::new(fin);
            }
            // kept moments left to check after an edit: the preview's thread wakes the UI per pass
            self.coverage_cache.final_pending = pending;
            if pending {
                self.coverage_cache.stamp = None;
            }
        }
        self.coverage_cache.per_clip.clone()
    }

    /// The rows of the events' reads in view (fx-graph-dag D2): each read asks the cache for the
    /// frames IT reads, at its own decode quality; a layer's pieces give their parts of one row.
    fn read_coverage(&self, view: (i64, i64)) -> HashMap<ClipId, Vec<Vec<std::ops::Range<i64>>>> {
        let mut out: HashMap<ClipId, Vec<Vec<std::ops::Range<i64>>>> = HashMap::new();
        let clips = &self.model.project().clips;
        let mut last = (ClipId(u64::MAX), 0usize);
        for r in self.player.video_read_rows() {
            let n = if last.0 == r.clip { last.1 + 1 } else { 0 };
            last = (r.clip, n);
            let id = kt_model::slice_origin(r.clip).unwrap_or(r.clip);
            let (t0, t1) = (r.start.0, r.end.0);
            if t1 <= view.0 || t0 >= view.1 {
                continue;
            }
            let Some(c) = clips.iter().find(|c| c.id == id) else { continue };
            let (m0, m1) = r.material;
            let runs = self.player.cache.coverage(
                kt_engine::source_id(kt_engine::clip_source_addr(c)),
                kt_cache::BurstKind::video(Some(r.quality)),
                m0..m1.max(m0 + 1),
            );
            // the material the read walks, laid over the event's window
            let at = |m: i64| t0 + ((m - m0) as i128 * (t1 - t0) as i128 / (m1 - m0).max(1) as i128) as i64;
            let rows = out.entry(id).or_default();
            if rows.len() <= n {
                rows.resize(n + 1, Vec::new());
            }
            rows[n].extend(runs.into_iter().map(|g| at(g.start)..at(g.end)));
        }
        for rows in out.values_mut() {
            for r in rows.iter_mut() {
                *r = merge_runs(std::mem::take(r));
            }
        }
        out
    }

    /// Clip names and the “suppress name” set (the pair partner) by model_rev.
    #[allow(clippy::type_complexity)]
    pub fn names(
        &mut self,
    ) -> (
        Arc<HashMap<ClipId, String>>,
        Arc<std::collections::HashSet<ClipId>>,
        Arc<HashMap<MediaId, String>>,
        Arc<Vec<usize>>,
    ) {
        // The length check is a safeguard — the drawing order now AFFECTS THE HIT TEST
        // (item 177), and a stale cache would mean “no clips”.
        // The model can be swapped wholesale without bumping model_rev (opening a
        // project, harness tests) — then this check saves.
        if self.names_cache.rev != Some(self.model_rev)
            || self.names_cache.lang != Some(crate::i18n::current())
            || self.names_cache.draw_order.len() != self.model.project().clips.len()
        {
            self.names_cache.rev = Some(self.model_rev);
            self.names_cache.lang = Some(crate::i18n::current());
            let mut names = HashMap::new();
            let mut suppress = std::collections::HashSet::new();
            let p = self.model.project();
            let media_names: HashMap<MediaId, String> =
                p.media.iter().map(|m| (m.id, media_display_name(&m.path))).collect();
            // the video halves by (group, media): asked per audio event, a scan of every event
            // made this pass quadratic (builder-cost-guard)
            let video_pairs: std::collections::HashSet<(kt_model::GroupId, MediaId)> = p
                .clips
                .iter()
                .filter(|o| o.kind == ClipKind::Video)
                .filter_map(|o| Some((o.link_group?, o.media)))
                .collect();
            for c in &p.clips {
                if let Some(n) = media_names.get(&c.media) {
                    names.insert(c.id, n.clone());
                }
                // suppress the name of the AUDIO half of an A/V pair (drawn on the video)
                if c.kind == ClipKind::Audio
                    && let Some(g) = c.link_group
                    && video_pairs.contains(&(g, c.media))
                {
                    suppress.insert(c.id);
                }
            }
            self.names_cache.names = Arc::new(names);
            self.names_cache.suppress = Arc::new(suppress);
            self.names_cache.media_paths =
                Arc::new(p.media.iter().map(|m| (m.id, m.path.clone())).collect());
            let mut order: Vec<usize> = (0..p.clips.len()).collect();
            order.sort_by_key(|&i| {
                let c = &p.clips[i];
                (std::cmp::Reverse(c.lane), c.start.0)
            });
            self.names_cache.draw_order = Arc::new(order);
            // bare overlaps: sorting by track + scanning neighbours,
            // O(n log n + intersections) — once per model version
            let mut sorted: Vec<&ClipEvent> = p.clips.iter().collect();
            sorted.sort_by_key(|c| (c.kind as u8, c.lane, c.start.0));
            let mut ov: Vec<(ClipKind, u32, i64, i64)> = Vec::new();
            let paired: std::collections::HashSet<(Option<ClipId>, Option<ClipId>)> =
                p.transitions.iter().map(|t| (t.a, t.b)).collect();
            for (i, a) in sorted.iter().enumerate() {
                let a_end = a.start.0 + a.duration.0;
                for b in sorted[i + 1..]
                    .iter()
                    .take_while(|b| b.kind == a.kind && b.lane == a.lane && b.start.0 < a_end)
                {
                    let covered = paired.contains(&(Some(a.id), Some(b.id)))
                        || paired.contains(&(Some(b.id), Some(a.id)));
                    if !covered {
                        ov.push((a.kind, a.lane, b.start.0, a_end.min(b.start.0 + b.duration.0)));
                    }
                }
            }
            self.names_cache.overlaps = Arc::new(ov);
        }
        (
            self.names_cache.names.clone(),
            self.names_cache.suppress.clone(),
            self.names_cache.media_paths.clone(),
            self.names_cache.draw_order.clone(),
        )
    }

    /// How many TIMES each media stands on the edit (R.53, item 416). It is computed
    /// once per model revision: the bin has dozens of cards, the edit has events by
    /// the thousands, and polling `Project::sequence_uses` per card per frame is
    /// a linear walk of the whole document multiplied by the number of cards
    /// (invariant 12).
    pub fn media_uses(&mut self) -> Arc<HashMap<MediaId, usize>> {
        if self.uses_cache.0 != Some(self.model_rev) {
            let p = self.model.project();
            let mut m: HashMap<MediaId, usize> = HashMap::new();
            for c in p.clips.iter().chain(p.sequences.iter().flat_map(|s| s.clips.iter())) {
                *m.entry(c.media).or_default() += 1;
            }
            self.uses_cache = (Some(self.model_rev), Arc::new(m));
        }
        self.uses_cache.1.clone()
    }

    /// Zones of bare overlaps (R.51). Freshness is ensured by `names()` —
    /// call it after that in the same frame.
    pub fn overlap_zones(&self) -> Arc<Vec<(ClipKind, u32, i64, i64)>> {
        self.names_cache.overlaps.clone()
    }
}

/// The '+' and '−' keys over a canvas (canvas-view D1.6; the numpad's included) are its zoom keys — bare, or '+' with
/// Shift (it is Shift on most layouts): with Ctrl or Alt they are another command's (Ctrl+'−' is the interface's
/// scale in the styles that bind it), never a zoom too.
fn add_plus_minus(ctx: &egui::Context, k: &mut crate::controls::Pressed) {
    use crate::controls::Cmd;
    let (plus, minus) = ctx.input(|i| {
        let bare = |m: &egui::Modifiers| !m.ctrl && !m.alt && !m.command && !m.mac_cmd;
        let hit = |want: egui::Key| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if *key == want && bare(modifiers)))
        };
        (hit(egui::Key::Plus), hit(egui::Key::Minus))
    });
    if plus && !k.iter().any(|c| c == Cmd::ZoomIn) {
        k.add(Cmd::ZoomIn);
    }
    if minus && !k.iter().any(|c| c == Cmd::ZoomOut) {
        k.add(Cmd::ZoomOut);
    }
}

/// The delay before the next redraw: 60 fps only when there is something to animate, and at rest
/// nothing at all (idle-cpu): a background thread wakes the UI through `wake`, a clock through
/// `KtApp::rest_wake`. A pure function — test 20-repaint (item 1).
pub fn repaint_delay(animating: bool, economy: bool) -> Option<std::time::Duration> {
    animating.then(|| std::time::Duration::from_millis(if economy { 33 } else { 16 }))
}

/// The files' key and the answer of the thread finding the largest source.
pub type MaxSrcJob = (u64, std::sync::mpsc::Receiver<Option<(u32, u32)>>);

/// The files the generators of the project at `path` hear, by its media paths (found-defects 978).
fn listen_from(path: Option<&Path>) {
    let base = path.and_then(|p| p.parent()).map(Path::to_path_buf);
    kt_engine::listen::set_files(move |p| resolve_media_path(base.as_deref(), p));
}

/// What a preview ask was for: (tick, size, content version, project version).
pub type PreviewAsk = (i64, (u32, u32), u64, u64);

/// The largest even video size among `paths` (each opened through the sidecar `db`).
fn max_source_resolution_of(paths: &[String], db: Option<&std::path::Path>) -> Option<(u32, u32)> {
    let (mut mw, mut mh) = (0u32, 0u32);
    for path in paths {
        if let Ok(src) = open_source_indexed(path, db) {
            let i = src.info();
            if i.has_video {
                mw = mw.max(i.width);
                mh = mh.max(i.height);
            }
        }
    }
    (mw >= 2 && mh >= 2).then_some((mw & !1, mh & !1))
}

/// How long a Play's sound device may stand in its open before the preview says it waits for it (P1): a normal open
/// takes tens of milliseconds, a busy sound server seconds.
const DEVICE_WAIT_SAID: std::time::Duration = std::time::Duration::from_secs(2);

/// A frame of the meters falling while nothing else moves.
const METER_FALL_STEP: std::time::Duration = std::time::Duration::from_millis(40);

/// What a UI frame gives a composite. The harness composes in the frame, as its steps expect.
pub const COMPOSE_GRACE: std::time::Duration =
    std::time::Duration::from_millis(if cfg!(test) { 5000 } else { 3 });

/// The first pause before an incomplete frame is composed again with nothing new in the cache.
pub const COMPOSE_RETRY_MIN: std::time::Duration = std::time::Duration::from_millis(250);
/// Past this pause an incomplete frame stops retrying: what it lacks is not coming on its own, and
/// a seek, an edit or an arriving frame composes it again.
pub const COMPOSE_RETRY_MAX: std::time::Duration = std::time::Duration::from_secs(8);
/// The incomplete frame's scrim shows after this long (v1).
const LOADING_SCRIM: std::time::Duration = std::time::Duration::from_millis(180);

/// The mouse position in window coordinates (points) during a DnD of a file.
/// winit 0.30/X11 discards the XdndPosition coordinates and does not send mouse
/// movement while dragging a file (item 2 of v1.4) — we poll the X server directly
/// (x11rb). On Wayland/without X11 → None (fallback: drop on the playhead).
#[cfg(target_os = "linux")]
fn dnd_pointer_pos(ctx: &egui::Context) -> Option<egui::Pos2> {
    use x11rb::protocol::xproto::ConnectionExt;
    let conn = x11_conn()?;
    let reply = conn.0.query_pointer(conn.1).ok()?.reply().ok()?;
    let inner = ctx.input(|i| i.viewport().inner_rect)?;
    let ppp = ctx.pixels_per_point();
    let p = egui::pos2(
        reply.root_x as f32 / ppp - inner.min.x,
        reply.root_y as f32 / ppp - inner.min.y,
    );
    (p.x >= 0.0 && p.y >= 0.0).then_some(p)
}

/// The X server, asked the pointer and the modifiers during a foreign drag (one connection for the process).
#[cfg(target_os = "linux")]
fn x11_conn() -> Option<&'static (x11rb::rust_connection::RustConnection, u32)> {
    use x11rb::connection::Connection;
    static X11: std::sync::OnceLock<Option<(x11rb::rust_connection::RustConnection, u32)>> = std::sync::OnceLock::new();
    X11.get_or_init(|| {
        x11rb::connect(None).ok().map(|(c, screen)| {
            let root = c.setup().roots[screen].root;
            (c, root)
        })
    })
    .as_ref()
}

/// Alt and Shift as the system holds them now: a foreign drag gives the window no keys (X11: the pointer query's mask).
#[cfg(target_os = "linux")]
fn dnd_modifiers(ctx: &egui::Context) -> (bool, bool) {
    use x11rb::protocol::xproto::{ConnectionExt, KeyButMask};
    let fallback = ctx.input(|i| (i.modifiers.alt, i.modifiers.shift));
    let Some((conn, root)) = x11_conn() else { return fallback };
    match conn.query_pointer(*root).ok().and_then(|c| c.reply().ok()) {
        Some(r) => (r.mask.contains(KeyButMask::MOD1), r.mask.contains(KeyButMask::SHIFT)),
        None => fallback,
    }
}

#[cfg(windows)]
fn dnd_modifiers(_ctx: &egui::Context) -> (bool, bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_MENU, VK_SHIFT};
    let down = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
    (down(VK_MENU), down(VK_SHIFT))
}

#[cfg(not(any(target_os = "linux", windows)))]
fn dnd_modifiers(ctx: &egui::Context) -> (bool, bool) {
    ctx.input(|i| (i.modifiers.alt, i.modifiers.shift))
}

/// Windows (windows-build): winit does not report the pointer during an OLE drag either —
/// the same reading of the pointer in screen pixels, from `GetCursorPos`. Before, every drop
/// landed at the playhead and the silhouette did not follow the pointer.
#[cfg(windows)]
fn dnd_pointer_pos(ctx: &egui::Context) -> Option<egui::Pos2> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut pt) } == 0 {
        return None;
    }
    let inner = ctx.input(|i| i.viewport().inner_rect)?;
    let ppp = ctx.pixels_per_point();
    let p = egui::pos2(pt.x as f32 / ppp - inner.min.x, pt.y as f32 / ppp - inner.min.y);
    (p.x >= 0.0 && p.y >= 0.0).then_some(p)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn dnd_pointer_pos(_ctx: &egui::Context) -> Option<egui::Pos2> {
    None
}

/// The life of the dnd position (item 2 of v1.4, test 47): it is held while there is a hover
/// AND on the drop frame (hovered_files is already empty for that frame); it goes out
/// only when there is neither.
pub fn dnd_keep_hover(hovering: bool, dropping: bool) -> bool {
    hovering || dropping
}

/// The layer of what the main window draws over its panels — the preview's and the meters' glow, the
/// project's title and its crumbs, the resting status line: over every panel, under every tool window
/// (`v26.10` W1, T9; window-chrome D1). Registered as an area each frame.
pub(crate) fn under_windows() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Background, egui::Id::new("under-windows"))
}

/// The resize zone of a borderless window by position at the edge (item 22 of round 6, test 64):
/// corners take priority over edges, centre → None.
/// The window resize zone: TWO radii (items 11–13 of round 8) — a thin edge and
/// a noticeably larger corner, otherwise corners cannot be hit with a mouse.
pub fn resize_zone(
    win: egui::Rect,
    pos: egui::Pos2,
    edge: f32,
    corner: f32,
) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection::*;
    if !win.contains(pos) {
        return None;
    }
    let (dl, dr) = (pos.x - win.left(), win.right() - pos.x);
    let (dt, db) = (pos.y - win.top(), win.bottom() - pos.y);
    // corners take priority over edges and are “caught” at a greater distance
    let (cl, cr, ct, cb) = (dl <= corner, dr <= corner, dt <= corner, db <= corner);
    if cl && ct {
        return Some(NorthWest);
    }
    if cr && ct {
        return Some(NorthEast);
    }
    if cl && cb {
        return Some(SouthWest);
    }
    if cr && cb {
        return Some(SouthEast);
    }
    Some(match (dl <= edge, dr <= edge, dt <= edge, db <= edge) {
        (true, ..) => West,
        (_, true, ..) => East,
        (_, _, true, _) => North,
        (_, _, _, true) => South,
        _ => return None,
    })
}

/// Cursor for the resize direction.
pub fn resize_cursor(dir: egui::ResizeDirection) -> egui::CursorIcon {
    use egui::ResizeDirection::*;
    match dir {
        North | South => egui::CursorIcon::ResizeVertical,
        East | West => egui::CursorIcon::ResizeHorizontal,
        NorthEast | SouthWest => egui::CursorIcon::ResizeNeSw,
        NorthWest | SouthEast => egui::CursorIcon::ResizeNwSe,
    }
}

/// Width of the “grabbable” window edge and the corner radius (item 12 of round 8: 4 px required
/// pixel-precise aiming).
/// Height of the invisible window-drag strip along the top edge
/// (item 2 of round 9). It takes no space — simply the first pixels of the central zone.
pub const TOP_DRAG_H: f32 = 20.0;
/// The window buttons' share of the header row: three buttons of the row of `draw_window_buttons`.
const WINDOW_BUTTONS_W: f32 = 3.0 * crate::toolbar::WINDOW_BUTTON_W;
/// The very edge of the window: here resize wins even over buttons, so that the corner
/// of the window stays “pullable” (item 9 of round 12).
/// The meter panel: width limits and its own drag strip to the LEFT of the
/// panel (item 6 of round 13). The maximum was set at the request of item 2 of round 12 — do not change
/// without a new user request.
pub const METERS_W_MIN: f32 = 64.0;
pub const METERS_W_MAX: f32 = 90.0;
pub const METERS_SEP_W: f32 = 10.0;
pub const WIN_BORDER: f32 = 4.0;
pub const WIN_EDGE: f32 = 8.0;
pub const WIN_CORNER: f32 = 16.0;

/// State machine of the preview detach (item 7 of v1.4, test 51): closing the window always
/// returns the preview; otherwise the button toggles.
/// What to show at the bottom right of the status line (item 14 of round 8). Priority:
/// hover → active mode → temporary message → routine line.
/// All in one place: no pop-ups, no overlays on top of the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    /// Action impossible: red, overrides everything (item 5 of R.28).
    Error,
    Hover,
    Mode,
    Status,
    Idle,
}

/// Write a hint to the frame accumulator where `&mut self` is not available
/// (inside the ui closures of panels). It does NOT create a pop-up (item 14 of round 8). The text
/// is a catalog string or a `&str` that exists already; a text with words of its own (`tf!`,
/// `format!`, a name a function returns as a `String`) goes through [`hint_when`], which makes it
/// where the hint shows (found-defects 947: made before this call, it is an allocation on every
/// frame, hovered or not).
pub fn hint_into(out: &mut Option<String>, r: egui::Response, text: &str) -> egui::Response {
    hint_when(out, r, || text.to_string())
}

/// [`hint_into`] for a text that is made: `text` runs only on a frame that shows the hint, and
/// what it returns is written to the accumulator without a second copy. t4613 reads every
/// `hint_into` call of the interface's sources, and the reader sees none of them make its own words.
/// It asks for the door, not for the property, and it is blind to three things: a `String` that a
/// function returns, a text that comes through a parameter, and another door. The last is held by a
/// count of the bare `on_hover_text` calls (seven today; the change `dot-memo-popups` takes them —
/// found-defects 1200). The first two are read by hand, and one place passes the reader and makes
/// its words on every frame of a drag: the picker's `axis_hint` (found-defects 1201).
pub fn hint_when(out: &mut Option<String>, r: egui::Response, text: impl FnOnce() -> String) -> egui::Response {
    // a disabled control is never `hovered()` in egui, and its hint is the one that says why it is greyed (rule 33,
    // wand-follow D8.4): under the pointer it gives its hint too
    if r.hovered() || (!r.enabled() && r.contains_pointer()) {
        *out = Some(text());
    }
    r
}

pub fn status_line(
    error: Option<&str>,
    hover: Option<&str>,
    mode: Option<&str>,
    status: Option<(&str, u64)>, // (text, age in ms)
    status_ttl_ms: u64,
    idle: &str,
) -> (String, HintKind) {
    // “everywhere in the hints such situations are made as errors” (item 5):
    // the impossibility of an action outweighs any hover and any status
    if let Some(e) = error {
        return (e.to_string(), HintKind::Error);
    }
    if let Some(h) = hover {
        return (h.to_string(), HintKind::Hover);
    }
    if let Some(m) = mode {
        return (m.to_string(), HintKind::Mode);
    }
    if let Some((s, age)) = status
        && age < status_ttl_ms
    {
        return (s.to_string(), HintKind::Status);
    }
    (idle.to_string(), HintKind::Idle)
}

/// The deferred single click on the preview (items 10–11 of round 7): a single =
/// play/pause (waits for the double-click window), a double = detach/attach.
/// A pure machine — test 74.
#[derive(Debug, PartialEq)]
pub enum PreviewClick {
    None,
    TogglePlay,
    ToggleDetach,
}

#[derive(Debug, PartialEq)]
pub enum PendingOp {
    Keep,
    Arm,
    Clear,
}

pub const PREVIEW_CLICK_DELAY_MS: u128 = 300;

/// How long the preview's single click waits for a second one: egui's double-click window as the
/// key clock last widened it, never under the base delay.
pub fn preview_click_delay_ms(clock: &KeyClock) -> u128 {
    ((clock.double_s * 1000.0).ceil() as u128).max(PREVIEW_CLICK_DELAY_MS)
}

pub fn preview_click_step(
    pending_ms: Option<u128>,
    clicked: bool,
    double_clicked: bool,
    delay_ms: u128,
) -> (PreviewClick, PendingOp) {
    if double_clicked {
        // a double cancels the deferred single (play does not jerk)
        return (PreviewClick::ToggleDetach, PendingOp::Clear);
    }
    if clicked {
        return (PreviewClick::None, PendingOp::Arm);
    }
    match pending_ms {
        Some(ms) if ms >= delay_ms => (PreviewClick::TogglePlay, PendingOp::Clear),
        _ => (PreviewClick::None, PendingOp::Keep),
    }
}

/// The search window's row after `down` and `up` presses of one frame, inside `n` hits.
pub fn search_step(sel: usize, down: usize, up: usize, n: usize) -> usize {
    (sel + down).min(n.saturating_sub(1)).saturating_sub(up)
}

pub fn preview_detached_next(detached: bool, toggle: bool, close_requested: bool) -> bool {
    if close_requested {
        false
    } else if toggle {
        !detached
    } else {
        detached
    }
}

// ---- transport speed scale (R.57, item 455) ----------------------------
// THREE different “0.25”s lived in the program, and the coincidence of numbers was taken for a rule:
// the edge of the slider’s dead zone, `RATE_MIN` right there, and `RATE_CLAMP` of the warp map.
// The owner has no decision beyond 0.25 — there is only the ENGINE’s limit
// (|rate| >= 0.001 in callback_step). So the scale goes down to 0.01, and exactly
// zero is given only by a narrow zone of 1.5 px around the centre.
/// The share of the slider stroke around the centre that gives EXACTLY 0 (a still frame).
/// 0.018 · 85 px ≈ 1.5 px — the “narrow zone” from the owner’s decision.
pub const RATE_STOP: f32 = 0.018;
/// The smallest representable speed: below it the sound no longer holds
/// (`kt_model::warp::RATE_AUDIO_FLOOR`), and the scale has no reason to go further.
pub const RATE_FLOOR: f32 = 0.01;
/// The knee: up to it the stroke is LINEAR in speed (otherwise 0.01…0.25 would be squeezed
/// into a pixel), after it — logarithmic in magnitude.
pub const RATE_KNEE: f32 = 0.25;
/// The share of the stroke up to the knee.
pub const RATE_KNEE_T: f32 = 0.30;
/// |rate| at the edge of the slider (beyond it — only the “second wind” overshoot).
pub const RATE_MAX: f32 = 2.0;
/// How many times Shift slows the movement when dragging the strip.
pub const SPEED_FINE_DIV: f32 = 8.0;

/// The colour of “cannot be done” (rule 16): the status line and the underline of the
/// input field with an unreadable value must speak of the error IDENTICALLY.
pub const HINT_ERROR: egui::Color32 = egui::Color32::from_rgb(255, 105, 97);

/// Speed input as a number (R.57). It lives IN THE SAME 170×20 rectangle as
/// the strip — the widget’s height was set by the owner’s request (item 18 of round 7) and
/// does not change; the input has no window of its own (rule 3 “nothing jumps”).
#[derive(Debug, Clone, Default)]
pub struct SpeedEntry {
    /// What is typed. Empty — we show the current speed muted:
    /// the first digit replaces it entirely (the same as “select all”).
    pub text: String,
    /// Take the focus on the nearest frame.
    pub focus: bool,
    /// Typed text is unreadable — underline in the error style
    /// (rule 16: inability is shown as an ERROR), the field is left open.
    pub bad: bool,
}

/// Window icon (item 6, round 9): without it the taskbar showed a placeholder. The raster —
/// the same silhouette that is drawn in the header and lies in packaging/.
pub(crate) fn app_icon() -> egui::IconData {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/kinetren-256.png"),
        image::ImageFormat::Png,
    )
    .expect("application icon")
    .to_rgba8();
    let (width, height) = img.dimensions();
    egui::IconData { rgba: img.into_raw(), width, height }
}

/// What we found by project search (item 3, round 10).
#[derive(Debug, Clone, PartialEq)]
pub enum HitKind {
    Marker,
    Media,
    Track,
    Clip,
    /// Group of bin cards (item 13, round 11).
    Group,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    pub label: String,
    /// Where to go (ticks); for media — 0.
    pub at: i64,
    pub media: Option<kt_model::MediaId>,
    pub clip: Option<kt_model::ClipId>,
}

/// Search by markers, media, tracks and clips. A pure function — exactly like
/// the FX registry filter: tested without UI. Empty query — empty result.
pub fn search_hits(
    p: &kt_model::Project,
    // groups live in the app and get into the project only on
    // save — search must see the LIVE ones (item 13, round 11)
    groups: &[kt_model::BinGroup],
    query: &str,
) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(u8, Hit)> = Vec::new();
    // rank 0 — exact match, 1 — starts with the query, 2 — substring
    let rank = |s: &str| -> Option<u8> {
        let l = s.to_lowercase();
        if l == q {
            Some(0)
        } else if l.starts_with(&q) {
            Some(1)
        } else if l.contains(&q) {
            Some(2)
        } else {
            None
        }
    };
    for m in &p.markers {
        let label = if m.name.is_empty() {
            crate::tf!(k::search::MARKER_AT, format!("{:.2}", m.t.as_secs_f64()))
        } else {
            m.name.clone()
        };
        if let Some(r) = rank(&label) {
            out.push((r, Hit { kind: HitKind::Marker, label, at: m.t.0, media: None, clip: None }));
        }
    }
    for g in groups {
        if g.name.is_empty() {
            continue;
        }
        if let Some(r) = rank(&g.name) {
            out.push((
                r,
                Hit {
                    kind: HitKind::Group,
                    label: format!("{} ({})", g.name, g.members.len()),
                    at: 0,
                    media: g.members.first().copied(),
                    clip: None,
                },
            ));
        }
    }
    for m in &p.media {
        let name = std::path::Path::new(&m.path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| m.path.clone());
        let r = rank(&name).or_else(|| rank(&m.path));
        if let Some(r) = r {
            out.push((
                r,
                Hit { kind: HitKind::Media, label: name, at: 0, media: Some(m.id), clip: None },
            ));
        }
    }
    let (v, a) =
        (p.lanes(kt_model::LaneKind::Video).max(1), p.lanes(kt_model::LaneKind::Audio).max(1));
    for (kind, count) in [
        (kt_model::LaneKind::Video, v),
        (kt_model::LaneKind::Audio, a),
        (kt_model::LaneKind::Morph, p.lanes(kt_model::LaneKind::Morph)),
    ] {
        for lane in 0..count {
            let label = p.track_label(kind, lane);
            if let Some(r) = rank(&label) {
                let at =
                    p.clips.iter().filter(|c| c.lane == lane).map(|c| c.start.0).min().unwrap_or(0);
                out.push((r, Hit { kind: HitKind::Track, label, at, media: None, clip: None }));
            }
        }
    }
    for c in &p.clips {
        // a reel instance is found by its reel's name — as shown (i18n-gaps, D3) and as stored
        let (name, stored) = match p.sequence(c.media) {
            Some(s) => (crate::i18n::reel_display_name(&s.name).into_owned(), s.name.clone()),
            None => {
                let n = p
                    .media
                    .iter()
                    .find(|m| m.id == c.media)
                    .map(|m| {
                        std::path::Path::new(&m.path)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| m.path.clone())
                    })
                    .unwrap_or_default();
                (n, String::new())
            }
        };
        if let Some(r) = rank(&name).or_else(|| (!stored.is_empty()).then(|| rank(&stored)).flatten()) {
            out.push((
                r + 1, // clips below media with the same name
                Hit {
                    kind: HitKind::Clip,
                    label: crate::tf!(
                        k::search::CLIP_AT,
                        name,
                        format!("{:.2}", c.start.as_secs_f64())
                    ),
                    at: c.start.0,
                    media: Some(c.media),
                    clip: Some(c.id),
                },
            ));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.at.cmp(&b.1.at)));
    out.into_iter().map(|(_, h)| h).collect()
}

/// Inline editing of a marker name (item 1, round 10).
#[derive(Debug, Clone)]
pub struct MarkerEdit {
    pub at: i64,
    pub buf: String,
    /// Marker just created: closing without Enter leaves it unnamed.
    pub is_new: bool,
}

/// Inline editing of a marker's note (marker-notes).
#[derive(Debug, Clone)]
pub struct MarkerNoteEdit {
    pub at: i64,
    pub buf: String,
    /// Request focus for the field (once, on open).
    pub focus: bool,
}

/// Inline editing of a track name (item 2, round 10).
#[derive(Debug, Clone)]
pub struct LaneEdit {
    pub kind: kt_model::LaneKind,
    pub lane: u32,
    pub buf: String,
}

/// Renaming a named region (R.38 item 1). Separate from `LaneEdit`:
/// for a region the key is the NAME, and the old name must be remembered so the command knows,
/// exactly what is being renamed.
#[derive(Clone)]
pub struct AreaEdit {
    pub name: String,
    pub buf: String,
}

/// The workspace's tag of a Show row (marker-kinds D3).
pub(crate) fn marker_show_tag(s: kt_model::MarkerShow) -> &'static str {
    match s {
        kt_model::MarkerShow::Mine => "mine",
        kt_model::MarkerShow::Chapters => "chapters",
        kt_model::MarkerShow::Checks => "checks",
        kt_model::MarkerShow::Speech => "speech",
        kt_model::MarkerShow::Sections => "sections",
    }
}

/// The name of a Show row and of a kind in the ruler's hint.
pub(crate) fn marker_show_name(s: kt_model::MarkerShow) -> &'static str {
    match s {
        kt_model::MarkerShow::Mine => tr(k::tl::marker_kind::MINE),
        kt_model::MarkerShow::Chapters => tr(k::tl::marker_kind::CHAPTERS),
        kt_model::MarkerShow::Checks => tr(k::tl::marker_kind::CHECKS),
        kt_model::MarkerShow::Speech => tr(k::tl::marker_kind::SPEECH),
        kt_model::MarkerShow::Sections => tr(k::tl::marker_kind::SECTIONS),
    }
}

/// Stop points for navigation (item 16, round 8): zero, region bounds, all
/// markers, bounds of MERGED clips (where emptiness gives way to
/// material) and the end of the project. Sorted, no duplicates. Built
/// only on a keypress, not every frame.
pub fn stop_points(p: &kt_model::Project, shown: impl Fn(&kt_model::Marker) -> bool) -> Vec<i64> {
    let mut v: Vec<i64> = vec![0];
    if let Some(r) = p.region {
        v.push(r.start.0);
        v.push(r.end.0);
    }
    // the markers of the kinds the ruler shows (marker-kinds D3): a hidden kind is no stop
    v.extend(p.markers.iter().filter(|m| shown(m)).map(|m| m.t.0));
    // end of a range marker is also a stop point (R.24)
    v.extend(p.markers.iter().filter(|m| m.is_range() && shown(m)).map(|m| m.end().0));
    // we merge overlapping clips: a boundary is a change of
    // “empty ↔ has material”, not every joint inside dense editing
    let mut spans: Vec<(i64, i64)> =
        p.clips.iter().map(|c| (c.start.0, (c.start + c.duration).0)).collect();
    spans.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(spans.len());
    for (s, e) in spans {
        match merged.last_mut() {
            Some((_, pe)) if s <= *pe => *pe = (*pe).max(e),
            _ => merged.push((s, e)),
        }
    }
    for (s, e) in merged {
        v.push(s);
        v.push(e);
    }
    // Points are aligned to the audio grid (item 7, round 10): the playhead is stored in
    // audio frames, and the round-trip “tick → frame → tick” truncates downward. Without
    // alignment the cursor after a jump landed on the tick LEFT of the target, and
    // “forward” kept finding the same point endlessly.
    let mut v: Vec<i64> = v.into_iter().map(|t| Tick(t).align_audio_up().0).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The nearest stop point STRICTLY left of the cursor. The strict inequality
/// itself gives “pressing again — next point”, without storing
/// direction and without sticking on the current position.
pub fn prev_stop(cursor: i64, points: &[i64]) -> Option<i64> {
    points.iter().copied().filter(|&p| p < cursor).max()
}

/// The nearest stop point strictly right of the cursor.
pub fn next_stop(cursor: i64, points: &[i64]) -> Option<i64> {
    points.iter().copied().filter(|&p| p > cursor).min()
}

/// “Second wind” of the shuttle (item 4, round 8): if during a drag the mouse left
/// the widget's area, the speed keeps growing past the edge of the scale — up to ±8×. The widget
/// does not change visually. `over_px` — by how much the cursor went past the edge
/// (>=0), `k` — how many pixels give a doubling.
pub fn overshoot_rate(base: f32, over_px: f32, k: f32) -> f32 {
    if over_px <= 0.0 || base == 0.0 {
        return base;
    }
    let mult = 2f32.powf(over_px / k.max(1.0));
    let out = base.abs() * mult;
    out.min(ENGINE_RATE_MAX) * base.signum()
}

/// Engine speed ceiling (the ring and look-ahead are computed for it).
pub const ENGINE_RATE_MAX: f32 = kt_engine::player::ENGINE_RATE_MAX;
/// Pixels of departure from the widget per speed doubling.
pub const OVERSHOOT_PX_PER_DOUBLE: f32 = 60.0;

/// Slider [−1..1] → speed [−2..2] (R.57, test 46).
///
/// Linear `RATE_FLOOR → RATE_KNEE` over the first `RATE_KNEE_T` of travel, then
/// logarithm `RATE_KNEE → RATE_MAX`. Exactly 0 is produced only for `|t| < RATE_STOP`.
/// Before R.57 the edge of the 7 % dead zone immediately equalled 0.25×, and the interval
/// (0, 0.25) was unrepresentable BY CONSTRUCTION — the owner's complaint: “should
/// be able to set 0.05”. Symmetric for reverse.
pub fn slider_to_rate(t: f32) -> f32 {
    let a = t.abs();
    if a < RATE_STOP {
        return 0.0;
    }
    let r = if a < RATE_KNEE_T {
        RATE_FLOOR + (RATE_KNEE - RATE_FLOOR) * (a - RATE_STOP) / (RATE_KNEE_T - RATE_STOP)
    } else {
        let x = ((a - RATE_KNEE_T) / (1.0 - RATE_KNEE_T)).clamp(0.0, 1.0);
        RATE_KNEE * (RATE_MAX / RATE_KNEE).powf(x)
    };
    r.copysign(t)
}

/// Inverse mapping (test 46): rate → slider position. |rate| > 2
/// sits on the edge of the scale — the label stays visible (as before R.57).
pub fn rate_to_slider(rate: f32) -> f32 {
    let a = rate.abs();
    if a < RATE_FLOOR * 0.5 {
        return 0.0;
    }
    let t = if a < RATE_KNEE {
        RATE_STOP
            + (a.max(RATE_FLOOR) - RATE_FLOOR) / (RATE_KNEE - RATE_FLOOR)
                * (RATE_KNEE_T - RATE_STOP)
    } else {
        let x = (a.min(RATE_MAX) / RATE_KNEE).ln() / (RATE_MAX / RATE_KNEE).ln();
        RATE_KNEE_T + x * (1.0 - RATE_KNEE_T)
    };
    t.copysign(rate)
}

/// A typed (or code-supplied) speed value → what is allowed to reach the player:
/// near-zero becomes a STOP frame, the rest
/// is clamped to the scale floor and the engine ceiling, with sign.
pub fn normalize_rate(v: f32) -> f32 {
    if !v.is_finite() || v.abs() < 0.005 {
        return 0.0;
    }
    v.abs().clamp(RATE_FLOOR, ENGINE_RATE_MAX).copysign(v)
}

/// Parsing of a typed speed. Tolerates what a person actually types: a typographic minus (“−”),
/// a comma instead of a dot, a “×”/“x” suffix,
/// a leading “+”. Clamps nothing — that is done by `normalize_rate`.
pub fn parse_rate_text(s: &str) -> Option<f32> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '\u{2212}' | '\u{2013}' | '\u{2014}' => '-',
            ',' => '.',
            c => c,
        })
        .collect();
    let body = cleaned.trim_end_matches(['\u{00d7}', 'x', 'X']).trim_start_matches('+');
    if body.is_empty() {
        return None;
    }
    body.parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Travel of the virtual cursor of the speed strip per drag frame.
///
/// The INCREMENT is what accumulates: dividing the absolute pointer position by
/// `SPEED_FINE_DIV` is not allowed — Shift pressed mid-drag would instantly
/// pull the value toward the center.
pub fn drag_advance(vx: f32, dx: f32, fine: bool) -> f32 {
    vx + if fine { dx / SPEED_FINE_DIV } else { dx }
}

/// Whether the speed accelerated by Space should be passed on to the player now. The hysteresis is
/// RELATIVE: the former absolute 0.02 at base 0.05 is 40 % of the base,
/// meaning the acceleration never reached the engine at all. Each `set_playback_rate`
/// resets the extrapolation window of the display clock (item 14, round 14), so the threshold
/// is still needed; a lower floor keeps it off zero at base 0.01.
pub fn boost_needs_update(want: f32, cur: f32, base: f32) -> bool {
    (want - cur).abs() > (base.abs() * 0.02).max(0.0005)
}

pub fn format_rate(r: f32) -> String {
    if r == 0.0 { tr(k::perf::RATE_STOP).to_string() } else { format!("{r:+.2}×") }
}

/// Key frame of the preview: a tick aligned to the project fps grid (test 39).
/// Preview size by fraction is SIMILAR to the project frame (R.64).
///
/// Independent even rounding of the axes was misleading: 1920×1080 at 1/8 gave
/// 240×134 (1.791), at 1/16 — 120×66 (1.818) instead of 1.778. “Fit”
/// computes the frame FROM THE CANVAS, so preview and export got different
/// frames, and the on-screen control would show something other than what goes into the file.
///
/// Evenness remains a decoder requirement (4:2:0), so exact similarity
/// does not exist at small fractions — we take the nearest EVEN PAIR from
/// the neighborhood of ±2 on each axis, minimizing the ratio error; on
/// a tie — the larger area.
pub fn preview_quality_for(w: u32, h: u32, f: f32) -> kt_media::Quality {
    let even = |v: f32| ((v.max(2.0) as u32).max(2)) & !1;
    let (w0, h0) = (even(w as f32 * f), even(h as f32 * f));
    let want = w.max(1) as f64 / h.max(1) as f64;
    let mut best = (w0, h0);
    let mut best_err = f64::MAX;
    for dw in [-2i64, 0, 2] {
        for dh in [-2i64, 0, 2] {
            let cw = (w0 as i64 + dw).max(2) as u32 & !1;
            let ch = (h0 as i64 + dh).max(2) as u32 & !1;
            let err = (cw as f64 / ch as f64 - want).abs();
            let better = err < best_err - 1e-12
                || ((err - best_err).abs() <= 1e-12
                    && (cw as u64 * ch as u64) > (best.0 as u64 * best.1 as u64));
            if better {
                best = (cw, ch);
                best_err = err;
            }
        }
    }
    kt_media::Quality::new(best.0, best.1)
}

pub fn preview_key_tick(grid: kt_time::FpsGrid, t: Tick) -> i64 {
    grid.align_floor(t).0
}

impl PerfState {
    /// A composite the preview took: whether it is a NEW picture of the moment asked (`moment` — its
    /// tick differs from the one on screen) — a complete one: an incomplete composite (a frame still
    /// loading, a stream catching up) is no picture of the moment (found-defects 393).
    pub fn take_composite(&mut self, moment: bool, complete: bool) -> bool {
        moment && complete
    }

    /// No new picture since the last V-fps second and that second said 0: the status bar's V-fps stands still (a
    /// test that compares frames waits for it: a composite taken late moves the reading, found-defects 939).
    #[cfg(test)]
    pub(crate) fn video_still(&self) -> bool {
        self.vfps == 0.0 && self.video_frames_shown == self.last_video_shown
    }

    /// The video counters' second: V-fps (new pictures shown) over `dt`.
    pub fn video_second(&mut self, dt: f32) -> f32 {
        self.vfps = self.video_frames_shown.saturating_sub(self.last_video_shown) as f32 / dt;
        self.last_video_shown = self.video_frames_shown;
        self.vfps
    }
}

pub struct PerfState {
    pub quality: crate::graphs::RollingGraph,
    pub decode: crate::graphs::RollingGraph,
    pub churn: crate::graphs::RollingGraph,
    /// The disk caches (cache-graphs D2): sampled only while Diagnostics is open, on its own time axis.
    pub disk: crate::graphs::RollingGraph,
    last_disk: kt_engine::render_cache::DiskCounts,
    disk_push: Option<std::time::Instant>,
    /// The line under the disk graph, made at its sample (not per frame: invariant 12).
    pub disk_text: String,
    last_sample: std::time::Instant,
    /// Samples taken: what moves the Diagnostics window when it stands outside (detached-windows D2).
    pub(crate) samples: u64,
    // previous cumulative values for deltas
    last_cache: kt_cache::CacheStats,
    last_decode: (u64, u64),
    last_io: (u64, u64),
    frames: u32,
    /// Cumulative of actually shown NEW video frames (aligned key).
    pub video_frames_shown: u64,
    /// Smoothed V-fps of the last measurement window (item 23, round 7:
    /// shown in the timecode of the toolbar).
    pub vfps: f32,
    last_video_shown: u64,
    /// Skipped cells of the frame grid during playback (jitter diagnostics).
    pub video_cells_skipped: u64,
    /// Backward rollbacks of the display key (item 14, round 14): the counter must not be
    /// one-directional — with slow playback there are no forward skips at all,
    /// and the panel stayed silent exactly in the case people complained about.
    pub video_rollbacks: u64,
    /// The cost of the preview compose (morpher-event-grid-cost, D1): the last frame and the
    /// average of the last second, in ms; the sum and count of the running second.
    pub compose_ms_last: f32,
    pub compose_ms_avg: f32,
    compose_sum_ns: u64,
    compose_n: u32,
    /// what a UI frame cost by stage over the last sample (ui-frame-cost), and the totals then
    pub frame_ms: Option<[f32; crate::frame_cost::Stage::ALL.len()]>,
    frame_cost_was: (u64, [u64; crate::frame_cost::Stage::ALL.len()]),
    pub diag_open: bool,
    /// When the graphs last took a sample: one resuming after a longer still stretch marks a break column first.
    pub last_push: Option<std::time::Instant>,
    /// The load watch has this app's player for its notes (telemetry-journal D4).
    probe_set: bool,
    /// The telemetry journal's tail as the Diagnostics pane shows it, refreshed when the journal's
    /// generation moves (not per frame: invariant 12).
    pub journal_view: Vec<(crate::tele_journal::Kind, String)>,
    journal_gen: Option<u64>,
    /// "Clear" hides what came before this moment; the file keeps it.
    journal_cleared: i64,
    /// The note of the next mark.
    pub mark_note: String,
    /// The playback in progress, for its summary in the journal: when it started and the counters
    /// then (shown frames, skipped cells, rollbacks, render and callback underruns).
    play: Option<(std::time::Instant, [u64; 5])>,
    /// What the instruments above the graphs took last frame (the window's split, D5).
    diag_used: f32,

    /// The process's resident memory and when it was read (frames-cache-growth): the status bar and
    /// Diagnostics read it at most once a second, and only in frames that are drawn anyway.
    resident: (Option<std::time::Instant>, Option<u64>),
}

impl PerfState {
    /// The process's resident memory, read again when the last reading is a second old.
    pub fn resident(&mut self) -> Option<u64> {
        if self.resident.0.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
            self.resident = (Some(std::time::Instant::now()), kt_time::mem::resident());
        }
        self.resident.1
    }
}

impl PerfState {
    fn new() -> PerfState {
        use crate::graphs::{Axis, RollingGraph};
        PerfState {
            quality: RollingGraph::new(
                k::perf::GRAPH_QUALITY,
                Axis::Percent,
                vec![
                    ("FPS", egui::Color32::from_rgb(120, 230, 90), 120.0),
                    // honest video fps: the NEW frames shown (item 1, v1.4;
                    // “FPS” is the UI frame rate and says nothing about the video)
                    ("V-fps", egui::Color32::from_rgb(255, 145, 80), 120.0),
                    ("A-hit", egui::Color32::from_rgb(114, 214, 255), 100.0),
                    ("V-hit", egui::Color32::from_rgb(240, 190, 70), 100.0),
                ],
            ),
            // FFmpeg activity: a port of v1's “avcpp Activity” (the same 5 series
            // and colors), but driven by LIVE counters of kt-ffmpeg::iostats
            decode: RollingGraph::new(
                k::perf::GRAPH_DECODE,
                Axis::LinearAuto,
                vec![
                    ("Total", egui::Color32::from_rgb(255, 145, 80), 10_000.0),
                    ("Open", egui::Color32::from_rgb(255, 205, 105), 500.0),
                    ("Read", egui::Color32::from_rgb(244, 99, 99), 10_000.0),
                    ("V-dec", egui::Color32::from_rgb(95, 209, 155), 1500.0),
                    ("A-dec", egui::Color32::from_rgb(130, 173, 255), 1500.0),
                ],
            ),
            churn: RollingGraph::new(
                k::perf::GRAPH_CHURN,
                Axis::LinearAuto,
                vec![
                    ("evict", egui::Color32::from_rgb(255, 160, 120), 2000.0),
                    ("miss", egui::Color32::from_rgb(200, 160, 255), 2000.0),
                    // the most valuable v1 metric: evicted BEFORE the first read
                    ("no-read", egui::Color32::from_rgb(255, 90, 90), 2000.0),
                ],
            ),
            // the disk tiers (cache-graphs D2): frames and mix restored and missed per second, the prerender's encode in ms
            // a frame. Five series, a graph's pinned legends at its floor: the folder's MB/s read and written are in its line
            disk: RollingGraph::new(
                k::perf::GRAPH_DISK,
                Axis::LinearAuto,
                vec![
                    ("F-hit", egui::Color32::from_rgb(240, 190, 70), 60.0),
                    ("F-miss", egui::Color32::from_rgb(200, 160, 255), 60.0),
                    ("V-enc", egui::Color32::from_rgb(255, 145, 80), 40.0),
                    ("M-hit", egui::Color32::from_rgb(114, 214, 255), 60.0),
                    ("M-miss", egui::Color32::from_rgb(130, 173, 255), 60.0),
                ],
            ),
            last_disk: Default::default(),
            disk_push: None,
            disk_text: String::new(),
            last_sample: std::time::Instant::now(),
            samples: 0,
            last_cache: Default::default(),
            last_decode: (0, 0),
            last_io: (0, 0),
            frames: 0,
            video_frames_shown: 0,
            compose_ms_last: 0.0,
            compose_ms_avg: 0.0,
            compose_sum_ns: 0,
            compose_n: 0,
            frame_ms: None,
            frame_cost_was: crate::frame_cost::totals(),
            vfps: 0.0,
            last_video_shown: 0,
            video_cells_skipped: 0,
            video_rollbacks: 0,
            diag_open: false,
            last_push: None,
            resident: (None, None),
            probe_set: false,
            journal_view: Vec::new(),
            journal_gen: None,
            journal_cleared: i64::MIN,
            mark_note: String::new(),
            play: None,
            diag_used: 300.0,
        }
    }

}

/// hh:mm:ss without a chrono dependency.
/// Autosave file of an unnamed project (port of v1
/// defaultAutosaveProjectPath: ~/.local/share/kinetren/).
/// Found unsaved work: the file, the time, and the project it
/// belongs to (`None` — work whose project had no name).
#[derive(Clone, Debug)]
pub struct RecoveryCandidate {
    pub path: PathBuf,
    pub mtime: std::time::SystemTime,
    pub for_project: Option<PathBuf>,
}

/// Collect everything the program did not manage to hand to the user (item 353).
///
/// Selection is by TIME, not by fact of existence. A scenario that before R.49
/// was not covered by anything: open project A → “New” → an hour of work → crash.
/// `last_project` pointed to A, the program obediently opened A, and said nothing about the hour
/// — because it looked only at `last_project` and
/// only at the moment when it was absent.
///
/// Project recovery is offered only if it is STRICTLY newer than the project itself
/// otherwise, after a normal Ctrl+S, the program would offer to “restore”
/// what already lies in the file. Unnamed work has nothing to compare against —
/// it is always offered until the user takes or deletes it.
pub fn recovery_candidates(project: Option<&Path>) -> Vec<RecoveryCandidate> {
    recovery_candidates_at(project, &autosave_path())
}

/// The same with an explicitly named file of unnamed work. A seam for the sake of tests: the data directory
/// is one per process, and tests run in parallel — swapping the environment variable
/// would break neighbours.
pub fn recovery_candidates_at(project: Option<&Path>, anon: &Path) -> Vec<RecoveryCandidate> {
    let mut out: Vec<RecoveryCandidate> = Vec::new();
    let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();

    if let Some(proj) = project {
        let base = recovery_path_for(Some(proj));
        let stem = recovery_stem(&base);
        let proj_time = mtime(proj);
        if let Some(dir) = base.parent()
            && let Ok(rd) = std::fs::read_dir(dir)
        {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                // both `<name>.recovery.kt` itself and the files of second copies
                // `<name>.recovery.kt.<pid>.kt`
                if !name.starts_with(&stem) || !is_recovery_name(&name) {
                    continue;
                }
                let path = e.path();
                let Some(t) = mtime(&path) else { continue };
                if proj_time.is_some_and(|pt| t <= pt) {
                    continue; // project is newer — nothing to restore
                }
                out.push(RecoveryCandidate { path, mtime: t, for_project: Some(proj.into()) });
            }
        }
    }

    // unnamed work — in the data directory
    let stem = recovery_stem(anon);
    if let Some(dir) = anon.parent()
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with(&stem) || !is_recovery_name(&name) {
                continue;
            }
            let path = e.path();
            let Some(t) = mtime(&path) else { continue };
            out.push(RecoveryCandidate { path, mtime: t, for_project: None });
        }
    }

    // newer — on top: the one worked on last is offered first
    out.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.path.cmp(&b.path)));
    out
}

/// The project file extension, with the dot — recovery files end with it too.
const RECOVERY_EXT: &str = ".ktren";
/// The former build's recovery files end with the former extension: still offered (project-extension-ktren D3).
const FORMER_RECOVERY_EXT: &str = ".kt";
/// Default name in the save dialog of an unnamed project.
const UNTITLED_PROJECT: &str = concat!("untitled", ".ktren");
const _: () = assert!(RECOVERY_EXT.len() == kt_model::project_file::EXTENSION.len() + 1);
const _: () = assert!(UNTITLED_PROJECT.len() == "untitled".len() + RECOVERY_EXT.len());

/// A recovery file's name without its extension: the former build's (`.kt`) and this build's (`.ktren`) files of
/// one project share it.
fn recovery_stem(base: &Path) -> String {
    let name = base.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    name.strip_suffix(RECOVERY_EXT).map(str::to_string).unwrap_or(name)
}

/// A recovery file of this build or of the former one (a crash before the update is recoverable after it).
fn is_recovery_name(name: &str) -> bool {
    name.ends_with(RECOVERY_EXT) || name.ends_with(FORMER_RECOVERY_EXT)
}

/// Recovery file for this project: `<full name>.recovery.ktren`
/// NEXT TO the project, of the SAME format as the project (R.70: writing megabytes
/// of the exchange format every half minute — both a delay and a loss window).
/// The suffix is appended to the FULL name, rather than replacing the extension (lesson
/// t150: `film.kt` and `film.mp4.kt` must give different names, otherwise one
/// project overwrites another's recovery).
/// An unnamed project is recovered in the data directory: there is no
/// directory next to it yet.
pub fn recovery_path_for(project: Option<&Path>) -> PathBuf {
    match project {
        Some(p) => {
            let mut name = p.file_name().unwrap_or_default().to_os_string();
            name.push(".recovery");
            name.push(RECOVERY_EXT);
            p.with_file_name(name)
        }
        None => autosave_path(),
    }
}

pub fn autosave_path() -> PathBuf {
    crate::journal::data_dir().join(format!("autosave-project{RECOVERY_EXT}"))
}

/// Project write: first to a temporary file next to it, then a rename.
/// A direct overwrite of the live file on a power loss or error midway
/// left the user with a truncated project.
/// Project write UNDER A GUARD (R.32): `rev` — the model revision carried by
/// `json`. If a snapshot NEWER than it (`*guard > rev`) has already landed on disk —
/// we do not write at all and return `Ok(false)`: otherwise the background autosave
/// would overwrite a more recent Ctrl+S with its stale snapshot, and the user's
/// edits were lost (the race was found by the live scenarios).
/// What the write attempt ended with (R.49, item 350).
///
/// Previously this returned a `bool`, and all three callers did
/// `.map(|_| ())` — “already newer on disk, I did not write” became
/// indistinguishable from “written”. The consequence for Ctrl+S: the asterisk went out,
/// “saved” was printed, and the recovery file was DELETED. The type removes this
/// branch: the three callers have three different answers, and one cannot be forgotten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveOutcome {
    /// Written. `dir_synced == false` — the file is in place, but the directory
    /// could not be synced (exFAT, network share, non-unix).
    Wrote { dir_synced: bool },
    /// A newer snapshot is already on disk — did not write at all.
    SkippedNewerOnDisk,
}

/// A media gesture waiting for its file (one-scheduler, row 148).
pub struct MediaAsk {
    answer: kt_time::sched::Answer<MediaDone>,
    then: MediaThen,
}

impl MediaAsk {
    /// An opened project's source load (tests).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn is_load(&self) -> bool {
        matches!(self.then, MediaThen::Load)
    }
}

/// What lands when the file answers.
enum MediaThen {
    /// `sync_media_sources`: note the lengths and the errors.
    Sync,
    /// `add_media_clip_at`: the media, its clips and its source.
    /// `ends`: `at` is where the clip ENDS (Alt+Shift over a track: its end at the playhead); its start is known once
    /// the file opened
    AddClip { path: String, resolved: String, at: Tick, lane_hint: Option<(ClipKind, u32)>, ends: bool },
    /// `place_media_at`: the clips.
    Place { media_id: MediaId, path: String, at: Tick, lane_hint: Option<(ClipKind, u32)>, how: crate::place_ui::PlaceHow },
    /// `poll_returned_sources`: the files that came back.
    Returned,
    /// `load_sources`: an opened project's sources (row 270).
    Load,
}

/// What the media lane answers.
/// "Decoding on the card: 3 files; on the processor: 1 (why)".
pub(crate) fn decoding_line(now: &[(String, Result<String, String>)]) -> String {
    if !kt_media::ffmpeg::decode_device() {
        return match kt_media::ffmpeg::decode_device_env() {
            Some(false) => tr(k::perf::DECODING_OFF_ENV).to_string(),
            _ => tr(k::perf::DECODING_OFF).to_string(),
        };
    }
    let mut why: Vec<&str> = now.iter().filter_map(|(_, by)| by.as_ref().err().map(String::as_str)).collect();
    let cpu = why.len();
    let card = now.len() - cpu;
    why.sort_unstable();
    why.dedup();
    match cpu {
        0 => crate::tf!(k::perf::DECODING_CARD, card),
        _ => crate::tf!(k::perf::DECODING, card, cpu, why.join("; ")),
    }
}

enum MediaDone {
    Synced(Vec<(MediaId, Option<Tick>, Option<String>)>),
    Opened(Result<Box<dyn kt_media::MediaSource>, String>),
    Info(Result<kt_media::MediaInfo, String>),
    Returned(Vec<(MediaId, String, String)>),
    /// Per source: its id, label, the error of a placeholder, its length.
    Loaded(Vec<(MediaId, String, Option<String>, Tick)>),
}

/// A project file read on the media lane (scheduler-followups D3).
pub struct Opening {
    path: PathBuf,
    then: OpenThen,
    answer: kt_time::sched::Answer<Result<String, String>>,
}

/// What a read project file becomes.
pub(crate) enum OpenThen {
    /// File › Open, a dropped project: the app, its lock.
    Open,
    /// A recent card or a start tile: the same, and the welcome window closes.
    Recent,
    /// The live rig's open (R.68): the replaced project leaves no recovery behind.
    Rig,
    /// A lesson's copy (written first when asked), then the lesson's state.
    Lesson(u32),
    /// File › Import older…
    Import,
    /// A dropped project inserted as a composition.
    Insert(Option<(Tick, (ClipKind, u32))>),
    /// A recovery file restored into the editor.
    Recovery(RecoveryCandidate),
}

/// Release a closed project off the UI thread (scheduler-followups D4, row 270): its player joins
/// the build, render and prefetch threads and each decoder's last span, and its recovery write (an
/// unsaved project the rig leaves) is a write. A thread of its own, not a lane: a decoder's last
/// span takes as long as the disk likes, and the next open's media job must not wait behind it.
fn release(old: KtApp) {
    let spawned = std::thread::Builder::new().name("app-drop".into()).spawn(move || drop(old));
    if let Err(e) = spawned {
        // no thread to be had: the release stands here, as it did before
        crate::journal::log("WARN", &format!("the closed project was released on the UI thread: {e}"));
    }
}

/// The media gestures' lane: class `Answer` (the person waits for the clip), one open at a time
/// in the order asked.
pub(crate) fn media_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("media", kt_time::sched::Class::Answer))
}

/// A Ctrl+S in flight (one-scheduler).
pub struct Saving {
    path: PathBuf,
    rev: u64,
    /// The view state the file holds: a bin or view edit made while it was written is not in it
    /// (`dirty_ui` moves no `model_rev`; class-walk-revision).
    ui: kt_model::UiState,
    answer: kt_time::sched::Answer<std::io::Result<SaveOutcome>>,
}

/// The lock's own lane: nothing a person opens stands in front of a claim.
pub(crate) fn claim_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("project-lock", kt_time::sched::Class::Answer))
}

/// A claim on its way.
/// What is left of a save's wait for the lock's answer. A test's mark stands for a bound that ran out
/// (`LockAsk::past_bound`); it is read under `cfg(test)`, where the field is compiled.
fn lock_left(ask: &LockAsk) -> std::time::Duration {
    #[cfg(test)]
    if ask.past_bound {
        return std::time::Duration::ZERO;
    }
    LOCK_WAIT.saturating_sub(ask.since.elapsed())
}

pub(crate) struct LockAsk {
    answer: kt_time::sched::Answer<crate::project_lock::LockState>,
    path: PathBuf,
    pub(crate) since: std::time::Instant,
    /// A save went on without the answer: the next ones do not wait for it.
    waived: bool,
    /// A test's: the ask counts as one whose whole bound ran out (disk_tests t3731, t3738). A machine up for
    /// less than the test's `LOCK_WAIT` has no instant that old to stand in `since`.
    #[cfg(test)]
    pub(crate) past_bound: bool,
}

/// A save waits for its project's lock this long (a Save As on a disk that stands), then goes on as the
/// owner's. Under test it is the test's bound, as `ANSWER_GRACE` and `CLOSE_WAIT` are: no frame of a loaded
/// run takes past it, and a test that wants the "does not answer" branch sets `since` by hand (disk_tests t3731).
pub(crate) const LOCK_WAIT: std::time::Duration =
    if cfg!(test) { kt_time::TEST_WAIT } else { std::time::Duration::from_secs(10) };

/// How long the UI thread waits for a job's answer inside the frame that asked (one-scheduler):
/// a small save lands in the same frame, a slow disk in a later one. The harness waits the
/// test's bound, so a test reads the file right after `save()` (as `COMPOSE_GRACE` composes in
/// its frame).
pub(crate) const ANSWER_GRACE: std::time::Duration =
    if cfg!(test) { kt_time::TEST_WAIT } else { std::time::Duration::from_millis(3) };

thread_local! {
    /// The UI thread's own grace for a save's answer, when set (save-then-act tests): the harness
    /// waits `ANSWER_GRACE` = the test's bound, so a save always landed inside `save()` there and
    /// a caller that acted on the flags right after it was green; zero makes the harness meet the
    /// live program's later frame.
    static SAVE_GRACE: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

thread_local! {
    /// The same for a project's open and its sources (scheduler-followups tests): zero makes the
    /// harness meet the live program's later frame, the load in flight.
    static MEDIA_GRACE: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn media_grace() -> std::time::Duration {
    MEDIA_GRACE.with(|g| g.get()).unwrap_or(ANSWER_GRACE)
}

/// Set this thread's grace for an open's and its sources' answers (`None` — `ANSWER_GRACE`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn set_media_grace(d: Option<std::time::Duration>) {
    MEDIA_GRACE.with(|g| g.set(d));
}

/// A test seam: an opened project's source load waits while this is held (zero in the product).
static LOAD_HOLD: (std::sync::Mutex<bool>, std::sync::Condvar) = (std::sync::Mutex::new(false), std::sync::Condvar::new());
static LOAD_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn hold_loads_for_tests(on: bool) {
    LOAD_HELD.store(on, std::sync::atomic::Ordering::Release);
    *LOAD_HOLD.0.lock().unwrap() = on;
    LOAD_HOLD.1.notify_all();
}

fn wait_load_hold() {
    if !LOAD_HELD.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    let mut g = LOAD_HOLD.0.lock().unwrap();
    while *g {
        g = LOAD_HOLD.1.wait(g).unwrap();
    }
}

fn save_grace() -> std::time::Duration {
    SAVE_GRACE.with(|g| g.get()).unwrap_or(ANSWER_GRACE)
}

/// Set this thread's grace for a save's answer (`None` — `ANSWER_GRACE`). Tests only.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn set_save_grace(d: Option<std::time::Duration>) {
    SAVE_GRACE.with(|g| g.set(d));
}

/// Ctrl+S's lane: class `Answer`, so it never waits behind background work or for playback.
pub(crate) fn save_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("save", kt_time::sched::Class::Answer))
}

/// The autosave's lane: class `Background`, it waits out playback and an export.
fn autosave_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("autosave", kt_time::sched::Class::Background))
}

/// The insurance autosave's lane (found-defects 513): class `Answer`, no vote holds it — an autosave
/// due after two intervals of playback reaches the recovery file while playing. One write a minute on
/// a pool worker, never the audio or the UI thread.
fn autosave_insurance_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("autosave-insurance", kt_time::sched::Class::Answer))
}

/// An autosave's write, taken by the first lane that starts it.
pub type AutosaveBody = std::sync::Arc<std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>>;

fn post_autosave(lane: &kt_time::sched::LaneRef, body: &AutosaveBody) {
    let body = body.clone();
    lane.post(move |_| {
        let f = body.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(f) = f {
            f();
        }
    });
}

pub fn write_project_guarded(
    guard: &std::sync::Mutex<u64>,
    path: &std::path::Path,
    rev: u64,
    json: &str,
) -> std::io::Result<SaveOutcome> {
    // A poisoned mutex is no reason not to save: the thread that panicked under it
    // left only a number (the last written revision), and it is intact
    // (item 354 — in `Drop` any panic would mean an abort).
    let mut last = guard.lock().unwrap_or_else(|e| e.into_inner());
    if *last > rev {
        return Ok(SaveOutcome::SkippedNewerOnDisk);
    }
    let _w = kt_time::block::wait(kt_time::block::kind::FSYNC);
    // a removal asked before this write is of an older file (`disk::remove_recovery`)
    crate::disk::written(path);
    let w = kt_otio::write_atomic(path, json)?;
    *last = rev;
    Ok(SaveOutcome::Wrote { dir_synced: w.dir_synced })
}

/// A thin wrapper over the single home of atomic writes (R.49, item 349):
/// the write itself, the fsync of the file and of the directory live in kt-otio, because kt-cli
/// goes there too — there is no second writer of the project file in the tree.
pub fn write_project_atomic(path: &std::path::Path, json: &str) -> std::io::Result<()> {
    kt_otio::write_atomic(path, json).map(|_| ())
}

/// The system file-picker dialog — ONE place (R.67). In the virtual
/// screen of live scenarios there is no portable dialog (rfd on Linux goes to
/// xdg-portal, which does not exist in Xvfb, and silently returns “nothing”), so
/// `KT_FILE_PICK=<path>` substitutes the dialog's answer: the menu item is
/// still clicked for real, and the file choice itself is the only thing that
/// a scenario cannot do by hand as a person would.
pub(crate) fn pick_file(title: &str, filter: &str, exts: &[&str]) -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("KT_FILE_PICK") {
        return Some(std::path::PathBuf::from(p));
    }
    rfd::FileDialog::new().set_title(title).add_filter(filter, exts).pick_file()
}

/// The FOLDER dialog — the same `KT_FILE_PICK` seam as `pick_file`.
pub(crate) fn pick_folder(title: &str) -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("KT_FILE_PICK") {
        return Some(std::path::PathBuf::from(p));
    }
    rfd::FileDialog::new().set_title(title).pick_folder()
}

/// The SAVE dialog — the same `KT_FILE_PICK` seam as `pick_file`:
/// the virtual screen of live scenarios has no dialog, while the menu item
/// is clicked for real. `hint` — where and under what name to suggest it
/// (after importing `film.otio` — `film.ktren` next to it).
pub(crate) fn pick_save(
    title: &str,
    filter: &str,
    exts: &[&str],
    hint: Option<&Path>,
    default_name: &str,
) -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("KT_FILE_PICK") {
        return Some(std::path::PathBuf::from(p));
    }
    let mut d = rfd::FileDialog::new().set_title(title).add_filter(filter, exts);
    match hint {
        Some(h) => {
            if let Some(dir) = h.parent() {
                d = d.set_directory(dir);
            }
            d = d.set_file_name(h.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| default_name.into()));
        }
        None => d = d.set_file_name(default_name),
    }
    d.save_file()
}

/// The text of the project file (R.70): the model as line-by-line JSON plus foreign
/// passthrough as a separate field, when there is one. The only place where
/// a document turns into the bytes of the project file: Ctrl+S, autosave and `Drop`
/// go here; kt-cli goes to the same function in kt-model.
pub fn project_text_of(
    project: &Project,
    retained: &kt_otio::Retained,
    base_dir: Option<&Path>,
) -> String {
    let otio = (!retained.is_empty()).then(|| retained.to_json());
    // in the file, media paths are RELATIVE to it (t797): the project moves
    // together with its material; in memory they are absolute (see `load_project_file`)
    let mut project = project.clone();
    kt_otio::relativize_project_media(&mut project, base_dir);
    kt_model::project_file::to_text(&project, otio.as_ref())
}

/// Reading a PROJECT file from disk for open() (R.70): only its own format.
/// Exchange and legacy files are rejected with the name of the import item (rule 19),
/// a file of a future version — with its version number and without a partial read.
/// Read and parse a project file at once (tests; the UI reads on the media lane).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn load_project_file(
    path: &Path,
) -> Result<(Project, kt_otio::Retained, Vec<String>), String> {
    parse_project_text(path, read_project_text(path)?)
}

/// Read a project file. Counted as a file open on a thread that must not wait (one-scheduler):
/// the UI's open paths read it on the media lane (scheduler-followups D3).
pub(crate) fn read_project_text(path: &Path) -> Result<String, String> {
    let _w = kt_time::block::wait(kt_time::block::kind::FILE_OPEN);
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

/// Parse a project file's text (CPU only: the media paths resolve against its folder by text).
pub(crate) fn parse_project_text(
    path: &Path,
    text: String,
) -> Result<(Project, kt_otio::Retained, Vec<String>), String> {
    // An empty file is not “broken JSON” but a known outcome of a power loss before
    // R.49: the rename reached the journal before the data. The raw serde string
    // (“EOF while parsing a value at line 1 column 0”) says nothing about this,
    // while the user needs to understand what to look for nearby — the recovery file —
    // rather than fix the syntax.
    if text.trim().is_empty() {
        return Err(crate::tf!(k::msg::PROJECT_FILE_EMPTY, path.display().to_string()));
    }
    use kt_model::project_file::{FileKind, ProjectFileError, from_text};
    match from_text(&text) {
        Ok(file) => {
            let retained = match file.otio {
                Some(v) => kt_otio::Retained::from_json(&v).map_err(|e| e.to_string())?,
                None => kt_otio::Retained::default(),
            };
            let mut project = file.project;
            kt_otio::resolve_project_media(&mut project, path.parent());
            Ok((project, retained, Vec::new()))
        }
        Err(ProjectFileError::NotOurs { looks_like: Some(FileKind::Otio) }) => {
            // an exchange file is not a project; its door is import, by the item name
            Err(crate::tf!(
                k::msg::OTIO_IMPORT_ONLY,
                path.display().to_string(),
                tr(k::menu::file::IMPORT_OLDER)
            ))
        }
        Err(ProjectFileError::NotOurs { looks_like: Some(FileKind::LegacyKtproj) }) => {
            Err(crate::tf!(k::msg::KTPROJ_IMPORT_ONLY, tr(k::menu::file::IMPORT_OLDER)))
        }
        Err(ProjectFileError::NotOurs { looks_like: Some(FileKind::FormerName) }) => {
            // saved before the rename to Kinetren: the import door renames
            // the root key (R.67 — the reader is not taught old forms)
            Err(crate::tf!(
                k::msg::FORMER_NAME_IMPORT_ONLY,
                path.display().to_string(),
                tr(k::menu::file::IMPORT_OLDER)
            ))
        }
        Err(ProjectFileError::OldForm { what }) => {
            // a row a breaking change removed: the import door turns it into the current form (R.67)
            Err(crate::tf!(
                k::msg::OLD_FORM_IMPORT_ONLY,
                path.display().to_string(),
                what,
                tr(k::menu::file::IMPORT_OLDER)
            ))
        }
        Err(ProjectFileError::TooNew { version }) => {
            Err(crate::tf!(k::msg::PROJECT_TOO_NEW, version))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// The journal pane keeps at least this many lines on screen, at any window height.
const JOURNAL_MIN_LINES: f32 = 6.0;
/// The floor of each Diagnostics graph.
const GRAPH_MIN_H: f32 = 64.0;
/// The Diagnostics graphs: quality, decode, churn and the disk caches (cache-graphs D2).
const GRAPHS: usize = 4;
/// The records the pane lists (the file keeps all).
const JOURNAL_SHOWN: usize = 400;

/// A journal line as the pane shows it: the time of day and the record, without the date, the
/// zone and the process offset (`2026-11-07 14:03:12.345+03:00  +12.345  ACT    …`).
fn journal_display(line: &str) -> String {
    let time = line.get(11..23).unwrap_or("");
    let rest = line.split_once("  +").and_then(|(_, r)| r.split_once("  ")).map_or(line, |(_, r)| r);
    format!("{time}  {rest}")
}

/// hh:mm:ss of the person's clock: it was UTC without saying so (telemetry-journal), three hours
/// off the clock on his wall.
fn chrono_like_now() -> String {
    crate::journal::stamp_of(std::time::SystemTime::now())[11..19].to_string()
}

impl KtApp {
    /// Metrics sampler every 500 ms (port of performanceTimer).
    fn sample_perf(&mut self) {
        if !self.perf.probe_set {
            // the load watch raises the problem notes from this player, at their second (D4)
            self.perf.probe_set = true;
            crate::load_watch::watch(crate::load_watch::PlayerProbe {
                cache: self.player.cache.clone(),
                transport: self.player.transport.clone(),
                offline: self.offline.clone(),
                underruns: self.player.underruns.clone(),
                audio: Some(self.player.shared.clone()),
                backend: Box::new(self.player.backend_probe()),
            });
        }
        self.perf.frames += 1;
        let dt = self.perf.last_sample.elapsed().as_secs_f32();
        if dt < 0.5 {
            return;
        }
        self.perf.last_sample = std::time::Instant::now();
        self.perf.samples += 1;
        let ord = std::sync::atomic::Ordering::Relaxed;
        if self.perf.diag_open {
            self.sample_copies();
        }

        // saturating: recreating the player zeroes the counters of the new cache,
        // while perf.last_* holds the cumulatives of the old one — a bare subtraction gave
        // a u64 wrap and “10870945131100372992 evictions/s” (item 24)
        let cache = self.player.cache.stats();
        let lc = self.perf.last_cache;
        let d_ah = cache.audio_hits.saturating_sub(lc.audio_hits);
        let d_am = cache.audio_misses.saturating_sub(lc.audio_misses);
        let d_vh = cache.video_hits.saturating_sub(lc.video_hits);
        let d_vm = cache.video_misses.saturating_sub(lc.video_misses);
        let d_ev = cache.evictions.saturating_sub(lc.evictions);
        self.perf.last_cache = cache;

        let a_dec = self.player.decode_stats.audio_decodes.load(ord);
        let v_dec = self.player.decode_stats.video_decodes.load(ord);
        let (la, lv) = self.perf.last_decode;
        self.perf.last_decode = (a_dec, v_dec);
        // FFmpeg activity: opens (demux + decoders, incl. reopen on seek) and
        // packets read (port of v1's avcpp open/read)
        let (opens, reads) = kt_media::ffmpeg::io_stats();
        let (lo, lr) = self.perf.last_io;
        self.perf.last_io = (opens, reads);

        let fps = self.perf.frames as f32 / dt;
        self.perf.frames = 0;
        let a_hit =
            if d_ah + d_am > 0 { d_ah as f32 / (d_ah + d_am) as f32 * 100.0 } else { 100.0 };
        let v_hit =
            if d_vh + d_vm > 0 { d_vh as f32 / (d_vh + d_vm) as f32 * 100.0 } else { 100.0 };
        let v_fps = self.perf.video_second(dt); // item 23, round 7: the toolbar timecode
        // the compose average of this second; an idle second (no compose) keeps the last one
        if self.perf.compose_n > 0 {
            self.perf.compose_ms_avg =
                self.perf.compose_sum_ns as f32 / self.perf.compose_n as f32 / 1e6;
            self.perf.compose_sum_ns = 0;
            self.perf.compose_n = 0;
        }
        // the frame's cost by stage; a second with no frame keeps the last one
        let cost = crate::frame_cost::totals();
        if let Some(ms) = crate::frame_cost::per_frame(&self.perf.frame_cost_was, &cost) {
            self.perf.frame_ms = Some(ms);
        }
        self.perf.frame_cost_was = cost;
        let quality = [fps.min(120.0), v_fps.min(120.0), a_hit, v_hit];
        let (r_open, r_read) =
            (opens.saturating_sub(lo) as f32 / dt, reads.saturating_sub(lr) as f32 / dt);
        let (r_vdec, r_adec) =
            (v_dec.saturating_sub(lv) as f32 / dt, a_dec.saturating_sub(la) as f32 / dt);
        let decode = [r_open + r_read + r_vdec + r_adec, r_open, r_read, r_vdec, r_adec];
        let d_unused = cache.unused_evictions.saturating_sub(lc.unused_evictions);
        let churn = [d_ev as f32 / dt, (d_am + d_vm) as f32 / dt, d_unused as f32 / dt];
        // a sample that repeats the last adds no column to any graph (hover-rest-2): the three keep one time axis, and a
        // still program's graphs stand still
        if !(self.perf.quality.is_last(&quality) && self.perf.decode.is_last(&decode) && self.perf.churn.is_last(&churn)) {
            // three sample periods with no column: the rest shows as a break, the runs are not joined (spec-features' A2)
            if self.perf.last_push.is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(1500)) {
                self.perf.quality.push_gap();
                self.perf.decode.push_gap();
                self.perf.churn.push_gap();
            }
            self.perf.last_push = Some(std::time::Instant::now());
            self.perf.quality.push(&quality);
            self.perf.decode.push(&decode);
            self.perf.churn.push(&churn);
        }

        self.sample_disk(dt);

        // the problem notes are the load watch's now: raised at the second they happen, into the
        // telemetry journal (telemetry-journal D4); underruns come from the playback black box
    }

    /// The disk caches' second (cache-graphs D2): deltas of the tiers' counts, only while Diagnostics is open; closed, the
    /// counts are only remembered, so the first sample after an opening is not the whole closed stretch.
    fn sample_disk(&mut self, dt: f32) {
        let now = self.player.disk_counts();
        let was = std::mem::replace(&mut self.perf.last_disk, now);
        if !self.perf.diag_open {
            return;
        }
        let per_s = |a: u64, b: u64| a.saturating_sub(b) as f32 / dt;
        let stored = now.f_stored.saturating_sub(was.f_stored);
        // the encoder's ms per frame written in this second: its pushes and the segment's finish over its frames
        let v_enc = if stored > 0 { now.enc_ns.saturating_sub(was.enc_ns) as f32 / stored as f32 / 1e6 } else { 0.0 };
        let mb = (1u64 << 20) as f32;
        let disk = [
            per_s(now.f_hit, was.f_hit),
            per_s(now.f_miss, was.f_miss),
            v_enc,
            per_s(now.m_hit, was.m_hit),
            per_s(now.m_miss, was.m_miss),
        ];
        let io = (per_s(now.read_bytes, was.read_bytes) / mb, per_s(now.write_bytes, was.write_bytes) / mb);
        if !self.perf.disk.is_last(&disk) {
            if self.perf.disk_push.is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(1500)) {
                self.perf.disk.push_gap();
            }
            self.perf.disk_push = Some(std::time::Instant::now());
            self.perf.disk.push(&disk);
        }
        self.perf.disk_text = self.disk_cache_text(io);
    }

    /// The load watch's last second: who held the processor, what ran, and the file with the
    /// last quarter of an hour (idle-cpu).
    fn draw_load_section(&mut self, ui: &mut egui::Ui) {
        use kt_time::work::Work;
        let name = |w: Work| match w {
            Work::UiFrame => tr(k::perf::work::UI_FRAMES),
            Work::Composite => tr(k::perf::work::COMPOSITES),
            Work::DeviceSubmit => tr(k::perf::work::DEVICE_SUBMITS),
            Work::DecodeRequest => tr(k::perf::work::DECODE_REQUESTS),
            Work::Decoded => tr(k::perf::work::DECODED),
            Work::PrefetchPass => tr(k::perf::work::PREFETCH_PASSES),
            Work::AudioRender => tr(k::perf::work::AUDIO_RENDERS),
            Work::ThumbOrder => tr(k::perf::work::THUMB_ORDERS),
            Work::FxThumb => tr(k::perf::work::FX_THUMBS),
            Work::ReelJob => tr(k::perf::work::REEL_JOBS),
            Work::EventPass => tr(k::perf::work::EVENT_PASSES),
            Work::ModelEdit => tr(k::perf::work::MODEL_EDITS),
            Work::ProjectSwap => tr(k::perf::work::PROJECT_SWAPS),
            Work::EngineBuild => tr(k::perf::work::ENGINE_BUILDS),
            Work::MixReplay => tr(k::perf::work::MIX_REPLAYS),
            Work::CompositeReplay => tr(k::perf::work::COMPOSITE_REPLAYS),
            Work::SchedJob => tr(k::perf::work::SCHED_JOBS),
            Work::EventFingerprint => tr(k::perf::work::EVENT_FINGERPRINTS),
            // the wand's pass counts in words, as the kinds beside them (wand-follow D9.10; the orchestrator's W1 of s5: a person read
            // `wand_reel_frames 19` beside translated words)
            Work::WandFile => tr(k::perf::work::WAND_FILE_FRAMES),
            Work::WandReel => tr(k::perf::work::WAND_REEL_FRAMES),
            Work::WandBuild => tr(k::perf::work::WAND_BUILDS),
        };
        if let Some(s) = crate::load_watch::last() {
            let cpu = format!("{:.0}", s.cpu);
            if s.at_rest() {
                ui.weak(crate::tf!(k::perf::LOAD_REST, cpu));
            } else {
                let who: Vec<String> = s.threads.iter().map(|(n, p)| format!("{n} {p:.0}")).collect();
                ui.weak(crate::tf!(k::perf::LOAD_LINE, cpu, who.join(", ")));
            }
            let ran: Vec<String> = Work::ALL
                .iter()
                .zip(&s.work)
                .filter(|(_, n)| **n > 0)
                .map(|(w, n)| format!("{} {n}", name(*w)))
                .collect();
            if !ran.is_empty() {
                ui.weak(crate::tf!(k::perf::LOAD_WORK, ran.join(", ")));
            } else if s.uncounted() {
                ui.colored_label(ui.visuals().warn_fg_color, tr(k::perf::LOAD_UNCOUNTED));
            }
            // what each pass cost the device (gpu-pass-cost): the journal's GPU record, as it reads
            // wrapped: a pass list is longer than any window is wide, and the section truncates
            if let Some(g) = &s.gpu {
                ui.add(egui::Label::new(egui::RichText::new(crate::tf!(k::perf::LOAD_GPU, g.line())).weak()).wrap());
            }
        }
        // the structured trace's folder (load-report-into-trace): what a complaint hands over
        let r = ui.button(tr(k::perf::TRACE_FOLDER));
        crate::widgets::field_probe::note("diag.trace_folder", r.rect);
        let r = self.hint(r, tr(k::perf::TRACE_FOLDER_HINT));
        if r.clicked() {
            let dir = crate::journal::data_dir().join("trace");
            self.open_outside(&dir, true);
        }
    }

    /// A playback's summary in the telemetry journal when it stops: the honest numbers of the
    /// performance panel for exactly that playback (telemetry-journal). One bool compare a frame.
    fn journal_playback(&mut self, playing: bool) {
        if playing == self.perf.play.is_some() {
            return;
        }
        let ord = std::sync::atomic::Ordering::Relaxed;
        let now = [
            self.perf.video_frames_shown,
            self.perf.video_cells_skipped,
            self.perf.video_rollbacks,
            self.player.underruns.load(ord),
            self.player.shared.callback_underruns.load(ord),
        ];
        match self.perf.play.take() {
            None => self.perf.play = Some((std::time::Instant::now(), now)),
            Some((t0, was)) => {
                let secs = t0.elapsed().as_secs_f64();
                let d = |i: usize| now[i].saturating_sub(was[i]);
                crate::tele_journal::record(
                    crate::tele_journal::Kind::Play,
                    &format!(
                        "playback stopped after {secs:.1} s: V-fps {:.1}, new frames {}, skipped cells {}, rollbacks {}, underruns render {} / callback {} frames",
                        d(0) as f64 / secs.max(0.001),
                        d(0),
                        d(1),
                        d(2),
                        d(3),
                        d(4)
                    ),
                );
            }
        }
    }

    /// The person's mark of the moment (telemetry-journal): the key and the Diagnostics button, one
    /// body (rule 17).
    pub(crate) fn mark_moment(&mut self, note: &str) {
        let note = note.trim();
        crate::tele_journal::record(
            crate::tele_journal::Kind::Mark,
            if note.is_empty() { "the person marked this moment" } else { note },
        );
        // the bell and the status line say so; the journal already has the MARK
        let text = crate::tf!(k::msg::MOMENT_MARKED, chrono_like_now());
        self.push_notice(Severity::Info, text.clone());
        self.status = Some((text, std::time::Instant::now()));
    }

    /// The telemetry journal's tail in Diagnostics, outside the window's scroll (D5): its head row
    /// marks the moment and opens the folder.
    fn draw_journal_pane(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr(k::perf::LOG_TITLE)).strong());
            let w = (ui.available_width() * 0.3).max(80.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.perf.mark_note)
                    .hint_text(tr(k::perf::MARK_NOTE_HINT))
                    .desired_width(w),
            );
            crate::widgets::field_probe::note("diag.mark_note", field.rect);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let b = ui.button(tr(k::perf::MARK));
            crate::widgets::field_probe::note("diag.mark", b.rect);
            let b = self.hint_key(b, k::hint::MARK, crate::controls::Cmd::MarkMoment);
            if b.clicked() || enter {
                let note = std::mem::take(&mut self.perf.mark_note);
                self.mark_moment(&note);
            }
            let o = ui.button(tr(k::perf::OPEN_FOLDER));
            crate::widgets::field_probe::note("diag.open_folder", o.rect);
            let o = self.hint(o, tr(k::hint::OPEN_FOLDER));
            if o.clicked() {
                self.open_outside(&crate::journal::data_dir(), false);
            }
            if ui.button(tr(k::perf::LOG_CLEAR)).clicked() {
                self.perf.journal_cleared = crate::tele_journal::current().map_or(i64::MAX, |j| j.now().unix_ms);
                self.perf.journal_gen = None;
            }
        });
        let journal = crate::tele_journal::current();
        let gen_now = journal.as_ref().map(|j| j.generation());
        if gen_now != self.perf.journal_gen {
            self.perf.journal_gen = gen_now;
            let cleared = self.perf.journal_cleared;
            self.perf.journal_view = journal
                .map(|j| j.tail(JOURNAL_SHOWN))
                .unwrap_or_default()
                .iter()
                .filter(|r| r.at.unix_ms >= cleared)
                .map(|r| (r.kind, journal_display(&r.line)))
                .collect();
        }
        let log_rect = crate::widgets::window_log(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            let (warn, mark) = (ui.visuals().warn_fg_color, ui.visuals().selection.stroke.color);
            for (kind, line) in &self.perf.journal_view {
                use crate::tele_journal::Kind;
                let text = egui::RichText::new(line).monospace();
                // the person's own marks and the problems stand out of the stream
                match kind {
                    Kind::Mark => ui.label(text.color(mark).strong()),
                    Kind::Note => ui.label(text.color(warn)),
                    _ => ui.label(text),
                };
            }
            if self.perf.journal_view.is_empty() {
                ui.weak(tr(k::perf::LOG_EMPTY));
            }
            ui.clip_rect()
        });
        crate::widgets::field_probe::note("diag.log", log_rect);
    }

    fn draw_diagnostics(&mut self, ctx: &egui::Context) {
        crate::load_watch::diag_open(ctx, self.perf.diag_open);
        if !self.perf.diag_open {
            return;
        }
        let mut open = self.perf.diag_open;
        let default_h = (ctx.content_rect().height() - 60.0).clamp(320.0, 720.0);
        // egui has never laid this window out (no remembered size): its first frame is the
        // invisible sizing pass, in which the body may claim the height its floors need
        let first = egui::AreaState::load(ctx, egui::Id::new("kt_diag")).is_none();
        let shown = crate::window_shell::Shell::new(
            egui::Id::new("kt_diag"),
            tr(k::win::DIAG_TITLE),
            crate::window_shell::Kind::Tool,
        )
            .detachable("kt_diag")
            .stamp(self.perf.samples)
            // the default height follows the screen: a 720-point window on a 420-point screen put
            // its title (and the cross) above the top edge (t779)
            .size([640.0, default_h], [460.0, 320.0])
            .show(ctx, |ui| {
                // The body is two parts (telemetry-journal D5): the instruments scroll above, and
                // the telemetry journal holds the lower part OUTSIDE the scroll, so it is on screen at
                // every window height — the owner had to make the window taller to see the log at
                // all (kkt-26.11.07b line 17, found-defects 109).
                let body_top = ui.cursor().top();
                let body_h = ui.available_height();
                let body_h = if body_h.is_finite() { body_h } else { default_h };
                let line_h = ui.text_style_height(&egui::TextStyle::Monospace) + ui.spacing().item_spacing.y;
                let head_h = ui.spacing().interact_size.y + 3.0 * ui.spacing().item_spacing.y + 8.0;
                // the instruments and the graphs at their floor come first; what the window has
                // beyond them goes three quarters to the graphs and a quarter to the journal (the
                // split the window had before, diagnostics-three-graphs D2: the graphs share three
                // quarters of any growth, a fourth since cache-graphs D2), and the journal never has
                // fewer than six lines (on a low window
                // the instruments scroll instead)
                let per_graph = ui.text_style_height(&egui::TextStyle::Small) + 6.0 + ui.spacing().item_spacing.y;
                let floor = self.perf.diag_used + GRAPHS as f32 * (GRAPH_MIN_H + per_graph) + 2.0 * ui.spacing().interact_size.y;
                let spare = (body_h - head_h - floor - JOURNAL_MIN_LINES * line_h).max(0.0);
                let journal_h = JOURNAL_MIN_LINES * line_h + 0.25 * spare;
                let top_h = (body_h - journal_h - head_h).max(60.0);
                egui::ScrollArea::vertical()
                    .id_salt("kt_diag_body")
                    .auto_shrink([false, false])
                    .max_height(top_h)
                    .show(ui, |ui| {
                    let top = ui.cursor().top();
                    // the play's pressure holds the background (background-during-play D3): said, and since when
                    // any pressure vote (the player's, or the live bench's seam)
                    let pressure = &self.player.shared.pressure;
                    if kt_time::sched::paused() & kt_time::sched::why::PRESSED != 0 {
                        let last = pressure.last_ns();
                        let since = if last == 0 { 0.0 } else { kt_time::trace::now_ns().saturating_sub(last) as f64 / 1e9 };
                        let r = ui.weak(crate::tf!(k::perf::PRESSED_SINCE, format!("{since:.1}")));
                        crate::widgets::field_probe::note("diag.pressed", r.rect);
                    }
                    // Edit › Check the edit (picture-check D3): a section of this window, not a window (UI rule 22)
                    if self.edit_check_open {
                        let rows = self.edit_check_rows();
                        let mut act = None;
                        let r = egui::CollapsingHeader::new(tr(k::compliance::EDIT_CHECK)).default_open(true).show(ui, |ui| {
                            act = crate::compliance::findings_list(ui, &rows, crate::compliance::ListAt::Diag, &[crate::compliance::Group::Edit]);
                        });
                        crate::widgets::field_probe::note("diag.edit_check", r.header_response.rect);
                        self.findings_act(&rows, act);
                        ui.separator();
                    }
                    // the former perf box of the left column (diagnostics-three-graphs D2)
                    self.draw_perf_section(ui);
                    ui.separator();
                    // video cache occupancy from the REAL limit (in v1 the limit constant
                    // was duplicated by hand and was off by a factor of 384); the limit is the
                    // bound the memory ledger grants now (frames-cache-growth)
                    let used = self.player.cache.video_bytes() as f64;
                    let limit = self.player.cache.max_video_bytes() as f64;
                    let occ = if limit > 0.0 { (used / limit * 100.0).min(100.0) } else { 0.0 };
                    ui.horizontal(|ui| {
                        ui.weak(crate::tf!(
                            k::perf::CACHE_OCCUPANCY,
                            format!("{occ:.0}"),
                            format!("{:.0}", used / (1u64 << 20) as f64),
                            format!("{:.0}", limit / (1u64 << 20) as f64)
                        ));
                        let cache = self.player.cache.stats();
                        ui.weak(crate::tf!(k::perf::NO_READ_DROPS, cache.unused_evictions));
                        // who decodes the open files (device-decode-sources D11), in what the row has left: a
                        // row of its own made the window taller than it opens (t918, t1147); the rest on hover
                        let line = decoding_line(&kt_media::ffmpeg::decoding_now());
                        let r = ui.add(egui::Label::new(egui::RichText::new(line).weak()).truncate());
                        crate::widgets::field_probe::note("diag.decoding", r.rect);
                    });
                    self.draw_load_section(ui);
                    let (bar, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 6.0),
                        egui::Sense::hover(),
                    );
                    let pnt = ui.painter_at(bar);
                    pnt.rect_filled(bar, 3.0, egui::Color32::from_gray(30));
                    let fill_w = bar.width() * (occ as f32 / 100.0);
                    let col = if occ > 90.0 {
                        egui::Color32::from_rgb(230, 120, 90)
                    } else {
                        egui::Color32::from_rgb(95, 209, 155)
                    };
                    pnt.rect_filled(
                        egui::Rect::from_min_size(bar.min, egui::vec2(fill_w, bar.height())),
                        3.0,
                        col,
                    );
                    // where the memory went (memory-ledger): the ledger's counters, read here only
                    {
                        use kt_time::mem::Tenant;
                        let m = kt_time::mem::snapshot();
                        let mb = |b: u64| format!("{}", b >> 20);
                        let device: u64 = [Tenant::Upload, Tenant::Readback, Tenant::Transient, Tenant::Compute, Tenant::Surfaces]
                            .iter()
                            .map(|t| m.used(*t))
                            .sum();
                        let room = Tenant::ALL.iter().map(|t| m.base(*t)).sum::<u64>() + m.budget;
                        // one line whatever the numbers: wrapped, a figure gaining a digit made the
                        // window grow by itself (t918); truncated, the whole text is on hover
                        ui.add(egui::Label::new(egui::RichText::new(crate::tf!(
                            k::perf::MEMORY_LEDGER,
                            mb(m.used(Tenant::Kept)),
                            mb(m.used(Tenant::History)),
                            mb(m.used(Tenant::Frames)),
                            mb(m.used(Tenant::Mix)),
                            mb(device),
                            mb(room)
                        )).weak()).truncate());
                        // the whole process (frames-cache-growth, found-defects 397): what the caches
                        // hold is a part of it, and the rest has no counter of its own — it is named

                    }
                    ui.add_space(6.0);
                    // the three graphs share what the scrolling part has left: a larger window
                    // shows larger graphs (D2); the floor keeps them readable, the part scrolls
                    let gap = 4.0;
                    let title_h = ui.text_style_height(&egui::TextStyle::Small) + 2.0;
                    let per_graph = title_h + gap + ui.spacing().item_spacing.y;
                    let used = ui.cursor().top() - top;
                    // the next frame's split reads what the instruments took (they change rarely)
                    self.perf.diag_used = used;
                    let graph_h = ((top_h - used - GRAPHS as f32 * per_graph - 2.0 * ui.spacing().interact_size.y) / GRAPHS as f32).max(GRAPH_MIN_H);
                    for (g, probe) in [
                        (&mut self.perf.quality, "diag.graph.quality"),
                        (&mut self.perf.decode, "diag.graph.decode"),
                        (&mut self.perf.churn, "diag.graph.churn"),
                        (&mut self.perf.disk, "diag.graph.disk"),
                    ] {
                        let r = g.draw(ui, graph_h);
                        crate::widgets::field_probe::note(probe, r);
                        ui.add_space(gap);
                    }
                    // the disk graph's text (D2): one line, the whole on hover (a wrapped line grew the window, t918)
                    let r = ui.add(egui::Label::new(egui::RichText::new(&self.perf.disk_text).small().weak()).truncate());
                    crate::widgets::field_probe::note("diag.disk.text", r.rect);
                    if ui.button(tr(k::perf::GRAPH_RESET)).clicked() {
                        self.perf.quality.clear();
                        self.perf.decode.clear();
                        self.perf.churn.clear();
                        self.perf.disk.clear();
                    }
                    });
                ui.separator();
                self.draw_journal_pane(ui);
                // The window OPENS at its floors where the screen has the room (t2304): the
                // instruments, the three graphs at their floor and the journal's six lines. The
                // fixed default (720) fell under them as rows were added (the memory line, a stall
                // line), so the third graph opened under the fold and a corner drag first paid off
                // that shortfall: the graphs did not take their quarter of the growth (D2). Only in
                // egui's sizing pass of a window it never laid out: the window then grows to what
                // the body took (egui's Resize), once, before it is first seen; a size the person
                // gave is never touched.
                if first && ui.is_sizing_pass() {
                    let floor = self.perf.diag_used + GRAPHS as f32 * (GRAPH_MIN_H + per_graph) + 2.0 * ui.spacing().interact_size.y;
                    let need = head_h + floor + JOURNAL_MIN_LINES * line_h;
                    // down to the screen's bottom edge, as a fitting window body (`fill_scroll`)
                    let room = ctx.content_rect().bottom() - body_top - 48.0;
                    let took = ui.min_rect().bottom() - body_top;
                    let want = need.min(room);
                    if want > took {
                        ui.allocate_space(egui::vec2(0.0, want - took));
                    }
                }
            });
        if shown.closed() {
            open = false;
        }
        // the whole window frame — the README screenshots crop by it
        if let Some(r) = &shown.response {
            crate::widgets::field_probe::note("win.diag", r.rect);
        }
        self.perf.diag_open = open;
    }
}

/// A UI frame long enough to be a stall goes into the trace when it ends.
struct UiFrameTrace(std::time::Instant);

impl Drop for UiFrameTrace {
    fn drop(&mut self) {
        let ns = self.0.elapsed().as_nanos() as u64;
        if ns >= 50_000_000 {
            kt_time::trace::ev(kt_time::trace::Ev::UiFrame).lasted(ns).emit();
        }
    }
}

/// Is the preview's "Loading" scrim on, as the trace last heard (one app draws a preview at a time).
static LOADING_TRACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl KtApp {
    /// A button's press or release is judged where it happened (found-defects 924): the moves after it
    /// wait for the next frame, which is asked for at once.
    pub(crate) fn hold_back_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if !self.held_input.is_empty() {
            let mut held = std::mem::take(&mut self.held_input);
            held.append(&mut raw.events);
            raw.events = held;
        }
        self.held_input = crate::clicks::hold_back(&mut raw.events);
        if !self.held_input.is_empty() {
            ctx.request_repaint();
        }
    }
}

/// The program's eframe app: [`KtApp`] behind the lock a detached window's pass takes too (detached-windows D1).
pub(crate) struct SharedApp(pub(crate) std::sync::Arc<std::sync::Mutex<KtApp>>);

impl SharedApp {
    fn app(&self) -> std::sync::MutexGuard<'_, KtApp> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl eframe::App for SharedApp {
    // every method KtApp overrides goes through here: the window runs this wrapper, and a method left out falls back
    // to eframe's default unseen (the opaque clear colour did, partial-repaint)
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        eframe::App::clear_color(&*self.app(), visuals)
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        eframe::App::raw_input_hook(&mut *self.app(), ctx, raw_input);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        eframe::App::ui(&mut *self.app(), ui, frame);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::App::save(&mut *self.app(), storage);
    }

    fn on_exit(&mut self) {
        eframe::App::on_exit(&mut *self.app());
    }
}

impl eframe::App for KtApp {
    /// The panels' own fill, OPAQUE (partial-repaint D4, P3): egui's pipeline always blends, so the vendored eframe's
    /// clear-colour rectangle clears a damaged area only at alpha 1, and its partial path runs only then. The panels
    /// cover the window, so nothing visible changes (eframe's default was (12, 12, 12) at alpha 180).
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_opaque().to_normalized_gamma_f32()
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // the keys a detached window took come first, as pressed before this frame's own
        if !self.forwarded_keys.is_empty() {
            raw_input.events.splice(0..0, self.forwarded_keys.drain(..));
        }
        self.key_clock.widen_before_input(ctx);
        self.hold_back_input(ctx, raw_input);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        kt_time::work::bump(kt_time::work::Work::UiFrame);
        // a frame of a refused surface reconfigure's hold is spent (gpu-errors-survive)
        kt_gpu::errors::display_frame();
        // a UI frame of 50 ms or more is a stall: the trace holds it beside what the other threads
        // did (structured-telemetry); a hover frame records nothing, so the pointer over a still
        // place wakes no writer
        let _ui_frame = UiFrameTrace(std::time::Instant::now());
        // the person acts: the disk prerender keeps its quiet from now (render-cache-disk D4) — an atomic
        // stamp, no wake, no work
        if ui.ctx().input(|i| !i.events.is_empty()) {
            self.player.note_input();
        }
        // LIVE BENCH (R.68): the bench command is executed BEFORE the frame — a scenario
        // that waited for the frame must already see the new project. Without
        // KT_LIVE_CTL there is just one OnceLock check here and not a single system operation.
        if crate::bench::enabled()
            && let Some((seq, cmd)) = crate::bench::poll()
        {
            match cmd {
                crate::bench::Cmd::Open(p) => self.bench_open(ui.ctx(), &p),
                crate::bench::Cmd::Store(dir) => crate::bench::set_store(dir),
                crate::bench::Cmd::Noop => {}
                crate::bench::Cmd::Crash => panic!("live bench: a deliberate panic on the UI thread"),
                crate::bench::Cmd::Fault => {
                    let t = std::thread::Builder::new().name("live-fault".into());
                    let _ = t.spawn(kt_crash::testing::kt_crash_probe_segv);
                }
                crate::bench::Cmd::GlStall(secs) => {
                    if let Some(engine) = self.preview_engine.clone() {
                        let t = std::thread::Builder::new().name("live-gl-stall".into());
                        let _ = t.spawn(move || {
                            crate::journal::log("BENCH", &format!("the preview's GL device is held for {secs} s"));
                            let held = engine.hold_gl_context(|| std::thread::sleep(std::time::Duration::from_secs(secs)));
                            crate::journal::log("BENCH", &format!("the preview's GL device is released (held: {held})"));
                        });
                    }
                }
                crate::bench::Cmd::UiStall(ms) => std::thread::sleep(std::time::Duration::from_millis(ms)),
                crate::bench::Cmd::Press(on) => {
                    self.bench_press = on.then(|| {
                        let v = kt_time::sched::Vote::new(kt_time::sched::why::PRESSED);
                        v.set(true);
                        v
                    });
                }
                crate::bench::Cmd::Measure => self.measure_scope(),
                crate::bench::Cmd::GpuBusy(count) => {
                    // on GL the window's device is the UI thread's alone (gl-context-holder): nothing of
                    // the program submits there off it, so there is nothing to stand in for
                    if let Some(rs) = _frame.wgpu_render_state().filter(|rs| !kt_gpu::display_is_ui_only(&rs.adapter.get_info())) {
                        let (device, queue) = (rs.device.clone(), rs.queue.clone());
                        let t = std::thread::Builder::new().name("live-gpu-busy".into());
                        let _ = t.spawn(move || crate::bench::gpu_busy(&device, &queue, count));
                    }
                }
            }
            crate::bench::finished(seq);
        }

        // Intercepting window close (item 354). `CancelClose` in eframe 0.36
        // works for the ROOT window too — so the question “save before
        // exit?” is asked by the standard path, without our own handling of system events.
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            if !self.quit_confirmed && !self.guard_unsaved(Pending::Quit) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else {
                // the close goes on (close-while-busy): the moment is in the journal and the trace,
                // which had no word of it — a close that hung could not be told from a kill
                self.note_close_asked();
            }
        }
        if self.quit_confirmed {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // software-renderer detection — once (items 17, 19)
        if self.sw_render.is_none() {
            let sw = _frame
                .wgpu_render_state()
                .map(|rs| {
                    let info = rs.adapter.get_info();
                    self.gpu_info = Some(format!("{} / {:?}", info.name, info.backend));
                    let name = info.name.to_lowercase();
                    let sw = info.device_type == eframe::wgpu::DeviceType::Cpu
                        || name.contains("llvmpipe")
                        || name.contains("softpipe")
                        || name.contains("swiftshader")
                        // Windows' software rasterizer (WARP)
                        || name.contains("microsoft basic render");
                    crate::telemetry::signal(crate::telemetry::Signal::Gpu(&info, sw));
                    sw
                })
                .unwrap_or(false);
            self.sw_render = Some(sw);
            if sw {
                self.warn(tr(k::msg::SOFTWARE_RENDER));
            }
            // R.29: video FX and composite on the GPU by default — the engine on the
            // eframe device. Software rendering (llvmpipe) also counts as “GPU present”.
            self.init_video_gpu(_frame);
        }
        self.take_video_gpu();

        // R.31 item 2: long UI-thread frames go to the perf log. The DURATION
        // of a frame is measured (not the gap between frames — idle repaint is
        // legitimately rare): a block inside a frame (a disk write,
        // a decode on the UI thread) is seen here with an exact timestamp.
        let t0 = std::time::Instant::now();
        let at = crate::tele_journal::current().map(|j| j.now());
        let queued0 = crate::frame_cost::run_delay_ns();
        self.draw_all(ui);
        let ms = t0.elapsed().as_millis();
        if ms >= 100
            && let (Some(j), Some(at)) = (crate::tele_journal::current(), at)
        {
            // stamped at the frame's START: the moment the UI stopped answering
            // where it went, waits included (ui-never-waits): the stages' wall time
            let wall = crate::frame_cost::last_frame_wall();
            let at_stage = if wall.is_empty() { String::new() } else { format!(" ({wall} ms)") };
            // and how much of it the thread stood ready with no processor: the machine's share
            let queued = crate::frame_cost::run_delay_ns().saturating_sub(queued0) / 1_000_000;
            j.record_at(
                at,
                crate::tele_journal::Kind::Note,
                &format!(
                    "the UI thread was blocked for {ms} ms inside one frame{at_stage}, {queued} ms of it waiting for a processor"
                ),
            );
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // R.31 item 2: eframe calls save() EVERY 30 seconds (auto_save_interval)
        // — only the cheap things remain here (egui-storage entries). The former
        // synchronous project save from here dropped the FPS to zero every 30 s:
        // “moved” (cursor/viewport shifted) was almost always true, and the whole
        // project was serialized and written ON THE UI THREAD even without edits.
        // Periodic saving is handled by our BACKGROUND autosave (draw_all), and the final
        // write on exit — on_exit below.
        // the language lives in the user store now (D8); the former `lang` stays only as the
        // one-time fallback of a store that has none
        // a lesson sandbox is never the last project: the next start would reopen it
        // (render-crash-and-recovery D6 — the owner's crash restored into `lesson-5`)
        if let Some(p) = &self.project_path
            && !crate::lessons::is_sandbox(p)
        {
            storage.set_string("last_project", p.to_string_lossy().to_string());
        }
        if let Some(v) = self.telemetry.as_ref().and_then(|t| t.stored_value()) {
            storage.set_string(crate::telemetry::STORAGE_KEY, v.to_string());
            // the choice's MIRROR in the data directory (found-defects 1369, the change
            // telemetry-start-at-launch): the launch's start and the supervisor read it before
            // eframe's storage exists
            // the 4-byte write goes to the disk lane (t3730): the mirror is read at the next
            // launch, so a lane's delay is fine
            let mirror = crate::journal::data_dir().join("telemetry-choice");
            let value = v.to_string();
            self.disk_write(move || std::fs::write(mirror, value), |_, _| {});
        }
        if let Some(v) = self.update.as_ref().and_then(|u| u.stored_value()) {
            storage.set_string(crate::update_check::STORAGE_KEY, v.to_string());
        }
    }

    fn on_exit(&mut self) {
        use kt_time::shutdown::record;
        // a close eframe made without our frame (a session's end) is named too
        self.note_close_asked();
        // The close holds back what a play had paused BEFORE it pauses the player (found-defects 1150): the reel strips,
        // effect cells and thumbnails (`Visible`) would start inside the bounded exit and take the device the poster
        // renders on. Up for the rest of the process: nothing it holds back is the close's. Not under the harness, whose
        // apps close in one process with the next test's
        #[cfg(not(test))]
        std::mem::forget({
            let v = kt_time::sched::Vote::new(kt_time::sched::why::CLOSING);
            v.set(true);
            v
        });
        // Closed while playing: the player's vote would hold the autosave and the poster jobs
        // this close waits for (Background lanes), each for its whole bound (class-walk-revision)
        self.player.pause();
        // The final save on exit — synchronous here is fine (the window is already gone).
        // First we wait for the background autosave: its rename must not
        // overwrite our fresher snapshot with the stale one.
        if let Some((_, rx)) = self.autosave_rx.take() {
            let since = std::time::Instant::now();
            let ended = rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok();
            record("autosave", since, ended);
        }
        // one moment for all that is still on its way: the lanes run beside each other, so the waits do too
        // (a dead share behind an export is not added to a save's bound)
        let until = std::time::Instant::now() + CLOSE_RECOVERY_WAIT;
        let left = || until.saturating_duration_since(std::time::Instant::now());
        // a Ctrl+S still writing finishes first: its outcome decides the asterisk below. What
        // waited for it (an open, a lesson) has no window to happen in any more
        self.after_save = None;
        // a Save As that waits for its file's lock: the lock within the bound, then the save itself; a file
        // another copy holds is not written over, there is nobody to ask
        if self.save_after_lock {
            let since = std::time::Instant::now();
            self.take_lock(LOCK_WAIT.min(left()));
            if self.save_after_lock {
                self.waive_lock();
            }
            record("lock", since, self.lock_ask.is_none());
            if self.lock_holder.is_some() && !self.lock_override {
                crate::journal::log("WARN", "the project was not saved: another copy holds it");
            }
        }
        if self.saving.is_some() {
            let since = std::time::Instant::now();
            self.take_saved(left());
            record("save", since, self.saving.is_none());
        }
        // what the person asked to be written (an export, the recovery file the save above made stale); a
        // question has no window to answer in any more
        self.close_disk(until);
        // R.49 item 351: exit is NOT the moment to silently rewrite the user's project.
        // Unsaved work goes to the recovery file; saved work carries its own recovery file
        // away with it, so that the next start does not offer
        // to restore what is already in the project.
        // Every disk call of the close runs on a thread and is waited for with a bound, and the trace
        // names the wait (found-defects 831): on a saturated disk an fsync or a rename stands for tens of
        // seconds in the kernel, and the close stood with it, at no load, unnamed
        if self.dirty_content || self.dirty_ui {
            self.model.set_ui_state(Some(self.ui_state()));
            let target = self.recovery_target();
            let json = self.project_text(&self.model.document(), target.parent());
            let (guard, rev) = (self.recovery_rev.clone(), self.model_rev);
            let path = target.clone();
            let failed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let f = failed.clone();
            close_write("recovery", CLOSE_RECOVERY_WAIT, move || {
                if let Err(e) = write_project_guarded(&guard, &path, rev, &json) {
                    crate::journal::log("WARN", &format!("recovery write failed: {} ({e})", path.display()));
                    f.store(true, std::sync::atomic::Ordering::Release);
                }
            });
            // the drop's write is for an app that never came here: after this one it repeated it, both
            // fsyncs on this thread, and stood on the guard of one still running. A failed one is tried
            // once more there
            if !failed.load(std::sync::atomic::Ordering::Acquire) {
                self.recovery_on_drop = false;
                self.recovery_written = Some(target);
            }
        } else if let Some(p) = self.recovery_written.take() {
            close_write("recovery-removed", CLOSE_WAIT, move || {
                let _ = std::fs::remove_file(p);
            });
        }
        // a clean exit: the file holds what the document holds and the history goes with the app, so the keyed
        // pictures it does not name go too (save-frame A6). With unsaved work the recovery names the newer ones and
        // the saved file the older: nothing is collected, the next save does it
        if !(self.dirty_content || self.dirty_ui) {
            let gone = self.stills_unnamed(false);
            if !gone.is_empty() {
                close_write("stills", CLOSE_WAIT, move || crate::save_frame::remove_stills(gone));
            }
        }
        // what the person saved beside the project (a preset, the render settings): as a Ctrl+S, and what
        // still did not land is in the journal (found-defects 1002)
        if crate::later::kept_waiting() {
            let since = std::time::Instant::now();
            // it was on its way beside the rest
            let ended = crate::later::flush_kept(left().max(CLOSE_WAIT));
            record("presets", since, ended);
        }
        for e in crate::later::failures() {
            crate::journal::log("WARN", &format!("not written: {e}"));
        }
        // the work is safe (the recovery written; the lock goes with the app): from here the exit is
        // bounded, whatever is still busy (close-while-busy, kkt-26.11.18 T1)
        kt_time::shutdown::mark(kt_time::trace::shutdown::DURABLE, "recovery");
        #[cfg(not(test))]
        crate::exit_watch::arm(crate::exit_watch::EXIT_BOUND, crate::exit_watch::end_now);
        // a convenience, and the exit is bounded by now: it goes beside the poster's wait
        let until = std::time::Instant::now() + CLOSE_WAIT;
        let workspace = self.workspace_now().and_then(|(path, w)| {
            let write = move || {
                crate::user_store::save_workspace_at(&path, &w);
                // its write goes through the small files' thread: the join below waits for the file
                crate::later::flush(CLOSE_WAIT);
            };
            std::thread::Builder::new().name("close-workspace".into()).spawn(write).ok()
        });
        // the effects' pass times measured since the last write: the exit hook no longer touches the disk
        // (found-defects 972)
        #[cfg(not(test))]
        let passes = std::thread::Builder::new().name("close-passes".into()).spawn(kt_gpu::flush_pass_times).ok();
        // closing a named project renders its poster (D5): one frame, within a budget
        self.queue_poster();
        let since = std::time::Instant::now();
        let ended = crate::welcome::wait_posters(std::time::Duration::from_secs(3));
        record("poster", since, ended);
        if let Some(h) = workspace {
            kt_time::shutdown::join("workspace", h, until);
        }
        #[cfg(not(test))]
        if let Some(h) = passes {
            kt_time::shutdown::join("pass-times", h, until);
        }
        // past its budget the poster stops: it would hold the offline engine's park and the GPU exit
        // hook past the exit's bound (found-defects 791)
        if !ended {
            crate::welcome::stop_posters();
        }
        // from here background GPU work stops between its steps (found-defects 962): a stream front's
        // engine still compiling would hold the exit hook past the close's bound, and a poster waiting
        // on it with it
        #[cfg(not(test))]
        kt_gpu::begin_exit();
        // a reel strip may be on the device: the process must not exit under it. A test's process
        // goes on after this close, and every later render would wait on the parked engine for good
        // bounded like every wait of the close (found-defects 964): a cancelled poster's or strip's frame
        // still on the offline device took 4.3 s under load, and the watcher forced the exit. The process
        // ends before the drivers' destructors (`kt_time::shutdown::end_before_libraries`), so a frame
        // left on the device past this bound no longer takes it down
        #[cfg(not(test))]
        if let Ok(h) = std::thread::Builder::new().name("offline-park".into()).spawn(kt_gpu::park_offline_engine) {
            kt_time::shutdown::join("offline-engine", h, kt_time::shutdown::deadline());
        }
        // after the recovery write (durability first): the clean-close event, within a
        // fixed budget; a dead network looks exactly like no telemetry
        crate::telemetry::signal(crate::telemetry::Signal::Exit);
        // the workspace, the records and the journal's last lines (found-defects 833)
        crate::later::flush(std::time::Duration::from_secs(1));
        crate::journal::flush(std::time::Duration::from_secs(1));
        // what the close did is in the file before the drops join threads (a clean exit flushed
        // nothing, and the owner's trace ended a second before his close)
        note_trace_flush();
    }
}

/// The trace's tail is in its file, or the journal says it is not (found-defects 918).
fn note_trace_flush() {
    if !kt_time::trace::flush() {
        crate::journal::log("TRACE", "the last records are not written: the disk did not take them in time");
        crate::journal::flush(std::time::Duration::from_millis(300));
    }
}

/// How long the close waits for a write nobody loses by.
const CLOSE_WAIT: std::time::Duration = if cfg!(test) { kt_time::TEST_WAIT } else { kt_time::shutdown::WAIT };
/// How long it waits for the unsaved work's recovery file, as for a Ctrl+S being written.
pub(crate) const CLOSE_RECOVERY_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// A disk call of the close, on a thread of its own, waited for at most `bound` and recorded as `who`:
/// past it the call is left to end with the process. `true` — it ended.
pub(crate) fn close_write(who: &'static str, bound: std::time::Duration, f: impl FnOnce() + Send + 'static) -> bool {
    let until = std::time::Instant::now() + bound;
    match std::thread::Builder::new().name(format!("close-{who}")).spawn(f) {
        Ok(h) => kt_time::shutdown::join(who, h, until),
        Err(_) => false,
    }
}

/// The last line of defence (R.49, item 354).
///
/// It fires where `on_exit` is not called at all: on `*self = app` (File →
/// New/Open recreate the application IN PLACE) and on stack unwinding from a
/// panic — `panic = "unwind"` is kept on purpose in our build.
///
/// The body contains NOT A SINGLE `unwrap`. A panic inside `Drop` during unwinding
/// is an immediate `abort`, and it would take with it exactly the file the whole thing
/// was for. For the same reason the guard is taken tolerant of a poisoned
/// mutex: a thread that panicked under the lock must not deprive us of the write.
impl Drop for KtApp {
    fn drop(&mut self) {
        if !self.recovery_on_drop || !(self.dirty_content || self.dirty_ui) {
            return;
        }
        self.write_recovery_now();
    }
}

/// GPU engines for export (R.29): their own headless devices per job — kt-cli has no window, and
/// the UI queue does not share time with the 4K export. The error is the REASON the render window
/// and its log name (render-window-v1-parity D4): a desktop start has no terminal, so an
/// `eprintln!` here was never seen.
/// The one application ID (change flatpak-flathub, D1; the owner chose it on 2026-10-28): the
/// window's app_id, and the name of the desktop file, the icons, the MIME package, the Flatpak
/// manifest and the AppStream metainfo. `dist-check.py` (t966) keeps every copy equal to this one.
pub const APP_ID: &str = "com.kinetren.Kinetren";

pub(crate) fn export_video_gpu(w: u32, h: u32) -> Result<Vec<std::sync::Arc<dyn kt_engine::VideoGpuExec>>, String> {
    kt_gpu::export_engines(w, h).map(|e| e.into_iter().map(|e| e as std::sync::Arc<dyn kt_engine::VideoGpuExec>).collect())
}

/// The start journal's GPU facts and the decision (bad-gpu-is-said, row 1371): the adapters of
/// every backend, then the decision line. The worst hour the journal is read in is the reason.
/// Said after `start_run`, under this run's header — the call site says why.
pub(crate) fn journal_gpu_facts(decision: &str) {
    let facts = kt_gpu::adapter_facts();
    if facts.is_empty() {
        // the worst hour the journal is read in: «none answered» must be SAID, not skipped
        crate::journal::log("GPU", "adapters: none answered");
    } else {
        for f in facts {
            crate::journal::log(
                "GPU",
                &format!("adapter: {} {:?} vendor {:#06x} device {:#06x}", f.name, f.backend, f.vendor, f.device),
            );
        }
    }
    crate::journal::log("GPU", &format!("decision: {decision}"));
}

pub fn run() -> eframe::Result {
    // The previous session's raw native report is absorbed FIRST of all — even before the refusal
    // block: the launch that itself refuses and exits must absorb it too, or a real death would sit
    // in `kt-app-crash.raw` through a refused start and never reach a report. Our own later lines
    // cannot be gathered by mistake: the record sign is textual (a `fault-record[` or a `signal: `
    // line), and this process has written nothing yet. The bell and the telemetry signal stay below,
    // where `app` exists (they read the report this gather wrote) — row 1373.
    crate::journal::absorb_native_report();
    // the telemetry journal: one file of what the program and the person did, stamped at the
    // moment (telemetry-journal); its RUN line goes next to the previous run's last records.
    // Installed BEFORE the refusal block (the reviewer's W-2, 2026-12-24): the refusal's RUN
    // record stood before `install()`, and `record` is a documented no-op without the journal —
    // the refusal's line never reached the tele journal. For the allowed start this changes only
    // the moment: the same calls, stamped milliseconds earlier (the trace and the tele RUN line
    // come before `start_run` now; `install` reads nothing `start_run` makes).
    crate::tele_journal::install();
    // bad-gpu-is-said (row 1366): on Windows a machine without DirectX 12 or Vulkan is refused
    // HERE — before eframe and before any OpenGL driver loads (the GL path killed the owner's
    // stand: the driver's own access violation, nothing of ours able to catch it). The dialog is
    // the system's; the journal and the telemetry are told; the exit code is the refusal's own.
    #[cfg(windows)]
    {
        let door = std::env::var("KT_GPU_ALLOW_GL").as_deref() == Ok("1");
        let answers = kt_gpu::enumerate_answers();
        if let Some(refusal) = kt_gpu::refuse::decision(true, &answers, door) {
            let why = kt_gpu::refuse::reason(&refusal);
            crate::journal::log("GPU", &format!("decision: refused: {why}"));
            // NEVER index the answers (the review's point 2): on the refused machine they are
            // EMPTY, and the person must read the refusal's dialog, not a crash window over an
            // index-out-of-bounds. The card and the driver: DXGI first (the card it names is the
            // real one), the driver's version from the answers when they exist, else the registry.
            let dxgi = dxgi_name();
            let card = dxgi.as_ref().map(|f| f.name.clone()).unwrap_or_default();
            let driver = dxgi
                .as_ref()
                .and_then(|f| f.driver.clone())
                .or_else(|| driver_version_from_registry(&card))
                .or_else(|| answers.first().map(|a| a.driver.clone()));
            // the LUID goes into the journal line: the field GetDesc writes whole is READ (the
            // stand's r15 died over exactly these bytes), and the id is the one the system's own
            // tools name for the adapter
            let luid_said = match dxgi.as_ref().and_then(|f| f.luid) {
                Some([lo, hi]) => format!("; luid: {lo:08x}:{hi:08x}"),
                None => String::new(),
            };
            crate::journal::log(
                "GPU",
                &format!(
                    "card: {card}; driver: {}{luid_said}",
                    driver.clone().unwrap_or_else(|| "unknown".into())
                ),
            );
            crate::tele_journal::record(
                crate::tele_journal::Kind::Run,
                &format!("gpu: refused: {why}; adapter: {card}"),
            );
            // the refusal is told to PostHog (bad-gpu-is-said, part 5): the same road the
            // supervisor's app_crashed takes — the send is fire-and-forget (gone is gone)
            crate::telemetry::send_refused(why, &card, driver.as_deref().unwrap_or("unknown"));
            // The dialog's kind from what DXGI and the enumeration saw (the card's name falls back
            // to the enumeration's first answer when DXGI said nothing).
            let kind = match dxgi {
                // the view is decided by what DXGI named (the review's point 3): a card named —
                // the words say THIS card lacks DirectX 12 or Vulkan
                Some(_) => crate::gpu_say::Kind::NoDirectX12 {
                    card: card.clone(),
                    driver: driver.clone(),
                },
                None => match answers.first() {
                    Some(a) => crate::gpu_say::Kind::NoDirectX12 {
                        card: a.name.clone(),
                        driver: Some(a.driver.clone()),
                    },
                    None => crate::gpu_say::Kind::NoAdapter,
                },
            };
            crate::gpu_say::show(kind);
            // the journals are written by threads of their own: everything still queued is lost at
            // exit (under wine, 18:42: a run that reached exit 3 left ONE line in the file). The
            // panic path's same three flushes, bounded the same way, before the process goes.
            crate::journal::flush(std::time::Duration::from_millis(300));
            crate::tele_journal::flush(std::time::Duration::from_millis(300));
            let _ = kt_time::trace::flush();
            std::process::exit(crate::supervisor::EXIT_GPU_REFUSED);
        }
    }
    let arg = std::env::args().nth(1);
    // the former data directory (Kinotrain) moves into place BEFORE eframe
    // reads its storage: that storage lives in the same directory
    let _ = crate::journal::data_dir();
    // the old empty eframe folder of the past crash windows goes away at start (bad-gpu-is-said,
    // row 1368's second half)
    crate::journal::remove_old_eframe_folder();
    // who holds the processor, from the first second and with nothing to switch on (idle-cpu)
    crate::load_watch::start();
    // the built-in plugin set, before any project is read (plugin-api-stage1, D6)
    crate::plugins::install();
    // the disk tier of compiled pipelines, in the data folder (pipeline-prewarm D7)
    kt_gpu::set_cache_dir(crate::journal::data_dir().join("shader-cache"));
    // the FFmpeg folder chosen with Locate… is the first step of the search (windows-build)
    crate::ffmpeg_setup::install_search_dirs();
    // this run's journal: the previous run moves aside, the header names the build (D5)
    crate::journal::start_run();
    // GPU: the egui-wgpu default is HighPerformance, i.e. the discrete card; on
    // hybrid graphics this is PRIME copying of every frame and a stutter of the WHOLE
    // system (item 1, v1.4). The card that drives the monitor is the one with no copy:
    // `display_power_preference` decides; WGPU_POWER_PREF overrides it.
    // the adapter list, once, BEFORE eframe opens its own instance (segv-crashes): no instance is
    // created beside eframe's at start. The trace takes it as the run's machine facts here, with
    // the monitors' cards and the power choice (load-report-into-trace): the trace is installed above
    // The journal's GPU facts and the decision are said HERE, under this run's header (row 1371):
    // a line said before start_run is written into the previous run's file and travels with it into
    // the fan (the orchestrator's probe of 2026-12-24: the crash window of a later crash reads the
    // tail after the last header and would not see it). A refused start never reaches the header:
    // its lines, said above, are the file's tail. The enumeration is the one the comment above names.
    journal_gpu_facts(if cfg!(windows) {
        "ok: the machine answers DirectX 12 or Vulkan"
    } else {
        "ok: Linux — the refusal is Windows-only"
    });
    kt_gpu::trace_machine();
    // a GPU error on any device is a line in the log and the telemetry journal, never a panic
    // (gpu-errors-survive, kkt-26.11.15 N1)
    kt_gpu::errors::set_sink(|line| crate::journal::log("GPU", line));
    // a loss the device's callback says asks the next frame (video-device-recovery D6): the
    // frame reads the queue and tells the player — at rest too (found-defects 1207). The hook
    // runs on the callback's thread past our locks; `wake::now` takes egui's lock alone
    kt_gpu::errors::on_wake(crate::wake::now);
    let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut wgpu_options.wgpu_setup {
        setup.power_preference = kt_gpu::display_power_preference();
        // the pass timer's timestamps where the adapter has them (gpu-pass-cost): the same
        // descriptor egui-wgpu builds, plus `TIMESTAMP_QUERY` and `PIPELINE_CACHE` (pipeline-prewarm)
        let base = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut d = base(adapter);
            d.required_features |= kt_gpu::pass_time::wanted_features(adapter);
            d
        });
    }
    // borderless (item 22, round 6): our own title bar in the toolbar row; the system frame
    // under wine or with KT_DECORATIONS=1 (wine-frame-and-dark-theme, `window_frame`)
    let decorations = crate::window_frame::current() == crate::window_frame::Frame::System;
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 860.0])
            .with_min_inner_size([640.0, 640.0])
            .with_icon(app_icon())
            // the one application ID (flatpak-flathub D1): the Wayland app_id and, on X11, the
            // WM_CLASS class (measured with xprop: `"", "<APP_ID>"`) — the desktop file's
            // `StartupWMClass` is the same string
            .with_app_id(APP_ID)
            .with_decorations(decorations)
            .with_title("Kinetren"),
        wgpu_options,
        // eframe's settings (`app.ron`) in OUR data directory: the same file eframe would
        // pick on Linux and on Windows, named explicitly so the two cannot drift apart
        // (windows-build, design D4)
        persistence_path: Some(crate::journal::data_dir().join(kt_dirs::EFRAME_SETTINGS_FILE)),
        ..Default::default()
    };
    let ran = eframe::run_native(
        "kinetren",
        options,
        Box::new(move |cc| {
            // The language is resolved BEFORE KtApp is built: the strings below (the restored
            // autosave, the prompt to open a project) are already translated.
            // KT_LANG — a debug override in the row with KT_AUTOPLAY/KT_DECORATIONS.
            // the program's preferences (the language among them) are in the user store, read
            // before anything is drawn (welcome-window-and-settings D8)
            let mut store = crate::user_store::StartStore::default();
            // where the projects' caches go, before any project names its folder (found-defects 1154)
            kt_media::cache_folder::set_shared(store.start.shared_cache.as_deref());
            let former = cc.storage.and_then(|s| s.get_string("lang"));
            let lang_choice = match std::env::var("KT_LANG") {
                Ok(v) => crate::i18n::choice_from_code(&v),
                Err(_) => store.lang_choice(former.as_deref()),
            };
            crate::wake::install(&cc.egui_ctx);
            crate::bench::watch_channel();
            crate::theme::apply(&cc.egui_ctx);
            crate::theme::apply_debug_flags(&cc.egui_ctx); // item 23, round 6
            crate::i18n::set_lang_ctx(&cc.egui_ctx, crate::i18n::resolve(lang_choice));
            crate::icons::install_fonts(&cc.egui_ctx);
            crate::journal::install_panic_hook();
            // the window's device before its first resize: egui reconfigures the surface on this
            // thread while the preview's thread composes on the same device (gpu-errors-survive)
            if let Some(rs) = &cc.wgpu_render_state {
                kt_gpu::errors::watch(&rs.device, kt_gpu::errors::role::DISPLAY);
                // ONE device per adapter (stream-picture-stays D2): before anything opens the compute
                // host, the window's device becomes its device where the backend computes and the host
                // would pick this adapter, so a Datamosh frame is composed where it was decoded
                kt_gpu::compute::share_display(&rs.device, &rs.queue, rs.adapter.get_info());
                let why = kt_gpu::compute::share_refusal(&rs.adapter.get_info(), kt_gpu::compute::compute_pick(&kt_gpu::adapter_facts()));
                crate::journal::log("GPU", &format!("compute on the window's device: {}", why.unwrap_or("yes")));
            }
            // before the first KtApp: every app of this process takes the same telemetry
            crate::telemetry::install(crate::telemetry::Telemetry::for_process(
                cc.storage.and_then(|s| s.get_string(crate::telemetry::STORAGE_KEY)).as_deref(),
            ));
            crate::update_check::install(crate::update_check::Checker::for_process(
                cc.storage.and_then(|s| s.get_string(crate::update_check::STORAGE_KEY)).as_deref(),
            ));
            // THE START ORDER (welcome-window-and-tour D4): the facts first, then one pure
            // decision. The between-projects records live in the user store; the former single
            // `last_project` seeds the recent list once.
            let last = cc.storage.and_then(|s| s.get_string("last_project"));
            // before the first source opens (device-decode-sources D2, D11)
            let mark = crate::journal::data_dir().join("decode-on-card");
            let card_ended_it = card_ended_the_last_run(&mut store, &mark);
            kt_ffmpeg::set_decode_mark(Some(mark));
            kt_ffmpeg::set_decode_device(store.start.decode_on_card);
            let plan = crate::welcome::plan_start(
                &mut store,
                last.as_deref(),
                arg.as_deref(),
                kt_ffmpeg::backend_info().is_none(),
                |p| !recovery_candidates(p).is_empty(),
            );
            let offer_controls = plan.offer_controls;
            let (window, after_ffmpeg, restored) = (plan.window, plan.after_ffmpeg, plan.open);
            let mut app = match restored {
                // the last project of the former build is imported (project-extension-ktren D3); the argument names a
                // file on purpose, and Open's door says where a `.kt` goes
                Some(path) if kt_model::project_file::is_former_name(&path) && arg.as_deref().map(PathBuf::from) != Some(path.clone()) => {
                    KtApp::open_older(&path).unwrap_or_else(|e| KtApp::new_empty(Some(e)))
                }
                Some(path) => {
                    let mut a = KtApp::open(&path).unwrap_or_else(|e| KtApp::new_empty(Some(e)));
                    a.claim_project_later(&path);
                    a
                }
                // the welcome window says what to do; the status-line instruction is for the
                // former start only
                None if window.is_some() => KtApp::new_empty(None),
                None => KtApp::new_empty(Some(tr(k::msg::OPEN_A_PROJECT).to_string())),
            };
            app.start.store = store;
            // the person's presets are read now, not by the first window that shows them (found-defects 911)
            app.presets.load();
            app.render_setup.presets.load();
            if app.cache_mode() != Default::default() {
                app.set_persistent_cache();
            }
            app.load_controls(offer_controls);
            app.note_recent();
            // R.49 item 353: unsaved work no longer “replaces the project if
            // last_project was not found”, but is OFFERED — with the path and
            // time of each candidate. The former branch did not cover the main
            // scenario: open project A, press “New”, an hour of work, crash —
            // last_project pointed to A, and not a line was said about the hour.
            // the previous session crashed — the report lies there and waits (item 355); the raw was
            // gathered at the start, before the first GPU question (row 1373), so what lies here is a
            // previous session's death, never this process's own counter line
            // a report the supervisor's crash window showed is still taken (telemetry), but not
            // announced a second time (render-crash-and-recovery D4)
            if let Some(r) = crate::journal::take_crash_report() {
                crate::telemetry::signal(crate::telemetry::Signal::CrashReport(&r.path));
                if !r.shown {
                    app.warn(crate::tf!(k::msg::PREV_SESSION_CRASHED, r.path.display()));
                }
            }
            if card_ended_it {
                app.warn(tr(k::msg::CARD_DECODE_OFF));
            }
            // without FFmpeg the FFmpeg window opens once, with one notice (windows-build)
            app.ffmpeg_startup_check();
            // no per-user directory: the data lives in temp and may vanish (windows-build)
            if kt_dirs::is_fallback() {
                app.warn(crate::tf!(k::msg::DATA_DIR_TEMP, crate::journal::data_dir().display()));
            }
            // "Restore the project" in the crash window: the person asked, an empty list is said
            app.offer_recovery(!crate::supervisor::after_crash());
            match window {
                Some(tile) if after_ffmpeg => {
                    app.start.welcome.primary = tile;
                    app.start.after_ffmpeg = true;
                }
                Some(tile) => app.open_welcome(&cc.egui_ctx, Some(tile), false),
                None => {}
            }
            // the app behind a lock: a detached window's OS window is painted on its own (a deferred viewport)
            // and draws its window through the app's sites (detached-windows D1). eframe runs every pass on this
            // thread, so the lock is never contended; a pass that finds it held asks a repaint and draws nothing.
            let shared = std::sync::Arc::new(std::sync::Mutex::new(app));
            let weak = std::sync::Arc::downgrade(&shared);
            crate::window_shell::set_host(
                std::sync::Arc::new(move |ui: &mut egui::Ui, id: egui::Id, key: &'static str| {
                    let Some(app) = weak.upgrade() else { return };
                    // eframe runs every pass on this one thread: the lock is free whenever a pass starts
                    let got = app.try_lock();
                    debug_assert!(got.is_ok(), "a detached window's pass found the app locked");
                    if let Ok(mut app) = got {
                        app.draw_detached(ui, id, key);
                    }
                }),
            );
            Ok(Box::new(SharedApp(shared)))
        }),
    );
    // the app and its threads are dropped (each join bounded): the drops' records reach the file
    // before the C exit hooks run (close-while-busy)
    kt_time::shutdown::mark(kt_time::trace::shutdown::RETURNED, "eframe");
    note_trace_flush();
    // a window that never opened says why in the journal, and nothing else flushes it
    crate::journal::flush(std::time::Duration::from_secs(1));
    ran
}

/// The last run ended while a first file of its kind was tried on the card (device-decode-sources D2): the choice
/// is turned off, or every start would end there.
pub(crate) fn card_ended_the_last_run(store: &mut crate::user_store::StartStore, marks: &std::path::Path) -> bool {
    let tried = kt_ffmpeg::take_decode_marks(marks);
    if tried.is_empty() {
        return false;
    }
    crate::journal::log("FFMPEG", &format!("the last run ended while it tried the card: {}", tried.join(", ")));
    store.refuse_card();
    true
}

impl KtApp {
    /// The header of the arrangements whose columns are not at the window's top: the logo, the
    /// menu and the project title on the left, the window buttons on the right, on one row that
    /// the Classic arrangement splits between its two columns.
    fn draw_header_row(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("header_row")
            .resizable(false)
            .exact_size(22.0)
            .frame(egui::Frame::new().fill(crate::theme::WINDOW))
            .show(ui, |ui| {
                let row = ui.max_rect();
                let buttons = if self.window_frame == crate::window_frame::Frame::System { 0.0 } else { WINDOW_BUTTONS_W };
                let split = row.right() - buttons;
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(row.min, egui::pos2(split, row.bottom()))),
                    |ui| self.draw_column_header(ui),
                );
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(split, row.top()), row.max)),
                    |ui| self.draw_window_buttons(ui),
                );
            });
    }

    /// The timeline with its button row under it.
    fn draw_timeline_area(&mut self, ui: &mut egui::Ui) {
        let _cost = crate::frame_cost::span(crate::frame_cost::Stage::Timeline);
        let full = ui.available_rect_before_wrap();
        self.timeline_rect = full;
        let strip_h = 34.0;
        let tl_rect = egui::Rect::from_min_max(
            full.min,
            egui::pos2(full.right(), full.bottom() - strip_h),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(tl_rect), |ui| {
            self.draw_timeline(ui);
        });
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
                egui::pos2(full.left(), full.bottom() - strip_h),
                full.max,
            )),
            |ui| {
                self.draw_toolbar_strip(ui);
            },
        );
    }

    /// The left column: the media bin, under the header when the column stands at the window's top.
    fn draw_bin_column(&mut self, ui: &mut egui::Ui, header: bool) {
        let _cost = crate::frame_cost::span(crate::frame_cost::Stage::Bin);
        // LIMIT SET ON COMPLAINT of item 4 round 13 — do not squeeze without a new
        // request from the user: 420 px were insurance of round 7.1, in round 9 raised to
        // half the window by his direct request, and in round 11 I cut them
        // back “by analogy” with the meters and broke the work for the third time.
        let column = egui::Panel::left("left_col")
            .frame(crate::theme::panel_frame())
            .resizable(true)
            .default_size(232.0)
            .min_size(72.0)
            .max_size((ui.max_rect().width() * 0.7).max(420.0))
            .show(ui, |ui| {
                // header: logo + menu + project name (items 15, 6, 7 round 8)
                if header {
                    self.draw_column_header(ui);
                    ui.add_space(2.0);
                }
                // Round 7 item 27: content in a ScrollArea — the panel frame no longer outgrows its
                // height, and the egui separator no longer climbs onto the timeline
                // (panel.rs takes the ACTUAL rect of the frame); the column also
                // scrolls at a small window height.
                // auto_shrink by WIDTH is mandatory: [false] made the content
                // demand the whole available width, the panel swelled to the content
                // and ate the preview (regression of item 3 round 7.1). For height
                // false — for the sake of item 27 (the frame does not outgrow the panel).
                egui::ScrollArea::vertical().auto_shrink([true, false]).show(ui, |ui| {
                    // the bin keeps the whole column (diagnostics-three-graphs): its frame reaches
                    // the column's bottom, so the space under the cards is the bin's background
                    // (drop, right click); `clip_rect` is the column's viewport (R.16)
                    let frame = egui::Frame::group(ui.style());
                    let margins = frame.total_margin().sum().y;
                    let fill = (ui.clip_rect().bottom() - ui.cursor().top() - margins).max(0.0);
                    frame
                        .fill(crate::theme::WINDOW)
                        .corner_radius(1.0)
                        .show(ui, |ui| {
                            ui.set_min_height(fill);
                            self.draw_bin(ui);
                        });
                    // the perf box that stood here lives in the Diagnostics window
                    // (diagnostics-three-graphs, kkt-26.11.01 item 14): the column is the bin's
                });
            });
        // the column's own rect: its right edge is the separator a person drags. The bin's rect
        // is the scroll area's content, which a shown scrollbar narrows (found-defects 729)
        crate::widgets::field_probe::note("bin.column", column.response.rect);
    }

    /// The meters column and its drag strip; the window buttons stand on it in the arrangement
    /// that has it at the window's top right.
    fn draw_meters_column(&mut self, ui: &mut egui::Ui, window_buttons: bool) {
        let host = ui.max_rect();
        // We hold the WIDTH ourselves, the standard resizable is off (item 6 round 13):
        // the egui grip is ±8 px over the WHOLE height of the panel and is registered
        // AFTER its content (as designed in egui), so it won over
        // the window buttons, and “minimize” was pressed halfway. Our own strip
        // lies to the LEFT of the panel and does not go inside it.
        let mw = self.meters_w.clamp(METERS_W_MIN, METERS_W_MAX);
        egui::Panel::right("meters_col")
            .resizable(false)
            .exact_size(mw)
            .frame(egui::Frame::new().fill(crate::theme::PANEL))
            .show(ui, |ui| {
                // window buttons — here, in the layout (item 15 round 8)
                if window_buttons {
                    self.draw_window_buttons(ui);
                }
                // the program stage under the meters (loudness-norms)
                // top to bottom: the peak meters, the loudness readout, the monitor's own row (program-loudness-levels D6)
                let all = ui.available_rect_before_wrap();
                let (rest, monitor) = all.split_top_bottom_at_y(all.bottom() - crate::program_ui::MONITOR_H);
                ui.scope_builder(egui::UiBuilder::new().max_rect(monitor.shrink(1.0)), |ui| self.draw_monitor_row(ui));
                if self.model.editing().is_some() {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| self.draw_meters(ui));
                    return;
                }
                let (meters, row) = rest.split_top_bottom_at_y(rest.bottom() - crate::program_ui::PROGRAM_H);
                ui.scope_builder(egui::UiBuilder::new().max_rect(meters), |ui| self.draw_meters(ui));
                ui.scope_builder(egui::UiBuilder::new().max_rect(row.shrink(1.0)), |ui| self.draw_program_row(ui));
            });
        // the drag strip — already OUTSIDE the panel: the panel itself took the space for it,
        // so the right edge of the remaining space is its left edge.
        // Below the window drag strip, so as not to contend with it.
        {
            // the panel’s edge is computed from the window (ui.max_rect(): the panel
            // does not shrink it), the strip lies to the LEFT of it and does not go into the panel
            // (in the row of the timeline — from the row itself)
            let win = if window_buttons { ui.ctx().content_rect() } else { host };
            let edge = win.right() - mw;
            let top = if window_buttons { win.top() + TOP_DRAG_H } else { win.top() };
            let sep = egui::Rect::from_min_max(
                egui::pos2(edge - METERS_SEP_W, top),
                egui::pos2(edge, win.bottom()),
            );
            let r = ui.interact(sep, egui::Id::new("meters-sep"), egui::Sense::drag());
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if r.dragged()
                && let Some(pos) = r.interact_pointer_pos()
            {
                self.meters_w = (win.right() - pos.x).clamp(METERS_W_MIN, METERS_W_MAX);
                self.dirty_ui = true;
            }
        }
    }

    /// The centre: the preview with its controls under it, the meters beside it where they stand.
    fn draw_centre(&mut self, ui: &mut egui::Ui, arrangement: Arrangement) {
        let _cost = crate::frame_cost::span(crate::frame_cost::Stage::Centre);
        let p = self.model.project();
        if let Some(r) = p.region
            && !p.loop_enabled
            && self.player.transport.is_playing()
            && self.player.transport.playhead() >= r.end
            && self.player.transport.playhead() < r.end + Tick(9000)
        {
            self.player.pause();
            // like a manual pause: double Space after an auto-pause = stop
            // to the start of the region (item 29 round 7)
            self.paused_at = Some(self.key_clock.frame_at);
        }
        egui::Panel::bottom("prev_controls").show(ui, |ui| {
            ui.add_space(3.0);
            self.draw_preview_controls(ui);
            ui.add_space(3.0);
        });
        if matches!(arrangement, Arrangement::Classic | Arrangement::TimelineOnTop) {
            self.draw_meters_column(ui, arrangement == Arrangement::Classic);
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            // Item 2 round 9: a CONTINUOUS window-drag zone across the full width.
            // The strip is invisible and lies between the resize edge (WIN_EDGE)
            // and the bottom of the column headers, so it takes no space and
            // joins the header on the left and the window buttons on the right.
            // The other arrangements have the header row for this.
            if arrangement == Arrangement::Classic && self.window_frame == crate::window_frame::Frame::Borderless {
                let full = ui.available_rect_before_wrap();
                // In the maximized window there is NO resize (the block below is disabled
                // by the maximized guard), so the top WIN_EDGE pixels
                // remained DEAD: you drag at the very edge — nothing, a little lower — it works
                // (item 11 round 13). We hand them over to the drag.
                let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                let top = if maximized { full.top() } else { full.top() + WIN_EDGE };
                let strip = egui::Rect::from_min_max(
                    egui::pos2(full.left() - 8.0, top),
                    egui::pos2(full.right() + 8.0, full.top() + TOP_DRAG_H),
                );
                let bg = ui.interact(
                    strip,
                    ui.id().with("top-drag"),
                    egui::Sense::click_and_drag(),
                );
                self.window_drag_from(&bg, ui.ctx());
                // The strip takes NO SPACE (item 1 round 11): previously here stood
                // advance_cursor_after_rect, and the preview lost 20 px of height for nothing.
                // The strip does not steal clicks — egui looks up the click target and
                // the drag target independently, and the preview itself does not accept
                // clicks above TOP_DRAG_H.
            }
            if self.preview_detached {
                ui.centered_and_justified(|ui| {
                    ui.weak(tr(k::hint::PREVIEW_DETACHED));
                });
            } else {
                self.draw_preview(ui);
            }
        });
    }
}

impl KtApp {
    /// The File → Import an old-version project… menu (R.67; with R.70 — one
    /// door for the legacy `.ktproj`, our old `.otio` and a foreign `.otio`;
    /// the former separate item “Import .ktproj…” was merged here).
    pub fn import_older_dialog(&mut self) {
        if self.guard_unsaved(Pending::ImportOlder) {
            self.import_older_dialog_now();
        }
    }

    fn import_older_dialog_now(&mut self) {
        let Some(p) = pick_file(
            tr(k::dialog::IMPORT_OLDER),
            "Kinetren .kt / OpenTimelineIO / legacy .ktproj",
            &[kt_model::project_file::FORMER_EXTENSION, "otio", "ktproj"],
        ) else {
            return;
        };
        self.import_older_path(&p);
    }

    /// The import body by path — shared by the dialog and by a file passed at
    /// startup (the live scenario and the command line). No lock is put
    /// on the source: after import the document is unnamed, and it does not yet
    /// have a project file.
    pub(crate) fn import_older_path(&mut self, p: &Path) {
        self.ask_open(p.to_path_buf(), OpenThen::Import, None);
    }

    /// File → Export → OpenTimelineIO… (R.70): a SEPARATE named action,
    /// not a save. The exchange file is self-sufficient — the timeline body inline in
    /// each instance, the foreign passthrough is put back in place. The project
    /// remains `.kt` in this case, the asterisk does not go out: an export is not a project write.
    pub fn export_otio_dialog(&mut self) {
        let hint = self
            .project_path
            .as_deref()
            .or(self.save_hint.as_deref())
            .map(|p| p.with_extension("otio"));
        let Some(dst) = pick_save(
            tr(k::dialog::EXPORT_OTIO),
            "OpenTimelineIO",
            &["otio"],
            hint.as_deref(),
            "untitled.otio",
        ) else {
            return;
        };
        let dst = if dst.extension().is_none() { dst.with_extension("otio") } else { dst };
        self.export_otio_to(&dst);
    }

    /// The export body by path — for the menu item and for the live scenario.
    pub(crate) fn export_otio_to(&mut self, dst: &Path) {
        let out = kt_otio::save_project(&self.model.document(), &self.retained, dst.parent());
        // two fsyncs: off the UI thread, the notice when it is done (found-defects 840)
        let dst = dst.to_path_buf();
        self.disk_write(
            move || write_project_atomic(&dst, &out).map(|()| dst.display().to_string()),
            |app, done| match done {
                Ok(p) => app.note(crate::tf!(k::msg::EXPORTED, p)),
                Err(e) => app.warn(crate::tf!(k::msg::SAVE_FAILED, e)),
            },
        );
    }

}

/// Merge overlapping/adjacent warmth ranges into one list
/// (R.46, item 322): pieces of one clip may be warmed at different decode
/// qualities, but the bar under the clip is one.
pub fn merge_runs(mut runs: Vec<std::ops::Range<i64>>) -> Vec<std::ops::Range<i64>> {
    if runs.len() < 2 {
        return runs;
    }
    runs.sort_by_key(|r| r.start);
    let mut out: Vec<std::ops::Range<i64>> = Vec::with_capacity(runs.len());
    for r in runs {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// Frame safe-zone rectangles: action 5 % and title 10 % from each
/// side (percentages — F-TXT-001, a legacy of CRT tubes).
pub(crate) fn safe_zone_rects(img: egui::Rect) -> [egui::Rect; 2] {
    let inset = |f: f32| {
        egui::Rect::from_min_max(
            img.min + egui::vec2(img.width() * f, img.height() * f),
            img.max - egui::vec2(img.width() * f, img.height() * f),
        )
    };
    [inset(0.05), inset(0.10)]
}

/// A paste's media fix (found-defects 943): the commands that bring copied files back, and the ids moved.
pub(crate) type MediaFix = (Vec<Command>, Vec<(MediaId, MediaId)>);

/// What the preview's right-click menu asked for (one body, two hosts: the picture and the R.64
/// frame over it).
#[derive(Default)]
pub(crate) struct PreviewMenuPick {
    picked: bool,
    cycle: bool,
    toggle: bool,
    mask_tool: Option<crate::maskctl::MaskTool>,
    /// The shown raster, the last size and the key that saves again, for "Save frame as image" (save-frame D3, D5).
    raster: (u32, u32),
    last: crate::save_frame::FrameSize,
    key: String,
    hint: String,
    save_frame: Option<crate::save_frame::FramePick>,
    /// Copy frame's key and hint (frame-hold-kinds D4) and whether it was picked.
    copy_key: String,
    copy_hint: String,
    copy_frame: bool,
}

impl KtApp {
    /// A pick for the preview's menu: the shown raster, the last size and its key for "Save frame as image".
    pub(crate) fn preview_pick(&self) -> PreviewMenuPick {
        let key = self.start.controls.label(crate::controls::Cmd::SaveFrame).to_string();
        let copy_key = self.start.controls.label(crate::controls::Cmd::CopyFrame).to_string();
        let copy_hint = self.needs_file(tr(k::tl::menu::COPY_FRAME_HINT));
        PreviewMenuPick { raster: self.shown_raster(), last: self.last_frame_size(), hint: self.frame_hint(&key), key, copy_key, copy_hint, ..Default::default() }
    }
}

impl KtApp {
    /// The preview's right-click menu body.
    pub(crate) fn preview_menu_ui(
        ui: &mut egui::Ui,
        detached: bool,
        mode_now: crate::geomctl::GeomMode,
        pick: &mut PreviewMenuPick,
    ) {
        pick.picked = true;
        // FRAME CONTROLS (R.64) — as the first item: this is the thing
        // for which people most often come to the preview with the right button.
        // One item for all three states: exactly one set is active
        // (the Resolve rule), and it has one switch.
        let r = ui.button(crate::tf!(
            k::geomctl::TOGGLE,
            crate::geomctl::mode_name(mode_now.next())
        ));
        crate::widgets::field_probe::note("geom.toggle", r.rect);
        if r.clicked() {
            pick.cycle = true;
            ui.close();
        }
        // MASKS of the selected event's picture (shape-masks): where a person
        // looks for them — on the picture itself
        let mr = ui.menu_button(tr(k::masks::MENU), |ui| {
            for (tool, label, probe) in [
                (crate::maskctl::MaskTool::Rect, tr(k::masks::RECT), None),
                (crate::maskctl::MaskTool::Ellipse, tr(k::masks::ELLIPSE), None),
                (crate::maskctl::MaskTool::Pen, tr(k::masks::PEN), Some("mask.menu.pen")),
                (crate::maskctl::MaskTool::Wand, tr(k::masks::WAND), Some("mask.menu.wand")),
            ] {
                let r = ui.button(label);
                if let Some(probe) = probe {
                    crate::widgets::field_probe::note(probe, r.rect);
                }
                if r.clicked() {
                    pick.mask_tool = Some(tool);
                    ui.close();
                }
            }
        });
        crate::widgets::field_probe::note("mask.menu", mr.response.rect);
        crate::widgets::hint(&mr.response, tr(k::masks::MENU_HINT));
        // the frame shown, rendered as the export renders it (save-frame D5): where a person looks at the frame
        let (raster, last, key) = (pick.raster, pick.last, pick.key.clone());
        let fr = ui.menu_button(tr(k::frame::MENU), |ui| {
            if let Some(p) = KtApp::frame_sizes_menu(ui, raster, last, &key) {
                pick.save_frame = Some(p);
            }
        });
        crate::widgets::field_probe::note("preview.save_frame", fr.response.rect);
        crate::widgets::hint(&fr.response, &pick.hint);
        // Copy frame (frame-hold-kinds D4): one body with the event's menu item
        let r = crate::widgets::menu_button(ui, tr(k::tl::menu::COPY_FRAME), &pick.copy_key);
        crate::widgets::field_probe::note("preview.copy_frame", r.rect);
        crate::widgets::hint(&r, &pick.copy_hint);
        if r.clicked() {
            pick.copy_frame = true;
            ui.close();
        }
        ui.separator();
        let label = if detached {
            tr(k::menu::view::ATTACH_PREVIEW)
        } else {
            tr(k::menu::view::DETACH_PREVIEW)
        };
        if ui.button(label).clicked() {
            pick.toggle = true;
            ui.close();
        }
    }

    /// Apply what the preview's menu asked for.
    pub(crate) fn apply_preview_pick(&mut self, pick: PreviewMenuPick) {
        if pick.cycle {
            self.cycle_geom_mode();
        }
        if let Some(tool) = pick.mask_tool {
            match self.geom_target() {
                Ok(id) => self.arm_mask_tool(crate::maskctl::MaskOwner::Picture(id), tool),
                Err(why) => self.refuse(why.key()),
            }
        }
        if pick.picked {
            self.set_panel_target(crate::ctx_menu::PanelTarget::Preview);
        }
        if let Some(p) = pick.save_frame {
            self.frame_pick(p);
        }
        if pick.copy_frame {
            self.copy_frame();
        }
        if pick.toggle {
            self.preview_detached = !self.preview_detached;
            self.dirty_ui = true;
        }
    }
}

/// The cache folder of a project file; an untitled project's lies under the user's data folder.
pub(crate) fn cache_folder_of(project: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    match project {
        // an unnamed recovery lies in the user's data folder: its project is untitled
        Some(p) if !p.starts_with(crate::journal::data_dir()) => Some(kt_media::cache_folder::of_project(p)),
        _ => kt_media::cache_folder::untitled(),
    }
}

/// Plugins found on opening, each with the places it sits on in words: "events: 10, 11; tracks: V1".
pub(crate) fn plugin_places_text<T: PartialEq>(found: Vec<(T, kt_model::PluginPlace)>) -> Vec<(T, String)> {
    use kt_model::{LaneKind, PluginPlace as P};
    let mut by: Vec<(T, [Vec<String>; 4])> = Vec::new();
    for (what, place) in found {
        let at = by.iter().position(|(w, _)| *w == what).unwrap_or_else(|| {
            by.push((what, Default::default()));
            by.len() - 1
        });
        let (group, text) = match place {
            P::Event(id) => (0, id.0.to_string()),
            P::Transition(id) => (1, id.0.to_string()),
            P::Layer(id) => (2, id.0.to_string()),
            P::Track(kind, lane) => {
                let letter = match kind {
                    LaneKind::Video => "V",
                    LaneKind::Audio => "A",
                    LaneKind::Morph => "M",
                    LaneKind::Camera => "C",
                };
                (3, format!("{letter}{}", lane + 1))
            }
        };
        by[at].1[group].push(text);
    }
    let keys = [k::msg::PLACES_EVENTS, k::msg::PLACES_TRANSITIONS, k::msg::PLACES_LAYERS, k::msg::PLACES_TRACKS];
    by.into_iter()
        .map(|(what, groups)| {
            let said: Vec<String> = groups
                .into_iter()
                .zip(keys)
                .filter(|(g, _)| !g.is_empty())
                .map(|(g, key)| crate::tf!(key, g.join(", ")))
                .collect();
            (what, said.join("; "))
        })
        .collect()
}

/// What Copy took, for Cut to take away (kkt-26.11.29 F3).
pub enum Took {
    Region(kt_model::Region),
    Part(Vec<ClipId>, kt_model::Region),
    Events,
}

#[cfg(test)]
mod repaint_tests {
    use super::repaint_delay;

    /// Test 58 (item 15 of round 6; replaces the former rules “from pause with a
    /// region — always back to the start” by the user's sanction): transport state machine
    /// Space — pause in place; resume from the spot; double Space (within the
    /// DOUBLE_PAUSE_MS window) = stop to the start of the region/0; resume with loop on and
    /// cursor outside the region — from the start of the region (wrap works from inside).
    #[test]
    fn t58_transport_toggle_rules() {
        use super::{KtApp, TransportAction as A};
        let toggle = KtApp::transport_toggle;
        // playing → pause (cursor not touched)
        assert_eq!(toggle(true, false, 500, Some((100, 200)), true), A::Pause);
        // pause → resume from the spot (region exists, but cursor inside / loop any)
        assert_eq!(toggle(false, false, 150, Some((100, 200)), true), A::Resume { seek: None });
        assert_eq!(toggle(false, false, 150, Some((100, 200)), false), A::Resume { seek: None });
        assert_eq!(toggle(false, false, 5, None, false), A::Resume { seek: None });
        // loop on, cursor OUTSIDE the region → resume from the start of the region
        assert_eq!(
            toggle(false, false, 500, Some((100, 200)), true),
            A::Resume { seek: Some(100) }
        );
        // t73 (item 29 of round 7, a sanctioned amendment of t58): loop off,
        // cursor ON/PAST the end of the region (after auto-pause) → Play plays the
        // region again from the start; previously Resume{None} with the same frame
        // fell back into the auto-pause window — “play does nothing”
        assert_eq!(
            toggle(false, false, 500, Some((100, 200)), false),
            A::Resume { seek: Some(100) }
        );
        assert_eq!(
            toggle(false, false, 200, Some((100, 200)), false),
            A::Resume { seek: Some(100) }
        );
        // ...but playback BEFORE the region is not touched (cursor < start)
        assert_eq!(toggle(false, false, 50, Some((100, 200)), false), A::Resume { seek: None });
        // double Space in pause → stop to the start of the region (or 0)
        assert_eq!(toggle(false, true, 150, Some((100, 200)), false), A::SeekStart(100));
        assert_eq!(toggle(false, true, 150, None, false), A::SeekStart(0));
        // empty region is ignored
        assert_eq!(toggle(false, true, 150, Some((100, 100)), true), A::SeekStart(0));
        assert_eq!(toggle(false, false, 500, Some((100, 100)), true), A::Resume { seek: None });
    }

    /// Test 765 (R.64): the preview fraction is SIMILAR to the project frame.
    ///
    /// Independent even rounding of the axes gave 1920×1080 → 240×134 at
    /// 1/8 and 120×66 at 1/16 (1.791 and 1.818 against 1.778): “fit”
    /// computed a different frame in the preview than in the export, and the on-screen control
    /// would show something other than what goes into the file.
    #[test]
    fn t765_preview_fraction_keeps_the_project_aspect() {
        use super::preview_quality_for;
        for (pw, ph) in [(1920u32, 1080u32), (1080, 1920), (1280, 720), (1998, 1080)] {
            let want = pw as f64 / ph as f64;
            for f in [1.0f32, 0.5, 0.25, 0.125, 0.0625] {
                let q = preview_quality_for(pw, ph, f);
                assert!(q.width >= 2 && q.height >= 2, "{pw}x{ph} @{f}: degenerate size {q:?}");
                assert!(
                    q.width.is_multiple_of(2) && q.height.is_multiple_of(2),
                    "{pw}x{ph} @{f}: odd size {q:?} — the 4:2:0 decoder will not return it"
                );
                // the aspect deviation — no more than half a pixel on the
                // SHORT side (parity does not allow more precision)
                let got = q.width as f64 / q.height as f64;
                let short = q.width.min(q.height) as f64;
                let tol = want * (0.5 / short) * 2.0;
                assert!(
                    (got - want).abs() <= tol,
                    "{pw}x{ph} @{f}: preview {q:?} is not similar to the frame — {got:.4} against {want:.4} \
                     (tolerance {tol:.4})"
                );
            }
        }
        // The FRAME of EVERY rule is the same in FRACTIONS of the canvas at all fractions —
        // that is the purpose of similarity: preview and export must compute
        // one frame. (The check lives here, not in kt-fx: there is no preview
        // fraction there, while kt-app has both halves.) "As is" joined in
        // still-image-frame-rule: counted in canvas pixels, a 720×720 picture filled the
        // whole height of a ½ preview and half of the export.
        use kt_fx::conform::ConformRule as R;
        for (view, rule) in [(1080.0f64, 1920.0f64), (3840.0, 2160.0), (720.0, 720.0)]
            .into_iter()
            .flat_map(|v| [R::Fit, R::Fill, R::Stretch, R::AsIs].map(|r| (v, r)))
        {
            let mut ref_frac: Option<(f64, f64)> = None;
            for f in [1.0f32, 0.5, 0.25, 0.125, 0.0625] {
                let q = preview_quality_for(1920, 1080, f);
                let canvas = (q.width as f64, q.height as f64);
                let d = kt_fx::conform::LeadCtx::new(Some(view), rule)
                    .in_raster((1920, 1080))
                    .dest(Some(view), canvas);
                let frac = (d.0 / canvas.0, d.1 / canvas.1);
                match ref_frac {
                    None => ref_frac = Some(frac),
                    Some(r) => {
                        // a pixel of the canvas, relative to the frame: fill runs past the canvas, and
                        // the rounding of a small canvas grows with the overflow
                        let tol = r.0.max(r.1).max(1.0) / q.width.min(q.height) as f64;
                        assert!(
                            (frac.0 - r.0).abs() <= tol && (frac.1 - r.1).abs() <= tol,
                            "view {view:?} {rule:?} @{f}: the frame in canvas fractions diverged — \
                             {frac:?} against {r:?} (tolerance {tol:.4})"
                        );
                    }
                }
            }
        }

        // …and this is NOT “any size fits”: the former independent
        // rounding does not pass its own tolerance at these same fractions
        for (f, w, h) in [(0.125f32, 240u32, 134u32), (0.0625, 120, 66)] {
            let want = 1920.0 / 1080.0;
            let got = w as f64 / h as f64;
            let tol = want * (0.5 / h.min(w) as f64) * 2.0;
            assert!(
                (got - want).abs() > tol,
                "the scene is degenerate: the previous rounding @{f} ({w}x{h}) fit within tolerance"
            );
            let now = preview_quality_for(1920, 1080, f);
            assert_ne!(
                (now.width, now.height),
                (w, h),
                "the @{f} share stayed the same — the function changed nothing"
            );
        }
    }

    /// Test 39 (item 1, v1.4): the preview key is aligned to the fps grid — within
    /// one frame cell the key is stable (the texture is not re-uploaded),
    /// at the boundary — a new one. The V-fps counter grows only on a new key.
    #[test]
    fn t39_preview_key_is_grid_aligned() {
        use super::preview_key_tick;
        let grid = kt_time::FpsGrid::new(30); // step 3000 ticks
        assert_eq!(preview_key_tick(grid, kt_time::Tick(0)), 0);
        assert_eq!(preview_key_tick(grid, kt_time::Tick(1)), 0);
        assert_eq!(preview_key_tick(grid, kt_time::Tick(2999)), 0, "inside the cell the key is the same");
        assert_eq!(preview_key_tick(grid, kt_time::Tick(3000)), 3000, "the boundary — a new key");
        // UI simulation at 60 fps (step 1500 ticks) on a 30 fps project:
        // of 60 ui frames exactly 30 yield a new key
        let mut shown = 0u64;
        let mut prev: Option<i64> = None;
        for ui_frame in 0..60i64 {
            let key = preview_key_tick(grid, kt_time::Tick(ui_frame * 1500));
            if prev != Some(key) {
                shown += 1;
            }
            prev = Some(key);
        }
        assert_eq!(shown, 30, "V-fps counts project frames, not UI frames");
    }

    /// Test 46 (items 4–5 of v1.4, REWRITTEN in R.57 item 455): mapping of the
    /// speed strip.
    ///
    /// The owner's claim: “the range −0.25…0…0.25 turns into 0, and I
    /// must be able to set 0.05 or −0.03”. The cause was right here: the dead zone of 7 % of
    /// travel gave 0, and its EDGE already equalled 0.25× — the interval (0, 0.25) was
    /// unrepresentable by construction. So the test now asserts not
    /// “the dead zone is wide”, but the reverse: only a narrow zone gives zero,
    /// the floor has no cliff, and 0.05 and 0.03 are spaced so that
    /// one can hit them with a mouse.
    #[test]
    fn t46_rate_slider_mapping() {
        use super::{RATE_FLOOR, RATE_MAX, RATE_STOP, rate_to_slider, slider_to_rate};
        // --- stop: ONLY |t| < RATE_STOP
        for t in [0.0f32, 0.01, -0.01, 0.0179, -0.0179] {
            assert_eq!(slider_to_rate(t), 0.0, "t={t} must be a stop");
        }
        for t in [RATE_STOP, -RATE_STOP, 0.02, -0.02, 0.05] {
            assert_ne!(slider_to_rate(t), 0.0, "t={t} is outside the stop zone, yet returns 0");
        }
        // --- continuity at the floor: a cliff at the edge of the zone — no more than RATE_FLOOR
        // (before R.57 it was 0.25× — and that is the defect)
        let edge = slider_to_rate(RATE_STOP);
        assert!(
            (edge - RATE_FLOOR).abs() < 1e-6,
            "the edge of the stop zone must give floor {RATE_FLOOR}, but gives {edge}"
        );
        // --- oddness
        for t in [0.02f32, 0.1, 0.3, 0.7, 1.0] {
            assert_eq!(slider_to_rate(t), -slider_to_rate(-t), "oddness violated at t={t}");
        }
        // --- strict monotonicity in steps of 0.001 (no plateaus or dips)
        let mut prev = 0.0f32;
        let mut t = RATE_STOP;
        while t <= 1.0 {
            let r = slider_to_rate(t);
            assert!(r > prev, "does not grow: t={t} gives {r} after {prev}");
            prev = r;
            t += 0.001;
        }
        // --- bounds
        assert!((slider_to_rate(1.0) - RATE_MAX).abs() < 1e-5);
        assert!((slider_to_rate(-1.0) + RATE_MAX).abs() < 1e-5);
        // --- round-trip, including WHAT THE OWNER ASKED FOR
        for r in [0.01f32, 0.03, 0.05, 0.1, 0.25, 0.5, 1.0, 1.5, 2.0, -0.03, -0.25, -1.0, -2.0] {
            let back = slider_to_rate(rate_to_slider(r));
            assert!((back - r).abs() < 1e-4, "round-trip {r} → {back}");
        }
        assert_eq!(rate_to_slider(0.0), 0.0, "stop — the center of the band");
        // |r| > 2 sits on the edge: the label stays visible
        assert_eq!(rate_to_slider(8.0), 1.0);
        assert_eq!(rate_to_slider(-8.0), -1.0);
        // --- 1× sits within [0.65, 0.80] of travel: there must be room on the right
        // for acceleration, and the whole slow section on the left
        let one = rate_to_slider(1.0);
        assert!((0.65..=0.80).contains(&one), "1× drifted by {one} steps");
        // --- 0.05 and 0.03 are spaced ~2 px apart (half of the 85 px strip):
        // “hit with the mouse on the first try” — rule 1. Before R.57 both values
        // lay in the dead zone and were indistinguishable from zero AT ALL.
        let px = |r: f32| rate_to_slider(r) * 85.0;
        assert!(
            px(0.05) - px(0.03) >= 1.9,
            "0.03 and 0.05 stuck together: {} px against {} px",
            px(0.03),
            px(0.05)
        );
    }

    /// Test 626 (R.57): arithmetic of input and fine adjustment.
    #[test]
    fn t626_rate_entry_arithmetic() {
        use super::{
            ENGINE_RATE_MAX, RATE_FLOOR, SPEED_FINE_DIV, boost_needs_update, drag_advance,
            normalize_rate, parse_rate_text,
        };
        // --- normalize_rate: almost-zero = stop, otherwise floor and ceiling with sign
        assert_eq!(normalize_rate(0.0), 0.0);
        assert_eq!(normalize_rate(0.004), 0.0);
        assert_eq!(normalize_rate(-0.004), 0.0);
        assert_eq!(normalize_rate(0.006), RATE_FLOOR, "above the threshold — not zero but the floor");
        assert_eq!(normalize_rate(0.05), 0.05);
        assert_eq!(normalize_rate(-0.03), -0.03);
        assert_eq!(normalize_rate(99.0), ENGINE_RATE_MAX);
        assert_eq!(normalize_rate(-99.0), -ENGINE_RATE_MAX);
        assert_eq!(normalize_rate(f32::NAN), 0.0);
        // --- parse_rate_text: what a person actually types
        for (s, want) in [
            ("0.05", 0.05f32),
            ("0,05", 0.05),
            ("-0.03", -0.03),
            ("\u{2212}0,03", -0.03), // typographic minus
            ("+1.5", 1.5),
            ("2×", 2.0),
            ("2x", 2.0),
            (" 0.5 ", 0.5),
        ] {
            let got = parse_rate_text(s).unwrap_or_else(|| panic!("“{s}” was not parsed"));
            assert!((got - want).abs() < 1e-6, "“{s}” → {got}, expected {want}");
        }
        for s in ["", "×", "--1", "fast", "1.2.3"] {
            assert!(parse_rate_text(s).is_none(), "“{s}” was parsed, and it should not have been");
        }
        // --- drag_advance: Shift divides the INCREMENT, not the position
        assert_eq!(drag_advance(85.0, 6.0, false), 91.0);
        assert_eq!(drag_advance(85.0, 6.0, true), 85.0 + 6.0 / SPEED_FINE_DIV);
        // a chain with Shift in the middle of a gesture does not teleport the value: it
        // continues from the same place where it was
        let mut vx = 85.0f32;
        for _ in 0..4 {
            vx = drag_advance(vx, 8.0, false);
        }
        let plain = vx;
        vx = drag_advance(vx, 8.0, true);
        assert!(
            vx > plain && vx - plain < 8.0,
            "Shift must slow the motion, not jump: {plain} → {vx}"
        );
        // --- acceleration hysteresis is RELATIVE
        assert!(boost_needs_update(1.05, 1.0, 1.0), "on a 1× base, 5 % must get there");
        assert!(!boost_needs_update(1.005, 1.0, 1.0), "on a 1× base, 0.5 % is noise");
        // the former absolute threshold 0.02 at base 0.05 is 40 % of the base:
        // the acceleration physically did not reach the engine
        assert!(
            boost_needs_update(0.06, 0.05, 0.05),
            "on a 0.05 base the double acceleration must reach the player"
        );
    }

    /// Test 47 (addition, regression of item 2 of round 5): the dnd position lives during
    /// hover and on the drop frame — the former unconditional take() erased it
    /// every frame, the drop always fell on the playhead, the silhouette was not drawn.
    #[test]
    fn t47_dnd_hover_survives_until_drop() {
        use super::dnd_keep_hover;
        assert!(dnd_keep_hover(true, false), "during hover — it persists");
        assert!(dnd_keep_hover(false, true), "on a drop frame (hover is already empty) — it persists");
        assert!(dnd_keep_hover(true, true));
        assert!(!dnd_keep_hover(false, false), "without hover and without a drop — it fades");
    }

    /// Test 74 (items 10–11 of R.7): the deferred-click machine for the preview —
    /// a single click waits for the double-click window and gives play/pause; a double
    /// cancels the single click and toggles detach.
    #[test]
    fn t74_preview_click_machine() {
        use super::{PendingOp as O, PreviewClick as C, preview_click_step};
        // click → arm, no action
        assert_eq!(preview_click_step(None, true, false, 300), (C::None, O::Arm));
        // window not yet expired → wait
        assert_eq!(preview_click_step(Some(100), false, false, 300), (C::None, O::Keep));
        // expired → play/pause
        assert_eq!(preview_click_step(Some(300), false, false, 300), (C::TogglePlay, O::Clear));
        assert_eq!(preview_click_step(Some(999), false, false, 300), (C::TogglePlay, O::Clear));
        // double click cancels the deferred single and detaches
        assert_eq!(preview_click_step(Some(120), false, true, 300), (C::ToggleDetach, O::Clear));
        // double without pending — also detach
        assert_eq!(preview_click_step(None, false, true, 300), (C::ToggleDetach, O::Clear));
        // no click and no pending — nothing
        assert_eq!(preview_click_step(None, false, false, 300), (C::None, O::Keep));
    }

    /// Test 92 (item 3 of round 10): project search — markers, media, tracks;
    /// case-insensitive, exact match ranks above substring.
    #[test]
    fn t92_search_hits() {
        use super::{HitKind, search_hits};
        use kt_model::*;
        use kt_time::Tick;
        let mut p = Project::new(ProjectSettings {
            fps: 30,
            width: 640,
            height: 360,
            sample_rate: 48000,
            pitch_engine: Default::default(),

            default_shape: Default::default(),

            conform: Default::default(),

            settings_explicit: false, precision: Default::default(),
        });
        p.media.push(MediaRef::new(MediaId(1), "/tmp/Interview.mp4"));
        p.markers.push(Marker::named(Tick(5000), "Intro"));
        p.markers.push(Marker::named(Tick(9000), "interview — start"));
        // the name of a track since R.62 lives on the object track
        p.track_at_mut(LaneKind::Audio, 0).unwrap().name = "Voice".into();
        let groups = vec![BinGroup {
            name: "City plans".into(),
            members: vec![MediaId(1)],
            locked: false,
        }];

        // empty query — empty result
        assert!(search_hits(&p, &groups, "   ").is_empty());

        // case does not matter; exact match first
        let hits = search_hits(&p, &groups, "intro");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Marker);
        assert_eq!(hits[0].at, 5000);

        // one substring finds both a marker and media
        let hits = search_hits(&p, &groups, "interview");
        assert!(hits.iter().any(|h| h.kind == HitKind::Marker));
        assert!(hits.iter().any(|h| h.kind == HitKind::Media));

        // a track by its user name and by its formula
        assert!(search_hits(&p, &groups, "voice").iter().any(|h| h.kind == HitKind::Track));
        assert!(search_hits(&p, &groups, "v1").iter().any(|h| h.kind == HitKind::Track));

        // no match
        assert!(search_hits(&p, &groups, "shchshch").is_empty());
        // bin groups are also searched by name (item 13, round 11)
        let hits = search_hits(&p, &groups, "plans");
        assert!(hits.iter().any(|h| h.kind == HitKind::Group), "group not found: {hits:?}");
        // an unnamed group does not appear in the results
        let anon = vec![BinGroup { name: String::new(), members: vec![MediaId(1)], locked: true }];
        assert!(search_hits(&p, &anon, "").is_empty());
    }

    /// Test 82 (item 16 of round 8): smart navigation — stop points and jumps.
    /// A cursor EXACTLY on a point moves further (does not stick), the chain of
    /// presses is monotonic, overlapping clips give one boundary.
    #[test]
    fn t82_stop_points_and_jumps() {
        use super::{next_stop, prev_stop, stop_points};
        use kt_model::*;
        use kt_time::Tick;
        let mut p = Project::new(ProjectSettings {
            fps: 30,
            width: 640,
            height: 360,
            sample_rate: 48000,
            pitch_engine: Default::default(),

            default_shape: Default::default(),

            conform: Default::default(),

            settings_explicit: false, precision: Default::default(),
        });
        p.media.push(MediaRef::new(MediaId(1), "synth:1"));
        let clip = |id: u64, start: i64, dur: i64| ClipEvent {
            role: None, holds: Vec::new(),
        trackers: Vec::new(),
            r#gen: None,
            gen_auto: Vec::new(),
            gen_source: None,
            overrides: Vec::new(),
            geometry: Default::default(),
            geometry_pos: 0,
            geometry_auto: Vec::new(),
            masks: Default::default(),
            id: ClipId(id),
            link_group: None,
            kind: ClipKind::Video,
            lane: 0,
            start: Tick(start),
            duration: Tick(dur),
            source_in: Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        };
        // two OVERLAPPING clips: 1000..3000 and 2500..4000 → one
        // region 1000..4000; the joint inside is not counted as a boundary
        p.clips.push(clip(1, 1000, 2000));
        p.clips.push(clip(2, 2500, 1500));
        p.markers.push(Marker::at(Tick(5000)));
        p.region = Some(Region { start: Tick(7000), end: Tick(9000) });
        let pts = stop_points(&p, |_| true);
        // points are aligned UP to the audio grid (a multiple of 15 ticks, item 7 of round 10):
        // a shift of ≤14 ticks = 0.15 ms, but a forward jump does not get stuck
        assert_eq!(pts, vec![0, 1005, 4005, 5010, 7005, 9000], "points: {pts:?}");
        assert!(pts.iter().all(|t| t % 15 == 0), "not aligned: {pts:?}");

        // cursor exactly on a point — move further, do not stick
        assert_eq!(prev_stop(5010, &pts), Some(4005));
        assert_eq!(next_stop(5010, &pts), Some(7005));
        // the chain of left presses is monotonic and without repeats
        let mut cur = 9000;
        let mut seen = vec![];
        while let Some(p) = prev_stop(cur, &pts) {
            assert!(p < cur);
            seen.push(p);
            cur = p;
        }
        assert_eq!(seen, vec![7005, 5010, 4005, 1005, 0]);
        // edges
        assert_eq!(prev_stop(0, &pts), None);
        assert_eq!(next_stop(9000, &pts), None);
        // empty project — only zero
        let empty = Project::new(ProjectSettings {
            fps: 30,
            width: 640,
            height: 360,
            sample_rate: 48000,
            pitch_engine: Default::default(),

            default_shape: Default::default(),

            conform: Default::default(),

            settings_explicit: false, precision: Default::default(),
        });
        assert_eq!(stop_points(&empty, |_| true), vec![0]);
    }

    /// Test 81 (item 4 of round 8): the shuttle's “second wind” — outside the widget
    /// the speed grows up to ±8×, symmetric by sign and monotonic.
    #[test]
    fn t81_overshoot_rate() {
        use super::{ENGINE_RATE_MAX, OVERSHOOT_PX_PER_DOUBLE as K, overshoot_rate};
        // inside the widget there is no multiplier
        assert_eq!(overshoot_rate(2.0, 0.0, K), 2.0);
        assert_eq!(overshoot_rate(-2.0, -5.0, K), -2.0);
        // exactly one doubling
        assert!((overshoot_rate(2.0, K, K) - 4.0).abs() < 1e-4);
        assert!((overshoot_rate(-2.0, K, K) + 4.0).abs() < 1e-4, "symmetry by sign");
        // engine ceiling
        assert_eq!(overshoot_rate(2.0, K * 10.0, K), ENGINE_RATE_MAX);
        assert_eq!(overshoot_rate(-2.0, K * 10.0, K), -ENGINE_RATE_MAX);
        // zero (stop) stays zero
        assert_eq!(overshoot_rate(0.0, K * 3.0, K), 0.0);
        // monotonicity
        let mut prev = 0.0;
        for i in 0..20 {
            let r = overshoot_rate(1.0, i as f32 * 10.0, K);
            assert!(r >= prev, "not monotonic at {i}");
            prev = r;
        }
    }

    /// Test 78 (item 14 of round 8): the single hint line — priorities:
    /// hover → mode → temporary message → idle line.
    #[test]
    fn t78_status_line_priority() {
        use super::{HintKind as K, STATUS_TTL_MS, status_line};
        let idle = "standby";
        // the impossibility of an action overrides even hover (item 5 of R.28)
        let (t, k) = status_line(
            Some("not allowed"),
            Some("hover"),
            Some("mode"),
            Some(("st", 0)),
            STATUS_TTL_MS,
            idle,
        );
        assert_eq!((t.as_str(), k), ("not allowed", K::Error));
        // hover overrides the rest
        let (t, k) =
            status_line(None, Some("hover"), Some("mode"), Some(("st", 0)), STATUS_TTL_MS, idle);
        assert_eq!((t.as_str(), k), ("hover", K::Hover));
        // mode overrides a temporary message
        let (t, k) = status_line(None, None, Some("mode"), Some(("st", 0)), STATUS_TTL_MS, idle);
        assert_eq!((t.as_str(), k), ("mode", K::Mode));
        // a temporary message lives until its TTL
        let (t, k) =
            status_line(None, None, None, Some(("st", STATUS_TTL_MS - 1)), STATUS_TTL_MS, idle);
        assert_eq!((t.as_str(), k), ("st", K::Status));
        // ...and yields to the idle line afterwards
        let (t, k) =
            status_line(None, None, None, Some(("st", STATUS_TTL_MS)), STATUS_TTL_MS, idle);
        assert_eq!((t.as_str(), k), (idle, K::Idle));
        // empty → idle line
        let (t, k) = status_line(None, None, None, None, STATUS_TTL_MS, idle);
        assert_eq!((t.as_str(), k), (idle, K::Idle));
    }

    /// Test 77 (items 11–13 of R.8, extends t64): window resize zones with TWO
    /// radii — corners are caught at a larger distance and take precedence over
    /// edges (previously the corner was 4×4 px and it was impossible to hit it).
    #[test]
    fn t77_resize_zones_edge_and_corner() {
        use super::{WIN_CORNER, WIN_EDGE, resize_zone};
        use eframe::egui::{Rect, ResizeDirection::*, pos2};
        let w = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 300.0));
        let z = |x: f32, y: f32| resize_zone(w, pos2(x, y), WIN_EDGE, WIN_CORNER);
        // corners — by the WIN_CORNER radius, even far from the edge itself
        assert_eq!(z(12.0, 12.0), Some(NorthWest));
        assert_eq!(z(389.0, 14.0), Some(NorthEast));
        assert_eq!(z(10.0, 290.0), Some(SouthWest));
        assert_eq!(z(392.0, 288.0), Some(SouthEast));
        // edges — by the WIN_EDGE radius
        assert_eq!(z(3.0, 150.0), Some(West));
        assert_eq!(z(397.0, 150.0), Some(East));
        assert_eq!(z(200.0, 3.0), Some(North));
        assert_eq!(z(200.0, 297.0), Some(South));
        // past the edge line but not yet in a corner — nothing
        assert_eq!(z(200.0, 150.0), None, "center");
        assert_eq!(z(30.0, 150.0), None, "away from the edge");
        // exact boundaries
        assert_eq!(z(WIN_EDGE, 150.0), Some(West));
        assert_eq!(z(WIN_EDGE + 0.1, 150.0), None);
        assert_eq!(z(WIN_CORNER, WIN_CORNER), Some(NorthWest));
        assert_eq!(z(WIN_CORNER + 0.1, WIN_CORNER + 0.1), None);
        // outside the window
        assert_eq!(z(-1.0, 150.0), None);
    }

    /// Test 51 (item 7 of v1.4): state machine of preview detach — closing the window
    /// always returns the preview to the main area; the button toggles.
    #[test]
    fn t51_preview_detach_state() {
        use super::preview_detached_next as next;
        assert!(next(false, true, false), "the button detaches");
        assert!(!next(true, true, false), "the button returns");
        assert!(!next(true, false, true), "closing the window returns");
        assert!(!next(true, true, true), "closing is stronger than the button");
        assert!(!next(false, false, false), "rest");
        assert!(next(true, false, false), "stays detached");
    }

    /// Test 20-repaint (item 1): when idle NOT 60 fps.
    #[test]
    fn t20_idle_repaint_is_slow_playing_is_60fps() {
        assert_eq!(repaint_delay(true, false).map(|d| d.as_millis()), Some(16));
        assert_eq!(repaint_delay(true, true).map(|d| d.as_millis()), Some(33));
        assert_eq!(repaint_delay(false, false), None, "at rest nothing ticks");
    }
}

#[cfg(windows)]
fn driver_version_from_registry(card: &str) -> Option<String> {
    // The driver's version by the card's NAME from the device class's registry key
    // (HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\00NN:
    // DriverDesc == the card → DriverVersion, a REG_SZ like "10.18.10.4252"). advapi32 is linked
    // by name; the review's point 4: DXGI's desc has no DriverVersion, and zeros or garbage are
    // not words a person reads.
    #[allow(non_snake_case)]
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: *mut core::ffi::c_void, sub: *const u16, options: u32, access: u32, out: *mut *mut core::ffi::c_void) -> i32;
        fn RegEnumKeyW(key: *mut core::ffi::c_void, index: u32, name: *mut u16, len: u32) -> i32;
        fn RegQueryValueExW(key: *mut core::ffi::c_void, name: *const u16, reserved: *mut core::ffi::c_void, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegCloseKey(key: *mut core::ffi::c_void) -> i32;
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    unsafe {
        // HKEY_LOCAL_MACHINE = (ULONG_PTR)(LONG)0x80000002 — the exact C cast: the u32 is
        // REINTERPRETED as the negative i32 first, and only then widened to the pointer's width
        let hklm = (0x80000002u32 as i32) as isize as *mut core::ffi::c_void;
        let class_path = wide("SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}");
        let mut class: *mut core::ffi::c_void = std::ptr::null_mut();
        const KEY_READ: u32 = 0x20019;
        if RegOpenKeyExW(hklm, class_path.as_ptr(), 0, KEY_READ, &mut class) != 0 {
            return None;
        }
        let mut answer = None;
        let mut index: u32 = 0;
        while answer.is_none() {
            let mut sub = [0u16; 64];
            // cchName INCLUDES the room for the terminating null (the review's point V)
            if RegEnumKeyW(class, index, sub.as_mut_ptr(), sub.len() as u32 - 1) != 0 {
                break;
            }
            index += 1;
            let mut key: *mut core::ffi::c_void = std::ptr::null_mut();
            if RegOpenKeyExW(class, sub.as_ptr(), 0, KEY_READ, &mut key) != 0 {
                continue;
            }
            let read_str = |name: &str| -> Option<String> {
                let mut kind: u32 = 0;
                let mut buf = [0u8; 512];
                let mut len = buf.len() as u32;
                if RegQueryValueExW(key, wide(name).as_ptr(), std::ptr::null_mut(), &mut kind, buf.as_mut_ptr(), &mut len) != 0 {
                    return None;
                }
                let pairs: Vec<u16> = buf[..len as usize]
                    .chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect();
                let end = pairs.iter().position(|&c| c == 0).unwrap_or(pairs.len());
                Some(String::from_utf16_lossy(&pairs[..end]))
            };
            if read_str("DriverDesc").as_deref() == Some(card) {
                answer = read_str("DriverVersion");
            }
            RegCloseKey(key);
        }
        RegCloseKey(class);
        answer
    }
}

#[test]
#[cfg(all(test, windows))]
fn t4939_dxgi_name_is_run_on_the_real_path() {
    // bad-gpu-is-said (the stand's r9, 2026-12-24): the vtable walk is proven on the REAL path —
    // both functions must RETURN (the process alive means the slots are the right ones), the card
    // is named without WARP, and the driver's version is None here (dxgi_name takes it from the
    // registry/answers). No clock bounds the calls (t1671): they return in seconds — no device, no
    // surface, no OpenGL driver is created, only the factory is asked and read; a hang is the
    // harness's own timeout.
    let named = dxgi_name();
    let by_registry = driver_version_from_registry("Intel(R) HD Graphics 4000");
    match &named {
        Some(facts) => {
            assert!(!facts.name.is_empty(), "the card's name is empty: {facts:?}");
            assert!(
                !facts.name.contains("Basic Render Driver"),
                "WARP is not the card the dialog names: {facts:?}"
            );
            assert!(facts.driver.is_none(), "dxgi_name carries no driver version: {facts:?}");
            assert!(facts.luid.is_some(), "the adapter's LUID is not read: {facts:?}");
        }
        // None is legal: on a machine without a card the first adapter is WARP, which dxgi_name
        // filters out by its own rule
        None => {}
    }
    println!("t4939: dxgi_name: {named:?}; the registry for the HD 4000: {by_registry:?}");
}

/// The memory layout of DXGI_ADAPTER_DESC (dxgi.h, x64) — the image `GetDesc` writes WHOLE, the
/// size unseen: the stand's r15 taught that a tail field missing here lands over the frame's own
/// saved words (the LUID wrote over a saved register and the run died reading those bytes as a
/// &str). The struct and its asserts are NOT behind cfg(windows): a wrong size must break the
/// Linux build too.
#[repr(C)]
#[allow(dead_code)] // the layout is DXGI's; every target compiles the asserts, only dxgi_name reads the fields
struct DxgiDesc {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    subsys_id: u32,
    revision: u32,
    dedicated_video_mem: usize,
    dedicated_system_mem: usize,
    shared_system_mem: usize,
    // LUID { LowPart: u32, HighPart: i32 } — the DESC's last 8 bytes
    adapter_luid: [u32; 2],
}
const _: () = assert!(std::mem::size_of::<DxgiDesc>() == 304);
const _: () = assert!(std::mem::offset_of!(DxgiDesc, vendor_id) == 256);
const _: () = assert!(std::mem::offset_of!(DxgiDesc, dedicated_video_mem) == 272);
const _: () = assert!(std::mem::offset_of!(DxgiDesc, adapter_luid) == 296);

/// What DXGI said about the machine's first adapter (bad-gpu-is-said D4): the card's name, the
/// driver's version (`None` — the callers take it from the wgpu answers or the registry), and the
/// adapter's LUID for the journal's `card:` line.
#[cfg(windows)]
#[derive(Debug)]
struct DxgiFacts {
    name: String,
    driver: Option<String>,
    luid: Option<[u32; 2]>,
}

/// The card's name and driver by DXGI (bad-gpu-is-said D4): the factory is asked without creating
/// a device and without touching any OpenGL DLL — the words a person reads in the dialog must not
/// come from the driver that kills the process. `None` — DXGI said nothing; the caller falls back
/// to the enumeration's answer.
#[cfg(windows)]
fn dxgi_name() -> Option<DxgiFacts> {
    // DXGI is asked BY NAME through LoadLibraryW: windows-sys 0.61 does not carry the Dxgi
    // bindings, and the words a person reads must not come from any OpenGL driver (the one that
    // kills the process — row 1366). One factory, the first adapter, its GetDesc — no device is
    // created. The GUID is IID_IDXGIFactory1 from mingw-w64's dxgi.h:
    // {770aae78-f26f-4dba-a829-253c83d1b387}.
    //
    // The vtable slots (dxgi.h's order of declarations): IUnknown 0-2; IDXGIObject 3-6
    // (SetPrivateData, SetPrivateDataInterface, GetPrivateData, GetParent); IDXGIFactory
    // 7 EnumAdapters, 8 MakeWindowAssociation, 9 GetWindowAssociation, 10 CreateSwapChain,
    // 11 CreateSoftwareAdapter; IDXGIFactory1 12 EnumAdapters1, 13 IsCurrent. The adapter's:
    // IUnknown 0-2, IDXGIObject 3-6, IDXGIAdapter 7 EnumOutputs, 8 GetDesc,
    // 9 CheckInterfaceSupport; IDXGIAdapter1 10 GetDesc1. GetDesc (not GetDesc1: DESC1's Flags
    // would sit over the halves of a DriverVersion field that DXGI_ADAPTER_DESC does not have)
    // names the card. THE DRIVER'S VERSION IS NOT IN THE DESC (the review's point 4): the second
    // element is None — the callers take the version from the wgpu answers or the registry, and
    // the words say it is unknown; `Some((name, ""))` would silence that chain.
    #[allow(non_snake_case)]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
        fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    // the Windows GUID layout: the u32 first, then the two u16, then the eight bytes
    let iid: [u8; 16] = [
        0x78, 0xae, 0x0a, 0x77, 0x6f, 0xf2, 0xba, 0x4d, 0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87,
    ];
    unsafe {
        let lib = LoadLibraryW(wide("dxgi.dll").as_ptr());
        if lib.is_null() {
            return None;
        }
        let create = GetProcAddress(lib, b"CreateDXGIFactory1\0".as_ptr());
        if create.is_null() {
            return None;
        }
        type Create = unsafe extern "system" fn(iid: *const u8, out: *mut *mut core::ffi::c_void) -> i32;
        let create: Create = core::mem::transmute(create);
        let mut factory: *mut core::ffi::c_void = std::ptr::null_mut();
        if create(iid.as_ptr(), &mut factory) != 0 || factory.is_null() {
            return None;
        }
        // the first word of a COM object is the address of its vtable: read that word, retype it
        // as a TABLE OF SLOT POINTERS (so add(n) steps by pointer sizes — c_void's own size is
        // one byte), then read the slot. The stand's r9: the cast without the read walked
        // [factory + 0x60] — a field of the object — and the call went to 0x20007d0 in no module
        let enum_adapters1: unsafe extern "system" fn(*mut core::ffi::c_void, u32, *mut *mut core::ffi::c_void) -> i32 =
            core::mem::transmute(kt_gpu::com_slot(factory, 12));
        let mut adapter: *mut core::ffi::c_void = std::ptr::null_mut();
        if enum_adapters1(factory, 0, &mut adapter) != 0 || adapter.is_null() {
            return None;
        }
        let get_desc: unsafe extern "system" fn(*mut core::ffi::c_void, *mut DxgiDesc) -> i32 =
            core::mem::transmute(kt_gpu::com_slot(adapter, 8));
        let mut desc: DxgiDesc = std::mem::zeroed();
        if get_desc(adapter, &mut desc) != 0 {
            return None;
        }
        let len = desc.description.iter().position(|&c| c == 0).unwrap_or(0);
        let name = String::from_utf16_lossy(&desc.description[..len]);
        // the card must not be WARP: the dialog's words are for a real card without DirectX 12 or
        // Vulkan
        if desc.vendor_id == 0x1414 || name.contains("Basic Render Driver") {
            return None;
        }
        Some(DxgiFacts { name, driver: None, luid: Some(desc.adapter_luid) })
    }
}
