# Proposal: app-lib-bench

> DESIGN (2026-12-26, agent-mem-1, after the memory research `memory-pools-research`). The owner's
> word, kkt-26.12.25 z9: "we need a binary for benchmarking, and I do not really want to lengthen the build..
> I would like all the main code built into a lib and already exes that pull the needed functions, that way we
> also speed up the build". Tests reserved t9005–t9007 (kt-alloc took t9000–t9003; t9004 is the allocator's wiring harness).

## Why

Two needs in one word:

1. **A benchmarking binary.** The memory research measured playback with an LD_PRELOAD shim and
   hand-built microbenches. What is missing is a house binary anyone can run: the named hot paths
   (the decoded-frame path, the ledger's memory probe, the audio pass's samples) with calls/second
   and bytes/second printed, so an allocator or pool change is a number, not a session.
2. **The main code as a lib.** `kt-app` is a bin crate: its 100+ modules compile only into the
   `kinetren` executable. As a lib target with thin executables, other binaries pull what they need
   and the shape stops lengthening the build — the lib compiles once, the exes are shells.

## What Changes

- **`kt-app` becomes a lib + bin package**: `[lib] name = "kt_app"` holds the whole module tree
  (moved verbatim from `src/main.rs`, each module `pub`) and `pub fn run()` — the launch body that
  was `fn main`. `[[bin]] kinetren` stays a THIN shell: the Windows subsystem attribute, the
  process's allocator line (kt-alloc), and `kt_app::run()`. No module's code changes; `crate::`
  paths inside the modules keep their meaning under the lib.
- **A new `kt-bench` binary** (`src/apps/kt-bench`) that pulls the libraries it needs
  (kt-time, kt-model, kt-media, kt-engine, kt-gpu, kt-plugins-builtin, kt-alloc) and runs the three
  benchmarks the research named, each printing ns/op, allocations/op and bytes/op through a counting
  allocator that wraps `kt_alloc::KtAlloc` (so every run's header names its allocator and its
  numbers are allocation-aware):
  - `decode-frames [--frames N] [--size WxH] [--file PATH]` — the frame production path
    (research Part 2 site 1): synthetic frames by default, a real fixture file through the factory
    when `--file` names one (`src/fixtures/out/*.mp4`, `src/fixtures/gen.sh` makes them).
  - `ledger-probe [--calls N]` — `kt_gpu::memory::available()`, the /proc walk the research
    measured at ~1000 calls per second of playback (site 3).
  - `audio-quantum [--seconds S]` — the audio render's per-burst path over a synthetic project
    with FX (the pass's samples; warm, it must stay at 0 allocations — the bench form of t2684).
- **The build is not lengthened** — measured, not assumed: a dev rebuild of `kt-app` on this
  worktree is timed before the restructure and after (touch one module, `cargo build -p kt-app`);
  `kt-bench` builds against the already-built libraries. The numbers stand in the change's report.

## Red-first

The thin `kinetren` binary is a one-line dependency on `kt_app::run` — before the lib target
exists that cannot compile, so the restructure's red is trivially shown by building between the
two steps (locally, not committed: the tree stays green on every commit). `kt-bench` itself pulls
only libraries that already exist (kt-engine, kt-media, kt-gpu are libs today) — that is the
owner's point: binaries pulling functions from libraries.

## Capabilities

- No behaviour changes: the GUI is the same program, the allocator is the same one line in the
  binary, the module tree moves as text. `distribution` and `ui-*` specs are untouched; their
  tests (the 985 of kt-app) must stay green — the restructure is proved by the suite, the dev
  build times stand in the report.

## Impact

- `kinetren` is unchanged for the person (same binary name, same launch, same allocator);
  `cargo run -p kt-app` still runs the editor.
- New binary `kt-bench` for the owner and the agents: three numbers per run, no profiler needed.
- The build: kt-app's dev rebuild before/after is measured and reported; the lib+bin split pays
  for itself as more binaries pull the lib (kt-bench is the first pattern).

> A research/structure change with no spec deltas: `skip_specs: true`.
