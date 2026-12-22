# Review: the archive of `geometry-curves` and `ui-disk-calls` — b593cb80a197fea1de4c729d44109a1f2a307f82 (branch `archive-a`, from orch `8c0602ea`; the orchestrator's) — 2026-12-21

Reviewer: spec. The first two of the audit's list A (`docs/reviews/changes-audit.md`, §2). Scope: one commit, 16 files — two change folders moved
to `openspec/changes/archive/2026-12-21-<name>/` (renames; only the two `tasks.md` differ, by three ticks) and five main specs with 136 lines added
and none removed. A review by reading, on an export of the merged tree; no build, no archive run by the reviewer.

**Verdict: merge-ok b593cb80a197fea1de4c729d44109a1f2a307f82.** No finding. Two advisories of record: the three ticks carry their evidence in the
commit's message and not in `tasks.md`; and what still names the two changes as to do — all of it in `docs/build-queue.md`, named in the last
section, for the file's next rewrite.

## The checks, as for archive-16

- **The trial merge into orch `deab0bc8` is clean** (tree `8192845c`). The commit's parent `8c0602ea` is orch before the morning's two merges;
  between them and orch's tip lie `4e28ef4a`'s three files and one review file, none shared. Nothing of `41fe05b2` (`archive-disk-chroma`) is an
  ancestor of the commit: the archive was made afresh, as the audit's table asked.
- **Each delta against its main spec, word for word.** Every `ADDED` requirement of the two deltas is in its main spec as the same block, title and
  body, after trimming the ends; each title stands once in its spec. Neither delta carries a `MODIFIED`, `REMOVED` or `RENAMED` section.

| Change → capability | Requirement | Words | Main spec's line |
|---|---|---|---|
| geometry-curves → `automation` | Every curve of an event obeys the rules of its curves | 291 | 1031 |
| geometry-curves → `automation` | The Geometry node leads a link as an effect does | 242 | 1056 |
| geometry-curves → `automation` | A formula plays wherever its field stands | 267 | 1074 |
| geometry-curves → `video-plan` | What an export paused resumes at its end | 169 | 2339 |
| ui-disk-calls → `distribution` | A live scenario cannot end green beside a failure it printed | 106 | 832 |
| ui-disk-calls → `durability` | No gesture of the interface waits for the disk | 884 | 1033 |
| ui-disk-calls → `generators` | A title's frame is named by the font file it is drawn with | 186 | 667 |

- **The additions sit at the end of each spec**, after its last requirement, one blank line before the first: requirements 33 → 36 (`automation`),
  29 → 30 (`distribution`), 35 → 36 (`durability`), 19 → 20 (`generators`), 78 → 79 (`video-plan`). No line of a main spec is removed; no file
  ends without its newline.
- **The tests the added lines name exist:** 24 names, each a `fn` of the merged tree.
- **The move lost nothing:** the file lists of the two folders are the same before and after (5 and 6 files); the deltas, designs and proposals are
  byte-identical. No unticked box is left: `geometry-curves` 6 of 6, `ui-disk-calls` 5 of 5 — the ticks are 2.3 and 3.1 of the first, 4 of the
  second, their text as it was.
- **The dry run equals the tree:** the orchestrator's copy (`/tmp/kt-openspec-dry-pqFLiF/openspec`) and the commit's `openspec/` differ in no byte.
- **On the merged tree:** `openspec validate --all --strict` 74 of 74; six guards rc 0 (features-index, live-coverage, specs-user-path,
  ktprompts-index, capture-guard, dist-check). 52 changes are active now, 228 archived.
- The ticks are true by what the audit read: 2.3 is `13e39a46` (11-25, in master since stage 25), its t3273 and t3274 in the tree, row 838 naming
  both; task 4 is paid by stage 29's finish run (live 150 of 150) and the eleven scenarios on disk.

## What else names the two changes — named, not changed

- **`docs/build-queue.md`**, all of it to change at the file's next rewrite:
  - `:89-91` — "Fifty-six changes are active in `openspec/changes/` (221 are archived)" and "eight are nearly done": it is 52 and 228 now, six
    nearly done (the count was already two behind at the audit).
  - `:105` — the heading of table B counts eight; the two are out of it.
  - `:110`, `:116` — the rows of `geometry-curves` and `ui-disk-calls` in table B.
  - `:137`, `:148` — `edit-analysis`'s and `point-tracker`'s rows still read "after row 838's class, which is `geometry-curves` 2.3": satisfied
    since 11-25.
  - `:213` — the order's row 4 names `ui-disk-calls` 4 among the measurement batch.
  - `:214` — the order's row 5 is `geometry-curves` 2.3 "two tests" and "two designed changes wait on exactly this task".
  - `:506`, `:537`, `:539-540` — the findings of the old rewrite: "made and never merged"; "`geometry-curves` 2.3 is two tests and the key of two
    changes"; "stale in part (`ui-disk-calls` has its task 4 open)" — the old archive commit is now wholly stale.
- `docs/reviews/changes-audit.md` (mine): a "Taken" line under §2 by this review's commit.
- `docs/found-defects.md`: rows 80, 370, 907, 911, 912, 915, 837, 838, 1002 name the changes as the fix — history rows, right as they stand.
- `openspec/changes/archive/2026-12-17-chroma-key-upgrade/design.md:3` — "built 2026-11-25 on `ui-disk-calls`": history.
- Nothing in `docs/orchestrator.md`, the feature cards under `docs/features`, the registries under `docs/ktprompts`, the main specs' designs or the
  crates' `CLAUDE.md` names either change.

## Advisories

- **A1. The three ticked lines carry no evidence in `tasks.md`** (`openspec/changes/archive/2026-12-21-geometry-curves/tasks.md:7-8`,
  `…-ui-disk-calls/tasks.md:4`): the commit's message holds it — `13e39a46`, t3273 and t3274, row 838; stage 29's finish run, live 150 of 150. An
  archive is a closed record and the message is in its history, so this is a note for the next archive rather than a change: one parenthetical on
  each ticked line at the moment of the tick.
- **A2. The queue** (`docs/build-queue.md`, the lines above): the orchestrator's to rewrite; nothing in the archived change depends on it.

## Not verified

- Nothing needs a run: no line of code or of a script changed.
