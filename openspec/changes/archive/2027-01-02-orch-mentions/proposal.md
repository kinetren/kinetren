# Proposal: orch-mentions

> Ordered by the owner in chat, 2027-01-02 ("yes, clean it out"), on his question about `orch-26-11-01`.

## Why

`orch-26-11-01` was the orchestrator's integration branch from 2026-11-01: a change went into it first and
`master` took it by a merge commit. Its last merge into `master` was on 2026-12-29 (`b256d1ed9`); since then a
branch goes into `master` directly, and the branch is deleted. Two things stayed behind: a folder
`.claude/worktrees/orch-26-11-01/` that holds only `src/.keep` (of 2026-12-29 18:13 — not an empty leftover: it
keeps a chat's shell alive where the worktree stood), and two passages of
`docs/orchestrator.md` that still give the old flow as an instruction ("The orchestrator merges"; the wine run
that "returns to `orch-26-11-01`"). The agent of `agents-md` repeated the name in a report as a branch that
"waits for its ff" — taken from the folder and old notes without `git branch`.

## What Changes

- `docs/orchestrator.md`: the merge bullet states the flow that runs — a branch into `master` by a merge
  commit, the merge rule in the tree that will be merged before it, the lessons about a red's evidence kept —
  and says the old branch is gone; the wine bullet says "back on its branch". The stage paragraphs (history)
  and the reviews that name the branch are records and stay.
- The folder stays, with its `.keep`: a session's cwd is not removed from under it (tasks, 2).

## Capabilities

- None of the product: one document.
