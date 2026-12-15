# Registry of the owner's message `kkt-26.12.15`

Source — [`kkt-26.12.15.txt`](kkt-26.12.15.txt) (verbatim, his message of 15.12.2026, after the work moved from
Claude Code to ZCode). Columns and states — as in [`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| L1 | 3 | understand where the work stopped, and go on | partial → read on 2026-12-15 from git and from the five Claude Code sessions' transcripts: master at Stage 27 (`d83b48d6`), orch at `42669039` with stage 28 unclosed (its Windows job red, found-defects 851); three worktrees carry uncommitted work (features-slow: found-defects 1039–1041; fx-graph: the dot memo's A1'; mosh-sharp: the LLVM gate of found-defects 1187); each session's last continuation summary is kept as `handover-<name>.md` in the shared notes | orchestrator; `docs/orchestrator.md` › In ZCode | 28 |
| L2 | 3 | go on in three or four chats | partial → four ZCode chats from 2026-12-15: the executors features-slow, fx-graph and mosh-sharp in their old worktrees and branches, and one reviewer that does what spec-engine and spec-features did; stage 28 closes there | the four sessions; `docs/orchestrator.md` › In ZCode | 28 |
| L3 | 3 | maybe something is to be worked out for the AI agents | partial → ZCode loads `AGENTS.md`, not `CLAUDE.md`, and does not see `.claude/commands` and `.claude/skills`: the root `AGENTS.md` points at the rules, `.agents/` links the OpenSpec commands and skills (both reach a session once `master` carries them; a brief says so until then); `docs/orchestrator.md` › In ZCode holds the new tool's mechanics; `scripts/windows-test.sh --check` lets a session prove a Windows compile in its own worktree and `--sh` asks for a look under wine | root `AGENTS.md`; `docs/orchestrator.md`; `src/scripts/windows-test.sh` | 28 |
| L4 | 4 | the bumps met before, the specs and the approaches are kept to | partial → a rule: a session that starts in another tool is not a new project. It reads its handover, the root and crate `CLAUDE.md`, `docs/user-feedback.md`, `docs/orchestrator.md`, `docs/found-defects.md` and the OpenSpec specs before any edit; a brief that omits them is a defect of the brief. In every brief since 2026-12-15; guarded by no test | every brief; `docs/user-feedback.md` (2026-12-15) | 28 |
