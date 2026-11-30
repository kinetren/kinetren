# Design: marker-kinds

> DESIGN ONLY (2026-11-30), base `de970e81`.

## D1. The kinds

```text
MarkerKind = Mine | Chapter | Check { check: CheckId } | Speech { what: Pause | Filler } | Section { role: RoleId }
```
Mine is what a person makes (a key, a menu, a paste); every marker of every file today reads as Mine. Chapter is a person's choice
(the owner's Q89 a). Check and Speech are the program's: they come from a run of a check or of the transcript and are replaced by
the next run of the same source. Section is `auto-ducking-by-role`'s range marker with a role (its D3, "Mark the region as").

## D2. The program does not mix its markers with his

`ReplaceMarkersOfKind { kind, check, markers }` removes every marker of that kind (and that check) and adds the new ones in one
undo step; a marker of the program that would land on the tick of any other marker is placed a frame after it (a marker's address is
its tick). Built: the shift says nothing in the note — the note is the run's own text and the model writes no language; the run that
needs to say it writes it into the marker it sends. "Keep as mine" turns a program marker into Mine (`SetMarkerKind`). Ripple's "with markers"
modes move markers of every kind; region-from-marker, A/D and the snap use the SHOWN kinds.

Built: `SetMarkerKind` refuses Check and Speech (a person never fakes a run's marker), `ReplaceMarkersOfKind` refuses Mine and a
marker of another source; Speech's pauses and fillers are one source (one transcript). A Section chosen by hand has an empty role
until `auto-ducking-by-role` names roles. Ripple (`ripple-and-trim-modes`) moves markers by `MoveMarker`, which carries the kind:
t4404 holds that path, the ripple's own tests hold the scopes.

## D3. Drawing and the Show menu

Built: the Show menu stands in the ruler's empty-place menu and in a marker's menu (one body, `markers_show_menu`), the hidden set in
the workspace (`markers_hidden`, Speech hidden until touched); a hidden kind is neither drawn nor grabbed.
Mine: today's flag. Chapter: a pennant in the chapter colour. Check: a small triangle in the warning colour, its note the finding.
Speech: a thin tick, hidden by default (a transcript makes hundreds). Section: a band under the ruler in its role's colour. The
ruler's right-click "Show ▸" toggles each kind (a convenience of the person, `user_store`); a hidden kind is hidden from A/D and the
snap too, and the hint of the ruler says how many of each kind exist.

## D4. Where it is used

| User | Kind | What it does |
|---|---|---|
| `picture-check` | Check { the check } | "Mark all" makes them; the next run of that check replaces them |
| `chapters-from-markers` | Chapter | the chapter list takes Chapter markers only (its D1 rewritten) |
| `subtitles-and-text-editing` | Speech | pauses and fillers as markers when shown |
| `auto-ducking-by-role` | Section { role } | a span with a role and nothing under it |
| a person | Mine | as today |

## D5. Format and OTIO

`kind` omitted at Mine; a file with any other kind is the next free version. OTIO: `metadata["kt"]["kind"]`; a Chapter is also
written as a marker named and coloured as chapters are in the exchange (read back to Chapter by our importer).

## Rejected

- **Marker colours as the kind** (Resolve) — a colour is his label; the program must not take his colours.
- **A boolean per use** (`chapter`, `check`) — each user would add one; a kind is one field.
