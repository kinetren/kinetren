# Tasks: orch-mentions

- [x] 1. `docs/orchestrator.md`: the merge bullet and the wine bullet without the dead branch as an instruction.
- [x] 2. The folder `.claude/worktrees/orch-26-11-01/` is NOT removed, and must not be: it holds `src/.keep`
  (of 2026-12-29 18:13, the hour the worktree went) — the cure for a chat whose shell still stands in that folder
  (a removed cwd kills the chat's shell: `spawn /bin/bash ENOENT`). `rmdir` refused it, as it should. It goes when
  the chat that stands in it has moved to the repository's root; said to the owner.
- [x] 3. Proven: `lang-en` and the other python guards rc 0; the catchers of `tests/dist_guard.rs` (the ones that
  read the repository's documents, t4801 among them) green on the tip.
