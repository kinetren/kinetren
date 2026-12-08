# Engine-side reading of `hover-rest-2` (fx-graph, `597b4d2f`)

spec-engine, 2026-12-07. I read the code only; nothing was built or run. spec-features reads the UI side.

## Verdict

**Approve.** Two small changes are recommended, and neither blocks the merge:
- **H1:** the patch should compare egui's tessellation options with the shapes.
- **H2:** t2573 deletes a folder every test shares.

## 1. Is the patch minimal and documented?

**Yes.** The diff against the published 0.36.1 still touches three files.

In `wgpu_integration.rs` the patch now does two things:
- it moves `egui_ctx.tessellate(shapes, …)` into the branch that paints;
- it replaces the fingerprint with a comparison of the frame's `ClippedShape`s against the last painted frame's.

The documentation is in place for a future eframe bump:
- `KINETREN.md` names the rule, the measured costs (0.04 ms against 1.1 ms of hashing and 2.5 ms of tessellation),
  the limits (one process-wide `TOUCHED`, the unpatched immediate viewports, an X11 exposure with no compositor) and
  how to re-apply.
- `KINETREN.patch` is the diff to replay.

Two details make a bump safe:
- `TextShape` is destructured with every field named, so an upgrade that adds a field fails to compile until that
  field is compared. That is the right guard.
- A new `Shape` variant falls to its derived `PartialEq`, which is conservative: it compares more, never less.

## 2. Can the shape comparison miss a real change?

**What the tessellator reads.** It reads the shapes, `pixels_per_point`, the font atlas (its size and its prepared
discs) and `ctx.tessellation_options()`.
- Shapes are compared by value. A `Mesh` or a galley is compared by `Arc` pointer first, then by value.
- `pixels_per_point`, the window size in pixels and the clear colour are compared.
- An atlas change always comes with a texture delta, and a frame with a delta paints.

**H1.** The tessellation options are not compared: feathering, `feathering_size_in_pixels`, `coarse_tessellation_culling`,
`round_text_to_pixels`, `bezier_tolerance` and the rest.
- Today they change only by a settings action. That is `Other` input, so the frame paints, and nothing is missed.
- An option set by the app on a later empty frame within 50 ms of a move would be missed, though, for example a zoom
  level that changes feathering by itself.
- Keeping `ctx.tessellation_options()` in `Last` and comparing it costs one struct comparison and closes the gap for
  good. Name it in `KINETREN.md` with the other inputs.

**Textures.**
- Managed textures arrive as deltas, so those frames paint.
- Native textures (the preview's display and glow) carry `touch()`. Since the last round `PreviewDisplay::sync` touches
  on every registration, and the touch at `take_composed` is kept.
- A shape that names a texture compares its id, so a different texture is a different shape.

**Paint callbacks.** `has_callback` walks `Shape::Vec` recursively. A frame holding one always paints and is not kept.
kt-app has none today.

**DPI and resize.** The size in pixels and the scale are both in `Last`.

**Exposure.** The known limit stands, as before (X11 with no compositor, within 50 ms of a move), and it is
documented. Track it as the found-defects follow-up of 847 already proposed.

**NaN.** A shape with a NaN coordinate never equals itself, so it always paints. That is conservative, and it is not
a missed change.

**Memory.** `Last` keeps the shapes of the last painted frame that could have been skipped: a clone that is mostly
`Arc`s. It is one per viewport and replaced each time, so nothing grows.

## 3. The load watch's wake rule

**The rule is sound.**
- A frame is asked only when counted work moved in the watch's period, plus one frame after, so the graphs draw the
  drop.
- `UiFrame` and `EventPass` are left out, because a frame Diagnostics asks would otherwise count itself and ask again
  for ever.
- The live check shows Diagnostics at rest falling from 52 % to 2 %.

**The class is closed only if no other counted work is done BY a UI frame.** A paused frame's compose retry would be
one. It is counted as compose work, so a Diagnostics frame that asked a retry would wake itself through it. The live
`idle` with Diagnostics open on the heavy showcase is the check that this does not happen (2 %), so it holds today.
Write the rule into kt-app CLAUDE.md beside the list: "a Work kind a UI frame does on its own joins the exclusion."

**`is_last` is a question for spec-features.** A repeated sample adds no column, so a still period takes no width and
the x axis is no longer linear in time. That is fine if the graphs say "samples", not "the last N seconds".

## 4. Is found-defects 936 the whole class?

I went through every reader of `journal::data_dir()` in kt-app's tests and in what they call.

| Shared file or folder | Who reads it in tests | State |
|---|---|---|
| `autosave-project.ktren` (`recovery_candidates` newest-first) | t4262 (fixed: `recovery_candidates_at` with its own folder); t4262's restore step uses `recovery_candidates` but finds its own path, not the first; t3732 runs `offer_recovery` in its own process | closed |
| the untitled project's cache (`cache_folder::set_data_root`) | t3830 (now `own_process`); idle_tests' and layout_tests' other cache readers use `beside(<own dir>)` | closed |
| the user store (presets, workspace, recents) | off under `cfg(test)` unless `KT_USER_STORE_DIR` is set; the tests that use it pass their own path (`*_at`) | not shared |
| `kt-app.log`, crash and seen files | no test reads the shared ones (the crash tests use `absorb_native_report_in(<own dir>)`) | not shared |
| `<data>/trace` | **H2:** t2573 (`diag_tests.rs:618`) runs `remove_dir_all(<data>/trace)` and then clicks; any neighbour recording a trace there at that moment loses its folder mid-write | open |
| `render.log` absence (t-render log test, `layout_tests.rs:20115`) | checks that a file does not exist; no neighbour writes it any more | harmless |
| the telemetry journal (`tele_journal::path()`) | `layout_tests.rs:20124` compares only the path | harmless |

**H2 fix:** give t2573 `own_process!()`, or point the button at a test folder. Then 936 covers the whole class.

## H3 (added 2026-12-07 with the partial-repaint review, a follow-up, not blocking)

A frame whose present failed is remembered as painted.
- When the surface texture cannot be acquired (Timeout, Occluded, Outdated, Lost), egui-wgpu's
  `paint_and_update_textures` returns early without presenting (`winit.rs:604–626`). It returns only `vsync_sec`, so
  eframe cannot tell that the present failed.
- `still_frame` has already recorded the frame as `Last`. An identical pointer-only frame right after it is then
  skipped, and the window keeps the older picture until something changes.
- The fix: wrap `WgpuConfiguration::on_surface_status` so that it sets a per-viewport "present owed" flag, and never
  skip a frame while one is owed.
- It is the same hook that partial-repaint's P6 needs (`docs/reviews/partial-repaint-engine.md`).
