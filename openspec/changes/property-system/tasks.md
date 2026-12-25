# Tasks: property-system

> PROPOSE (documents only), 2026-12-26, base orch `7f179cd8`. Tests t5104–t5110 (design D7; the tree's next free at
> this base is t5104), the live scenario `bindings`. Areas: MODEL (`project.rs` `addr_*`, `links.rs`, new
> `link_sources.rs` or its home in `links.rs` — no format change), FX-UI (`widgets.rs` `param_edit`,
> `automation.rs`, `fx_editor.rs`, `gen_ui.rs`, `masks.rs`, `camera_editor.rs`, the transition window). Not beside
> `wand-rework`'s s3 (the same mask rows and the same status line slot) — the build queue's word, not this design's.
> Read: design D0–D8; kt-model and kt-app `CLAUDE.md`; the UI checklist 1–43. Commit per section; target-prune after
> each. RED FIRST: every section starts with its failing test.

## 0. Notes

- [x] 0.1 the complaint recorded in `docs/user-feedback.md` (з6, verbatim) before this document; the registry row stands at `docs/ktprompts/kkt-26.12.25-index.md` — stands on orch; merges first (the branch's base predates the registry commits; orch is merged into this branch before the apply, and the apply branch rebases its work on the merged tree)
- [x] 0.2 proposal, design (D0–D8, the class walk D6), deltas `automation`, `ui-reach`; `openspec validate property-system --strict`
- [ ] 0.3 the apply re-reads `openspec/specs/automation/design.md` and `ui-reach/design.md` before the first edit (the reasons behind t693, t788, the track refusal)

## 1. Model — the enumeration and the completed address space

- [ ] 1.1 RED t5104: `link_sources` walks the passports — the owners' set of design D1, each `LinkSource` parses back through `LinkPath::parse` and matches `addr_type`; the own event first. Then the function; the sort total.
- [ ] 1.2 RED t5105: `pub<id>` in `LinkPath::parse`/`to_text`; `read_link` resolves the instance's effective handle value (override first, the target's live value second); the boundary and law E hold; `check_links` explains the address in its error path. Then the branch; t702/t702b/t703/t704/t705 green (the link tests untouched), t649 green (the loud refusal).
- [ ] 1.3 the enumeration is pure and allocation-bounded (a walk, not a build): no plan, no revision bump, no format line. `cargo test -p kt-model`; commit.

## 2. Interface — the row speaks

- [ ] 2.1 RED t5106: the row menu "Driven by…" on a plain numeric row creates curve + link in ONE undo step; the field shows the resolved value; Ctrl+Z removes both; "Unlink" from the row; "Curve…" opens the block. Then `param_edit`'s menu and the mark (D2), the picker fed by `link_sources` (the closure thrown away after the menu closes); `automation::link_events` retired behind the model walk.
- [ ] 2.2 the mark: the caption's arrow + the driver's short caption; the hint names the address in words (rule 10's door, `hint_when` for its own words); RED t5109 (layout: the row's width does not move — rule 3; the menu opens during playback — rule 2).
- [ ] 2.3 the carriers: `gen_ui`, `masks.rs`, `camera_editor.rs`, the transition window pass the same row door (the camera's and the transition's rows are DRIVEN never — the greyed entry with the reason, D2); the refusals keep today's words (the warp's `rate`, a track's rows, an override's curve).
- [ ] 2.4 i18n ×5 (the menu's words, the mark's caption, the hint sentences); reach, layout, font tests green; t788 green (the block's door kept); commit.

## 3. Interface — the list and the stops

- [ ] 3.1 RED t5107: the Bindings section of the effects window — IN and OUT, "show" and "remove", the collapsed empty state; built from the document when open (D3's cost class).
- [ ] 3.2 RED t5108: the stops door — a flag by threshold, snapshots for choice/text/media/colour; the refusal of a snapshot into a numeric target named (rule 16). The table lives in the curve block under the link field; the block's formula field and layer expression do not move.
- [ ] 3.3 RED t5110 (idle): with bindings on the heavy showcase the rest check holds — the enumeration on press only, the marks' frames inside the play's cadence (`wake::` rules). Then the measurement, `frame_cost` before/after in the journal.
- [ ] 3.4 the class walk of design D6 re-walked on the built tree, each row answered in the report; commit.

## 4. Close

- [ ] 4.1 the live scenario `bindings` (OUR fixtures): the row menu bind across two events, the mark, the Bindings section, Unlink; a screenshot per step, the PATH lines of the delta spec checked against the run.
- [ ] 4.2 `docs/features/automation/keyframes/parameter-linking.md` stays frozen (done, rule 7) — the note's "How it fits" line is NOT edited; the registry row of з6 (kkt-26.12.25) moves its state when the change merges; kt-model's `CLAUDE.md` gains the one rule a new owner needs ("a source appears in every picker by its passport and its address branch — never a per-place list").
- [ ] 4.3 the report names what the tracker now stands on: the enumeration contract (D1) is the door `point-tracker`'s `tracker<id>` owner and its apply gestures (which write links) will use; no tracker code here.
- [ ] 4.4 What's new line at the merge ("one parameter can follow another: pick Driven by… on any parameter row; the event's bindings are listed in one place") — the orchestrator's, not this branch's; final commit.
