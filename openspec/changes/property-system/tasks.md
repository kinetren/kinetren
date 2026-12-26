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
- [x] 0.3 the apply re-reads `openspec/specs/automation/design.md` and `ui-reach/design.md` before the first edit (the reasons behind t693, t788, the track refusal)

## 1. Model — the enumeration and the completed address space

- [x] 1.1 RED t5104: `link_sources` walks the passports — the owners' set of design D1, each `LinkSource` parses back through `LinkPath::parse` and matches `addr_type`; the own event first. Then the function; the sort total.
- [x] 1.2 RED t5105: `pub<id>` in `LinkPath::parse`/`to_text`; `read_link` resolves the instance's effective handle value (override first, the target's live value second); the boundary and law E hold; `check_links` explains the address in its error path. Then the branch; t702/t702b/t703/t704/t705 green (the link tests untouched), t649 green (the loud refusal).
- [x] 1.3 the enumeration is pure and allocation-bounded (a walk, not a build): no plan, no revision bump, no format line. `cargo test -p kt-model`; commit.

## 2. Interface — the row speaks

- [x] 2.1 RED t5106: the row menu "Driven by…" on a plain numeric row creates curve + link in ONE undo step; the field shows the resolved value; Ctrl+Z removes both; "Unlink" from the row; "Curve…" opens the block. Then `param_edit`'s menu and the mark (D2), the picker fed by `link_sources` (the closure thrown away after the menu closes); `automation::link_events` retired behind the model walk.
- [x] 2.2 the mark: the caption's arrow + the driver's short caption; the hint names the address in words (rule 10's door, `hint_when` for its own words); RED t5109 (layout: the row's width does not move — rule 3; the menu opens during playback — rule 2).
- [x] 2.3 the carriers: `gen_ui`, `masks.rs`, `camera_editor.rs`, the transition window pass the same row door (the camera's and the transition's rows are DRIVEN never — the greyed entry with the reason, D2); the refusals keep today's words (the warp's `rate`, a track's rows, an override's curve).
- [x] 2.4 i18n ×5 (the menu's words, the mark's caption, the hint sentences); reach, layout, font tests green; t788 green (the block's door kept); commit.

## 3. Interface — the list and the stops

- [x] 3.1 RED t5107: the Bindings section of the effects window — IN and OUT, "show" and "remove", the open empty state; built from the document when open (D3's cost class). RECONCILIATION (the re-review's must-fixes 1, 2, 4, 5, 6, 2026-12-26): the first shape walked the whole project per frame while the window stood open and stood at the body's end below the fold — cured: the section stands with the anchor's form after its masks and shows at the stand size (the window's default height keeps found-defects 810's 520; the automation graph's band 150 → 130 keeps the curve block's field inside the fold — a 560 default was tried and withdrawn: it grew the pair editor's fit-to-room canvas over the wire-drop picker's anchor), the lists are cached by the model's (instance, revision) and built only while the header stands open (t1914: ten frames 344.4 ms against 5.7 ms before the cure), "show" is drawn only on the chain's and the Geometry node's IN entries (the mask rows' Show was dead — no handler arm), and t5107 now asserts the Show consequence (the carrier selected, its curve in the block), the masks' remove-without-show and the empty state's visible line.
- [x] 3.2 WITHDRAWN at the apply (t5108's number stays free): staging a link with marks on a real non-numeric target is refused by validation (GenAutoOrphan — a non-numeric target's curve has no home in the model); the stops table was built and taken out, the ui-reach delta carries the honest requirement (the marks stay data, still validated) and the design names the follow-up's ground (the target's automatable home first, the door after).
- [x] 3.3 RED t5110 (idle): with bindings on the heavy showcase the rest check holds — the enumeration on press only, the marks' frames inside the play's cadence (`wake::` rules). Then the measurement, `frame_cost` before/after in the journal. RECONCILIATION (the re-review's must-fix 1, 2026-12-26 — the measurement taken honestly this time): t1914's own line, the effects and settings windows open, ten frames, UI thread's own clock — BEFORE the cure 344.4 ms with 200 000 events outside the view against 5.7 ms (the red run on the cured-nothing tree; the section walked the whole project per frame); AFTER the cure 5.6 ms against 5.6 ms, a second run 5.2 against 5.3 — the window's frame costs what is visible, not the project (the bound ×3 holds at ×1.0, deterministic). The lists are cached by the model's (instance, revision) and built only while the section's header stands open.
- [x] 3.4 the class walk of design D6 re-walked on the built tree, each row answered in the report (the design's D2/D3/D4/D6 carry the built truth); commit d5c26b3ff.

## 4. Close

- [x] 4.1 the live scenario `bindings` (OUR fixtures): the LINK door on a row, the picker, Unlink, the Bindings section — green (1 of 1, the program clean at the exit); a screenshot per step. The door's lessons stand in the design: a button on the row widened the column (t3598), the field's right edge is a click target (t786), the door's menu scrolls in its own area (rule 32), and the click right after a popup of its own closed is swallowed by egui — a person clicks twice.
- [x] 4.2 `docs/features/automation/keyframes/parameter-linking.md` stays frozen (done, rule 7) — the note's "How it fits" line is NOT edited; the registry row of з6 (kkt-26.12.25) moves its state when the change merges; kt-model's `CLAUDE.md` gains the one rule a new owner needs ("a source appears in every picker by its passport and its address branch — never a per-place list").
- [x] 4.3 the report names what the tracker now stands on: the enumeration contract (D1) is the door `point-tracker`'s `tracker<id>` owner and its apply gestures (which write links) will use; no tracker code here.
- [ ] 4.4 What's new line at the merge (the merge's, not this branch's) ("one parameter can follow another: pick Driven by… on any parameter row; the event's bindings are listed in one place") — the orchestrator's, not this branch's; final commit.
