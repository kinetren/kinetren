# Review: frame-hold-kinds stage 2, the model, the engine and the vendored eframe (77b3718b, from orch ddfc53c5)

Read only; no build, no test run. spec-features reviews the UI.

Verdict: **the model and the engine are merge-ok. The vendored fix is blocked on V1; V2 is small.**

## Model and engine: merge-ok

- **The gap in the sound with ripple off is designed.** D3 says a picture hold "leaves a gap in the audio partner (ripple
  off) or inserts silence (ripple on)", and the stage-2 scenario of the ui-timeline delta says "the audio partner leaves
  a 2 s gap". The audio's right half gives its last 2 s and moves past the hold, as the video's right half does, so the
  sound after the hold stays in sync with the picture after it. Nothing to change.
- **`AddHold { insert }`**:
  - Inserted, the slice keeps the whole body and `add_hold` grows it by `len`.
  - Not inserted, the slice drops the last `len` first, so the length is unchanged as before.
  - The check skips "the moment leaves room for `len`" only when inserting, which is right: an insert takes nothing
    from the event.
  - Every existing caller says `insert: false`. Their behaviour is unchanged.
- **`still::encode_still_alpha`**:
  - It un-premultiplies with rounding: `(c·255 + a/2) / a`, capped at 255.
  - A pixel with alpha 0 is written black and transparent.
  - A saved frame keeps `encode_still` (RGB, G21). Correct.
- **The picture is the event alone.** Rendering it with its track left plain, and no `still_of`, is the right reading of
  D2: a still that baked the other tracks in would stand on the event's track with them in it.

## Vendored eframe (found-defects 942)

The mechanism is right. egui-winit 0.36.1 (`lib.rs` 1027–1034) returns on the paste command whether or not it pushed a
`Paste`. So with an empty clipboard, neither the paste nor the key reaches the app. Pushing an empty `Paste` only when
none was pushed changes nothing when the clipboard holds text. The scope is right too: one hook in `on_window_event`,
a new file, and KINETREN.md with the live step in the upgrade list.

**V1 (blocks): `is_paste` reads "logical OR physical" where egui-winit reads "logical, else physical".** egui-winit
takes `logical_key.or(physical_key)` (lines 1019–1020): the physical place counts only when the logical key maps to no
egui key, which is the case on a layout with no Latin letters. The patch accepts `physical_key == KeyV` whatever the
logical key is. On Dvorak, the key at V's place types `.`. egui-winit reads Ctrl+that key as Ctrl+Period, not as a
paste. The patch pushes an empty `Paste` for it, and kt-app (`controls.rs:1344`) reads that as Ctrl+V and pastes its
events. The same happens on any layout whose V place carries another Latin key. Fix: use the physical place only when
the logical key gives no egui key. `key_from_winit_key` is private, so either:
- (a) use the physical place only when the logical character is not ASCII; or
- (b) copy the one-line rule with egui's `Key::from_name`, the call egui-winit's mapping uses.

A unit test can drive `is_paste` with a `KeyEvent`: logical `.` at the physical `KeyV` place, with Ctrl down, is not a
paste.

**V2: a synthetic press is taken as a paste.** egui-winit ignores a `KeyboardInput` that is `is_synthetic` and
pressed (lines 397–405). winit sends one for each key held when the window gains focus. `is_paste` does not check the
flag. So focusing the window with Ctrl and V held, for example straight after a paste in another program, pastes
kt-app's events. Fix: match `is_synthetic: false`, or pass the flag to `is_paste`.

What holds:
- Key repeat pastes again, as egui-winit does when the clipboard holds text.
- Ctrl+Shift+V and Ctrl+Alt+V are pastes in both egui-winit and the patch, and kt-app binds neither.
- The preferences' key capture (`prefs_window.rs:150`) hears the key the same way.

## Re-review: 9c650d67

Verdict: **merge-ok**. V1 and V2 are closed. One follow-up stays open, below.

- `reads_as_paste` is a pure function, exported the same way as `pace`, and t4608 tests it from kt-app. That is how to
  test a vendored crate that is not a member of the workspace.
- V1: the logical key comes first, through `egui::Key::from_name`, and the physical place counts only when that gives
  nothing. This is egui-winit's `logical.or(physical)`. A Dvorak `.` on V's place is not a paste, and t4608 has the
  case.
- V2: a synthetic press and a release are not pastes.
- Not a finding: `OtherNamed` stands in for "a named key that egui maps". egui-winit leaves a few named keys unmapped
  (media keys), and for those it would fall back to the physical place. No such key sits at V's or Insert's place, so
  the two agree.
- **Follow-up, not blocking this commit:** one run of the live `freeze_frame` before the fix was red without a FAILURE
  line. `said.txt` stopped after the `sleep` line, and the next run overwrote the evidence. Four runs since are green.
  The test-stability rule says a red is a cause to find, not noise to rerun. So the run goes into found-defects as an
  open row with what is known (the scenario, the last line written, no verdict, the evidence lost), and that kind of
  red should keep its evidence next time, for example by copying `target/live-out` aside on a red.
