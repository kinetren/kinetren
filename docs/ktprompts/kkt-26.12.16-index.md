# Registry of the owner's message `kkt-26.12.16`

Source — [`kkt-26.12.16.txt`](kkt-26.12.16.txt) (verbatim, his message of 16.12.2026, 23:17, after a day in which no
chat worked). Columns and states — as in [`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| M1 | 3 | "do you take the reports? The chats do nothing now" | partial → the two reports that had waited since 2026-12-15 13:18 (the reviewer's two merge-ok of 6ab596b7 and 0deb0b29, mosh-sharp's wine request for 9eb6c3a2) were taken at 23:17 on 2026-12-16: `win-ui-reds` merged (`4c357d3b`), the wine run started, fx-graph given its next branch. The cause — the orchestrator's chat stood 35 hours on the owner's approval of a command of its own — is closed by rules: the orchestrator deletes only a build cache inside the workspace, a command that may stop on a click runs in the background, and the reports of the four chats are read first at every turn | `docs/orchestrator.md` › In ZCode | 28 |
| M2 | 4 | nothing is merged into master: he pushes from master and has nothing to push | partial → master is Stage 27 (`d83b48d6`), orch 405 commits ahead of it at the message. The stage's Windows reds are closed on orch (found-defects 1042–1048, 948, 949, 1188, 1189; 1190–1195 are at their wine run); the stage closes the night of 16→17.12 on a finish run with both container jobs, then the merge to master and the release builds | `docs/orchestrator.md` › Stages and finish.sh | 28 |
| M3 | 5 | the other specs are to go on too; they may lie about, out of priority | partial → the 69 active changes of `openspec/changes/` go on beside the stage's follow-ups, two chats at a time; while the finish run holds the machine an executor does the propose phase (reading, documents, specs; no cargo) and gets "builds allowed" after it. `docs/build-queue.md` was last rewritten on 2026-11-30: the reviewer rewrites it against the current orch. fx-graph: `dot-memo-popups` (the review's A1–A5 of the dot memo), then `motion-driven-params` | `docs/build-queue.md`; the three executors' briefs | 28 |
