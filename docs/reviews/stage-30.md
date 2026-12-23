# Review: the documents of stage 30's close — orch `367ab85f`, `5628c2b2`, `876e3f41` (row 1349), `c678da1c` (the paragraph "Stage 30, where it stands"), `d32fb9fa`; master `5a79c188` — 2026-12-22, 22:30

Reviewer: spec. Scope: the order of 22:21, item 2 — the close read after the push: is the evidence enough. Five commits of documents over orch
`32588b41` (twenty lines of `docs/orchestrator.md`, thirty of `docs/build-queue.md`, one row, the registry of 12-22 and `docs/user-feedback.md`), the
merge message `/tmp/kt-handover/stage30-msg.txt`, the finish run's log and status, the release. A review by reading: what ran here were read-only —
`second-tries.py` on a reconstructed journal line against two files of rows, `sha256sum` on the two packages, counts over the log. Nothing was built.

**Verdict: merge-ok d32fb9fa — the documents of the close; master `5a79c188` is the merge of `ddbc7f7f` and orch `c678da1c`, its tree equal to
orch's.** The evidence is enough for a bugfix stage, and every number of the paragraph was found in the log or the file it names (section 1). The answer
to the order's question: yes — `finish-status` says `live red` by the journal's line alone; with row 1349 the journal's check is green; the scenario alone
on the final tree is 1 of 1 on its first try — each run here (section 2). What is owed is words: the close departed from the letter of the rule of the merge
(`docs/orchestrator.md:42-49`: no `red` in `finish-status`), and the paragraph gives the facts without the word "deviation" (A1); the file and the paragraph
will disagree until the file is rewritten (A2); the scenario's cure is not ordered (A3). Four numbers and words (A4–A7). Seen on the way: the CI run of
master is already red in `windows-picture` (section 4) — no verdict on it here.

## (1) What the close rests on — read here

- **master.** `5a79c188` = the merge of `ddbc7f7f` (stage 29) and `c678da1c` (21:38); tree `ebec2188` on both. The merge message of master is the file of
  the handover and one blank line more.
- **The finish run** (`/tmp/kt-handover/finish-s30-run1.log`, 19:36–21:30; `src/target/finish-times.txt`: 227 + 1825 + 1545 + 1283 + 1959 + 3 = 6842 s):
  - `:318` — `Summary [ 627.073s] 2863 tests run: 2863 passed (1 slow), 21 skipped`;
  - `:10253` — `Summary [ 298.774s] 1031 tests run: 1031 passed, 5 skipped`;
  - `:13347` — `Summary [ 331.867s] 2847 tests run: 2847 passed (6 leaky), 20 skipped`;
  - **live:** the script's own count `:321` — 149 in the set — and `idle_real` alone after it (`live-check.sh:104-107`): 150 scenarios, each started in the
    log and each the name of a file on disk (150 by the script's rule). One FAILURE in the stage: `render_cache`'s first try — `:187` "the hover names the
    encoder: 'Linear preview smoothing (off — hard pixels)'"; the lone retry passed (`:4371`); `:4373` "live scenarios: ok"; `:4374` the journal's line.
- **`src/target/finish-status`** (21:30): workspace ok, **live red**, rebuild not-run (optional, not asked), ffmpeg9 ok, windows ok. Why the live line is
  red: `src/scripts/finish.sh:163-165` — the step is red while `second-tries.py` fails, and it fails while a second try has no row of found-defects that
  names the scenario in backticks and this run's commit or time (`second-tries.py:8-11`, `:24-27`).
- **The scenario alone on the final tree** (`/tmp/kt-handover/live-s30-render_cache.log`, 21:37): "live scenarios: 1 of 1 green", "live-check rc 0" — on
  its first try; the journal of that run is empty.
- **Row 1349** — five cells, OPEN; names `render_cache` and `5628c2b2`; its reading of the first try is the log's `:187`; the first try's folder named.
- **The release** — in the main checkout's `src/target/dist-out/`, read only: the Linux tarball (21:42) and the Windows zip (21:47) of
  `kinetren-26.12.22-5a79c188`, each `sha256` as its `.sha256` says; `LATEST` = `kt26.12.22-5a79c188`.
- **The rows the paragraph names**, at master: 857, 858, 859, 1212, 1260, 1263 fixed; 860 "built, not understood"; 1262 and 1264 open — as it says.

## (2) Is the evidence enough — and the rule's letter

- **Enough, by the facts.** The stage's own jobs are green where green is the word (workspace, the two container jobs); the one red line is produced by
  one rule and one line, and that rule is satisfied by the row: run here, read-only, on the run's journal line reconstructed from the log (`render_cache`,
  `2026-12-22T17:35:58Z`, `5628c2b2` — it stands in `src/target/second-tries.log`, the history across runs) — against the rows of `5628c2b2` the check is
  red with the log's own message; against the rows with 1349: "second tries: 1, each acknowledged by a row naming its run".
- **A1 — the departure from the rule, named as one.** `docs/orchestrator.md:42-49`: before the merge into master `finish-status` has "no `red`". The file
  said `live red` at the merge, and says it still. The paragraph gives the facts and not the word; one sentence makes the record honest: that the merge
  went with a red line in the file by the journal's line alone, and whether that line stood in the report to the owner before his push of 22:11.
- **A2 — the file and the paragraph disagree** for as long as `src/target/finish-status` stands as it was written at 21:30. `finish.sh` could run
  `second-tries.py` once more and rewrite its live line when a row lands (a script of stage 31), so that a close is never read against a stale `red`.
- **A3 — the scenario's cure is "not ordered"** (row 1349): under the next full run's load the step will meet the neighbour's hint again, and the stage
  after will carry the same second try. Order the step's cure — the wait for the expected words within its timeout — before the next finish run.

## (3) Numbers and words

- **A4.** "Live 152 scenarios green" — in the paragraph, the queue and the merge message: 150 (149 in the set and `idle_real` alone). 152 is the count of
  the files of `src/scripts/live/`, three of which are no scenario (`kt_live.py` the frame, `worker.py`, `balance.py`). The message is master's and
  stands: one line in the queue for the record.
- **A5.** The merge message lists found-defects 857–860 among "fixed" and 860 among the open in one sentence. 860 is "built, not understood"; the
  paragraph says it right. The queue for the record.
- **A6.** The merge message: "t4181's class line green under Windows by hand and on the orchestrator's wine stand" — by hand a line is computed, a run
  is green: "computed by hand on both sides and green on the wine stand; the real runner's word is the CI's". The rule of the cfg lines, for the next
  message.
- **A7.** The queue: "`pass-head-1260` is in orch (`52a361a2`, 17:58)" — 17:55, author's and committer's time.

## (4) Seen on the way — the CI of master, no verdict

By the orchestrator's copies under `/tmp/kt-handover/` (`ci-run-51145633501.json`, `ci-jobs-51145633501.json`, 22:27): the push of `5a79c188` at 22:11;
`ffmpeg9`, `flatpak` and `windows-build` success; **`windows-picture` failure, 22:23–22:25**; `test` and `windows-test` in progress. The stage's cures were
read for the two jobs red at stage 29 (`test`, `windows-test`); `windows-picture` is a third, red in two minutes — a row and a reading for stage 31, its
log the orchestrator's to fetch.

## (5) What's new and the owner's checks

Both are silent on stage 30: no line of 26.12.22 in `docs/guide/whats-new.md`, no row of it in `docs/owner-checks.md`. For a bugfix stage that is the
orchestrator's call. **A8:** if the owner is to meet the cures of 1260 and 1263 in the program, three lines of What's new at the next documents' commit
(a play is no longer starved by a render slower than its device; the background is not held after a pause).

## Not verified — what a run would tell

- The real runner: the CI of `5a79c188` in flight — two jobs still running, one red.
- The runs behind the paragraph's numbers that are not the finish run's: the author's 4000 launches of t4534, the orchestrator's whole runs of kt-engine
  and his wine stand of 18 — theirs.
- The live scenario's stability under a full run's load: one red in one full run, one green alone.
