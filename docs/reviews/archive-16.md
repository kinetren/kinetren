# Review: archive-16 — 703f9febb3dac2e67f25e60cc45f4cdc0fb57a87 (mosh-sharp's branch, on orch `7276dfa1`) — 2026-12-17

Reviewer: spec. Scope: sixteen changes moved to `openspec/changes/archive/2026-12-17-…/` and their deltas deployed into the
main specs. Read without a checkout: two exports of `openspec/` (the branch's own and the trial merge's) and my scripts.

**Verdict: merge-ok 703f9febb3dac2e67f25e60cc45f4cdc0fb57a87 — the sixteen archives and their deployment are right; it is
ready for the orchestrator's merge.**

## What I read

- Sixteen commits, one per change, and nothing else in the range: bin-alt-playhead, chroma-key-upgrade,
  click-in-its-place, controls-vegas-tile, detached-windows, determinism-relaxed, durable-history-and-mix, one-scrollbar,
  project-extension-ktren, stage24-reds4, stage24-reds5, timeline-gestures-f1-f5, toolbar-more-menu,
  track-graph-picture, ui-classes-12-05, undo-per-gesture. 86 files moved, 17 main specs edited.
- **A trial merge with orch's tip `8e1ebec0`** (`git merge-tree --write-tree`) is clean: no conflict, though orch moved
  45 commits since the base — today's `distribution` and `video-plan` edits among them. In the merged tree
  `ffmpeg9-image-noble`'s two requirements are still word for word the main spec's, `win-gpu-export-reds`' six are too,
  and the gate's requirement of `video-plan` is untouched by archive-16 (its hunks in that file are at lines 117–149 and
  from 2249).
- **Every deployed delta equals the main spec's text**, on an export of the merged tree, by my script: 58 requirements
  over the sixteen — 56 equal word for word; the other 2 are `determinism-relaxed`'s removals, under
  `## REMOVED Requirements` in its `export` and `plugins` deltas and absent from main, as its proposal says.
- **No task unticked** in the sixteen `tasks.md`.
- `openspec validate --all --strict` in the merged export: 75 of 75, no WARN — orch's 91 less the sixteen that left the
  active list.

## One thing to know — not a finding

`llvm-gate-1187`'s archived delta differs from the main spec's text of its requirement — on orch already, before
archive-16: today's hand edits of that Why (A13, A17, A24) went into `openspec/specs/video-plan/spec.md` alone. An
archived change is a record of its time; the next compare-by-script will show it, and it is right.

## Not verified

What the merge itself would tell: the guards on the merged tree (the five text guards, `dist-check --check`,
`openspec validate --all`) and that the merged `openspec/changes/` holds no half-moved directory — the orchestrator's
run after the merge.
