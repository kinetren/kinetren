# Re-check: fx-outputs-dot-memo (fx-graph-outputs 4.3, spec-features' A1/A2)

Reviewer: spec-features, 2026-12-09. Branch `fx-outputs-dot-memo`: 661196dc by fx-graph, from orch 811d6bf3. Read only;
nothing was built or run.

## Verdict

**merge-ok 661196dc.** A1 and A2 are done. One advisory, not blocking.

## The memo's key

`kt_fx::plan::reads_beside(fx, fx_in, slot, out)` reads only its four arguments. The memo covers each of them:

- `fx`: the dot's lane, compared element by element with `FxInstance: PartialEq`, length included. Parameters are part
  of the comparison. A parameter drag therefore plans once per change, which is correct and still cheap.
- `fx_in`: `strip.wiring(lane)`, compared whole.
- `slot`: `at`, compared.
- `out`: `k`, which is in the memo's `egui::Id`, together with the editor's id and the slot index `i`.

Every input is either compared or part of the id, so an edit cannot leave a stale answer. The only risk would be an
input the function does not take: the plan reads nothing global except the plugin registry, which does not change while
the program runs.

The memo is bounded. Egui temp data holds one `Arc<BesideMemo>` per dot that was hovered, and it is replaced on a miss.

t4612 is a real test.
- The positive case: twelve hovered frames with a moving pointer ask the plan exactly once, and a guard confirms the
  scene shows the "twice" words.
- The negative case: a changed chain asks again, and the words follow.
- Its PATH line and the TEST line in `openspec/specs/plugins/spec.md` are present. The change is archived, so the main
  spec is the right place.

## Allocation and rest

- **At rest it costs nothing.** All of this runs only under `resp.hovered()`. A still pointer triggers no repaint, and
  nothing here asks for one.
- **While hovered, two small vectors are still built every frame** (A1'): `mine` (the lane's slot indices) and
  `strip.wiring(lane)` (which returns a `Vec<SlotInputs>`).
  - These were there before. The plan's clones of the chain, and the plan itself, now happen only on a miss.
  - kt-app AGENTS.md allows a hint to be built only while hovered (a `tf!` per hovered frame, line 643), and this falls
    in the same class, so it is not a blocker.
  - If wanted, both can go:
    - compute `at` and the `fx` comparison by iterating `(0..of.len()).filter(..)` without collecting;
    - keep the memo keyed by the strip's stored links and lane (borrowed slices compared with `PartialEq`);
    - build `wiring` only on a miss.

## A2

The text now reads "this effect costs twice" in all five catalogs. The zh-Hans text adds “此效果的”, and the Arabic text
adds “هذا التأثير”. Every one of these characters is already in the same string, so the font subsets need no regeneration.
