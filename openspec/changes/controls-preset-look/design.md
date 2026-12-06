# Design: controls-preset-look

> DESIGN ONLY, revision 1 (2026-12-05), base orch `bca9f4ce`. The owner's H35; note F-UI-013 with its sources.

## Context

- `controls.rs`: `Style` (frozen codes 0–5, append only), `Arrangement`, `WheelAct`, `KEYS`, `CODE_VERSION` with a
  reader per version (control-layouts, controls-vegas-tile). Ours (`Style::Own`) is the owner's default, t1700 lists it.
- The waveform (`timeline.rs` ~5010): one mesh per clip from the peak pyramid; L above the middle, R below, centred.
  It is drawn at the source level; the volume line is drawn over it.
- The filmstrip: continuous thumbnails from the sidecar (invariant 8).
- Track names: the row's name or its number by kind.
- An empty-space click moves the playhead; the bin's card click places at the playhead (`place_media_at_cursor`), always
  on track 1 of each kind.

## D1. The look is four fields of a style

```text
Look { wave: Centred | Rectified, channels: Split | Sum, wave_gain: bool, strip: Continuous | HeadCenterTail | HeadTail,
       names: Own | Numbers | Prefixed }
```

| Tile | wave | channels | wave_gain | strip | names |
|---|---|---|---|---|---|
| ours | Centred | Split | false | Continuous | Own |
| VEGAS | Centred | Split | false | HeadCenterTail | Numbers |
| Premiere | Rectified | Split | false | HeadTail | Prefixed |
| Resolve | Rectified | Split | false | Continuous | Prefixed |
| Final Cut, After Effects | as ours | | | | |

- **Rectified** draws each channel's |peak| from its lane's bottom up (two lanes for Split, one for Sum); **Centred** is
  today's mesh. Both come from the same pyramid samples, one mesh per clip.
- **wave_gain** scales the drawing by the event's gain and volume line at each pixel (the rail's value). It is off in
  every tile (F-UI-013 trick 2) and offered in Preferences.
- **HeadCenterTail / HeadTail** draw thumbnails at those places only, from the same sidecar strip; Continuous is today's.
- **Prefixed** names rows V1, V2 / A1, A2 by kind rank (the rank is the track number, R.56); **Numbers** names them 1, 2
  in one sequence over the rows. A row's own name, if the person gave one, is shown after it in every mode.

## D2. Habits

```text
Habits { empty_click: MovesPlayhead | ClearsSelection, bin_place: Click | DoubleClick, place_track: First | Selected }
```

| Tile | empty_click | bin_place | place_track |
|---|---|---|---|
| ours | MovesPlayhead | Click | First (today) |
| VEGAS | MovesPlayhead | DoubleClick | Selected |
| Premiere | ClearsSelection | DoubleClick (opens nothing: places) | Selected |
| Resolve | ClearsSelection | DoubleClick | Selected |

- **ClearsSelection**: the playhead moves only from the ruler and the time row. The status line's hint on the empty
  lanes says so (checklist 34).
- **place_track Selected**: the track of the selected header, or of the last selected event, gets the file; with none,
  the first.
- **H1 is not answered here.** "Курсор" in the owner's words is the timeline cursor, the playhead (kkt-26.12.06 I1). His
  H1 is the bin DRAG: one held key puts the clip's start at the playhead, another its end. That gesture is the same in
  every tile; it is a `ui-timeline` defect for the small-change lane (I1), not a preset habit. Its keys follow the
  tile only where the tile's own key table takes those modifiers.
- **Keys** already differ per tile (`KEYS`); the place commands get rows: VEGAS A / Shift+A (place from the playhead,
  place ending at it), Premiere `,` insert and `.` overwrite at the playhead, Resolve F9 insert, F10 overwrite, F12 place
  on top. Insert ripples by the ripple mode's rules; overwrite replaces. The commands are one implementation (`Cmd`
  rows, rule 17), new `Cmd` numbers appended.

## D3. Preferences and the code

- Preferences › Controls shows the tile and, under it, the look and habit rows by their industry names ("Rectified
  waveforms", "Dynamic waveforms", "Thumbnails", "Track names", "Click on empty space", "Place from the bin"). Picking a
  tile sets them all; a changed row is remembered (rule 23) and the tile shows "changed".
- `CODE_VERSION` + 1 appends the fields; a code of an older version takes its tile's defaults.
- Ours: every field as today, t1700 extended to say so.

## D4. Class walk — "a habit of another program that our own look overrides"

| Place | Today | Here |
|---|---|---|
| keys | per tile | unchanged |
| wheel | per tile (`WheelAct`) | unchanged; modifiers per tile checked against F-UI-013 |
| waveform, filmstrip, track names | ours under every tile | per tile (D1) |
| empty-space click, placing from the bin | ours | per tile (D2) |
| fades drawn from the top corners | ours = VEGAS's | unchanged |
| the canvas behaviour (checklist 31) | one for all canvases | unchanged: not a habit of a tile |

## Rejected

- **A look picked apart from the tile only**: he switched tiles and expected the look to follow.
- **Dynamic waveforms on by default for Premiere**: disputed by its own users (F-UI-013, src 2).
- **Imitating each program's track header widgets** (VEGAS's fader and pan in the header): our row is the owner's
  layout, his rule against swelling panels (R.7.1, R.13). The meters and the track window keep them.
