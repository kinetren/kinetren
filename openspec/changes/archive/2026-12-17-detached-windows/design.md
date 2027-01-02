# Design: detached-windows

> **Revision 2 (2026-12-01, the executor, against master `23535d6a`).** D1 and D2 as written could not keep "without losing
> performance": an IMMEDIATE viewport is run and PAINTED on every frame of its parent (eframe
> `render_immediate_viewport`; egui's own doc: "it will require the parent viewport to repaint anytime the child is
> repainted, and vice versa … double work"), and a viewport not shown in a pass is closed, so the D2 gate had nothing
> to skip. A playing main window would have painted every detached window at its frame rate. Rev 2 takes the rejected
> DEFERRED viewport after all, at the one cost that rejection named: the app lives behind `Arc<Mutex<KtApp>>` (it is
> `Send`; eframe runs every pass on one thread, so the lock is never contended), and the child's callback locks it and
> draws the window through the SAME site code. D1, D2 and Rejected below are rewritten; Q1 is folded in (16 windows).

> DESIGN ONLY, revision 1 (2026-11-20), base `ccae9d10`. Q1 answered 2026-11-29: (a), the tools, the project's settings and
> the render's progress stand outside, the questions stay over the main window (E5). Q2 (Wayland) in `proposal.md`.

> Re-read 2026-11-25 against `fc60a5d9`: 28 windows in the registry (14 `Tool`, 12 `Dialog` with the two modals, 2 `Progress`); "detachable" is a flag of the registry row, not of `Kind` (project settings is a
> `Dialog` and the render's progress a `Progress`, both worth a second monitor). Q1 a/b/c change that flag's rows only. `ctx.show_viewport_immediate` is used by the preview (`app.rs:2068`); the
> windows are drawn after the panels in one list (`draw_fx_editors` …), so a detached body keeps its place in it.

## Context

- `window_shell::Shell` (`src/apps/kt-app/src/window_shell.rs`) is the only way to a window (t921); its `Kind`
  (`Tool`, `Dialog`, `Progress`) decides Esc, the cross, scroll and width; sizes per kind are remembered;
  `escape_action` closes the window on top by the previous frame's layer order.
- The detached preview: `ctx.show_viewport_immediate(ViewportId::from_hash_of("kt-preview-window"), …)` with its
  own close/Esc handling (`app.rs`).
- egui 0.36 viewports: an IMMEDIATE viewport runs its closure inside the parent's frame and can borrow the app;
  a DEFERRED viewport has its own repaint but its closure must be `'static + Send + Sync` (no borrow of
  `KtApp`). The effect windows borrow `&self.model`, so the immediate form is the one that fits.
- The rest rules (kt-app AGENTS.md): no frame at rest; `wake::now()`; work counters.

## D1. The detached form of a shell window (rev 2)

- **Which windows.** A site opts in with `Shell::detachable("<registry id>")`. The owner's Q66 (a): the 14 tools (fx,
  morph, transition, camera, track_window, kt_program, kt_search, kt_notices, kt_diag, kt_guide, published_win,
  kt_prefs, kt_controls, kt_ffmpeg), the project settings and the render's progress. The questions (`kt_ask`, the name
  prompts, the recovery offer) never detach: they stay over the main window where they cannot be lost.
- **The inner host** (egui `Window`, as today) gains a detach button in its title row, left of the cross; a spacer atom
  in the title keeps a long title from running under it. The button is an area set as a SUBLAYER of the window's
  layer (`Context::set_sublayer`): drawn and hit with the window, under any window above it.
- **The outer host** is `ctx.show_viewport_deferred(id, builder, cb)`, called by the shell every main pass while the
  window is detached (cheap: it registers, it runs nothing). The builder: no decorations, the title, the inner size
  and min size, the remembered outer position. `cb` is a `Host` closure the app installs once in the context
  (`window_shell::set_host`): it upgrades a `Weak<Mutex<KtApp>>`, `try_lock`s it and runs `KtApp::draw_detached`.
- **One body, two hosts.** `draw_detached(ui, target, key)` runs ONE site, the window's own (a dispatch by registry
  key), under `window_shell::child_pass(target)`: in a per-object family every `Shell::show` but the target's returns
  at once, the target's draws its title row (title, dock, cross) and its body in a full-viewport area with the window
  frame. So a window's code exists once; a site needs no change beyond `.detachable`.
- **The walk of what runs before `show`** (spec-features' review). Running every site in each child pass would run their
  pre-`show` code once more per child paint: the welcome window consumes `after_ffmpeg` and `at_whats_new`, the render
  and FFmpeg windows poll their jobs and ask repaints, the dialogs take their state and put it back. Hence the dispatch:
  no other site runs (t3901b holds the other windows' state across child passes). The 16 sites' own pre-`show` code:
  the take-and-put of their state (fx, transition, camera, morph, track, settings, published: put back after `show`),
  `presets_reported` (idempotent), the render window's `render_found` (keyed by revision) and job poll, the FFmpeg
  window's poll, its one-shot rescan and disk question; their repaint asks name the MAIN viewport
  (`request_repaint_of(ROOT)`), which repaints the window by its stamp. `program_win = false` runs only when the
  window is not to be drawn at all.
- **A gesture belongs to its viewport.** egui's focus is per viewport, so `end_gestures` keeps the focus per viewport
  and ends only a gesture whose last edit was made in the same viewport: a detached window's pass ended the main
  window's typing on every keystroke (one undo step per letter, t3901b, red on the former rule).
- **The lock** cannot be held when a pass starts (one thread); a `debug_assert` says so, a failure draws nothing.
- **Its title row** drags the OS window (`StartDrag`), its edges resize it (`BeginResize`), each followed by the pointer
  release (`release_pointer_after_wm_grab`'s rule). Esc and the OS close request in the child are the shell's
  `Closed`, the same action as the cross. The child's other keys, when no field of it takes them, are handed to the main
  window's next frame (`raw_input_hook`) and read there as its own: run in the child's pass, Space's hold and the double
  press kept a bookkeeping of their own and Space did not play (live `detached`).
- **It stays above the main window while the program is in use.** egui gives a viewport no owner, and a click on the
  main window raised it over the detached one: on a single screen the window was buried (found by the live `detached`).
  The level stands for the owner: `AlwaysOnTop` while one of the program's windows has the focus, `Normal` while the
  person is in another program.
- **No host** (the harness: `embed_viewports`) — the detached state draws the window inside with the dock button.

## D2. Repaint per surface (rev 2)

A deferred child is painted only when it asks: its own input, or `request_repaint_of(id)`. The shell asks that in the
main pass only when the window's STAMP moved: the app's stamp of the frame (`window_shell::set_stamp`: the model
revision, the selection, the notices, the transport's state and, paused, the playhead) and, for a window whose content
moves on its own, the site's `.stamp(n)` (Diagnostics' sample, the program stage's meters, the render's progress). A
playing main window with a detached effects window over a static chain therefore paints the child NOT ONCE (t3903).
The other way: a child pass that changed the model, the transport or a hint asks one main repaint
(`request_repaint_of(ROOT)`); a hover that changes nothing asks none.

## D3. Detaching and docking (rev 3, the owner's remarks of 2026-12-05, H2–H7)

- **Dragged out, it stands out; no button** (H3: "you pull the window outside the main one - it is already
  pulled out and that's it.. without an extra press"). The inner window has no detach button. While its title (or its
  body, egui's area "move") is held and the pointer leaves the main window, the window goes out under the pointer,
  held where its title was taken (`press_origin`), at its inner size.
- **Out, it stands anywhere, over the main window too** (H2). Rev 2 docked a window whose title was dropped wholly
  inside the main window — and read that at the first pass after `StartDrag`, before the system had moved it: the
  first drag of a window just put out docked it at once, and only the system's alt+drag moved it. Only its dock button
  (and Reset) brings it back.
- **Out or in is each window's own** (spec-features' B1): one effects window dragged out pulled its family out and one
  dock button docked them all. A window keeps `(out, place, size)` by its id (`window_state`); one shown inside records
  "inside" at once, so a sibling dragged out later leaves it; the family remembers only whether (and where) its NEXT
  window opens. t3901d.
- **It opens on the screen** (B2): a maximized main window's only "outside" is its last pixel; `fit_on_monitor` keeps
  the window wholly on the main window's monitor while the pointer is on it, and leaves a window dragged to another
  monitor where it was asked. The limit: egui gives the monitor's size, not where it starts; a main window that fills its
  monitor (maximized: the case B2 is about) gives the start, otherwise the monitor is taken at the origin — a window not
  maximized on a secondary monitor opens where the pointer is. t3901e.
- **The corner gives way to the buttons** (B3): the title row's cross and dock stand in the top-right resize corner; a
  press there is theirs. t3901d.
- **A question is never covered** (advised): while a modal question shows over the main window, a detached window is
  not kept on top.
- **Each window its own place** (H7: a second effects window covered the first and followed it). The family keeps the
  detached state and the place of the last window moved (where its next window opens); each window keeps its own place
  and size (`window_place`, by window id) and is given its position at creation only from there. A family's window
  that has no place yet opens a step (32 points) below the one before it in the same frame.
- **Reset window positions** (H6: a lost or forgotten window), in Preferences and in View: every family back inside,
  every window's place forgotten (a generation number in the persisted memory keys the per-window places).
- **Its hints stand in the main status line** (H4): `hint()` writes `hover_hint`, the shared widgets the sink; the
  child pass takes both (the main window's own hover saved and restored around it) and the main frame shows it below
  its own hover. Rev 2 took only the sink: every `hint()` of a window was lost.
- **Its buttons hold** (H5): the outer host's area does not fade in (each pass runs only on the window's news, and an
  area appearing again faded in what it drew) and is not constrained; the frame fills the OS window exactly.
- The guards t779/t921/t1125 run inside; t3902 runs every detachable window in its own window (its body fills it).

## D4. Placement

On X11 and Windows the outer position and size are read from the child's viewport info when it moves/resizes
and stored per window (D3); on Wayland only the size and the detached state (Q2 a): the system places it.

## D5. Class walk — "a second surface that costs while nothing in it moves", and "what moves in it" (rev 2)

| Window (key) | What moves in it on its own | Its repaint |
|---|---|---|
| fx, morph, transition, camera | the automation graph's playhead line | the playhead's frame, only while its last pass drew a graph (`shows_time`) |
| track_window | its chain's graph when one is shown; its masks are static | as above |
| kt_program | the measured program sound, the analysis running | `.stamp(heard, busy)` |
| kt_diag | its samples, twice a second | `.stamp(samples)` |
| kt_render_progress | frames, bytes, time | `.stamp(bytes, fraction, seconds)` |
| kt_ffmpeg | the download's bytes and mirror | `.stamp(done, mirror, running)` |
| kt_search, kt_notices, kt_guide, published_win, kt_prefs, kt_controls, project_settings | nothing but the model, selection and notices | the app stamp only |
| detached preview | the picture (immediate viewport, unchanged) | every frame — it shows the playing picture |
| egui tooltips and popups in a child | come with its input | its own passes |
| the main window behind | its own rest rules | unchanged |

The app stamp (every detached window): the model revision, the selection, the notices, the transport's state and, on
a pause, the playhead and `wake::news` (playing, the news ticks with every composed preview frame — in the stamp it
painted the window with every main frame, which the live `detached` measured once the window stood on top; a hidden
window had read 0 because eframe does not paint an occluded viewport). Playing over a still chain with no graph shown: no paint (t3903); a graph shown
follows the playhead (t3903b).

## Rejected

- **Immediate viewports** (rev 1's choice) — painted with every parent frame; see the note at the top.
- **A `'static` state per window for the deferred callback** — every window would be rewritten; the lock on the one app
  costs a wrapper in `run` and keeps every site as it is.
- **OS decorations** — "with exactly the same style as the window itself".
