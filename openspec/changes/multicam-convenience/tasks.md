# Tasks: multicam-convenience

> DESIGN ONLY (2026-12-26, base orch `5922b8dcc` — rebased from `7f179cd8` at the review, the line
> citations exact at this base). Supersedes `multicam` (revision 2, 2026-11-25,
> unapplied) — the owner's answers A18 stand; the old tasks 1.x–4.x move here. Documents only: nothing
> built. Planned tests t5110–t5120 and the live `multicam` t5126; renumbered at the apply on a collision,
> as the registry says. Red first: each slice's test is written red before the slice's code.

## 0. Notes

- [x] 0.1 Proposal, design (D0–D9), the four deltas (`compositions`, `media-index`, `project-format`,
      `ui-reach`); `openspec validate multicam-convenience --strict`
- [x] 0.2 Supersedes `multicam` (the request is M1, `kkt-26.11.01.txt:55`, registry row M1 of
      `kkt-26.11.01-index.md`): at the APPLY, that change's folder is archived/moved; the registry rows
      move at the close — M1 (`kkt-26.11.01`), N1
      (`v26.10`), A18 (`kkt-26.11.20`), F-TL-005's verdict
- [ ] 0.3 At the apply: the `WINDOWS` registry row for the create window; the planned test numbers
      renumbered on a collision

## 1. The model (kt-model) — red first

- [ ] 1.1 `Multicam`, the reserved `ANGLE`/`SOUND` handles, `ParamOwner::Angle` in `apply_overrides`
      (before morphers, `Follow` reading the linked picture piece), validation; the resolution in the
      single output point (`resolve_reel`/`effective_clips`); t5110
      - red committed first: `src/libs/kt-model/src/multicam.rs` (the types, the reserved
        `PUB_ANGLE`/`PUB_SOUND` at the top of the `PubId` range, the Choice keys
        `"<n>"` / `fixed:<n>` / `track:<id>` / `follow:<n>`), the `Sequence.multicam` field
        (serde default, not written when `None`), the declaration-only error variants
        (`MulticamNoAngles`/`MulticamTrackUnknown`/`MulticamTrackDuplicate`/`MulticamNested`/
        `ReservedPubId`/`OverrideBadValue`, `CommandError::ReservedPub`), and the tests
        `tests/multicam.rs` t5110/t5110b/t5110c — RED BY RUN on the base: kt-model 328 run,
        325 passed, 3 failed (t5110 at :142 "the piece shows angle 1 only" — the resolve
        returns the whole reel; t5110b at :231 "at least one angle (D1)" — validate ignores
        the multicam; t5110c at :350 "publishing over a reserved id is refused" — the door
        accepts it). The nest.rs exhaustiveness guard carries the new field.
- [ ] 1.2 `ops::create_multicam`: the grouping by media, the recorder, the three methods, the granule
      rounding (the frame for the picture, the sound kept), one undo step; t5111
- [ ] 1.3 `ops::cut_switch` + `Command::SetAngle`: the pair split with a new group, the boundary and the
      transition window's nearest legal frame, the override of the right piece; t5112
- [ ] 1.4 The live pass one undo step through `amend_batch`; t5113
- [ ] 1.5 Expand; t5114; the file version by content; t5115; kt-otio (the active angle per piece, the
      `kt` metadata); t5116

## 2. Sources and the engine — red first

- [ ] 2.1 `Source::timecode` (the format, the video stream, `tmcd`; drop-frame), `MediaInfo.start_tc`;
      t5117
- [ ] 2.2 No decode, prefetch or coverage request for hidden angles; t5118
- [ ] 2.3 The nest stream handed on at a cut: the sound byte-equal to no cut with an equaliser, a
      compressor and a reverb inside an angle, played through and after a seek; t5119

## 3. The interface (kt-app)

- [ ] 3.1 The create window (the `WINDOWS` row): the method combo with the honest refusals, the progress
      rows with their held-by words, the not-found rows with the three buttons; the menu items — one body
      for the selection's menu and the Edit menu; t5121
- [ ] 3.2 The corner "Angles" button (visible on an instance, persistent while open), the split (dragged,
      remembered in `user_store`), the grid's cells (number and name always, the active stroke, the
      dimmed hold, the poster's placeholder, never ahead of the program frame); t5122
- [ ] 3.3 The digits through `Controls::pressed` with their gates (the playhead on the instance, no text
      focused) and the Shift+8 collision decided (inside the gate the switch wins over the After Effects
      style's Marker, outside it the style binding stands), Shift without a cut, the no-op on the shown
      angle; the cell click / Shift+click; the
      instance menu ("Audio follows the angle", "Expand multicam"); the hints; i18n ×5 (en, ru, es, ar,
      zh-Hans); `docs/guide/shortcuts.md` in the same commit (bare 1–9 and the gate, cameras 10–16
      click-only); t5123
- [ ] 3.4 The angles' orchestrator (kt-app; the engine sees ordinary reel renders): the enumeration of
      the composition's angles, an override-set each, composed at ⅛ raster on `sibling_exec`/`side_engine`
      (the `reel_preview`/`fx_thumbs` precedent), the `Near` lane, the budget (the program's moment
      first, the near prefetch before a cell), the withdrawals, `Tenant::AngleCells`; t5120
      (`src/apps/kt-app/src/layout_tests.rs`) — the cells starve before the program picture; on a pause
      each cell composes once
- [ ] 3.5 The live scenario `multicam` (t5126) with a screenshot per step — the create window's rows, the
      grid, a live switch landing a cut, the not-found row (C33: the states shown where he looks, the
      words never asked); the live `idle` halves (D8: the grid open on nine paused angles, the mouse over
      the grid; the rest with the button hidden)

## 4. Close

- [ ] 4.1 What's new (kt26.12), one line: "multicam: cameras matched by their sound, cut on the fly with
      a click or a digit while it plays, and the sound does not hear the cuts"; the row in "What OTIO
      export loses" (`docs/ktprompts/v26.10-index.md`); the registry rows moved (0.2)
- [ ] 4.2 The class walk's places re-checked on the merged tree; `finish.sh` (the orchestrator)
