# Proposal: finish-ci-green

> Two owner decisions of 2026-12-30 at the CI and tests review (the same review that raised the
> finish budget and sharded the CI's `test` job — `accel-ci2-1`), made ONE change because both live
> in the same requirement of `durability` ("Work ends with `finish.sh`, and the proof is a live
> scenario") and in the same script. Tests: t5400–t5402 (the block t5400–t5409 was free at the
> propose — checked with `grep -rhoE 'fn t[0-9]{4}_' src`; the rest of the block stays this
> change's). No crate in the diff.

## Why

**A. The budget the spec still misstates.** The code is already in master (`9c1a34bd6`:
`src/scripts/finish-budget.py` holds `BUDGET = 3600` — the owner's hour, his "let's do everything" at
the review, because R.68's five minutes was every run's overrun: the suite grew threefold since, one
stage cost 2803 s). The spec did not move with it: the requirement still says "a total longer than
**five minutes** (the budget set by the owner)", and its scenario is still named "The cost of each
stage and the five-minute budget" with "above 300 s". A spec that says 300 while the code says 3600
is the "red under someone else's name" class: the document lies about what the guard holds.

**B. The suite ran four times on one commit.** On one merged commit the Linux suite ran four times:
the executor's run, the merge rule's run, `finish.sh`'s stage, and the CI's `test` job on the owner's
push. Asked whether `finish.sh` may leave out its suite when CI has just run it green on the same
sha, the owner answered — **"yes, I agree with 1 and 4"**. The other three runs stay: an executor proves its
own tree, the merge rule proves the tree that will be merged, and CI is CI; what `finish.sh` may
drop is its own repeat, and only when a GREEN CI run exists on the SAME sha.

## What changes

1. **The budget words come level with the code** (decision A; documents only — no code moves):
   the requirement speaks of one hour (3600 s) and names the owner's word and his reason; the
   cost scenario says "above 3600 s". One limitation, decided in design D8: the installed openspec
   CLI (1.13.1) refuses to RENAME a scenario inside a MODIFIED requirement (it counts the old
   header as dropped), so the scenario's header stays "The cost of each stage and the five-minute
   budget" while everything under it states the hour — the header's move is asked in the report
   (CLI upgrade, or the orchestrator's one-line edit at the archive). The scenario's TEST (t800)
   keeps guarding the arithmetic, and its selftest gains the case of a skipped stage's line
   (below).
2. **`finish.sh --ci-green <run id>`** (decision B): the workshop test stage is not run when GitHub
   CI has run it green on this exact sha. The script asks the public runs API ITSELF
   (`https://api.github.com/repos/kinetren/kinetren/actions/runs/<id>` — fields `status`,
   `conclusion`, `head_sha`) and refuses BEFORE the first stage — before the build, before the
   machine lock, before the measurement file exists — unless the run is `completed` + `success` on
   `git rev-parse HEAD` of this tree; the API unreachable or the run not found is a refusal too
   (the flag is not for offline work). The skipped stage keeps its line in `target/finish-times.txt`
   at 0 s and names the skipped stage AND the run that stands for it — the cost table cannot lose a
   stage in silence; `target/finish-status` says `workspace not-run` with the run. Build, live
   scenarios, container stages, guards, cleanup — exactly as without the flag. Without the flag —
   the old behaviour, byte for byte.
3. **The documents** (root `CLAUDE.md`, `docs/orchestrator.md`, `docs/user-feedback.md`) carry the
   rule to its readers: when the flag is lawful (after the owner's push and a green CI run on that
   sha), where it runs (the worktree standing on that sha — never the main checkout, whose
   `.claude/worktrees` the walking guards read as sources), and what it does not cover.

## Capabilities

- `durability`: the cost requirement MODIFIED (the hour budget, the scenario's name); a new
  requirement ADDED — a green CI run on the same sha stands in for the workshop suite, with the
  refusal gate, the table that names the skipped stage, and the unchanged no-flag behaviour.

## Impact

- Code: `src/scripts/finish.sh` (the flag, the gate, the skipped stage, the `finish-status` line);
  `src/scripts/finish-budget.py` (the selftest's skipped-line case only — `BUDGET` and the report
  are already master's).
- Tests: t5400–t5402 (`src/apps/kt-cli/tests/dist_guard.rs`, the house form: the catchers read the
  script and RUN its refusals on the real file — the refusals must happen before the first stage,
  so they are safe to run as tests); t800's selftest grows one case.
- Documents: root `CLAUDE.md` (one bullet's two sentences), `docs/orchestrator.md` (one bullet),
  `docs/user-feedback.md` (the owner's question and his word, appended to the 2026-12-30 review).
- Not changed: the budget arithmetic (`BUDGET = 3600`, the selftest's budget=300 case), the live
  scenarios, the container stages, the guards, the machine lock, the status file's other lines.
