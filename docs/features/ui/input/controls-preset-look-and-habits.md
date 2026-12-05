---
id: F-UI-013
title: A controls preset changes what you see and how the timeline answers, not only the keys
status: candidate
priority: B
cost: M
category: ui/input
editors: [vegas-pro-2026, premiere-26, resolve-21]
we_have: partial
crates: [kt-app]
invariants: [8, 12]
ui_rules: [4, 21, 27]
round: kkt-26.12.05
point: H35
tests: []
depends_on: [F-UI-010]
checked: 2026-12-05
---

# F-UI-013 — A controls preset changes what you see and how the timeline answers, not only the keys

## Essence

A person coming from another editor brings his eyes and his hands, not only his shortcuts. The owner,
`kkt-26.12.05.txt` line 44 (H35): "в других программах пики аудио дорожек отображаются по разному, а когда я
переключаюсь на другие \"пресеты управления\" - я по прежнему вижу наш вариант.." Today a style (`controls.rs` `Style`)
binds keys, a panel arrangement and the wheel; the waveform, the filmstrip, the track names and the click habits stay
ours.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | Preferences › Video "Thumbnails to show in video events"; event envelopes | the waveform is centred and mirrored per channel [NOT VERIFIED: no option found]; thumbnails None / Head / Head,Tail / Head,Center,Tail (default) / All; fades from the event's top corners; the plain wheel zooms, Shift+wheel scrolls sideways, Ctrl+wheel scrolls tracks; tracks numbered 1, 2…; an audio header holds a fader and a pan slider (src 1) |
| Adobe Premiere | 26 | Timeline display settings: "Rectified Audio Waveforms", "Show Video Thumbnails" (Head / Head and Tail / Continuous); View › "Dynamic Audio Waveforms" | RECTIFIED by default (one-sided, from the bottom); since 25.2 the waveform may shrink with clip volume; tracks V1/A1 with patch/target cells, lock, sync lock, eye; the wheel scrolls, Alt+wheel zooms; `,` insert and `.` overwrite at the playhead (src 2) |
| DaVinci Resolve | 21 | Timeline View Options: Audio "Non-Rectified", "Full Waveform"; Video "Filmstrip" / "Simple" | rectified unless Non-Rectified is on; Full Waveform drops the name strip; tracks V1/A1 with the destination control; Alt+wheel zooms the Edit timeline; F9 insert, F10 overwrite, F12 place on top (src 3) |

## The trick behind it

**1. The waveform shape is the strongest habit, and the editors disagree on it.** Premiere and Resolve draw a rectified
waveform from the bottom of the clip by default; VEGAS draws it centred and mirrored. A cutter reads a beat by the
silhouette, and the wrong silhouette reads as another program. Each has one preference for it (src 2, src 3).

**2. A waveform that follows the volume is a choice, and a disputed one.** Premiere's Dynamic Audio Waveforms shrink the
drawing with clip gain; people cutting to music asked for the old scaling back (src 2). The shape to cut on is the
source; the level belongs to the envelope.

**3. The wheel and the empty-space click are habits of the hand.** VEGAS zooms with the plain wheel; Premiere and Resolve
scroll and zoom with Alt. VEGAS's track numbers (1, 2) and Premiere's and Resolve's (V1, A1) are what a person reads to
find a track. These belong to the preset, not to a separate settings page.

## Pros

- A person from VEGAS, Premiere or Resolve sees a familiar timeline the moment he picks his tile.
- Every item stays a preference of its own; ours remains the owner's default.

## Cons

- The waveform mesh, the filmstrip and the row names take a mode each.
- More preset fields to keep frozen in the settings code.

## What users say

NO QUOTES: the 2026-12-05 search (VEGAS help and forum, Adobe help and community, Blackmagic forum and manual mirror) gave
search snippets only. Among them an Adobe community feature request titled "please change audio waveform scaling back,
it's breaking music editing" (src 2), seen as a title, not read whole.

## How it fits Kinotrain

CAPABILITY: openspec/specs/ui-controls/
- The preset: `src/apps/kt-app/src/controls.rs` (`Style`, `Arrangement`, `WheelAct`, frozen codes, `CODE_VERSION`).
- The waveform: `src/apps/kt-app/src/timeline.rs` ~5010, a centred stereo mesh (L above, R below the middle) from the
  peak pyramid (invariant 8: no decode on scroll or zoom); invariant 12: a look is chosen once, nothing per frame.
- UI rules 4 and 27: our look stays our tile's default; rule 21: industry names for the switches.

## Estimate

| What | Answer |
|---|---|
| Scope | M |
| Where | kt-app: the preset's look and habit fields, the waveform mesh, the filmstrip mode, track names, the empty-space click, the bin's place commands |
| Project format | none (a preference) |
| Tests | each tile gives its look; ours unchanged; the settings code round trip |
| Depends on | F-UI-010 (control styles, done) |
| Breaks compatibility | no: the settings code gains a version |

## Verdict

Candidate, designed as `controls-preset-look` (2026-12-05): a style carries a LOOK (the waveform shape and its scale,
the filmstrip mode, track names) and HABITS (the wheel, the empty-space click, placing from the bin), each changeable by
itself in Preferences; ours stays exactly as it is.

## Sources

- (src 1) VEGAS Pro 2026 help (Boris FX): https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/9-audio/audiotrack.htm ;
  "Thumbnails in video events": https://www.vegascreativesoftware.info/us/support/article/thumbnails-in-video-events--327 (search results, 2026-12-05)
- (src 2) Adobe, Premiere timeline preferences: https://helpx.adobe.com/premiere/desktop/get-started/preferences-and-settings/timeline-preferences.html ;
  Adobe community: https://community.adobe.com/feature-requests-730/please-change-audio-waveform-scaling-back-it-s-breaking-music-editing-1328778 (search results, 2026-12-05)
- (src 3) DaVinci Resolve 18.6 manual mirror: https://www.steakunderwater.com/VFXPedia/__man/Resolve18-6/DaVinciResolve18_Manual_files/part842.htm ;
  Blackmagic forum: https://forum.blackmagicdesign.com/viewtopic.php?p=1143391 (search results, 2026-12-05)
