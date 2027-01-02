# Proposal: marker-kinds

> DESIGN ONLY (spec session, 2026-11-30). The owner's answers to Q72 and Q89 (`docs/ktprompts/kkt-26.11.30.txt` lines 8 and 23,
> rows G5, G18). Used by `picture-check`, `chapters-from-markers`, `subtitles-and-text-editing` and `auto-ducking-by-role`. Tests
> reserved: t4400–t4404 (block asked of the orchestrator).

## Why

His words, whole: Q72 — "p.1. but we probably need to introduce marker typing, so as not to get tangled in one's markers and not make a
mess"; Q89 — "The marker's kind «Chapter» (rec.)". Today a marker has a time, a length, a name, a note and a colour carried from foreign
files; the program is about to put its own markers on the ruler (the picture check's findings, the subtitles' pauses and fillers),
and chapters were designed as a boolean on a marker.

## What Changes

- **A marker has a kind**: Mine (every marker a person puts; the default, every marker of every file today), Chapter, Check (a
  finding of a check, with the check's name), Speech (a pause or a filler of the transcript), Section (a span marked with a role of
  `auto-ducking-by-role`). The kinds are a closed list the program owns; a person's own markers may also carry his own
  label-colour, as today's.
- **Each kind is seen as itself**: its own flag shape and colour on the ruler, its own row in the ruler's menu "Show ▸" (Mine,
  Chapters, Checks, Speech, Sections — all on by default but Speech), its own count in the hint.
- **The program never touches Mine**: a check's "Mark all" makes Check markers, a new check REPLACES the previous Check markers of
  that check only; "Clear check markers" removes them; nothing a program makes is ever of kind Mine, and A/D, region-from-marker and
  ripple's markers act on the SHOWN kinds.
- **Changing a kind**: a marker's right-click menu "Kind ›" turns Mine into Chapter or Section and back; Check and Speech markers are
  the program's, and "Keep as mine" turns one into a Mine marker (it then survives the next check).

## Capabilities

### Modified Capabilities

- `ui-timeline`: marker kinds, their drawing, the Show menu, the program's markers kept apart from the person's.

## Impact

- kt-model: `Marker.kind: MarkerKind` (serde default Mine, omitted at Mine), `Command::SetMarkerKind`, `ReplaceMarkersOfKind {
  kind, check, markers }`; validate; `version_for` by content.
- kt-app: the ruler's drawing per kind, the Show menu (user_store), the Kind menu, navigation over shown kinds; i18n ×5.
- kt-otio: the kind in `metadata["kt"]` (a Chapter also as OTIO's standard marker of that name).
- Format: a file with a kind other than Mine takes the next free version. `chapters-from-markers` uses Chapter instead of its
  boolean (its D1 rewritten).
