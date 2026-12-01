# Design: detached-windows

> **Revision 2 (2026-12-01, the executor, against master `23535d6a`).** D1 and D2 as written could not keep "без потери
> производительности": an IMMEDIATE viewport is run and PAINTED on every frame of its parent (eframe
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
- The rest rules (kt-app CLAUDE.md): no frame at rest; `wake::now()`; work counters.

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
- **One body, two hosts.** `draw_detached` runs the app's window sites (`draw_tool_windows`, `draw_late_windows`)
  under `window_shell::child_pass(target)`: every `Shell::show` but the target's returns at once without its body, the
  target's draws its title row (title, dock, cross) and its body in a full-viewport area with the window frame. So a
  window's code exists once; a site needs no change beyond `.detachable`.
- **Its title row** drags the OS window (`StartDrag`), its edges resize it (`BeginResize`), each followed by the pointer
  release (`release_pointer_after_wm_grab`'s rule). Esc and the OS close request in the child are the shell's
  `Closed`, the same action as the cross. The child's other keys go to `handle_keys` (as the detached preview's).
- **No host** (the harness: `embed_viewports`) — the detached state draws the window inside with the dock button.

## D2. Repaint per surface (rev 2)

A deferred child is painted only when it asks: its own input, or `request_repaint_of(id)`. The shell asks that in the
main pass only when the window's STAMP moved: the app's stamp of the frame (`window_shell::set_stamp`: the model
revision, the selection, the notices, the transport's state and, paused, the playhead) and, for a window whose content
moves on its own, the site's `.stamp(n)` (Diagnostics' sample, the program stage's meters, the render's progress). A
playing main window with a detached effects window over a static chain therefore paints the child NOT ONCE (t3903).
The other way: a child pass that changed the model, the transport or a hint asks one main repaint
(`request_repaint_of(ROOT)`); a hover that changes nothing asks none.

## D3. Docking and the registry

The dock button and dragging the child's title over the main window's rect (on release) dock it: the state
returns to inside, the inner window opens at its remembered inner place. The `WINDOWS` registry gains a column
"detachable" (true for tools); the guards t779/t921/t1125 run for both hosts (a detached window's body fills
it, its buttons are visible, it has no window-level scroll).

## D4. Placement

On X11 and Windows the outer position and size are read from the child's viewport info when it moves/resizes
and stored; on Wayland (`WAYLAND_DISPLAY` and no position given back) only the size and the detached flag
(Q2 a). A stored position outside every monitor is dropped (the window opens at the system's place).

## D5. Class walk — "a second surface that costs while nothing in it moves"

| Surface | Today | Here |
|---|---|---|
| detached preview | immediate viewport, repaints with playback (it shows the playing picture — correct) | unchanged |
| detached tool windows | — | D2 gate |
| egui tooltips/popups in a child | drawn in the child | the same gate (they come with input) |
| the main window behind a detached window | its own rest rules | unchanged |

## Rejected

- **Immediate viewports** (rev 1's choice) — painted with every parent frame; see the note at the top.
- **A `'static` state per window for the deferred callback** — every window would be rewritten; the lock on the one app
  costs a wrapper in `run` and keeps every site as it is.
- **OS decorations** — "с полностью тем же стилем самого окна".
