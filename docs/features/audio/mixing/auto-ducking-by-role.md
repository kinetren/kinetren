---
id: F-AUD-007
title: Auto-ducking by the role of a clip — music under speech, titles over the background
status: candidate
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

### What already exists

- The compressor with a key input (R.65, capability `audio-fx`): the live sidechain, keyed by ONE audio track
  (`src/libs/kt-model/src/project.rs`, `sidechain_keys`), in the track window as two compressors
  (`src/apps/kt-app/src/track_window.rs`).
- Track objects with chains (R.62 B), the level line of an event, curves with one automation widget.
- The analysis lane (`src/apps/kt-app/src/analysis.rs`) for background audio passes (loudness, sync).

### What is missing

- A role on the track and the event; a key that is "every event of these roles"; a ducking form in dB; the drawn
  reduction; the boost/mute rules of the owner's sections.

### What hinders

- The key today is a track id (`RowRole::SidechainKey`); a role key needs a mix of matching events computed in the
  render thread before the background's chain — the same order rule as a track key (the key renders first).

### Which invariants it touches

- **1, 2, 3** — the key mix is f32 48 kHz on the render thread; the compressor keeps its state across edits.
- **6, 11** — no new clock; the same bytes every run.
- **12** — the drawn reduction is computed once per revision on the analysis lane, never in a frame.
- UI rules 21 (the industry name "Auto-ducking"), 23 (the form remembers), 24 (one compressor, not a copy).
- CAPABILITY: openspec/specs/audio-fx/

## Estimate

| What | Answer |
|---|---|
| Scope | M |
| Where | kt-model (roles, the role key), kt-engine (role key mix), kt-app (roles, the ducking form, the drawn reduction) |
| Project format | yes: roles and role keys — a `.kt` version by content |
| Tests | the role key equals a track key on the same material; moving speech to another track changes nothing |
| Depends on | F-AUD-002 (the keyed compressor), F-AUD-004 (track chains) |
| Breaks compatibility | no (new rows by content) |

## Verdict

Take it as the owner's sections, by the industry's word "Auto-ducking": during CONTENT the background ducks under the
content's sound (keyed by several tracks or by roles); during a TITLE the background is either raised or muted while
the title's own sound plays — the sections are what the person MARKED with a role — on anything, never by an event's kind (2026-11-29) — and marking is one gesture.
The automatic gain is drawn on the background, and the person's own level keys add on top of it (hand edits kept
across re-edits).

## Sources

- `docs/ktprompts/v26.10.txt` lines 84–88 (N3); registry `v26.10-index.md` N3; `docs/user-feedback.md`
  question 10 of 2026-10-30.
- F-AUD-002 `audio/processing/compressor-and-limiter.md` (Premiere's ducking snapshot, Resolve's Ducker).
- (src 1) Adobe, "Automatic audio ducking" tutorial: https://www.adobe.com/learn/premiere-pro/web/automatic-audio-ducking (search result, 2026-11-29)
- (src 2) Adobe community, "Feature request: add ducking for any tag or a track": https://community.adobe.com/feature-requests-730/feature-request-add-ducking-for-any-tag-or-a-track-1328346 ; "Essential Sound ducking won't generate keyframes when target clip is soloed": https://community.adobe.com/bug-reports-728/essential-sound-ducking-won-t-generate-keyframes-when-target-clip-is-soloed-1331816
- (src 3) Indiana University training, "Adjust audio using Essential Sound": https://ittrainingcontent.iu.edu/training/proba/files/pc/adjust-audio-using-essential-sound.c.html
- (src 4) Blackmagic, Fairlight overview: https://blackmagicdesign.com/fairlight ; Larry Jordan, "Automatically duck background music under dialog in DaVinci Resolve": https://larryjordan.com/articles/automatically-duck-background-music-under-dialog-in-davinci-resolve/ ; Boris FX blog: https://borisfx.com/blog/davinci-resolve-audio-ducking-tutorial-in-5-steps/
- (src 5) Final Cut Pro User Guide (12.3), roles and audio lanes: https://support.apple.com/guide/final-cut-pro/verb71cbb80/mac ; "Create custom roles": https://support.apple.com/kb/PH12651
