# kt-cli

> Capabilities: `export`, `distribution`; the catchers below read the tree for `video-fx`, `transitions`, `audio-fx`, `plugins` and the repository's order. Contracts — `openspec/specs/<cap>/spec.md`, the reasons — `design.md` next to them.

The headless door to the engine, and the home of the repository's catchers. The crate has no library of its own: one binary (`src/main.rs`) and its tests. The rules for every agent stand in the root `AGENTS.md`; this file says what is not obvious here.

## The binary

- **One dispatch.** Every command is an arm of the one `match` in `main.rs` (`render`, `export`, `probe`, `preview`, `trace`, `showcase`, the measuring ones). A command of its own module (`showcase.rs`, `trace_query.rs`, the `*cost.rs`, `firstframe.rs`, `gpushare.rs`) is called there as `<module>::run(args)`; a short one stays an arm. A new command is a module and an arm, never a second dispatch.
- **No engine of its own.** kt-cli builds a `Project` and hands it to kt-engine; the built-in plugins are installed at the start (`kt_plugins_builtin::install()`, plugin-api-stage1 D6). A change to how something renders or sounds belongs to the engine's crates, with kt-cli as its door.
- **`synth:<pattern>` media** resolves to `SyntheticSource`: a render with no FFmpeg and no audio hardware — what most tests here run on.
- **A native crash** (SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT) prints its report and leaves it in the temporary folder (`kt-crash`); `crash-probe` crashes on purpose, for the test of that path. The process's allocator is `kt-alloc`'s (jemalloc by default, `KINETREN_ALLOC=system` the way back).

## The catchers

`tests/` is the repository's guard rail. Most of its files are catchers: tests that READ the tree as text — sources, scripts, workflows, docs, specs, the instruction files — and fail when a rule the owner set is broken.

- `tests/dist_guard.rs` — how Kinetren reaches people (`src/scripts/dist-check.py`, t834) and the repository's order: the test waits bounded by the clock (t1671), the containers' variables (t3686), the named threads and actors (t4117), the workflows and the guards' tables (t4658), the files `finish.sh` and the scripts read (t3685, t1422), the two guards of the root `AGENTS.md` (t4800, t4801).
- `tests/cli.rs` — kt-cli on a project file and its two exchange doors (`import`, `export-otio`, `roundtrip`).
- `tests/cross_render.rs`, `tests/oc_render.rs` — cross-render conformance against melt: skipped with a clear reason without melt or the media; `KT_REQUIRE_CROSS_RENDER=1` and `KT_REQUIRE_OC_RENDER=1` turn the skip into a failure, as the CI job does.
- `tests/lang_guard.rs`, `tests/name_guard.rs`, `tests/readme_guard.rs`, `tests/fx_catalogue.rs`, `tests/plugin_graph.rs` — the written language, the program's name, the public face (README, CONTRIBUTING, the guide), the catalogue note against the code, the crate graph with the plugins at the leaves.
- `tests/gen_demo.rs` is a generator, not a test: `cargo test -p kt-cli --test gen_demo -- --ignored` overwrites `fixtures/demo-concat`.

### Adding a catcher

- **A number from a block.** Test numbers are taken per session (`docs/orchestrator.md`, "Test numbers by block"; the blocks since 2026-12-16 are in the same file, "Blocks since 2026-12-16"). A number taken twice is renumbered on the later branch.
- **A catcher is a function of texts.** It is first run on a broken copy — a tree copied from `FILES` into a temporary folder (`copy_tree`), or a text held in memory — and must go red there, naming the culprit; then on the tree, green. Nothing is written into the repository.
- **A file a new check reads goes into `FILES`** of `dist_guard.rs`: the drift guards run on a copy made from that list, and a file missing there makes the copy's check red or blind. A test named in `src/.config/nextest.toml` goes there too.
- **A wait is bounded by `kt_time::test_deadline()`**, never by a fixed `Duration`: t1671 reads every test's sources. A limit that IS the check stands in its `LIMIT_IS_THE_CHECK` with its reason.
- **A container script's variable is named** in t3686's `NAMED` with its reason, or the new `-e VAR` turns it red.
- **A guard skipped on Windows says so** in its first lines — `cfg!(windows)` → a printed reason, `return` — and the Linux job runs it. Never a silent green; a Windows-only claim is proven on Windows or named as not verified.
- **nextest runs each test in a process of its own** (found-defects 89): process-wide statics are not shared between two tests, and what one shared process would have shown is not seen here.

### Running them

From `src/`, always through `heavy.sh` and with `DBUS_SESSION_BUS_ADDRESS=disabled:`. A filtered run goes free — `scripts/heavy.sh cargo nextest run -p kt-cli -E 'test(t4801)'`; the whole crate takes the machine's lock — `flock "$XDG_RUNTIME_DIR/kinetren-heavy.lock" scripts/heavy.sh cargo nextest run -p kt-cli`. Run them in a worktree, never in the main checkout: its `.claude/worktrees/` holds whole trees of their own. A merge of any branch runs this crate whole (`src/scripts/merge-rule.sh`), because the catchers read every other change's files.
