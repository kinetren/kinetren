//! The Kinetren editor as a LIBRARY (app-lib-bench, kkt-26.12.25 з9): the whole module
//! tree of the GUI, moved verbatim from the former `src/main.rs`, with `pub fn run` as
//! the launch. The executables are thin shells around it:
//! - `kinetren` (`[[bin]]`, this package's `src/main.rs`) - the Windows subsystem
//!   attribute, the process's allocator line (kt-alloc), the frame_alloc first statement
//!   (t1458) and `kt_app::run()`;
//! - other binaries pull the modules they need from `kt_app` instead of growing this
//!   package's bin.
//!
//! The allocator is NOT declared here: a global allocator belongs to the binary (one
//! per process), and kt-alloc is the one line every binary carries.
//!
//! UI invariants - see the root CLAUDE.md (No. 3, No. 8) and this crate's CLAUDE.md.

#[cfg(test)]
pub mod alone;
pub mod analysis;
pub mod app;
pub mod multicam_ui;
pub mod mass_edges;
pub mod stretch_ui;
pub mod place_ui;
pub mod ripple_ui;
pub mod save_frame;
pub mod frame_hold;
pub mod gpu_say;
pub mod source_ui;
pub mod audio_out;
pub mod listen;
pub mod automation;
pub mod handlectl;
pub mod clicks;
pub mod eyedropper;
pub mod roles_ui;
pub mod bench;
pub mod bg;
pub mod bin_panel;
pub mod cache_prefs;
pub mod copies_ui;
pub mod camera_editor;
pub mod compliance;
pub mod controls;
pub mod ctx_menu;
#[cfg(test)]
pub mod controls_tests;
#[cfg(test)]
pub mod diag_tests;
pub mod disk;
#[cfg(test)]
pub mod disk_tests;
#[cfg(test)]
pub mod idle_tests;
#[cfg(test)]
pub mod canvas_view_tests;
#[cfg(test)]
pub mod ui_wait_tests;
#[cfg(test)]
pub mod input_work_tests;
#[cfg(test)]
pub mod frame_cost_tests;
pub mod envclip;
pub mod exit_watch;
pub mod deck_face;
pub mod band_graph;
pub mod duck_bands;
pub mod point_gestures;
pub mod curve_editor;
pub mod eq_graph;
pub mod ffmpeg_setup;
#[cfg(test)]
pub mod font_tests;
pub mod fonts;
pub mod fx_editor;
pub mod fx_registry;
pub mod frame_cost;
pub mod fx_thumbs;
pub mod gen_ui;
pub mod geomctl;
pub mod graphs;
pub mod guide;
pub mod i18n;
#[cfg(test)]
pub mod i18n_tests;
pub mod icons;
pub mod isp_panel;
pub mod journal;
#[cfg(test)]
pub mod layout_tests;
pub mod later;
pub mod lessons;
pub mod load_watch;
#[cfg(test)]
pub mod mask_tests;
pub mod maskctl;
pub mod masks;
pub mod map_watch;
pub mod meters;
pub mod morpher_editor;
pub mod graph_layout;
pub mod node_editor;
pub mod key_analyze;
pub mod program_ui;
#[cfg(test)]
pub mod program_tests;
#[cfg(test)]
pub mod save_frame_tests;
#[cfg(test)]
pub mod frame_hold_tests;
pub mod project_lock;
pub mod plugins;
pub mod pubparam;
#[cfg(test)]
pub mod reach_tests;
#[cfg(test)]
pub mod ripple_ui_tests;
#[cfg(test)]
pub mod mass_edges_tests;
#[cfg(test)]
pub mod stretch_ui_tests;
#[cfg(test)]
pub mod preset_look_tests;
#[cfg(test)]
pub mod gen_audio_tests;
#[cfg(test)]
pub mod segfield_tests;
#[cfg(test)]
pub mod window_fill_tests;
#[cfg(test)]
pub mod welcome_prefs_tests;
#[cfg(test)]
pub mod vhs_tape_tests;
#[cfg(test)]
pub mod node_editor_tests;
#[cfg(test)]
pub mod pitch_tail_tests;
#[cfg(test)]
pub mod form_width_tests;
pub mod reel_preview;
pub mod render_dialog;
pub mod settings_window;
pub mod prefs_window;
pub mod preview_display;
pub mod supervisor;
pub mod tele_journal;
pub mod telemetry;
pub mod track_window;
pub mod theme;
pub mod thumbs;
pub mod timeline;
pub mod toolbar;
pub mod transition_editor;
pub mod update_check;
pub mod user_store;
pub mod welcome;
pub mod util;
pub mod viewer;
pub mod canvas_view;
pub mod widgets;
pub mod wake;
pub mod window_frame;
pub mod window_shell;


/// The launch: the old `fn main` body, now the library's entry the thin `kinetren`
/// binary calls. Everything the launch did before, in the same order.
pub fn run() -> eframe::Result {
    // frame-sized buffers go back to the system when freed (export-throughput D11)
    kt_media::frame_alloc::return_large_frames_to_os();
    // a throwaway process that meets a hardware driver for the render (hw-encode-context D10)
    kt_media::muxer::hw_trial::serve_with(Some(kt_media::muxer::hw_trial::Host { surface: kt_gpu::surface::hosted }));
    // a run of ours never writes into a person's data (own-data-dir, found-defects 829)
    if let Some(var) = kt_dirs::rig_without_data_dir(&kt_dirs::SystemEnv) {
        eprintln!("{var} is set and neither KINETREN_DATA_DIR nor XDG_DATA_HOME: a rig gives the program a data directory of its own");
        std::process::exit(2);
    }
    // the first process watches the editor and shows the crash window (render-crash-and-recovery)
    if let Some(code) = supervisor::run() {
        std::process::exit(code);
    }
    // the editor's process: a fatal signal leaves a report naming its thread and stack (segv-crashes)
    journal::install_crash_handler();
    // the native-death records go into the data folder (native-report-windows, found-defects 1370): a
    // person's launch has no stderr anywhere, and the supervisor's report takes the records whole
    kt_time::fault::set_raw_path(&journal::data_dir().join(journal::NATIVE_RAW));
    kt_time::fault::ensure();
    // the threads that keep a deadline ask the system, the background gives up (deadline-thread-priority); before any
    // of them starts, the trace's writer included
    kt_prio::install();
    // THE LAUNCH'S START (found-defects 1369, the change telemetry-start-at-launch): the telemetry is
    // installed and `app_started` leaves HERE — before eframe, the GPU and any window — so a launch
    // that dies before the first frame is visible. The consent comes from the data directory's mirror;
    // the eframe-side install below returns this same value (`install` is per process).
    let t = crate::telemetry::Telemetry::at_launch(&crate::journal::data_dir());
    t.started_at_launch();
    crate::telemetry::install(t);
    app::run()
}
