# Review: wand-follow-c33 at 47aa1676940b19ad9902b0e3ec5b22453cbf3fc5 — revision 3 of the design: D10, what the person sees of a wand (features-slow's, branch `wand-follow-c33`: one commit on orch `1fc63400`; documents only) — 2026-12-22, 22:39

Reviewer: spec. Scope: the order of 16:58 to features-slow (its third item), sent here at 22:21 as item 4 — as a design for apply (tasks 4.1–4.8 wait for
this word). Six files, +314/−17: `design.md` +189/−1, `proposal.md` +8/−2, the deltas `video-fx` +58/−13 and `ui-timeline` +25, `tasks.md` +33/−1, row 1265.
A review by reading: the owner's words, the checklist's items, every cite at `1fc63400`, the deltas against their own text of `1fc63400`; validate and the
six guards on an export of the trial merge. Nothing was built.

**Verdict: merge-ok 47aa1676 — as a design; tasks 4.1–4.8 may be applied after 3.2's live half (s5), as the head of tasks section 4 says.** No
finding. D10 does what C33 asks — a state stands where the person looks and for as long as it stands, and nothing that names a cause flashes: four places
with one job each, and the status line for hovers alone (section 1). The facts D10 reads from the tree hold (section 2). The deltas: two requirements
added, six scenarios with PATH and TEST; four scenarios changed by decisions D10 names, none removed; t4807's rewrite is named (section 3). Row 1265 and
t4817–t4824 are free; the merge is clean, the guards green (section 4). Three advisories, words.

## (1) The design against the owner's words

- **The rule.** C33 (`docs/ktprompts/kkt-26.12.20.txt:33`; kept at `docs/user-feedback.md:3326`): a state is shown where the person looks and for as long
  as it stands; HOW it is made visible is designed and shown to him by a live scenario's screenshot — never asked as words; nothing that tells a cause
  may flash. K2 (`kkt-26.11.10b.txt:3`): a wait says its cause where Loading is written — quoted in the code too (`app.rs:9077-9078`).
- **The four places.** (1) The picture's corner line — the frame save's chip's place and style (`save_frame.rs:506-534`: the picture's bottom left, 13 px,
  `black_alpha(190)`, a probe of its own); it stands while its state stands on the frame on screen, elided and whole on hover (checklist 7), a click goes
  where there is a place to go, above a running save, and in the detached preview (class 30). (2) Loading's place — the third choice of the one text
  (`app.rs:9079-9087`), gone the moment the picture comes. (3) The mask's row — the state's NAME in the reserved width (checklist 3); the cause is not
  the row's. (4) The bell — ONE Warn a finding, for "not followed" and "stopped", with "Go there" (a `NoticeAction` beside `PersistentCache`,
  `app.rs:92-97`; the playhead to the frame, the event selected — and then the corner line stands on the picture with the sentence); a loss is not noticed
  there: an object leaving is the normal end of a track (checklist 9). (5) The status line — hovers only (checklist 10); nothing of a wand's state is a
  `note()`; the pass laid is not said at all.
- **The states.** Red for an impossibility (checklist 16), amber for a hold, plain text for a job. "Paused while playing" is `background-during-play`'s
  (archived 2026-12-09). A track's wand: the switch greyed and "Stands still", its cause the hover's alone — and the design says why: nothing is wrong
  with the picture, and the corner line would stand over every such picture for ever.
- **Rejected, each on a rule:** a scrim with the cause (it hides the picture); a notice per loss (noise, 9); the whole sentence in the row (wider than
  the reserved width, 3); "Lost at" for a cut (two causes, two things to do); a track's wand without a switch (a hunt, 16); a flash "Tracked" when the
  pass ends (C33); an unfollowed switch shown on (33).
- **The words are not asked of the owner.** The live scenario `wand_states` shows them: eight steps, a screenshot each (checklist 26), on copies of the
  sources it touches — a file renamed away and back — never on his media. What's new's sentence and C31's are proposed for the orchestrator to number.
- **The checklist's items the design cites** — 3, 7, 9, 10, 13, 16, 26, 33, 34, 35 — are those of `src/apps/kt-app/CLAUDE.md` (`:371-470`), each apt to
  its use. "The bell (item 18, as built)" names no list (A1).

## (2) The facts D10 reads from the tree (`1fc63400`)

- **What stands today:** "Lost at" in the row and a click (`masks.rs:294-300`); what to do in the hover (`FOLLOW_LOST_HINT`, `:297`), and the status
  line's six seconds (`STATUS_TTL_MS = 6000`, `app.rs:10240`); the greyed, unticked box (`masks.rs:262`); the measure of the reserved width — the
  percentage at 100 and the lost mark (`:281-285`); Loading's bare word (`app.rs:9071-9094`); the frame save's chip drawn where the line will be
  (`app.rs:9069-9070`).
- **Row 1265's reading:** `lay` returns `Laid::Failed` at the first frame the source does not give (`kt-engine/src/wand_follow.rs:1043`); the key goes
  into the gave-up set (`:438`); the row is published `given_up` (`:342`). t4807 (`kt-engine/tests/wand_follow.rs:1011`) and t4626b
  (`kt-app/src/idle_tests.rs:2653`) exist.
- **The engine's part (task 4.3) is walked:** `lay` fills a gave-up span with lost samples at the last good position and keeps it (not in the folder —
  the next build lays it again); the look publishes `laid`, `given_up` and `lost_at` = the cut; the reader (`seed_at`, `wand_paths.rs:298`) changes
  nothing; the memo may drop the span, and the gave-up set keeps a copy against that; `MaskState::given_up` stays for the row's word; the export reads
  what the store holds.
- **The class walk is in the design** — "a state a person must see while it stands": a lost device and no device (`lost-device-words`, C29), the play's
  pressure, a render's phases, a missing source (F-RES-009's), a save's failure and autosave.

## (3) The deltas

- **All ADDED** — an active change's own. New: `ui-timeline` "The picture's corner line says a state that stands on the frame on screen" (one scenario;
  PATH; t4819 + the live scenario) and `video-fx` "A wand's state stands where the person looks, for as long as it stands" (five scenarios — the first
  pass says what the picture waits for, t4818; a cut-short span is shown and said, t4820 and t4822; a wand the pass cannot follow, t4821; said once and
  nothing flashes, t4823; the corner line costs nothing at rest, t4824), each with PATH and TEST.
- **Changed, their titles kept:** "A span the source cuts short is asked once per build" (THEN: from the cut the span is kept, its frames 40–59 lost at
  39's position; t4807 is rewritten and t4822 added — named in D10 and in task 4.3); "Loss is said, at its time" (THEN and PATH: the corner line);
  "A track's wand stands still and says why; nothing reads on where nothing follows" (the requirement's text — the switch greyed, "Not followed" in
  red, the corner line's sentence, the bell once — and the scenario's THEN and PATH; t4817 and t4821 added). No requirement or scenario is removed;
  each change is a decision D10 names (D5, D8.4, D8.5, D9.4, D9.9).
- t4625 and t4629 assert today's facts — a track's row without a switch; the apply rewrites them to the new (A3).

## (4) The numbers, the merge

- **Row 1265** — five cells, open: features-slow's next after 1264; its cites hold (section 2); the cure is task 4.3.
- **Tests t4817–t4824** — no test of these numbers in the tree; named in no other change.
- **The merge** into orch's tip `3ef3855e`: clean, tree `ae2df386`. On a full export: validate 77 of 77 (55 active and 22 specs); six guards rc 0.

## Advisories — words

- **A1.** `design.md:730`: "The bell (item 18, as built)" — say of which list: the kt-app checklist's 18 is a menu item's name.
- **A2.** The row's measure: "takes the stopped mark too" — take every name of the states table, in the language of the run: "Paused while playing" may
  be wider than the stopped mark in a catalogue other than English, and the measure is the row's one defence against a wrap (checklist 3). t4817
  holds the row's height with the widest of them.
- **A3.** Task 4.1: name t4625 and t4629 as rewritten to the new facts (a track's row's switch greyed and its line) — a built test changed is a
  decision named.

## Not verified — what a run would tell

- Everything of D10: nothing is built. The eight tests' first reds; the live scenario's eight screenshots; the cost at rest (t4824); what a gave-up
  span costs each build that lays it again.
