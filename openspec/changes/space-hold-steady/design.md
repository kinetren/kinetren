# Design: space-hold-steady

> DESIGN ONLY (spec-features, 2026-12-07, base orch `03e2d016`). Implementation-ready.

## Context

Read on `03e2d016`:
- `app.rs` `handle_keys`: Space edges are read from `Event::Key` in order. `SpaceEdge::Down { ctrl }` takes Ctrl from
  the event's modifiers, and Shift is ignored, so Shift+Space today behaves as Space.
- `SpacePress { at, from_pause, reverse, held }`.
- `tick_space_boost`:
  - a hold is proven at `SPACE_HOLD_MS` (300 ms) by a frame that began after it;
  - the boost eases in (`space_boost_eased`, `SPACE_EASE_SECS`) toward `SPACE_BOOST_MAX` (4×) over `SPACE_BOOST_SECS`;
  - a release during forward playback decays (`space_decay_step`), and a release out of reverse or from pause drops to
    the base speed at once (`on_space_released`).
- `controls.rs` `holder`: the play key without Shift or Alt belongs to `PlayPause`, Ctrl included (the reverse hold).
  Shift+Space and Ctrl+Shift+Space are free in all six tables, so a person could bind them in the key dialog.
- `speed_temp_slider` shows `space_boost` while it is `Some`.

## D1. Shift at the press: a steady hold

- `SpaceEdge::Down { ctrl, shift }`, and `SpacePress` gets `steady: bool` from the press's own modifiers. A chord is
  what was held when its key went down (UI checklist: t1672's rule).
- A proven steady hold sets `space_boost = Some(1.0)` and never steps it. The speed strip then shows the base speed while
  held, like any temporary speed (kt-app CLAUDE.md, "everything that shows a state must also show a TEMPORARY state").
  From pause it starts the play at `space_rate(1.0, reverse)`, as the ramping hold does.
- Release: `on_space_released` is unchanged.
  - From pause it pauses where the picture got to.
  - Out of reverse it returns to forward base speed.
  - During forward playback, `space_decay_step(1.0)` is already done, so `space_boost` clears on the next frame with no
    rate change.
- An unproven steady press is a tap: `on_transport_toggle`, the double-tap window included.

## D2. Shift during a ramping hold: the ramp stops where it is

- While a ramping hold is proven (`held` and not `steady`), a frame whose modifiers hold Shift does not call
  `space_boost_eased`; the multiplier stays at its value.
- Releasing Shift (Space still held) resumes the ramp from that value, with no new ease-in (the ease belongs to the
  press).
- Shift is read from `i.modifiers` here, the state at the frame: this is a held state over many frames, not a chord.
- The release decays from the frozen value as from any other.
- Why not "Shift mid-hold drops to 1×": the owner asked to switch the speed-up off, not to undo it. Holding at the
  reached speed is the one form of "off" that a hold already started can mean, and it costs one branch.

## D3. The key table and the dialog

- `Controls::holder`: the play key with Shift (and Ctrl+Shift) also answers `PlayPause`. The key dialog then lists
  Shift+Space as the transport's in every style. A style or a person cannot take it, and t1700's list of OWN does not
  change: no new row, the machine owns it as it owns Ctrl+Space.
- `lookup` already drops an unbound Shift from a non-arrow key. The holder answers first, so nothing else reaches it.

## D4. Texts

- `docs/guide/shortcuts.md`, after the Ctrl+Space row:
  - "hold <kbd>Shift</kbd>+<kbd>Space</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd>: play forward /
    backward at the set speed while held, with no speed-up";
  - "<kbd>Shift</kbd> during a held <kbd>Space</kbd>: the speed stays where it got to until you let go".
- The status line's hint for the play button (`k::transport::PLAY_HINT` or its neighbour) gains the Shift line, in 5
  catalogs.
- What's new: "Hold Shift with Space (or Ctrl+Space) to play while held at the set speed, without the speed-up; Shift
  during a hold keeps the speed it reached."

## D5. Class walk: "a hold gesture whose ramp cannot be turned off"

Other places where holding something ramps by itself:
- **The arrow keys' repeat** (frame step) uses the system's key repeat, a constant rate with no ramp. Nothing to do.
- **J/L shuttle**: each press doubles the speed, never by itself. That is a press count, not a ramp. Nothing to do.
- **The timeline's edge auto-scroll** while dragging: its speed follows the pointer's depth into the zone, which the
  person controls. Nothing to do.
- **The speed strip's drag** has Shift for fine adjustment already (R.57). Shift meaning "slower, finer" there and
  "steady" here are the same family.
- **The jog of the scrub on the ruler**: follows the pointer. Nothing to do.

The Space hold is the only self-ramping gesture.

## D6. Idle and invariants

- A steady hold changes the player's rate once, at its start, and the strip repaints while it is held (it shows the
  playhead moving). At rest nothing new runs.
- Invariant 6: the rate goes through `set_playback_rate` as before. Invariant 12: no new repaint source.

## Rejected

- **A preference "Space speeds up: on/off".** The owner asked for a modifier ("maybe with shift for example"). A setting
  would hide the choice in a window and change both directions at once (checklist 41: a simple action is a gesture with
  a modifier).
- **Alt instead of Shift**: Alt with a key is the window manager's on some desktops, and he named Shift.
