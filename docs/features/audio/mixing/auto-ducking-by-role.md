---
id: F-AUD-007
title: Auto-ducking by the role of a clip — music under speech, titles over the background
status: accepted
priority: B
cost: M
category: audio/mixing
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: partial
crates: [kt-model, kt-engine, kt-app]
invariants: [1, 2, 3, 6, 11, 12]
ui_rules: [16, 21, 23, 24]
round: null
point: null
tests: []
depends_on: [F-AUD-002, F-AUD-004]
checked: 2026-11-29
---

# F-AUD-007 — Auto-ducking by the role of a clip — music under speech, titles over the background

## Essence

A video made of sections (an intro, a title, content, the next title, more content) has a background sound
under all of it. During the content the background must sit under the speech; during a title it may rise, or
it may give way to the title's own sound. Doing it by hand means a volume curve per section, redone after every
re-edit. The owner asked for a "thing that switches by itself", and chose the clip TYPE as what decides it
(2026-10-30, question 10): the background knows it is the background, speech knows it is speech, and the
program ducks one under the other wherever they meet.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | no role-based ducking; a sidechain on Track Compressor in some builds | ducking is done with a compressor keyed by a bus or by hand envelopes [NOT VERIFIED live] |
| Adobe Premiere | 26 | Essential Sound: clip types Dialogue, Music, SFX, Ambience; Music → Ducking → "Duck against" | a clip is TAGGED with a type (an option auto-tags clips as they are added, src 3); Adobe's own steps: assign the audio type, pick what to duck against, Sensitivity, Duck Amount, Fades, Generate Keyframes (src 1); users report that a clip takes one tag only and that keyframes are not made on a soloed track (src 2); on a Music clip "Ducking" picks which types it ducks against (dialogue, SFX, ambience, unassigned), with Sensitivity, Reduce By (dB), Fades; "Generate Keyframes" writes volume keys onto the music clip (they are replaced on the next generate) [NOT VERIFIED against the primary source] |
| DaVinci Resolve | 21 | Fairlight Track FX "Ducker"; a sidechain on a bus | a live Ducker on the music track with the dialogue TRACK as its source, duck level, recovery, lookahead and rise time; for many tracks the dialogue goes to a bus that keys the music bus (src 4, third-party guides; the Blackmagic manual not opened) — by place, not by tag |
| Final Cut Pro | 12.3 | Roles and subroles, custom roles, audio lanes | a role is metadata on every clip, assigned on import from the clip's metadata and changed in the inspector or the timeline index; custom roles with a name; showing audio lanes groups the timeline by role (src 5). No ducking found in Apple's guide (src 5) |
| After Effects | 26 | none | — |

## The trick behind it

**0. A role is a mark a person puts on a THING, not a property of a KIND** (the owner, 2026-11-29: tying it to Text events is "a direct narrowing of the program's functions"). FCP's custom roles are the widest form: any clip, any name.

**1. The role is the address, not the signal.** Premiere and FCP do not ask the person which TRACK is the speech:
the clip carries its type, and the music says "duck against Dialogue". Moving a line to another track, adding a
second narrator, or nesting a section changes nothing, because the rule names a role, not a place. A track-keyed
sidechain (ours since R.65, Resolve's Ducker) breaks the moment the speech is not on the one key track.

**2. The person's knobs are not the compressor's knobs.** Premiere's ducking has three: how much (dB), how
sensitive, how fast. A compressor has threshold, ratio, knee, attack, release, makeup — and to get "music −12 dB
under speech" from it a person has to invert the compression law in their head. The owner said exactly this about
ours: "it is very unclear what and where to turn". The device can stay a compressor; the form must speak dB of
reduction.

**3. A generated curve is visible; a live device is not.** Premiere's keys are a snapshot (stale after a re-edit,
regenerated over hand edits); a live ducker is always right but shows nothing on the timeline. The useful
combination is a live device whose reduction is DRAWN on the background event, and a "convert to curve" for the
rare hand fix.

## Pros

- One tag per clip replaces a curve per section; re-edits need nothing.
- The same mechanism serves "background up during titles" (a role-level offset) and "title sound mutes the
  background" (a deep duck under another role).

## Cons

- A role is one more property to set; untagged clips must have a sane default (by track).
- Drawing the reduction needs the key's loudness ahead of playback: an analysis pass, kept in a cache.

## What users say

The owner, `docs/ktprompts/v26.10.txt` lines 84–88, whole:

> Also I would like in the function something like: auto-mute of the audio track(s) during the main content, i.e.
> intro-title1-content-title2-content2-title3 and so on,
> during the content the sound of the content and the background sound, and during a title there may be either an automatic boost of the background sound
> or a mute of the background sound and an unmute of the title sound. One can place all this by hand (because the sounds differ and so on) or one can
> invent some gadget so that it can switch back and forth automatically.
> This function may be arranged and named differently in other editors - it is better to do it as they do, I may not
> know something and narrow the meaning.).
> it seemed to me we even have some ducking code already

On 2026-10-30 (question 10): "point 1. by the kind of clip" and "our ducking is made very stupidly". On 2026-11-22
(`kkt-26.11.20b.txt` line 16): "probably several tracks are meant, not two. well and yes manual edits are useful too. and
anyway it seems to me it was clear in my text what was written and you trimmed the substance".

NO QUOTES: of other users, verbatim. Searched 2026-11-29: Adobe's tutorials and community threads on Essential Sound
ducking, third-party guides of Resolve's Ducker, Apple's guide on roles (Sources 1–5); the threads were read as search
results, so their words are told above, not quoted.

Earlier: no web access in that spec session (2026-11-20). The search would be the Adobe community threads on
Essential Sound "Generate Keyframes" (some are quoted in F-AUD-002), r/premiere and r/davinciresolve for "auto
ducking" and "ducker"; the editor rows are [NOT VERIFIED] for the same reason.

## How it fits Kinotrain

CAPABILITY: openspec/specs/audio-fx/
Done in `auto-ducking-by-role` (sections 1–3, 2026-12-29): the roles a person marks events, tracks and named areas with (the palette, a range marker's role as its Section kind); a track's auto-ducking rules (the content key of tracks and roles, the raise/mute/leave/only-in title rules, the depth and centred fades); the duck computed in the engine's audio stage beside R.65's keyed compressor with the person's gain edits folding on top; `.kt` v22 by content; nothing at rest. The design's history lives in `openspec/changes/auto-ducking-by-role/design.md`. Named follow-ups: the export carries the roles and rules (OTIO), and Convert-to-volume-curve waits for the gain-automation ground.

## Estimate

| What | Answer |
|---|---|
| Scope | B — the roles model and palette, a track's ducking rules, the engine's duck stage, the track window's section, the marking gestures |
| Where | kt-model (`roles`, `Ducking`, `validate`), kt-engine (`audio.rs` the DuckStage, `ducking.rs`), kt-fx (the band over EnvFollower), kt-app (the section, the gestures, the strips) |
| Project format | v22 by content (`has_ducking`) |
| Tests | t3914 the cycles, t3918 the format byte-equal, t3915 the section and the Cancel, t4300 the marking gestures and the areas, t3917/t4301 the rest cost |
| Depends on | R.65 (done), program-loudness-levels (done, the marks' ground) |
| Breaks compatibility | no — a project without ducking stays byte-identical under v22 |

## Verdict

Landed as marked-anything ducking: the person marks roles wherever they live (events, tracks, named areas), the track's rules (raise/mute/leave/only-in, centred fades, the closed form exact to −60) duck the music under speech while the person's gain edits fold on top, and nothing computes at rest. Convert-to-volume-curve is a named follow-up (the events have no gain-automation ground yet — the band's bake needs it); the export carries the roles and rules in a later slice. The palette editor (custom roles) is deferred with the model and format serving them whole.

## Sources

- `v26.10-index.md` N3 (lines 84–88): «auto-mute/boost of the background by sections (title/content)».
- The owner, 2026-10-30, question 10: by clip type, like Premiere's Auto-Ducking — a role on the event/track; the program builds an ordinary editable volume curve of the background. Today's ducking (R.65) is «not intuitive at all… very dumb» — the round revises its UX.
- `kkt-26.11.29` E1, E2: marks on anything, only the marked things.
