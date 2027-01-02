# Design: finish-ci-green

> Two owner decisions of 2026-12-30 in one change. What the owner decided is quoted; everything
> else is designed here and is the reviewer's and the orchestrator's to change. Tests:
> t5400–t5402. Read at master `ab6dd92cc`.

## D0. The decisions, verbatim context

- **A (the budget):** the review of 2026-12-30 found `finish-budget.py`'s 300 s budget marked every
  run as an overrun — stage 30 cost 2803 s, the suite 3002 tests against R.68's 1078. His word on
  the review's batch: **"let's do everything"**; the budget is the hour. The code is master's
  (`9c1a34bd6`); this change only brings the spec and the scenario's name level with it.
- **B (the flag):** the suite ran four times on one commit (the executor, the merge rule,
  `finish.sh`, CI). Asked "may `finish.sh` not repeat the Linux suite when CI is green on the same
  sha", he answered: **"yes, I agree with 1 and 4"** (points 1 and 4 of that proposal — the skip and its
  guard; the rest was not asked for).

## D1. The gate asks the API itself — variant (a), not the caller's word

The brief offered two forms: (a) `finish.sh` asks
`https://api.github.com/repos/kinetren/kinetren/actions/runs/<id>` itself; (b) the caller passes
the sha and the run id and the script compares. **(a) is taken.**

- The thing the gate protects is the report's truth (`finish-status`, the cost table, the version
  line the master merge reads). A caller-supplied sha is exactly the report trusting the requester
  to have checked — the same class as "verdict from tail" (R.58) that the script exists to kill.
- One `curl` costs nothing; the runs API allows 60 anonymous requests per hour per IP, and the
  flag's use is one call per finish run, right after a push — when the network is there by
  definition.
- Under (b) the honest order of operations would be: caller fetches the JSON, passes three fields,
  the script re-checks anyway — the caller's fetch saved nothing and added a way to lie.

The checks, in order, each with its own refusal text (exit 2, on stderr, prefix
`finish.sh: --ci-green refused:`): the run id is a number; the tree has a HEAD; the API answers
(`curl -f --max-time 30`; failure = "cannot fetch run <id> … the flag is not for offline work");
`status == "completed"`; `conclusion == "success"`; `head_sha == $(git rev-parse HEAD)`. Only then
the run is printed as the reason the suite is skipped. JSON is read with `python3` (already a
dependency of the script's own guards; no `jq` dependency added).

**The stand-in API for the catchers.** `KT_FINISH_RUNS_API` overrides the URL's prefix; the run id
is appended as before. It exists for t5400 only: the refusals must be runnable without network and
without spending the shared IP's rate limit (a test that hits api.github.com is flaky in CI). The
override serves a canned JSON through `file://`; it is the same door as t801's substitute scenario
directory. A production run does not set it.

## D2. The skipped stage goes through the SAME wrapper

The guard `finish-budget.py --check-script` holds one law: a stage header is printed only from the
timed wrapper, so no stage's seconds can quietly leave the budget. A second wrapper (`stage_skipped`)
would need the guard's function list widened and would be a second way to print a header. So the
skip reuses the existing wrapper with the reason in the name:

```bash
stage "workshop tests (skipped: CI run $CI_GREEN_RUN green on ${CI_GREEN_SHA:0:8})" true
```

The command is `true`: the stage ran, its work was done by CI, its cost here is 0 s. The printed
header, the measurement line (`name<TAB>0<TAB>0`) and the cost table all carry the run id and the
sha — the table names the skipped stage BY NAME, nothing vanishes. `--check-script` is untouched
and stays green; the selftest gains the skipped line's case (t800).

## D3. The gate stands before the lock and before any cost

Order in the script: argument parsing → the gate → the machine lock → the session hygiene → the
first stage. A refusal therefore waits for nobody, takes no lock, truncates no measurement file
(`target/finish-times.txt` is created later), and runs no build. This is also what makes the
refusals safe to run as tests on the real script: they must happen before the first stage, and if a
refusal ever reaches the build, that is a defect the catcher sees (no `== ` header in the output).

The flag is parsed with a `while … shift` loop (it takes a value; the old `for` loop could not).
Unknown keys are refused exactly as before.

## D4. `finish-status` says not-run, not ok

The status file's convention (found-defects 850) is one line per job: `ok`, `red`, or `not-run`
with its reason — "a job that did not run is `not-run` … never silently absent". The suite did not
run here; the honest line is `workspace<TAB>not-run<TAB>CI run <id> green on <sha> (--ci-green)`.
The orchestrator reading the file before a merge sees WHY there is no local suite and which run
stands for it. The other lines are untouched: live scenarios are not in CI's Linux suite, the
container jobs reproduce the CI's OTHER jobs on this machine (found-defects 850's whole point was
that stages' green and CI's red differ — the owner's decision named the suite, not the container
jobs), the guards cost seconds.

## D5. The class walk — where else a "green elsewhere" could stand in for work here

The owner's decision is one instance of the class "a green somewhere is counted as a green here".
Walked:

- **The executor's run and the merge rule's run** — stay, by the same decision: they prove
  different trees (the branch's tip; the merged tree). Only `finish.sh`'s own repeat of the SAME
  suite on the SAME sha that CI already ran is redundant.
- **The live scenarios** — not part of CI's Linux suite (they need a screen; the CI has none), so
  nothing in CI can stand in for them. They run as always.
- **The container stages (ffmpeg9, windows)** — these REPRODUCE the CI's jobs here; the flag does
  not touch them (D4). If a future decision wants them skipped on a green CI run, that is a new
  decision — the gates would need the same sha check per job.
- **The guards** (`finish-budget.py --check-script`, `specs-user-path.py`, …) — seconds; nothing
  to save; they run as always.
- **The cleanup** — runs as always (the run's litter is this tree's either way).
- **`--check-script`'s wrapper list** — reused, not widened (D2): no second way to print a header.
- **A second `--ci-green` on the command line** — the last one wins silently like `--release`
  does today; not worth a new refusal class. The gate still runs once on the value it keeps.
- **The budget** — the skipped stage's 0 s makes the total HONESTLY smaller: the hour budget
  measures what THIS run cost, and this run did not run the suite.

## D6. Documents

- Root `AGENTS.md` — the "Work ends with `./scripts/finish.sh`…" bullet gains the flag's rule:
  when (after the owner's push and a green CI run on that sha), where (the worktree standing on
  that sha — never the main checkout, whose `.claude/worktrees` the walking guards read as
  sources; the same rule merge-rule.sh already states).
- `docs/orchestrator.md` — the same rule in "Stages and finish.sh", one bullet, because the flag's
  user is the orchestrator's finish run.
- `docs/user-feedback.md` — the owner's question and his word appended to the 2026-12-30 review
  section (rule 3 of AGENTS.md: the words before the behaviour).

## D7. Risks

- **The API's shape changes** — the gate then refuses ("the API's answer is not a run"); a refusal
  is the safe direction: the suite runs, the flag fails loudly. The fields read
  (`status`, `conclusion`, `head_sha`) are the run object's stable core.
- **The owner pushes while a finish run with the flag is going** — the gate checked the sha at the
  start; a push does not move this tree's HEAD. The run stands on the sha it proved.
- **CI green but the tree dirty** — the gate compares HEAD; a dirty tree prints its usual
  "(there are uncommitted changes)" in the version line. The suite ran on HEAD; the uncommitted
  delta is the executor's own risk, unchanged since before this flag.
- **A run id of another repository** — the URL names ours; a foreign id is "cannot fetch" → refusal.

## D8. The scenario's title cannot move with this tool — the one word left behind

Decision A asked for the scenario renamed away from "five-minute". The openspec CLI installed on
this machine (1.13.1; upstream is at 2.5.0) refuses a scenario rename inside a MODIFIED requirement
at BOTH doors, with the same arithmetic: a MODIFIED block replaces the requirement whole, so a
scenario whose header is absent is counted as DROPPED —

- `validate --strict`: `MODIFIED "Work ends with …" omits scenario(s) the current spec still has:
  "The cost of each stage and the five-minute budget"` (the authoring-time face of #1477);
- the apply/merge builder: `current spec contains scenario(s) not present in the modified block`
  (`specs-apply.js`, the same check archive runs).

The delta sections know renames only at the REQUIREMENT level (`## RENAMED Requirements`, FROM/TO of
`### Requirement:` headers); there is no scenario-level door, and REMOVED+ADDED of the requirement
under a new name is refused as a same-name conflict (or, under a different name, a requirement
rename nobody asked for). The 7 renames in the archive predate the check.

So the delta keeps the scenario's header EXACTLY as the current spec has it and moves the truth
into what the tool lets change: the requirement's cost paragraph (the hour, 3600 s, the owner's
word and his reason — "five minutes" is no longer stated as the budget anywhere in the body), the
scenario's WHEN/THEN ("above 3600 s … the owner's hour of 2026-12-30, which replaced R.68's five
minutes"), and the TEST line. The one place "five-minute" survives is the scenario's HEADER — a
known, named leftover, to be moved by whichever of these the orchestrator or the owner picks:

1. upgrade the openspec CLI (if a newer version gives scenarios a rename door), then a one-line
   delta in a follow-up change;
2. at the archive of THIS change, one hand edit of the header line in
   `openspec/specs/durability/spec.md` ("… and the hour budget") beside the applied delta — the
   orchestrator's merge commit carries it;
3. leave it: the body everywhere states the hour; the header is history.

Not decided here — questions to the owner travel in the executor's report.
