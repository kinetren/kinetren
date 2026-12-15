# Review: the move to ZCode and `windows-test.sh --check` / `--sh` — a7be19462178acf45f20c382a7c807cc33091ad2 (the orchestrator's own tooling, orch-26-11-01 from 42669039)

Reviewer: spec. Scope: the commit's eight files — `src/scripts/windows-test.sh`, the root `AGENTS.md`, the two links
under `.agents/`, `docs/orchestrator.md` ("In ZCode" and the handover bullet), `docs/ktprompts/kkt-26.12.15.txt` and
its registry, `docs/user-feedback.md`. By reading; nothing built. The script's two new branches were dry-run in bash
with `docker run` replaced by `echo` (no Docker, no cargo). The four guards and `openspec validate --all` are green on
this tree, and no guard or test reads `docs/reviews`. No interface is touched: the UI checklist (1–43) does not apply.

**Verdict: not merge-ok — one blocker (F1). Merge-ok once F1 is fixed and one `--check` has run green on the fixed
script.** Fourteen advisories; A2–A5 are the script's and can ride with F1's fix.

## 1. The script

**What holds**
- Both new `docker run` lines (`windows-test.sh:51`, `:63`) keep `heavy.sh --yield "$CMAX"`, `--memory="$CMAX"` and
  `--memory-swap="$CMAX"`, and the wrap at `:24` is still the first command. t3685 (`dist_guard.rs:1776-1786`) reads
  each line with `docker run`; by reading, and by a grep that repeats its two checks, all three pass.
- The `-e` names of the two lines are `CARGO_BUILD_JOBS`, `CARGO_INCREMENTAL`, `CARGO_TARGET_DIR`, `RUSTFLAGS`,
  `HOME`, `NEXTEST_TEST_THREADS`, `WINEPREFIX`, `KT_FFMPEG_WIN_DIR`: each is in t3686's `NAMED`
  (`dist_guard.rs:1794-1811`), so t3686 passes by reading. `KINETREN_FFMPEG_DIR` is passed quoted (`-e '…'`, `:69`)
  and t3686's reader takes no key from a quoted form (`:1836-1841`): it is named for the CI's sake, so nothing is
  red (S1).
- `--check` builds into `target/win-check`, beside the test target, so the two forms never share a target; it passes
  no wine variable, which is right, since nothing is run; it takes the container slot as every form does.
- `--sh` shifts its word (`:62`).
- The refusal the orchestrator met is the designed one: `heavy.sh:93-98` declines a container the slice has no room
  for (exit 75) instead of taking the room from the other sessions' builds.

**F1 (blocks) — `--check` is not shifted, so cargo gets it.** `windows-test.sh:50-58`: the branch tests `$1` and never
`shift`s, and `:58` ends in `$*`. The dry run of the script's own lines prints, for `scripts/windows-test.sh --check`:

```
cargo check --target x86_64-pc-windows-gnu --workspace --all-targets --check
```

and `cargo check` has no `--check` option (the cargo book: package, target, feature, compilation, output, manifest
and common options, `-j`, `--keep-going`, `--future-incompat-report`). The run ends in "unexpected argument" after the
image build and the FFmpeg download. So every `--check` fails: an executor proves nothing, and the three briefs carry
this command (step 3 of each Windows loop). The run now going on the orchestrator's tree will end there too.

Fix: `shift` under the `if`, as `--sh` does (`:62`), or `${*:2}` on `:58`. A script that a test reads goes in after one
run of its new path, not before it ("never commit what was not run", the executors' brief).

**The free command of `--sh` is acceptable. Narrow the tree, not the command.**
- A1. It can do nothing its session cannot: it runs in the container, as the host's user, with the worktree and the
  registry cache mounted, under `--memory`, the yield and the container slot, with `HOME=/tmp`, no session bus and no
  path of the owner's. A fixed list of looks would grow with every red.
- What is not a bound is where the two wine forms run. `--sh` and the plain form both write `target/win-container`,
  so in an executor's tree either one builds the second 49 GB target. Today that is a sentence of a brief ("You never
  run `scripts/windows-test.sh` without `--check`"). Make it a bound: the plain form and `--sh` refuse in a tree
  without `target/win-container` unless `KT_WIN_TARGET_NEW=1` is set, and say why (found-defects 851). That is the
  lesson of 849 in `heavy.sh`'s own header: a rule that is a request.

Advisories on the script:
- A2. `--check` runs `scripts/fetch-ffmpeg-win.sh` (`:57`) for nothing. A check links nothing and loads nothing: the
  DLLs are taken at run time (`kt-ffmpeg/src/loader.rs`; `KT_FFMPEG_WIN_DIR` is read by tests only,
  `reach_tests.rs:5150`, `loader_windows.rs:13`). A failed download now fails a compile check before it starts, and
  each executor's tree gains the archive. Drop the line from `--check`.
- A3. The header says "COMPILE" (`:14`, `:18`). `cargo check` proves that the workspace and its tests type-check for
  the target; linking and running stay with the orchestrator's run. Say so, so a green `--check` is not read as a
  green job.
- A4. `target/win-check` is outside `target-prune.py` (it knows `target/debug` only): a few GB in each of three
  trees for as long as the trees stand, inside the "under 40 GB" rule. Say when an executor deletes it (when its
  Windows work is merged), or teach the pruner the folder.
- A5. The root `CLAUDE.md`'s build block (`CLAUDE.md:66-67`) names the test form only. `AGENTS.md` sends every agent
  there for "the build and the tests", and the briefs will not outlive the stage: add the two forms there, with exit
  75 ("the machine had no room for the container now; run it again when the other sessions' builds end").

## 2. `AGENTS.md` and the two links

**What holds**
- No contradiction with the root `CLAUDE.md`, and no rule weakened. Items 1–7 each restate a rule it has: the rules
  read whole; a crate's `CLAUDE.md` and its specs; `docs/user-feedback.md` before an interface or behaviour change;
  `docs/orchestrator.md` and the one list; OpenSpec as a change; the main checkout never edited and `master` by a
  merge only; `heavy.sh`. It repeats nothing that it could weaken.
- The links resolve: `.agents/commands/opsx` → `.claude/commands/opsx` (six steps), `.agents/skills` → six
  `openspec-*` skills, all tracked.
- No guard of the repository is hurt. `dist-check.py`'s one walk of the root (`:111-118`) looks for a Dockerfile and
  does not follow a link to a directory, so the two links are two small files to it; `ktprompts-index.py` walks
  `src/` only; the Rust tests read `docs/`, `scripts/live`, `openspec/changes` and the crates' sources, never the
  root's listing; t834's `FILES` names neither. On the Windows runner git writes a link as a text file, and nothing
  reads it. No tracked file names `.agents` outside this commit's docs.

Advisories:
- A6. Two pointers miss. `AGENTS.md:9-10` says "the checklist at the top of `src/apps/kt-app/CLAUDE.md`": the
  checklist is at `:366` ("UI/UX is made FOR THE USER") and the numbered classes at `:418`; the first 360 lines are
  redraw and frame cost. Name the two headings. `AGENTS.md:21-22` says the reasons for item 7 are in the root
  `CLAUDE.md`, "Rules for agents": true for `heavy.sh`; the rule "the GUI binary is never started outside the live
  bench" and its reason (2026-11-08) are in `docs/orchestrator.md` only ("What executors find and leave"), and the
  root file does not carry the rule. Put its one line beside `heavy.sh`'s in the root file, so the pointer is true
  for a reader of `CLAUDE.md` alone.
- A7. No rule a session reads says "no session pushes": not the root `CLAUDE.md`, not `AGENTS.md`. It is in
  `docs/orchestrator.md` for the orchestrator and in the briefs. One line in the root file's "Rules for agents".
- A8. A guard for the pointer and the links (Linux only; it skips on Windows as t834 does): the two links resolve to
  tracked directories, and `AGENTS.md` names `CLAUDE.md`, `docs/orchestrator.md`, `docs/user-feedback.md` and
  `docs/found-defects.md`. A link whose target is renamed dangles silently today.

## 3. `docs/orchestrator.md`

**The lock is a rule of the briefs.** `kinetren-heavy.lock` is named in one tracked file, the line itself
(`docs/orchestrator.md:168`). `heavy.sh` enforces the container slot (`kinetren-heavy-yield.lock`,
`heavy.sh:78-83`) and `finish.sh` its own (`finish.sh:47`); nothing counts whole-crate runs or live checks. The
sentence is true as an order and reads as a bound. Say it in the sentence ("a rule of the briefs; no script enforces
it: `heavy.sh` bounds memory, not the count"), or make `heavy.sh` take the lock for the named classes. (A9.)

**False or stale in the section**
- A10. The split of the 46 reds (`:182-183`): "33 … to fx-graph, eight … to mosh-sharp, eight … to features-slow" is
  49. The kept list (`windows-reds-s28.txt`) has 33 under `kt-app::bin/kinetren`, and four of them are features-slow's
  (t985, t986, t3310, t2979): fx-graph 29, mosh-sharp 9, features-slow 8, the numbers of the three briefs.
- A11. The status paragraph (`:181-185`) cites three things that are not so. `:181` "orch is `42669039`": the commit
  that carries the line is orch's tip; a dated snapshot in a rules file goes stale by its own commit. `:184` and the
  registry's L1 (`kkt-26.12.15-index.md:10`) cite found-defects 1039–1041: the list on this branch ends that block
  at 1038, the rows were in features-slow's uncommitted tree (they are in 0d033067 now). `:170` and the script's
  `:17` say "49 GB (found-defects 851)": row 851 holds no such measurement. Write it into the row (the tree, the
  date, the size).

**Every lesson of the sections around it.** Kept: the wake in place of the subscription and the watcher, with "a
turn that ended is not a stop" (`ReadSession`, `ps`); `heavy.sh`; the GUI binary; a report is the last message; the
briefs carry the rules; who runs wine; a stage closes on a finish run with both container jobs green. The common
part of the three briefs carries the session bus, the log-line wait and the report's last section. Not restated, or
changed in silence:
- A12. "Three execute, two prepare" (`:269-289`) still says two spec sessions; "In ZCode" (`:165-166`) says one
  reviewer that does both. Say it there: who reads a design the one reviewer wrote before an executor applies it,
  and whose the test blocks of spec-features are now.
- A13. The common part of the three briefs leaves out two standing rules of "Briefs for executors" (`:90-92`):
  imitation is not a simulation, with both halves of a device that records sound; an old file that stopped loading is
  fixed in the import door, and a model change OTIO cannot express goes into "What OTIO export loses". Nothing of
  the Windows reds touches them; the next brief that does needs them.
- A14. Whether archiving a ZCode chat removes its worktree is not said; the Claude app's did, and "Disk" (`:252-253`)
  stands on it.

## 4. The owner's words and the registry

- Verbatim: the original is in the orchestrator's chat, which I cannot read. Every quote of `docs/user-feedback.md`
  `:3237-3245` is a substring of `docs/ktprompts/kkt-26.12.15.txt`, and the registry's lines 3 and 4 are right (the
  header is line 1, as in `kkt-26.12.09.txt`).
- `partial` is honest on all four. L1: the state is read, the going on is stage 28's. L2: four chats, the stage open
  ("their old worktrees and branches" is true of all three, mosh-sharp's included). L3: it says itself that `.agents`
  reaches a session only once `master` carries it. L4: "guarded by no test" is true (A8 would change it).

## Not verified (what a run would tell)
- t3685 and t3686 on this tree: read as passing.
- The first `--check`: by reading it ends at F1; the size of `target/win-check` ("a few GB") is not measured.
- That ZCode loads `AGENTS.md` and follows a link to a directory, `.agents/skills`, from the main checkout once
  `master` carries them: the first chat started there shows it. If it does not follow the link, make
  `.agents/skills/` a real directory of six links.
- `target/finish-status` "green except the Windows job" was read in the orchestrator's tree (2026-12-09 23:51:
  workspace, live and ffmpeg9 ok, rebuild not asked, windows red).

## Seen on the way, not of this commit
- S1. t3686 reads no `-e 'NAME=value'` (`dist_guard.rs:1836-1841`: the key stops at the quote). A new variable
  passed quoted is invisible to the guard. Strip a leading quote in the reader.
- S2. The briefs' common part and "Disk" (`docs/orchestrator.md:254-256`) disagree on a target over 40 GB: the doc
  says the executor deletes `target/debug/deps` too, the brief says never by hand, report and stop. The brief's way
  stops the executor; say which.
