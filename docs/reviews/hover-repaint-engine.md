# Engine-side reading of `hover-repaint` (found-defects 847 part 2)

spec-engine, 2026-12-06, against `0bed7f60` (fx-graph). Read only; nothing was built or run except
`cargo metadata --offline --no-deps` on an exported tree. spec-features reads the UI side.

## Verdict

**May merge after one small change (C1).** C2–C4 are worth doing in the same branch, but they are not merge blockers.

- **C1:** the fingerprint is computed on every frame that paints. It should be computed only on a frame that could be skipped.
- **C2:** `touch()` should go inside `PreviewDisplay::sync`.
- **C3:** the hash should include the lengths of the frame's parts.
- **C4:** the egui licence files should go into the vendored copy.

t1521 cannot be caused by the patch.

## 1. Is the "same output" comparison sound, and is it cheap?

**What it compares.** For a frame that only pointer moves started, or an empty frame within 50 ms of one, the patch
compares:
- the window size in pixels, the scale and the clear colour;
- each primitive's clip rectangle and texture id;
- each mesh's indices and its vertices (position, uv, colour).

It paints anyway when any of these hold:
- the frame has a texture delta;
- a screenshot was requested;
- a primitive is a paint callback;
- `touch()` was called since the last paint.

This is the whole input of the wgpu renderer for a frame except two things:
- the contents of managed textures, which always arrive as a delta;
- the contents of native textures, which `touch()` stands for.

So the comparison is sound: an equal fingerprint means equal pixels, apart from a hash collision.

**C1 (cost, before merge).** `unchanged()` calls `fingerprint()` before it decides whether the frame is eligible.
- Every painted frame hashes every vertex. That includes playback frames, frames of other input and frames of animations.
- The hash is one serial multiply-xor-rotate chain: five words per vertex and one per index.
- A dense timeline has 10⁵–2·10⁵ vertices, which is roughly 1–3 ms of the UI thread per frame. During playback that is
  paid 60 times a second for nothing. The branch has no number for it.
- The fix keeps the patch the same size:
  - compute the print only when the frame is eligible (`Moves`, or `Empty` within `AFTER_MOVE`);
  - on an `Other` frame, set `last.painted = None` instead of hashing.
- The cost of the fix: the first move after other input paints once and records its print. Playback without the mouse
  then hashes nothing.
- Measure the fingerprint's ns on the heavy showcase's timeline and write the number into `KINETREN.md`.

**C3 (collisions).** The chain is bijective step by step, but no lengths go into it: not the primitive count, not
`indices.len()`, not `vertices.len()`. So the boundary between one mesh's indices and the next mesh's data is not
fixed. A collision is unlikely, but adding three lengths costs nothing.

**`TOUCHED` is one process-wide flag.** Whichever viewport's `unchanged()` runs first consumes it. This is safe today:
- `touch()` is called in the root pass, from `take_composed`, and the root's check runs in the same `run_ui_and_paint`.
- The detached preview is an immediate viewport (kt-app CLAUDE.md, `show_viewport_immediate`), whose paint goes through
  eframe's unpatched immediate path, so it always paints.
- The deferred viewports (`window_shell.rs`, the detached windows) show no native texture.

Write the rule into `KINETREN.md`: a native texture shown in a deferred viewport needs a per-viewport touch. Also say
there that a hover over the detached preview still paints every frame. That is not a regression, only no gain.

## 2. Does an engine-fed picture reach the screen without `touch()`?

The patch only affects pictures that change with no texture delta, that is, textures the app registered itself or
paint callbacks.
- **Paint callbacks:** kt-app has none (`git grep` for `Callback::new_paint`/`PaintCallback`).
- **Native textures:** two, both in `preview_display.rs`:
  - the display target (`id`);
  - the glow view (`glow`).

  Both are written by the GPU engine's `present` and change on screen only through `take_composed` → `sync`. The patch
  calls `touch()` at `take_composed` (`app.rs:8271`), in the same pass, before the paint check.

  The engine writes the target before kt-app takes the result. A moves-only frame in between is skipped and keeps the
  previous painted image, which is what the screen showed anyway. So no stale frame comes from that order.
- **Everything else goes through managed textures and carries a delta:**
  - the bytes path texture and its glow (`load_texture`/`set`);
  - reel previews (`reel_textures`);
  - the filmstrip and thumbnails;
  - effect-cell thumbnails;
  - waveforms and meters (meshes).

  Scopes are not built yet. `scopes` D-display must call `touch()` if it renders into a native texture: add that line
  to the change's design when it is taken.
- **During playback with the mouse moving,** the playhead, the timecode and the meters change vertices every frame, so
  those frames paint no matter what. The preview is covered by `touch()`.

**C2.** `sync_preview_filter` calls `PreviewDisplay::sync`, which re-registers the target with a new filter (the same
TextureId, a new bind group) without `touch()`.
- Today the filter changes only on zoom input or the smoothing setting. Those are `Other` frames, which always paint.
- But a filter change driven by anything else would sit unpainted under a hover.
- Move the `touch()` into `sync` wherever it re-registers or registers. That closes the class for any later caller,
  for a new target generation and for the glow's first registration.

## 3. Build risk of the vendored crate

- **The copy is faithful.** Diffed against `~/.cargo/registry/.../eframe-0.36.1`, only `src/lib.rs`, `src/native/mod.rs`
  and `src/native/wgpu_integration.rs` differ. The extra files are `KINETREN.md` and `KINETREN.patch`, and the registry's
  `Cargo.lock` and `.cargo-ok` are absent.
- **It is not a workspace member.** `cargo metadata` lists 35 members and no eframe: a `[patch]` path is not auto-joined.
  So `cargo clippy --workspace --all-targets` and `cargo test --workspace` neither lint nor test it.
- **Its warnings are not capped,** because it is a path dependency. Nothing turns warnings into errors: CI sets
  `RUSTFLAGS: ""`, release-build.sh passes `-e RUSTFLAGS=`, and there is no `-D warnings` in `.cargo/config.toml`.
- **The release container:** release-build.sh mounts the repository root (`MOUNT_STAMP` "repo-root"), so `src/vendor`
  is inside it. The Windows stage uses the same mount.
- **Windows:** the patch uses `std` and egui types only, with no `cfg(unix)`, so the mingw build sees nothing new.
- **Flatpak:** the `dir` source is the whole repository minus `src/target`, `.flatpak-builder` and `.git`, so the copy
  is in the sandbox. eframe left `cargo-sources.json`, and `Cargo.lock` lists eframe with no source, which is
  consistent. With `--offline` and the generator's `replace-with = "vendored-sources"`, a `[patch.crates-io]` path still
  applies.
- **dist_guard:** its file list names no vendor path, and nothing needs one.
- **C4 (licence).** eframe is MIT OR Apache-2.0, and both require the notice to go with redistributed source.
  - The published crate carries no licence file: its `include` names `../../LICENSE-*`, which `cargo package` drops.
  - The repository now redistributes the source, so add `LICENSE-MIT` and `LICENSE-APACHE` from egui's tag 0.36.1 to
    `src/vendor/eframe/`.
  - Name them in `KINETREN.md`'s "Keep the diff as small as it is" as the one allowed addition.
- **For your stage run:** `cargo tree -i eframe` should show `(src/vendor/eframe)`. Nothing else should change in
  `ldd`, the PE imports or the GLIBC ceiling, since the patch adds no symbol from outside `std`.

## 4. t1521 red once in the full run

**The patch cannot cause it.**
- t1521 is `src/libs/kt-engine/tests/preview_throughput.rs`. kt-engine does not depend on eframe, so its test binary
  does not link the vendored crate.
- No kt-engine code changed on the branch.

**The likely mechanism, from the test's code.**
- The test enqueues `near(i, SHARP)` and `near(i, BACKDROP)` one call after another while the worker is already running.
- It then asserts that no moment was asked in two chunks.
- Under load, the worker can wake between the two calls and take moment i's SHARP ask as a chunk of its own. The
  BACKDROP ask of the same moment then arrives in a later chunk, and the test fails with "the moment {m} was asked in
  two chunks".
- Nothing in the test makes "both sizes queued before the worker looks" true.

That is a test defect of the test-stability class: a cause to fix, not noise to rerun. Write it as a found-defects row.
The fix: hold the worker until all twenty asks are queued (a paused or not-yet-started worker), or assert the property
only for asks queued in one batch.
