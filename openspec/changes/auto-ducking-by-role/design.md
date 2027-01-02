# Design: auto-ducking-by-role

> DESIGN ONLY, revision 4 (2026-11-29), base `d51c7e21`: the owner's answer to Q74 (`kkt-26.11.29.txt` lines 4–5, rows E1, E2):
> no rule is keyed to an event KIND; a section is what is MARKED (the minimum), and marking is made trivial. Revision 2
> (2026-11-22) rebuilt it from the whole item and B5; revision 3 keyed titles by Text events — withdrawn. No open question.

## Context

- R.65 (capability `audio-fx`, "Compressor with a KEY input"): one compressor kind; the key a processing argument; the
  key is ONE track (`RowRole::SidechainKey`, `sidechain_keys`, `sidechain_cycle`); the track window draws two
  compressors and a dashed wire.
- Every event of any kind (a file, a generator, a composition instance, a still), a track, a range marker and a named
  area is a thing a person can point at; the timeline index (`EventIndex`) answers spans of events.
- The level of an audio event is `gain_db` with curves (automation); track stages run after the events' sum.

## D1. The two rules

On an audio track, `Ducking`:
- `content`: `reduce_db` (0…−60, −∞; default −12), `fade_ms` (default 250), `key: Set { tracks, roles }`. Realised by
  the R.65 compressor on the track's stage, its rows solved in closed form so a key at the sensitivity level gives
  exactly `reduce_db` (attack = fade/4, release = fade); the compressor's rows dimmed under "Details".
- `titles`: `Raise(db)` (0…+12, default +6) | `Mute` | `Leave`, with `title_fade_ms` (default 400). Realised as a gain
  envelope G(t) from the title spans: 1 outside, the raise or 0 inside, linear fades of `title_fade_ms` centred on each
  span edge; a pure function of the spans (no state), so seek, loop and export agree.
- `Mute` also unmutes: a track tagged "Title sound" whose ducking rule is `titles: OnlyInTitles` plays only inside title
  spans (the same envelope inverted) — the owner's "unmute the title's sound".

## D2. The key of several tracks and roles

`Set { tracks, roles }`: the key per window is the sum of the post-chain, pre-fader outputs of every event on the
listed tracks and of every event (same reel) whose effective role is in `roles`, the keyed track excluded. Cycles
refused by name. Order: the keyed track renders after every key holder (the R.65 rule).

## D3. Sections are what is marked — on anything (E1, E2)

A **role** is a label a person puts on a THING, never a property of a kind: on an event of any kind (a file, a
generator, a composition instance, a still, a picture with no sound and a sound with no picture alike), on a track (its
events take it unless they carry their own), on a range marker or a named area (a span of the timeline with nothing in
it). The built-in roles are Dialogue, Music, Effects, Ambience and **Title**; a person adds roles of his own with a
name and a colour (FCP's custom roles), and the rules list roles, so a "Chapter" or "Sponsor" role works as Title does.

`Project::role_spans(reel, role)`: the union of the spans of every marked thing with that role — an event's span
(its picture or its sound, whichever it has), a track's events' spans, a range marker's or an area's own span —
merged where closer than `2 × fade`, indexed per revision. Moving, trimming, rippling or deleting a marked thing moves its
section; a range marker moves as markers do. Nothing is inferred from what a thing IS: a text on screen that is not
marked is not a section, a marked audio sting is one.

The two rules read role spans:
- "During content" ducks under the SOUND of events with the key roles or on the key tracks (D2: a level, not a span);
- "During [roles]" (default: Title) raises, mutes or leaves the background over the role spans; "Only during [roles]"
  is the unmute of a sting track. Several "During" rules may stand on one track (Title +6 dB, Sponsor −∞).

Rejected (E1): keying a section to the Text generator, to a picture event, or to "a picture with no sound under it".
Each narrows the program to one way of making a title, and the owner forbade it.

## D4. Hand edits

The background events' own `gain_db` and its curve are summed in dB AFTER the automatic gain: the person's key at a
spot raises or lowers it there whatever the automation does. The band (D5) shows the automatic part; the event's level
line shows the person's part; "Convert to volume curve" writes the automatic part into the event's curve (summed
with the person's) and turns both rules off — one undo step.

## D5. The band

The analysis lane computes the automatic gain over the project (the compressor's detector and gain code over the key's
loudness, times G(t)), cached by the content hash of the key events, the title spans and the rules; drawn as a shaded
band under each background event's level line; matches the rendered gain within 0.5 dB.

## D6. Format and OTIO

Roles, `Ducking` and `Set` keys by content (the next free `.kt` version when present); a project with R.65's single
track key reads as `Set { tracks: [it], roles: {} }` with no text change. OTIO: in `metadata["kt"]`.

## D9. Marking made trivial (E2: "so that it is as simple as possible for him")

Each is one gesture, each its own undo step, each said in the status line:
1. **A track's role** — a role chip on the track header: click it, pick the role. Every event on the track, now and later,
   carries it unless it has its own; an event dropped or pasted onto the track takes it.
2. **The selection** — right-click › **Role ›** with the roles and their colours, on any selection of events of any kind,
   tracks, markers and areas together; and the style table's commands `Role 1…5` (unbound in our style, so no key of
   his moves; bound to nothing until he binds them in Layout & Controls).
3. **A span with nothing under it** — draw a region, right-click the ruler › **Mark the region as ›** a role: a range
   marker with that role (it carries a name too; a range marker that exists takes the role from its own menu).
4. **The role brush** — click a role's chip in the Auto-ducking section (or the header chip with Alt): the pointer
   carries it, each click on an event marks it, Esc puts it down. For marking twenty chapter cards in a row.
5. **What is marked is seen** — events show their role's colour as a strip along the top edge and the band of the rule;
   the section lists each role with the count of marked things and "Show" selects them; a role with nothing marked says so.
6. **Copy, split and paste keep the role**; a composition instance carries its own role (its content's roles stay inside);
   "Convert to volume curve" leaves the roles.
Nothing is guessed: no detector proposes a role (a loudness or speech detector would be a second opinion the person has
to correct; Premiere's auto-tagging of dialogue is exactly that, and it tags by KIND of sound). A later "Suggest roles"
from `pause-detection`'s speech finder is listed as a follow-up, never a default.

## D7. Class walk — "a mix setting that must follow the edit"

| Setting | Follows the edit today? | Here |
|---|---|---|
| background under speech | yes if the speech is on the one key track | several tracks + roles |
| background during titles | no (by hand) | spans of marked things, any kind (D3) |
| title sound only during titles | no (by hand) | "Only during [roles]" |
| a section with no event (a pause in the edit) | no | a range marker with a role |
| sections inside a composition | no | its own marks, its instance's role outside |
| loudness to a target | no | `loudness-norms` |
| crossfades at cuts | yes (transitions) | — |

## D8. Idle

Nothing at rest; the band once per content hash on a background lane, paused by playback.

## Rejected

- **A loudness-only detector for titles** — a quiet title would not count; the person knows where the sections are.
- **Any rule by event kind** (revision 3: Text events, minus those with speech under them) — withdrawn by E1.
- **A generated curve as the only result** (Premiere's keys) — stale after a re-edit; the owner keeps hand edits on top
  instead.
