---
id: F-EXP-009
title: A picture check like the loudness one — black, flash and frozen frames, gaps, levels
status: done
priority: B
cost: M
category: export/pipeline
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: yes
crates: [kt-model, kt-engine, kt-app]
invariants: [7, 8, 11, 12]
ui_rules: [16]
round: features-slow
point: change picture-check
tests: [t3908, t3909, t3910, t4405, t4406]
depends_on: [F-CLR-005]
checked: 2026-11-20
---

# F-EXP-009 — A picture check like the loudness one — black, flash and frozen frames, gaps, levels

## Essence

The render window already reports loudness. The owner asks for the same for the picture: something that
catches the frequent mistakes before the file goes out — a gap that renders black, a one-frame leftover of a
cut (a flash frame), a frozen frame where media went missing, a clip letterboxed by a wrong conform, levels
outside the legal range, a strobing passage.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | none built in | third-party QC; the render does not report the picture [NOT VERIFIED live] |
| Adobe Premiere | 26 | none built in for edit errors; Lumetri Scopes; "Gaps" via Sequence > Go to Gap | gaps can be navigated; no flash-frame report [NOT VERIFIED live] |
| DaVinci Resolve | 21 | the Cut page's flash-frame and gap indicators; Studio broadcast-safe checks | the Cut page shows flash frames and gaps by colour; Studio has broadcast-safe checks [NOT VERIFIED live] |
| Final Cut Pro | 12 | Range Check (luma/saturation) | zebra-like overlay of out-of-range levels [NOT VERIFIED live] |
| After Effects | 26 | none | — |

## The trick behind it

**1. Half of the common mistakes are visible in the EDIT, not the pixels.** A flash frame is an event shorter
than two frames left by a cut; a gap is time where the top layer has no event; a frozen frame is a placeholder
or a missing plugin. These need no decode — a pass over the model finds them instantly and names the event.
Only the other half (black frames inside footage, out-of-range levels, letterbox, strobing) needs pixels.

**2. The pixel half is free at export.** An export reads every composite back already; counting black/flat
frames, levels outside 16–235 and frame-to-frame luminance change costs a few integer passes per frame on bytes
that are there — the same place the loudness is measured.

**3. Strobing has a standard.** Broadcasters check photosensitive-epilepsy flashes (more than three large
luminance flashes in one second — the Harding/ITU-R BT.1702 rule); it is the one picture check with a legal
consequence, and it is computed from the same per-frame luma averages.

## Pros

- Catches mistakes that cost a re-delivery; the edit half is instant; the pixel half rides the export.

## Cons

- Intentional black or freeze frames are reported too: findings are notes to dismiss, not errors.

## What users say

The owner, `docs/ktprompts/v26.10.txt` line 57: "is there no such score for video? well like something about the picture I
don't know... something that helps against frequent mistakes or something like that".

NO QUOTES: no web access in this spec session (2026-11-20). The search would be the editors' forums and r/premiere, r/davinciresolve, r/VEGASPro for the feature by its name in the table; the editor rows are [NOT VERIFIED] for the same reason, and the next wave verifies them live.

## How it fits Kinotrain

CAPABILITY: openspec/specs/export/ (the picture beside the loudness) and ui-reach/ (Check the edit, Compliance, Mark) — the
contract is in `spec.md`, the "why" in `design.md`. The edit check is the model's (`kt_model::lint`), the picture's
statistics the export's (`kt_engine::picture`), the findings become `marker-kinds`' Check markers.

## Estimate

| What | Answer |
|---|---|
| Scope | M |
| Where | kt-model (lint), kt-engine (export statistics), kt-app (report, navigation) |
| Project format | none (findings are not stored; dismissals may be markers) |
| Tests | lint finds flash/gap/placeholder; export stats on synthetic black/strobe/out-of-range |
| Depends on | F-CLR-005 (shares the integer luma) |
| Breaks compatibility | no |

## Verdict

Take it in two halves: an instant edit check (flash frames, gaps, placeholders, missing plugins, letterbox by
conform) runnable any time, and picture statistics computed during export (black and frozen spans, out-of-range
levels, flash rate) reported beside the loudness; each finding jumps to its moment.

Built 2026-11-30 (features-slow): `kt_model::lint`, `kt_engine::picture` (per-frame stats where the frame is on the
host, an in-order reducer), the render window's Compliance card and one findings list for edit, picture and sound;
"Mark" makes `MarkerKind::Check` markers. Levels flag highlights above 235 only: a composite's black is legal once encoded.

## Sources

- `docs/ktprompts/v26.10.txt` line 57 (T15); registry `v26.10-index.md` T15.
