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

**0. A role is a mark a person puts on a THING, not a property of a KIND** (the owner, 2026-11-29: tying it to Text events is "прямое сужение функций программы"). FCP's custom roles are the widest form: any clip, any name.

**1. The role is the address, not the signal.** Premiere and FCP do not ask the person which TRACK is the speech:
the clip carries its type, and the music says "duck against Dialogue". Moving a line to another track, adding a
second narrator, or nesting a section changes nothing, because the rule names a role, not a place. A track-keyed
sidechain (ours since R.65, Resolve's Ducker) breaks the moment the speech is not on the one key track.

**2. The person's knobs are not the compressor's knobs.** Premiere's ducking has three: how much (dB), how
sensitive, how fast. A compressor has threshold, ratio, knee, attack, release, makeup — and to get "music −12 dB
under speech" from it a person has to invert the compression law in their head. The owner said exactly this about
ours: "очень не очевидно что и куда крутить". The device can stay a compressor; the form must speak dB of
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

> Также хотелось бы в функции что-то типо: Авто-мут трека(-ов) аудио во время основного контента, т.е.
> вступление-заголовок1-контент-заголовок2-контент2-заголовок3 и т.д.,
> во время контента звук контента и задний звук, а во время заголовка может быть либо автоматом усиление заднего звука
> или мут заднего звука и размут заголовочного звука. можно это всё руками проставлять (т.к. звуки разные и т.д.) а можно
> какую-то штуку придумать, чтобы оно автоматом могло туда-сюда переключаться.
> Эта функция может быть по другому в редакторах устроена и называется - лучше как у них сделать, я могу чего-то не
> знать и сузить смысл.).
> мне казалось у нас даже какой-то код дакинга есть

On 2026-10-30 (question 10): "п.1. по типу клипа" and "очень втупую сделан дакинг у нас". On 2026-11-22
(`kkt-26.11.20b.txt` line 16): "наверное имеется ввиду несколько дорожек а не две. ну и да ручные правки тоже полезны. а
вообще мне кажется там в моем тексте понятно было что написано а ты подрезал суть".

NO QUOTES: of other users, verbatim. Searched 2026-11-29: Adobe's tutorials and community threads on Essential Sound
ducking, third-party guides of Resolve's Ducker, Apple's guide on roles (Sources 1–5); the threads were read as search
results, so their words are told above, not quoted.

Earlier: no web access in that spec session (2026-11-20). The search would be the Adobe community threads on
Essential Sound "Generate Keyframes" (some are quoted in F-AUD-002), r/premiere and r/davinciresolve for "auto
ducking" and "ducker"; the editor rows are [NOT VERIFIED] for the same reason.

## How it fits Kinotrain

CAPABILITY: openspec/specs/audio-fx/
Done in `auto-ducking-by-role` (sections 1–3, 2026-12-29): the roles a person marks events, tracks and named areas with (the palette, a range marker's role as its Section kind); a track's auto-ducking rules (the content key of tracks and roles, the raise/mute/leave/only-in title rules, the depth and centred fades); the duck computed in the engine's audio stage beside R.65's keyed compressor with the person's gain edits folding on top; `.kt` v22 by content; nothing at rest. The design's history lives in `openspec/changes/auto-ducking-by-role/design.md`. Named follow-ups: the export carries the roles and rules (OTIO), and Convert-to-volume-curve waits for the gain-automation ground.
