# Proposal: window-chrome

> Built 2026-11-24 (features-slow); revision 2 (2026-11-22): the owner's B9 drops the drag by the preview. Registry `v26.10-index.md` U10, U11, T5, T7, T8, T9, W1, W3 (round R.76).
> Tests reserved: t3935–t3942.

## Why

The owner's `v26.10` list, the window items (verbatim in `docs/ktprompts/v26.10.txt`):
- line 36 (U10): "for a window small in width one would like the ability to scroll the toolbar left-right
  with the mouse wheel";
- line 37 (U11): "one would like to drag the video preview window grabbing right onto it + the titlebar design of the window
  made the same as the main window's. and one would like to drag the main window too even grabbing the preview";
- line 47 (T5): a window started maximized and dragged by its title moves at the same size; maximized again and
  dragged, "it will finally shrink a little … which means the code is shit";
- line 49 (T7): "all the copy-paste buttons … shorten the text a bit, make icons";
- line 50 (T8): "in the effects ui, when unfolding audio/video they have a side strip on the left … throw it the fuck out";
- line 51 (T9): "if the effects ui is moved to the very top of the window, the inscription
  project_name+kt+program_version creeps onto the window ui's header";
- lines 62–64 (W1): the glow of the preview and the meters shows through an opaque window, and only partly ("the
  body does not show through … can it be simplified and done all on one object? … fix it so nothing shows through");
- line 66 (W3): "something to the point shown in the header instead of an abstract event number. But the event number needs
  to be displayed somewhere casually at least in the window itself".

Two of these share one mechanism: **the main window's own drawing is painted on egui's `Foreground` order, which
lies above every tool window** (`app.rs`: the "ambient-overlay" glow layer, the "status-hint" layer, the title text).
A window moved over them shows them through itself (W1, T9). The others are separate small defects of the same
round.

## What Changes

- **Nothing of the main window is painted over a tool window** (W1, T9): the glow of the preview and the meters
  becomes ONE mesh per glowing thing in one layer at the bottom of the window stack (above the panels, below every
  window); the title text and the status hint move under the windows too. A guard lists every `Foreground` layer
  of the program with its reason (tooltips, drag ghosts, the lesson outline, popups).
- **A window started maximized drags like one** (T5): the maximized state is read from the window manager at the
  start; restoring a window that never had a normal size gives it 80 % of the monitor's work area centred, before the
  drag starts.
- **The toolbar scrolls with the wheel when it does not fit** (U10): over the toolbar row the wheel (and Shift+wheel)
  moves the row sideways; the "more" menu of groups that do not fit stays.
- **The detached preview's title row** is the shell's (change `detached-windows`), the same as the main window's (U11's
  second half). Dragging a window by the preview picture is dropped (the owner, B9).
- **The effects window's folds have no side strip** (T8): the per-chain fold is drawn unindented.
- **Copy and paste buttons are icons** (T7): Copy the chain, Paste the chain, Copy the envelope, Paste the envelope
  become icon buttons with their hints (the head menu of change `presets-everywhere` replaces them where it lands).
- **An event window's title says which event** (W3): "<event name> — Effects" (the event's source file name, a
  generator's kind or a title's first words, a reel's name), a pair "<name> + sound — Effects"; the event's number is
  written small in the window's chain head row, where there is room.

## Capabilities

### Modified Capabilities

- `ui-timeline`: the layer order of the main window's drawing; the glow as one object under the windows; the
  maximized start; the toolbar's wheel.
- `ui-reach`: the event windows' titles and the number in the body; icon copy/paste buttons; unindented folds.

## Impact

- kt-app: `app.rs` (the ambient overlay and the status hint layers, the title), `meters.rs`/`theme.rs` (one glow
  mesh), `toolbar.rs` (wheel offset; `window_drag_from` restoring a maximized start), `window_frame.rs` (the WM's
  maximized state at start), `fx_editor.rs` (titles, unindented folds, icon buttons), `node_editor.rs` (icon
  buttons), i18n ×5 (titles).
- No model, engine or format change.
- Idle: no new work; the glow is the same meshes, drawn in another layer.

## Questions to the owner

Decided (2026-11-22, B9, `kkt-26.11.20b.txt` line 21): dragging a window by the preview — "we skip this requirement."
No open question.
