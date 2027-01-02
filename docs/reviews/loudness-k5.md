# Review: loudness-k5 (program-loudness-levels 5.4a, the owner's K5)

Reviewer: spec-features, 2026-12-09. Branch `loudness-k5`: 7f7fb098 → merge 8c7df928 (orch 811d6bf3) → b5280fc9.
Read only; light runs on a detached checkout of b5280fc9: `openspec validate program-loudness-levels --strict` (valid),
`specs-user-path.py --check` (green), `ktprompts-index.py --check` (green). Nothing built.

## Verdict

**merge-ok b5280fc9.** No blockers. Six advisories below. Fix them in 5.1/5.4/5.5, or before the stage reaches master,
as each one says.

## The orchestrator's questions

1. **Nothing the owner kept is lost.**
   - K5 (kkt-26.12.09 line 18, Q-K4a "Remove the old") names exactly what goes:
     - the "Match loudness…" window;
     - the track's Match and Clear match;
     - t4502, t4503, t4503b and t4503c.
   - The diff removes exactly that:
     - the window and `MatchWin`;
     - `AnalysisKind::{Clips, Tracks}`;
     - the event and track menu items;
     - the panel's per-track Match and Clear;
     - the catalog keys in all five catalogs (no caller of `MENU_MATCH`, `MENU_MATCH_TRACK`, `CLEAR_MATCH`,
       `MATCH_TITLE` or `MATCH_TRACK` is left);
     - `match_pick`;
     - the `kt_match_loudness` registry row and opener;
     - `SetMatchMarks`.
   - What stays:
     - "Match the program", the scope reading, "Use this play" and the render normalization;
     - their tests: t3922's program part, t3923, t4501, t4504, t4505, t4506 and t4508's play and render part;
     - the engine's `match_clips` and `match_tracks` (t3920, for 5.2);
     - the model's marks, which old files carry (for 5.1).
   - The removed features' replacement is the switch, 5.4 with t4540–t4550. Until 5.4 lands, a person cannot set a level
     on events or tracks. That is the owner's choice of order, and index row K5 says "partial" honestly.
2. **A file with the removed store field still loads.** There are two "fields", and both load.
   - `match_pick` sits in the user store (start record), not in a `.ktren`.
     - `StartStore` reads each key with `.get()`, so a record carrying `match_pick` reads as before and the key is ignored.
     - `save_start` builds the record from scratch, so the key drops at the next save. Nothing to import.
   - The project's `matched` (format 15) is still in the model.
     - The reader and the OTIO door read it, so a `.ktren` or `.otio` with marks opens with the plain Open today.
     - Live `loudness_meter` now loads such a file and reads `loud.track.0.mark`.
     - Its move to the import door is 5.1 (design D16: Open refuses formats 15–19 with marks and names "Import older
       Kinetren project…", two `KT_FIXES` rows, t4547). That is R.67's rule, correctly placed: removing the field
       belongs with the import row, not here.
3. **The removed tests' scenarios are gone from the specs, with a reason.**
   - No TEST line in `openspec/specs` or in the change's deltas names t4502, t4503, t4503b or t4503c.
   - tasks 5 (the K4 note) and 5.4a give the reason: the owner refused the behaviour they asserted.
   - The MODIFIED requirements in the ui-reach and audio-render deltas take the window out of the main specs' text at
     archive. Until then the main specs still describe it (ui-reach:1933, audio-render:741). That is normal for an open
     change.
4. **The live scenarios read consequences.**
   - `loudness_meter` waits for every probe with `app.until`.
   - The pressure seam (`press 1` / `press 0`) replaces the race of found-defects 1035 with a held state.
   - Each step reads its consequence before its screenshot.
   - `render_norms` has a new fixture, the quiet line raised 6 dB, so step 3's Reset gain is a real edit. Each step
     reads its consequence with `until` or `wait_gone`.
5. **No test is weakened.**
   - t3922 and t4508 lose only their window parts and are renamed to what they still assert.
   - t3754's floor goes from 20 to 19 because exactly one window is gone, and the line says so.
   - t4202's `SERIAL` lock does not weaken it: it isolates a process-wide counter (found-defects 1035).
   - The four removed tests are the owner's named retirements.

## Checklist (kt-app AGENTS.md, items 1–43)

This is a removal. The items that apply:
- **Registry and reach:** the windows registry row is gone, the openers are gone, and t3754's floor follows.
- **Catalogs:** five catalogs, with no orphan key and no dangling `k::` reference.
- **Guide:** `export.md` and `timeline.md` no longer offer the items.
- **PATH lines:** t3922, t3923 and t4508 have PATH lines (specs-user-path is green).
- **Menus:** no separator is left doubled in the event and track menus, because the removed items sat between ordinary
  buttons.
- **Rest cost:** no new per-frame work. `busy_kinds` shrinks.

## Advisories

- **A1. The t3922 scenario's THEN is not asserted.** The ui-reach delta adds "no 'Match loudness…' is offered in the
  event or track menus". Neither t3922 nor live `render_norms` checks it. Either open both menus in t3922 and assert that
  `clip.menu.match`, `track.menu.match` and `track.menu.match_track` are absent, or drop the clause.
- **A2. The marks' code is untested until 5.1.** The marks' code stays until 5.1, but its unit tests are gone. The code
  that went untested:
  - the format-15 `.ktren` round trip and `version_for`;
  - the OTIO round trip;
  - a hand gain edit dropping a mark (`loudness.rs`);
  - a removed event or track taking its mark (`model.rs` RemoveClip and RemoveTrack).

  Only the live OTIO read and the display are still exercised. 5.1 deletes this code and t4547 covers the old files
  through the import. If 5.1 does not land in the same stage as 5.4a's master merge, keep a minimal `.ktren` round-trip
  check of a file with marks until it does.
- **A3. The mark has no hover and nothing to act on.** A mark on a track row (`loud.track.{i}.mark`) or an event chip
  "≈−14" had no hover before, so this branch did not cause it. With Clear match gone, a person who opens an old file sees
  the mark and has no way to act on it or learn what it is (rule 10). 5.1 replaces marks with the computed layer. If that
  slips, give the mark a hover that says where it came from and that a level edit drops it.
- **A4. No What's new line yet.** A person can notice the removal, so a What's new line is due in the merge that brings
  it to master (root AGENTS.md). 5.5 holds the revision's line. If 5.4a reaches master before 5.5, it needs its own line
  saying that "Match loudness…" went and that auto-level replaces it.
- **A5. Bad indentation in `kt-model/src/model.rs`.** In `Band`'s match (about line 1522), `| Command::AddMorpher(_)` is
  indented four spaces too far, left behind when `SetMatchMarks` was removed. It is cosmetic: no fmt gate runs.
- **A6. The design's tests list is out of date.** The list "Tests (reserved t4500–t4511)" still describes t4502 and
  t4503 as live. Mark them "retired by K4/K5 → t4540, t4542, t4545, t4547b", as tasks.md does, so that the design does
  not promise them.
