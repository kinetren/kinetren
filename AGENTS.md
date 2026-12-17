# Kinetren — instructions for every agent

This file is what a tool that reads `AGENTS.md` loads (ZCode does; Claude Code reads `CLAUDE.md` by itself). The
rules live in one place and are not repeated here.

1. **Read `CLAUDE.md` in this repository's root first, whole.** It holds the rules for every agent: the invariants,
   the build and the tests, `heavy.sh`, the disk, commits, the class rule, What's new. They are mandatory.
2. **Before editing a crate, read its `CLAUDE.md`** (`src/libs/*/CLAUDE.md`, `src/apps/*/CLAUDE.md`) and the specs it
   names (`openspec/specs/<cap>/spec.md`, `design.md` next to it). For interface work: the UI checklist in
   `src/apps/kt-app/CLAUDE.md`, the section "UI/UX is made FOR THE USER" — its "Checklist before closing ANY UI
   item" (items 1–27) and "Classes the owner repeated, numbered" (items 28–43).
3. **Before any interface or behaviour change — `docs/user-feedback.md`:** what the owner asked for, in his words, and
   what he decided. A limit, mode or look set at his request is not changed without a new request.
4. **The orchestrating session follows `docs/orchestrator.md`.** An executor's brief carries the rules it needs;
   `docs/found-defects.md` is the one list of what was seen and not fixed.
5. **OpenSpec.** Work is a change: propose → apply → archive. The steps are in `.claude/commands/opsx/` (`propose.md`,
   `apply.md`, `archive.md`, …) and `.claude/skills/openspec-*/SKILL.md`. A tool that does not load them as commands or
   skills reads the file and follows it. `openspec` needs Node ≥ 20 (`~/.nvm/versions/node/v24.21.0/bin`).
6. **Where you stand.** The main checkout is `master`: never edit or commit there. A session works in its own worktree
   under `.claude/worktrees/<name>`, on its own branch, by absolute paths. `master` takes a branch only by a merge
   made by the orchestrator or the owner.
7. **Every heavy command goes through `src/scripts/heavy.sh`,** and the GUI binary is never started outside
   `scripts/live-check.sh` (the reasons are in the root `CLAUDE.md`, "Rules for agents").
