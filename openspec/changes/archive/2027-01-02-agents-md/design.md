# Design: agents-md

## D1. One name, no stub

Every instruction file is `AGENTS.md`: the root rulebook and one per crate that has rules of its
own (`src/libs/*/AGENTS.md`, `src/apps/kt-app/AGENTS.md`, `src/apps/kt-cli/AGENTS.md`). The crates
without a file (`kt-version`, `kt-bench`, the plugins under `src/plugins/`) have nothing
non-obvious to say beyond the workspace map of the root file; a plugin reads
`src/libs/kt-plugin-api/AGENTS.md`.

No `CLAUDE.md` stub stays at the root. The owner moved the work from Claude Code to ZCode on
2026-12-15; a stub would be one more leftover. If Claude Code is opened on this tree again, its
first message says "read `AGENTS.md` whole" (its skills and commands still reach it through the two
links of D3).

*Rejected:* keeping the name and only improving the pointer file — the owner's word was "we do the
rename"; a second name for one thing is what the survey was about.

## D2. The root file: the read-first list, then the rulebook

The old `AGENTS.md` (seven numbered items, the door for a tool that reads that name) becomes the
head of the root `AGENTS.md`, under its own heading; the sections of the old root `CLAUDE.md`
follow unchanged. One file, read whole, as the first item always asked.

`t4801` read the old file as numbered items only. The rulebook has numbered lists of its own
("Invariants" 1–12) whose backticked spans are code, not paths (`kt_time::Tick`,
`BurstCache::coverage()`), so the guard now reads the items of the head alone: the lines before
the first `## `. A double-quoted string in an item must be a heading of the root file itself or of
an instruction file the item names (before: of a `CLAUDE.md` the item named). The list of paths
the guard must have read follows the rename; `.claude/commands/opsx/` becomes
`.agents/commands/opsx/`.

## D3. `.agents/` is the home; `.claude/` holds the links

`openspec init --tools agents` writes the steps into `.agents/` and links `.claude/skills` to them;
this tree had it reversed by hand on 2026-12-15 (found-defects 852). The content moves to
`.agents/commands/opsx/` and `.agents/skills/`, and two links stand in `.claude/`:
`commands/opsx -> ../../.agents/commands/opsx` and `skills -> ../.agents/skills`. `.claude/` keeps
what is a session's: `worktrees/` (running chats stand in theirs — not touched) and the ignored
`settings.local.json`.

`t4800` walked `.agents/` and asked every link to resolve inside the repository to a folder of the
link's own name. It now checks the two links of `.claude/` by path and does not walk: `.claude/`
holds worktrees, each a whole tree of its own.

*A checkout on Windows* may write a link as a file holding its target; the guards stay skipped
there, as before.

## D4. Thin commands

A command keeps its frontmatter and says where its steps are:
`Read .agents/skills/openspec-<name>/SKILL.md whole and follow it.` The skills carry the steps in
full (the generator wrote each pair from one source; the differences were the voice). What only
the `archive` command had — the output templates for "no delta specs", "archived with warnings"
and "archive exists" — moves into `openspec-archive-change/SKILL.md`, so nothing is lost.

The files are maintained by hand from now on; `openspec init` is not run again on this tree (it
would write the twins back and reverse the links). `openspec update` touches the CLI only.

## D5. `src/apps/kt-app/AGENTS.md`: nothing moved

The survey called half of the file "a chronicle of rounds". Measured, it is not: of its 644
sentences, 17 have a twin (token Jaccard ≥ 0.5) in `openspec/specs`, the archive's designs or
`docs/reviews`. Each section is the one place the rules of its topic are written down — rules the
owner demanded be written down ("Rules won by the R.28 round", the classes 28–43). Moving them
into designs would scatter them and break the pointers that name the file (the reviewer's checklist
walk, `reach_tests.rs`, the cross-cutting table of `docs/user-feedback.md`).

What a reader lacks is a way in: 57 sections, 165 KB, no table of contents. The file gets a short
map after its first line — the sections read before ANY change in the crate, and the ones read by
topic — and the line that the translation of 2026-10-22 broke is repaired: "`=1` — require the GPU"
is `KT_REQUIRE_GPU=1` (15 uses in `src/apps/kt-app/src/`).

*Not done here, said to the owner:* rows 1058, 1060, 1100–1103 of `docs/found-defects.md` — crate
notes that name what no longer exists — are the change `crate-notes` of the build queue, not this
one.

## D6. `src/apps/kt-cli/AGENTS.md`

Written from the tree, each statement checked in it: the crate is one binary with a module per
measuring command; `tests/dist_guard.rs` and the other test files are the repository's catchers —
tests that read the tree as text; a catcher is first run on a broken copy held in memory (red,
naming the culprit), then on the tree; a new file a check reads goes into `FILES`; test numbers
come from a block; the guards run in a worktree, never in the main checkout.

## D7. `docs/orchestrator.md`

The Claude Code orchestra's tools go: the subscription by `SendMessage` with `notify_when_idle`,
`ListAgents`, `mcp__ccd_session_mgmt__list_sessions`, the watcher `executor-watch.py` (deleted
2026-12-30). Their lessons stay, as the file's own section "In ZCode" keeps them. The stage
paragraphs ("Stage 28/29/30, where it stands") and "Current plan (2026-11-06)" are history in a
file of instructions; they are the orchestrator's to move, and are named to the owner.

## D8. Which mentions are rewritten

A mention that is a path or a pointer is rewritten, wherever it stands — code comments, `docs/`,
`openspec/specs`, the active changes and the archive. Three kinds are records and keep the old name:
`docs/found-defects.md` (rows cite lines of files that were), the owner's claims files
`docs/ktprompts/*.txt` (his words; the registries' summary columns restate them) and the sentences
that report the move of 2026-12-15 or today's language change (`kkt-26.12.15` L3,
`docs/user-feedback.md` of 2026-12-25, the change `repo-english-only`). In the registries
`docs/ktprompts/*-index.md` only the pointer cells change ("the rule is in the root `CLAUDE.md`").

## D9. Branches in flight

Five agent trees stand on masters before this change (`agent-hdr-1`, `agent-tracker-1`,
`agent-finish-green-1`, `agent-wandfollow-1`, `accel-sccache-1`). Their commits that edit
`src/apps/kt-app/CLAUDE.md` or the root `CLAUDE.md` meet a rename at their merge: git follows a
rename while the file keeps more than half of its lines, and the crate files keep all of theirs
(D5 moves nothing; the root gains the head). A merge that reports modify/delete on one of them
applies the branch's diff to the file's new name by hand. The merge message of this change says so.
