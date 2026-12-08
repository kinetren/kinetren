# edge-rate-stretch, section 1 (the model and the effect)

spec-engine, 2026-12-08. Read against `edge-rate-stretch` at `7002965e` (features-slow, from `mass-edge-edits`
`b163f040`):
- `kt-model/src/stretch.rs`;
- `Command::StretchClip` in `model.rs`;
- `TwoTimeWarps` with its slot name;
- the Slowed plugin in `fx-audio-modulation`;
- the tests t4459, t4460, t4460b, t4465 and t4464.

I read the code only; nothing was built or run.

## Verdict

**Changes, one.** S1, a link partner that does not share the event's edges, loses sync. The rest is right.
- The arithmetic is right.
- The inserted slot is right.
- The one-speed refusal is right.
- The plugin is right.

The simplification features-slow asked about is not a simplification. It is the exact rule, and the design's sentence
is what needs fixing (D1 below).

## The question: keys and holds

**The linear map is exact, and D2.3's "a key under a hold keeps its place relative to the hold's start" is wrong.**
- Keys and holds are on the time without holds:
  - `Hold.at` lies on the material axis, which is the event's time without holds: `hold_offset = at − source_in`, the
    `u` of `hold_windows`.
  - The curves are keyed on the same axis. `expand_holds` cuts `unheld_view(c)` and freezes every curve at the hold's
    `u` (`freeze_curves(&mut frozen, axis)`).
  - So a hold takes no length on the axis, and there is no key "under" it. A key at the hold's `at` is the held frame's
    look, and a key after it sits at its unheld offset.
- **Why the map is exact.** The stretch scales the time without holds by `k`, exactly, because the holds keep their
  `len`. So every axis value maps `si + (a − si)·k` with no piecewise part:
  - **forward:** `u' = k·u`;
  - **reversed:** `a − si = d_u − u`, and since `d_u' = k·d_u` and `u' = k·u`, `a' − si = k·(a − si)`.
  t4460's hold at 2 s → 4 s is that rule.
- **D2.3 should say:** "every key time and every `Hold.at` lies on the time without holds and maps
  `a ↦ source_in + (a − source_in)·k`; a hold takes no length there and keeps its `len`."
- **Small, reversed only.** `expand_holds` and `clip_timeline_at` read a reversed event's axis one `frame_step` in from
  the mirror (`si + d_u − frame_step − u`). The plain map scales that step too, so a reversed event's keys move by
  `(k − 1)·frame_step`: one frame at `k = 2`. If that reading is the curves' own, the map for a reversed event is
  `a ↦ si + (a − si + fs)·k − fs`. Check which axis `clip_material_at` gives reversed curves, and add a reversed case to
  t4459 either way.

## S1. A partner that does not share the event's edges loses sync

- `apply` moves each member's same edge to the same absolute `to`. Each member then gets its own `k` from its own
  played length.
- Take an L-cut, whose audio ends after the video. A stretch of the video's end:
  - sets the audio's end to the video's new end, so the overhang the person made is lost;
  - gives the audio a different `k`, and so a different rate.
  The two halves then drift apart for the whole event.
- **Even with one rate, a member whose fixed edge differs (a J-cut start) desyncs.** The material at `t` is
  `si + rate·(t − start)`. After the rate is divided by `k`, the pair stays in sync only if the members' start offset
  from each other scales by `k` too.
- D2.5 has the same gap in other words: "the same `start`/`duration`" overwrites the offset.
- **The rule that keeps sync:**
  - one `k`, from the named event;
  - every member's rate and rate keys are divided by it;
  - every member's edges map about the named event's fixed edge `E`: `t ↦ E + k·(t − E)` on its time without holds,
    with its holds keeping their `len`;
  - `source_in` stays.
  For a partner with the same edges this is what the code does today. Validate every member at that one `k`
  (`check` takes `k`, not `to`).
- **Test, beside t4460.** An L-cut pair (the audio 1 s past the video's end), the video's end stretched ×2. Assert:
  - both rates are halved;
  - the audio's overhang is 2 s;
  - the audio's material at the video's last frame equals the video's.
  A J-cut pair stretched at its start does the same mirrored.
- The design's D2.5 needs the same correction (spec-features owns it).

## Small

| # | Where | What |
|---|---|---|
| M1 | `check` | A frozen frame is `base == 0 && every key 0`. With a rate curve the base is not what plays: if the engine reads the curve when there is one, a curve at 0 over a base of 1 is a freeze that passes. Read "frozen" as the curve's keys when a curve exists, else the base |
| M2 | `TwoTimeWarps(ClipId, String)` | It carries `manifest().ui.name`, the English name. The status line shows it in the person's language, so carry the plugin id (or the catalog key) and let kt-app translate it, as the picker names effects |
| M3 | `apply`, the key map | When `k` compresses, rounding can put two keys on one tick (`k` down to 1/32). The map is monotonic, so the order stays. Say in the doc that two keys may meet, or check that `ParamCurve` takes two keys at one tick as a step |
| M4 | design D2.2 | "a `slowed` slot … is inserted at index 0" — the code inserts it at the trunk's end (`add_time_slot`), which is right: the warp is the host's, not a node. Fix the design's text |

Checked and right:
- `k` in i128 and rounded to the nearest tick (invariant 11).
- The rate curve's keys move by the axis map and their values are divided by `k`, so `∫rate` over the event is
  unchanged: the same material.
- `add_time_slot` inserts the slot's `fx_auto`/`fx_bypass` entries when they exist, the extra resize covers the slot at
  the end, and `slot_addr::remap` moves the published parameters and links (906).
- The lane footprint and the band matches have the new command.
- Slowed declares no state and no tail. Its kernel passes the sound through and the warp is the host's. t4464 equals
  Slowed+Reverb at mix 0 within `AudioTol::CLOSE`, at 220 Hz.
- OTIO: neither speed effect writes a `LinearTimeWarp`, so there is no new loss (1.6).

## Summary

| # | Where | What | When |
|---|---|---|---|
| S1 | `stretch::apply`/`check`, `Command::StretchClip`, design D2.5 | one `k` for the link group; every member's edges map about the named event's fixed edge; test an L-cut and a J-cut pair | before section 2 builds the gesture on it |
| D1 | design D2.3 | keys and holds lie on the time without holds; the linear map is exact; drop "a key under a hold" | with S1 |
| — | `apply` on a reversed event | the axis's `frame_step` offset: check, and add a reversed case to t4459 | with S1 |
| M1–M4 | as above | small | any time |
