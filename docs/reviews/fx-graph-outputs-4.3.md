# Review: fx-graph-outputs 4.3 — a04d964b (fx-outputs-beside-dot, from orch f7eb5c88); archive e929ae70

Reviewer: spec-features. Scope: the UI (the output dot's hint in `node_editor.rs`), i18n, t4609 and its PATH, against
kt-app checklist 1–43, including rule 10's disabled hints. `plan::reads_beside` and t4307r are spec-engine's; I read
them only for what the hint claims. Nothing was built (stage 28's finish holds the machine).

**Verdict: merge-ok a04d964b**, and the archive e929ae70 on it. No blockers; two advisories.

## Checked and fine

- **Rule 34, warned before the action.** Hovering an extra output's dot says, before the wire is drawn, that reading
  it runs the effect a second time beside the chain and costs twice. Where the plan does not make the output beside
  the line, the hint names the output only, so it does not cry wolf (t4609: a Vignette between two Geometry nodes says
  so, a lone Greenscreen does not).
- **The answer is the plan's, not a guess by kind** (rule 43, the owner's no-kind-narrowing):
  - `reads_beside` plans the chain with a reader of that output appended and asks `ChainPlan::beside`, which is set
    only by `outputs_beside`.
  - So a geometry window, a run and a K× stretch all answer through one fact (t4307r covers the window and K×).
- **Rule 17, paired ways.** A wire is made only by dragging from the dot (`Op::Out` in the drag), so the hover hint
  covers the one way to read an output. There is no list or combo that wires an output past it.
- **Rule 10.** The hint goes through `hint_into` to the status line. The dot is never disabled, so the new
  disabled-hint path is not involved. Audio slots are skipped (`is_audio`), and their dots keep the plain hint.
- **Rules 2 and 12.** The hint works during playback: the plan is CPU-only, opens no source and touches no GPU. It runs
  only while the dot is hovered, so nothing is computed at rest.
- **Rule 11.** The zh subset is regenerated (977 codepoints, manifest updated). The Arabic text is in the whole-block
  font.
- **i18n ×5, PATH in t4609 and in the spec; the archive** carries the scenario into `openspec/specs/plugins/spec.md`
  (line 825).

## Advisories

- **A1, cost while hovered.** Every repaint while the pointer moves over the dot clones the chain's slots, lowers the
  graph and plans it (`reads_beside`). This is cheap on CPU, but it allocates on a draw path, and repaints follow
  mouse motion. Memo the answer per (chain revision, slot, output) in the editor, as `wand_paths_of` does per revision.
- **A2, "it costs twice".** It is the effect that runs twice, not the frame. "…so the picture stays as it is: this
  effect costs twice" says what doubles. This changes one string in each of the 5 catalogs. The ru and es texts
  already read as "twice as expensive" and "cuesta el doble" of the effect in context, so they can stay.
