//! The `kinetren` executable: a THIN shell around the kt-app library (app-lib-bench,
//! kkt-26.12.25 з9): the Windows subsystem attribute, the process's allocator line, the
//! frame threshold line and one call. The editor's code is `src/lib.rs` - every binary
//! pulls it as a library and the build compiles it once.

// A release build on Windows is a GUI program: no console window next to it (windows-build).
// Debug builds keep the console for eprintln diagnostics.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// The process's allocator: jemalloc by default (kkt-26.12.25 з4), `KINETREN_ALLOC=system`
/// the way back; Windows keeps the system allocator. See kt-alloc.
#[global_allocator]
static ALLOC: kt_alloc::KtAlloc = kt_alloc::KtAlloc;

fn main() -> eframe::Result {
    // frame-sized buffers go back to the system when freed (export-throughput D11, t1458):
    // the binaries' first statement, before any allocation of the process. `kt_app::run`
    // keeps its own line - the lib launch is an entry path of its own (other binaries pull
    // kt_app). The double call is idempotent: on glibc the second `mallopt` sets the same
    // threshold; off glibc both answer `false` (the gate is target-based - the allocator
    // choice changes nothing in it, jemalloc does not interpose `mallopt`)
    kt_media::frame_alloc::return_large_frames_to_os();
    kt_app::run()
}
