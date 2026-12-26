# Tasks: app-lib-bench

- [x] 1. Measure the dev rebuild of `kt-app` BEFORE the restructure (touch `src/app.rs`,
      `cargo build -p kt-app`, warm): 35.7 s.
- [x] 2. `kt-app` lib + bin: `src/lib.rs` carries the whole module tree (`pub mod`, moved
      verbatim) and `pub fn run()` (the old `fn main` body); `src/main.rs` is the thin shell
      (Windows subsystem attribute, the kt-alloc line, `kt_app::run()`); `[lib] name = "kt_app"`
      in Cargo.toml. `cargo check -p kt-app` clean (the only warnings are the merge's
      pre-existing kt-time fault.rs constants and the i18n notices).
- [x] 3. `kt-bench` (`src/apps/kt-bench`): decode-frames / ledger-probe / audio-quantum, each
      ns/op + allocations/op + bytes/op through a counting allocator over `KtAlloc`; runs the
      header `kt-bench (allocator: …)`; `--file` runs the real decode against a fixture.
      Its own findings: the ledger probe costs ~33–39 µs and 55 allocations PER CALL;
      the audio render is clean (0 allocs/burst, t2684 holds — after the bench's first
      version counted its own seek and its own decoder; both corrected in place).
- [x] 4. Measure AFTER: warm dev rebuild of `kt-app` 32.1 s (the lib+bin split is not
      longer — slightly shorter); `kt-bench` builds against the already-built libraries.
- [x] 5. The whole `kt-app` suite green on the restructured tree (994 tests), clippy clean
      for kt-bench and kt-alloc.
- [x] 6. `scripts/windows-test.sh --check` green (exit 0): the whole workspace type-checks
      for Windows with the new crate and the lib split — kt-alloc compiles there WITHOUT
      jemalloc (the dependency is target-gated out; the decision table keeps the system
      allocator) and the kt-app lib+bin and kt-bench compile. The one warning is
      pre-existing (reach_tests' windows-only cfg pattern, another branch's file).
