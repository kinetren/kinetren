//! GUI editor of Kinetren. Modules: app (state/panels), timeline
//! (the timeline), util (sources/index), audio_out (cpal).
//!
//! UI invariants — see the root CLAUDE.md (No. 3, No. 8).

// A release build on Windows is a GUI program: no console window next to it (windows-build).
// Debug builds keep the console for eprintln diagnostics.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]


/// The process's allocator: jemalloc by default (kkt-26.12.25 з4), `KINETREN_ALLOC=system`
/// the way back; Windows keeps the system allocator. See kt-alloc.
#[global_allocator]
static ALLOC: kt_alloc::KtAlloc = kt_alloc::KtAlloc;
#[cfg(test)]
mod alone;
mod analysis;
mod app;
mod mass_edges;
mod stretch_ui;
mod place_ui;
mod ripple_ui;
mod save_frame;
mod frame_hold;
mod gpu_say;
mod source_ui;
mod audio_out;
mod listen;
mod automation;
mod handlectl;
mod clicks;
mod eyedropper;
mod bench;
mod bg;
mod bin_panel;
mod cache_prefs;
mod copies_ui;
mod camera_editor;
mod compliance;
mod controls;
mod ctx_menu;
#[cfg(test)]
mod controls_tests;
#[cfg(test)]
mod diag_tests;
mod disk;
#[cfg(test)]
mod disk_tests;
#[cfg(test)]
mod idle_tests;
#[cfg(test)]
mod canvas_view_tests;
#[cfg(test)]
mod ui_wait_tests;
#[cfg(test)]
mod input_work_tests;
#[cfg(test)]
mod frame_cost_tests;
mod envclip;
mod exit_watch;
mod deck_face;
mod band_graph;
mod eq_graph;
mod ffmpeg_setup;
#[cfg(test)]
mod font_tests;
mod fonts;
mod fx_editor;
mod fx_registry;
mod frame_cost;
mod fx_thumbs;
mod gen_ui;
mod geomctl;
mod graphs;
mod guide;
mod i18n;
#[cfg(test)]
mod i18n_tests;
mod icons;
mod isp_panel;
mod journal;
#[cfg(test)]
mod layout_tests;
mod later;
mod lessons;
mod load_watch;
#[cfg(test)]
mod mask_tests;
mod maskctl;
mod masks;
mod map_watch;
mod meters;
mod morpher_editor;
mod graph_layout;
mod node_editor;
mod key_analyze;
mod program_ui;
#[cfg(test)]
mod program_tests;
#[cfg(test)]
mod save_frame_tests;
#[cfg(test)]
mod frame_hold_tests;
mod project_lock;
mod plugins;
mod pubparam;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod ripple_ui_tests;
#[cfg(test)]
mod mass_edges_tests;
#[cfg(test)]
mod stretch_ui_tests;
#[cfg(test)]
mod preset_look_tests;
#[cfg(test)]
mod gen_audio_tests;
#[cfg(test)]
mod segfield_tests;
#[cfg(test)]
mod window_fill_tests;
#[cfg(test)]
mod welcome_prefs_tests;
#[cfg(test)]
mod vhs_tape_tests;
#[cfg(test)]
mod node_editor_tests;
#[cfg(test)]
mod pitch_tail_tests;
#[cfg(test)]
mod form_width_tests;
mod reel_preview;
mod render_dialog;
mod settings_window;
mod prefs_window;
mod preview_display;
mod supervisor;
mod tele_journal;
mod telemetry;
mod track_window;
mod theme;
mod thumbs;
mod timeline;
mod toolbar;
mod transition_editor;
mod update_check;
mod user_store;
mod welcome;
mod util;
mod viewer;
mod canvas_view;
mod widgets;
mod wake;
mod window_frame;
mod window_shell;

fn main() -> eframe::Result {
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
