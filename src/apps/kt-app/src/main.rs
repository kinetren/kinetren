//! The `kinetren` executable: a THIN shell around the kt-app library (app-lib-bench,
//! kkt-26.12.25 з9): the Windows subsystem attribute, the process's allocator line and
//! one call. The editor's code is `src/lib.rs` - every binary pulls it as a library and
//! the build compiles it once.

// A release build on Windows is a GUI program: no console window next to it (windows-build).
// Debug builds keep the console for eprintln diagnostics.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// The process's allocator: jemalloc by default (kkt-26.12.25 з4), `KINETREN_ALLOC=system`
/// the way back; Windows keeps the system allocator. See kt-alloc.
#[global_allocator]
static ALLOC: kt_alloc::KtAlloc = kt_alloc::KtAlloc;

fn main() -> eframe::Result {
    kt_app::run()
}
