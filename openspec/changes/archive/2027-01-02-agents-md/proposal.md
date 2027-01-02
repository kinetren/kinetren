# Proposal: agents-md

> Ordered by the owner in chat, 2027-01-02. The instructions for agents are one set of files under the
> tool-neutral name `AGENTS.md`; the Claude Code leftovers and the duplicates found with them go.

## Why

The owner walked the instruction files with an agent and called them "leftovers of ancient civilizations": eighteen files named `CLAUDE.md` behind a 23-line `AGENTS.md` that only points at them, because ZCode loads `AGENTS.md` and not `CLAUDE.md` (the move of 2026-12-15, found-defects 852). He asked whether they can be made readable by any agent and whether there are redundant ones. The survey found a name that only two tests open by name while about 390 places mention it, the OpenSpec steps written twice with their home in `.claude/`, no instruction file for kt-cli (where every repository guard lives), and the Claude Code orchestra's tools still in `docs/orchestrator.md`. The findings in full: design.md.

## What Changes

- Eighteen `CLAUDE.md` become `AGENTS.md` (`git mv`): the root one takes the read-first list of the
  old `AGENTS.md` as its head, so one file holds what every agent reads first and the rulebook.
  No `CLAUDE.md` stub stays.
- Every mention of the name is rewritten where it is a path or a pointer: code comments, `docs/`
  (the registries' pointer cells included), `openspec/specs`, the active changes and the archive
  (the owner decided on 2027-01-02 that the archive is maintained, `repo-english-only`).
  Records of what was said or done keep the old name: `docs/found-defects.md`, the owner's claims
  files `docs/ktprompts/*.txt` and the row that reports the move of 2026-12-15.
- `.agents/` becomes the real home of the OpenSpec steps and skills; `.claude/commands/opsx` and
  `.claude/skills` become the links a tool that reads only `.claude/` follows. The six commands
  become thin: their frontmatter and a pointer at their skill; what only a command had (the archive
  command's three output templates) folds into its skill.
- The guards follow: `t4800` checks the two links under `.claude/`, `t4801` reads the numbered
  items of the root file's head and its own headings, `t422` reads `AGENTS.md`.
- `src/apps/kt-cli/AGENTS.md` is written: what the catchers are, how a new one is added, how they
  are run.
- `docs/orchestrator.md` loses the Claude Code tools; the lessons stay.
- `src/apps/kt-app/AGENTS.md` gets a map of its sections (what is read before any change, what is
  read by topic) and the repaired line.

## Capabilities

- None of the product: documents, two links, and the guards `t4800`/`t4801` of the repository's
  catchers.
