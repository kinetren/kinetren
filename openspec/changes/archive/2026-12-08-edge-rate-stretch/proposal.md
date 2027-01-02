# Proposal: edge-rate-stretch

## Why

The owner, kkt-26.12.07 line 6 (J4, verbatim in `docs/ktprompts/kkt-26.12.07.txt`): "missing like in sony vegas -
ctrl+dragging an event's edge gives either slowing or speeding of the event (one could brute-force it by just throwing slowedreverb
with different rates and reverb off, but better to just make a separate slowed effect)".

What the build has (read on `03e2d016`):
- An event's speed is the `rate` row of a time-warping slot. Today the only such kind is Slowed+Reverb
  (`plugins/fx-audio-modulation`, `Decl.time_warp`). It is signed and includes zero since R.57 (−32…32: minus runs
  backward, zero is a freeze frame).
- The video reads the same map, and the A/V pair keeps one speed (`sync_warp_to_link_group`).
- The length of an event and its speed are independent: to slow a piece and still show all of it, a person sets the
  rate and then drags the edge to `length ÷ rate` by hand. That is F-SPD-001's "missing half" (its What is missing,
  item 1).
- Ctrl during any timeline drag switches the magnet off.
- A speed-only slot does not exist. Slowed+Reverb with mix 0 is the workaround the owner names.

## What Changes

- **Ctrl+drag of an event's edge stretches it.** The material it shows stays the same and its speed follows the new
  length, as in Vegas.
  - Dragging the right edge keeps the start; dragging the left edge keeps the end.
  - The linked partner stretches with it, so the pair keeps one speed and one length.
  - Its curves, holds and markers inside it stay over the same moments of its picture.
  - A selection stretches together, each event by the same edge delta.
  - The speed is shown live while dragging, and afterwards as a chip on the event when it is not 1×.
- **The modifier is read at the press.** Ctrl pressed on an edge is a stretch, and the magnet stays on. Ctrl pressed
  later in a plain trim still switches the magnet off, as today.
- **A new effect "Slowed"**: the time warp alone, with `rate` and `frames`, in the same Time stretch category.
  - A stretch on an event with no warp slot adds a Slowed slot at the chain's head, in the same undo step.
  - An event that already has a warp (Slowed or Slowed+Reverb) has that slot's rate rewritten.
  - The pitch follows the speed, as "slowed" means. A pitch-keeping stretch is F-SPD-001's separate DSP and stays out.
- **Every kind of event stretches**: a file, a composition instance, a generator, a title (no narrowing by kind, the
  owner 2026-11-29). Morpher blocks and camera events have no material and keep their plain resize.
- **Limits are said, not silent** (checklist 16):
  - the stretch stops at |rate| 32× and 0.01×, with the edge drawn red and the reason in the status line;
  - a freeze frame (rate 0) has nothing to stretch, so its Ctrl+edge drag is a plain trim and the hint says why.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui-timeline`: the Ctrl+edge stretch gesture and the speed chip.
- `audio-fx`: the Slowed effect, a warp without a reverb.

## Impact

- kt-model: `Command::StretchClip { id, edge, new_edge }`, with the rate, curve, hold and link-group arithmetic in one
  mutation. kt-plugins: `fx-audio-modulation` gets `slowed`, and `kt-plugins-builtin` lists it.
- kt-app: `timeline.rs` `DragMode::Stretch*`, the chip, the status line, catalogs ×5. Guide rows.
- No file version: a new effect id and ordinary rows. OTIO carries the slot as every effect, and the event's
  `LinearTimeWarp` is already written from the warp rate (check in 1.6).
- Tests t4458–t4469 (spec-features' fifth block).
- Interplay: `ripple-and-trim-modes` D5 (roll, slip and slide take Shift, Alt and Ctrl+Shift, so Ctrl alone on an edge
  is free). Its non-goal "ripple of a speed change, F-SPD-001 will call `ripple_plan`" is the hook used here when
  auto-ripple is on.
