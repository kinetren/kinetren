---
id: F-AUD-015
title: Loudness at every level — a live meter, scoped measurement, visible corrections
status: candidate
priority: B
cost: M
category: audio/mixing
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: partial
crates: [kt-fx, kt-engine, kt-app, kt-model]
invariants: [2, 6, 11, 12]
ui_rules: [1, 9, 13, 17]
round: null
point: null
tests: []
depends_on: [F-AUD-005]
checked: 2026-12-09
---

# F-AUD-015 — Loudness at every level — a live meter, scoped measurement, visible corrections

## Essence

F-AUD-005 gave the project a loudness target, one correction on the master (gain plus a true-peak limiter), a clip match, and a
report at render. The owner (kkt-26.12.05 z10) read it as "one analysis, then nothing; one number for the whole project".
Professional programs do three different things that a person learns to tell apart:
- a **live meter** of the program (momentary, short-term and integrated loudness, LRA, true peak) while it plays;
- a **measurement of a chosen scope** (a clip, a track, a range, the whole programme);
- **corrections that stay visible values** at the level they were made: a clip's gain, a track's fader, the master, or a
  normalization step of one render.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| Vegas Pro | 2026 | Loudness Meters; Generate Loudness Log | live M/S/I/LRA meters on the master. The log measures the **timeline selection**, or the whole timeline if nothing is selected, and a render can write one too. Its event Normalize is **peak** based. It has no loudness normalization of its own |
| Premiere | 26 | Loudness Meter (master effect); Essential Sound Auto-Match; Normalize Mix Track; Export → Loudness Normalization | live meter on the mix track. Auto-Match writes per-clip gain for Dialogue. Normalize Mix Track moves the master fader to a **peak**. The export step does analysis, then gain, then an optional true-peak limiter, writes an XML report, and is a checkbox on the render |
| Resolve | 21 | Fairlight loudness meter and loudness track; Normalize Audio Levels; Deliver normalization | live meter with Reset/Pause and a loudness history track for the Main bus. Normalize per clip (sample peak, true peak, BS.1770, R128; **Relative** = selected clips as one block, or **Independent**) writes the clip's volume. Deliver normalizes one render |
| Final Cut Pro | 12 | MultiMeter (Loudness) | a live LUFS meter as an effect. No loudness normalization |
| After Effects | 26 | no | no loudness meter or normalization |

**Outside the core.** Audition is where the editors' clip match comes from: a list of files, Scan, then Run, with a tolerance and
a true-peak limiter.

| Program | Version | What it is called | How it works |
|---|---|---|---|
| Audition | 26 | Match Loudness panel | drop files or clips in → **Scan** (an offline pass) → choose Match To, tolerance and maximum true peak → **Run**. It works per item |

## The trick behind it

- **The integrated number is a property of a PROGRAMME, and one number for the whole delivered file is the standard itself, not a
  shortcut.** BS.1770 / R128 gate and average over the programme. That is why the master or export step in Premiere and Resolve is one gain.
  Loudness that differs from scene to scene is corrected one level below: clip gain, a track fader, a leveler. A program that
  offers only the master step therefore looks like "one number for everything", and a program that offers only clip matching never
  meets the delivery target. Both levels are needed, and the person must see which one acted.
- **The scope is chosen, not implied.** Vegas measures the timeline **selection** when there is one. Resolve's Relative/Independent
  switch decides whether selected clips are one block or each its own. A measurement whose scope is not shown cannot be trusted
  after an edit.
- **The live meter is free and the offline pass is not.** A meter on the master costs a K-weighting filter and 400 ms blocks while
  playing. One straight 1× play through a range is already a full integrated measurement of that range, but only if nothing
  starved, sought or changed the sound during it. No program offers to keep that play's measurement. That is the cheap move for us
  (design D4).

- **A computed level and the person's correction are two numbers, not one (added 2026-12-09, the owner's K4).**
  - Premiere's Essential Sound Auto-Match applies its gain apart from the clip's Volume, which stays the person's
    fine-tune. A second Auto-Match changes its own gain only.
  - Resolve's Normalize Audio Levels and Audition's Match Loudness write the result into the clip's own level, so a re-run
    overwrites a hand tweak.
  - The owner asked for the first behaviour: "the recalculation … 100500 times and the corrections still stayed the user's".
  - Our levels keep the computed part in a list of their own and the person's in the field he edits. "Level again"
    re-computes only what changed since, once the person has switched auto-leveling on (design D10–D12).

## Pros

- The person sees where a correction lives: a clip's gain on the clip, a track's on its fader, the master's on the stage, a render's
  in that render's report. So "turn it off" and "re-measure" have an obvious place.
- Delivering one project at two norms (−14 for a platform, −23 for broadcast) does not change the project. It is a render setting.

## Cons

- Three places that touch loudness must be taught apart: the clip, the track and the master in the project, plus the render step.
  Resolve users do confuse the Fairlight and Deliver normalizations.
- A measurement taken from playback must be refused when the play was not a clean 1× pass. The program must say why, or the person
  will wonder why the button is grey.

## What users say

NO QUOTES: on 2026-12-05 the Adobe helpx pages (Loudness Normalization, Loudness Meter) answered 403 and the Blackmagic manual mirror
answered 404. Facts come from search snippets of those pages and from Blackmagic forum threads (viewtopic p=763476, p=1004123,
p=916789), and are not quoted. The owner's own words are in `docs/ktprompts/kkt-26.12.05.txt` z10.

## How it fits Kinotrain

CAPABILITY: openspec/specs/audio-render/

### What already exists

- The BS.1770 meter: `src/libs/kt-fx/src/audio/loudness.rs` (integrated, LRA, dBTP, per channel). It is used only by
  passes; the meters column draws peaks (`src/apps/kt-app/src/meters.rs`).
- The program stage, the target and the match: `src/libs/kt-model/src/loudness.rs`, `src/libs/kt-engine/src/program.rs`,
  `src/apps/kt-app/src/program_ui.rs`. The clip match writes ordinary event gains in one step.

### What is missing

- A live M/S/I/LRA/TP readout of the program.
- A measurement of a chosen range or track.
- A track-level match.
- A normalization step of one render.
- A visible mark on a matched event, so the match can be seen, re-measured or cleared.

### What hinders

- The meters' probe has its own store (invariant 2). A live loudness meter must be fed there, not from the render thread's
  effect state.
- A play that starved (invariant 6) put silence into the stream, and that silence must not enter a measurement.

## Estimate

| What | Answer |
|---|---|
| Scope | M — 2–3 stages |
| Where the main work is | kt-app (meters column, loudness panel), kt-engine (probe meter, scoped measurement), kt-model (matched marks) |
| Project format | raises by content only (a matched mark on an event or track; a render preset's normalization) |
| Tests that will have to be written | the probe meter against the pass meter; the play-measurement refusals; track match; render normalization; the reach paths |
| Depends on | F-AUD-005 |
| Breaks compatibility | no |

## Verdict

Take it. The change `program-loudness-levels` (audio-render, export, ui-reach) builds it. The program stage stays one gain, because
that is what a programme's loudness is. What changes is that every level is visible, measured over a scope the person picked, and
can be switched off and re-measured where it lives.

## Sources

- https://community.adobe.com/t5/premiere-pro-discussions/premiere-pro-does-not-automatch-loudness-correctly/m-p/14748427 (search snippet, 2026-12-09: Auto-Match, then fine-tune with Clip Volume)

- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/9-audio/loudness.htm (access date 2026-12-05)
- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/9-audio/loudness_meters.htm (access date 2026-12-05)
- https://helpx.adobe.com/media-encoder/desktop/encoding-and-exporting/automatic-loudness-correction.html (search snippet, 2026-12-05)
- https://helpx.adobe.com/premiere/desktop/add-audio-effects/apply-audio-effects/edit-loudness-meter-settings.html (search snippet, 2026-12-05)
- https://helpx.adobe.com/audition/using/match-loudness.html (search snippet, 2026-12-05)
- https://forum.blackmagicdesign.com/viewtopic.php?p=763476 (access date 2026-12-05)
- https://support.apple.com/guide/final-cut-pro-logic-effects/lgex1d0722a3/mac (access date 2026-12-05)
