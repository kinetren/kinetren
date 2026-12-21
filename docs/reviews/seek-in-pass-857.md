# Review: the fix of found-defects 857 — a seek inside a pass of the audio-render thread — 2534281fb220d6828d516613ffbae707c4061903 (features-slow's, branch `seek-in-pass-857`, from orch `1a024cbd`) — 2026-12-21 09:00

Reviewer: spec. Scope: one commit over orch `1a024cbd`, three files, +209/−20 — `src/libs/kt-engine/src/player.rs` (+78/−4),
`src/libs/kt-engine/tests/program_player.rs` (+149/−16), `src/libs/kt-engine/CLAUDE.md` (one line, `:122`). The trial merge into orch
`0ffc6e12` is clean (tree `ea73a5cd`), and the three blobs of the merged tree are the commit's own. On a full export of it
`openspec validate --all --strict` 75 of 75 (53 changes and 22 specs; the author's 76 of 76 was orch `1a024cbd`'s count, before archive-a and
the propose of `windows-check-refuse-warnings`) and six guards rc 0. A review by
reading: no build, no test run. Line numbers are the commit's files, which are the merged tree's.

**Verdict: merge-ok 2534281fb220d6828d516613ffbae707c4061903.** No finding. The fix holds at rest by the order of its reads and stores
(section 1); the gates cannot be set in the product for want of a caller (section 2); t4813 is red on the old pass by construction and
green after, and it reaches three of the fix's five pieces — the other two cover a window no gate can hit (section 3, A2); the stand
leaves a straight play as it was (section 4). Five advisories: A1 the window that stays by construction, A2 what t4813 cannot reach,
A3–A5 what rows 857, 1260 and 1261 must carry. The rows are not in this commit: they came after it in `2e024ed0` and are read there
on the way, with no verdict on it.

## What the fix is

A seek while playing that landed inside a pass of `audio_render_loop` was not seen: the pass took the generation once, at its head
(`player.rs:3466`), and went on pushing the old place's bursts behind the consumer's one reset of the seek's flush
(`audio_out.rs:163`). In the program up to a ring of the old place sounded after the seek; with a render the device kept up with, the
pass never ended and the place sought never came. In the test the stand's gate asked the decode of a place counted from what it heard
before the seek, so it never opened again.

- The fill loop reads the generation before each burst it pushes (`:3916`) and after the push (`:3927`), and the start's pass around its
  commit (`:3938`, `:3942`). Changed: the burst is not pushed, the start's pass is not committed, the pass ends, and the flush is stored
  once more (`:3946-3950`).
- `seek_all` stores the flush a second time, behind the generation (`:2780`).
- Two test gates, `RenderHold::{Push, Commit}` (`:2874-2912`), stand the thread before a push or before a commit.
- The stand of `tests/program_player.rs` takes the place of what it hears from the transport again at each drop of the ring and each
  jump of the transport (`:125-140`); t4813 (`:382-444`) lands a seek inside a start's pass and inside a running pass.

## (1) The fix at rest

- **`seek_all` against the reads of the pass.** `:2777` stores the flush; `:2778` bumps the generation (`transport.rs:116-123`: the
  playhead first, then `fetch_add`); `:2780` stores the flush again. The first store is D3's: a start that sees the new generation sees
  the flush and holds. The second covers a push that lands between the two stores: its check before the push (`:3916`) still read the
  old generation, and the consumer's reset of the first store may have passed before the push. Both orders are right: the playhead is
  stored before the bump, so a reader that sees the new generation sees the new place. The second store has no side of its own: a start's
  pass could be dropped by its reset only if a callback drained the first store inside the few nanoseconds before the bump and the
  render thread read the flag inside the same gap — read, and dismissed.
- **The window between a push and its read.** A seek that lands after the check of `:3916` and before the end of the push is caught at
  `:3927`: microseconds after the push, `cut` is set and the store of `:3949` follows. A seek that lands inside a commit is caught at
  `:3942`. What stays is A1: the microseconds between the pass's last push of the old place and that store.
- **The start's pass.** Its bursts go to `start_pass`, never to the ring (`:3920-3922`), and each is checked before it is appended
  (`:3916` runs for `whole_pass` too). Three cases: a seek seen before an append — the loop breaks with `cut`, the commit's check
  (`:3938`) fails, nothing is written, the store of `:3949` re-arms the reset (harmless: nothing of this pass is in the ring); a seek seen
  at `:3938` — not committed, `cut` stays false, no store is needed since nothing was written and the seek's own two stores stand; a seek
  during the write — caught at `:3942`, the store of `:3949` drops what was written behind the consumer's first reset. The next head
  (`:3468`) sets `starting` again, and D3 (`:3751-3752`) holds that start until the flag set at `:3949` is drained — so no reset falls on
  the new place's own first ring.
- **The two flips left for the next pass (a change of the rate's sign `:3503-3518`, a loop on or off `:3541-3558`).** They bump no
  generation, so the new checks do not see them; the pass goes on in the former direction or coordinate until it ends. Nothing of it
  stays in the ring once it has: both branches store the flush (`:3517`, `:3555`) after the straddling pass's last push, and the start
  that follows waits for its drain. What stays is the time until the pass ends — with a render slower than the device, for ever. That is
  row 1260's, not a regression of this commit.
- **A consumer that does not drain (`drains_flush` false).** The engine reads the flag at one place only, `:3752`, behind that flag; a
  hand-popping test never waits on it. The cut adds no wait anywhere: the loop breaks, the iteration ends, the next head starts the new
  place's pass at once (`:3764-3768`, `hold` false). The store of `:3949` sets a flag nobody reads in that mode. No new hang by reading.
- **`consumed_frames` on this path.** The head's rule is untouched: at a generation it folds what the callback handed out since the last
  fold if the seek was to where the play stood (`in_place_gen`, `:3476-3481`, found-defects 946) and drops it otherwise. What the cut
  changes is how many old frames can be handed out after the seek: those before the consumer's reset, and no more — the cut's store
  guarantees a reset behind the last old push, and the next start is held behind that reset. So after the head's fold or drop no frame of
  the old place is counted. An in-place seek (`seek_where_it_stands`, `:2762-2769`, also from the preview thread at `:4533`) cuts the
  running pass the same way, and its frames of the same place count as before.
- **The class's other consumers** (every `flush.swap(false)` of the tree): the bench's device (`preview_bench.rs:191`, clocked by the
  wall), two of `mix_settle_player.rs` (`:79`, `:207`), one of `player_dynamic.rs` (`:863`), `play_start.rs`'s hand (`:95-96`),
  `loop_disarm.rs`'s (`:181`). None has a gate keyed by what was heard: the stand of `program_player.rs` was the only member of that half,
  and the pass's half covers them all.

## (2) The gates in the product

Not by cfg: the enum, the two statics and the three functions are compiled in every build — they must be, for an integration test to
reach them — and kt-engine has no `[features]` at all. By the absence of a path: in the whole tree the callers of
`hold_render_thread_for_tests` and `RenderHold` are `tests/program_player.rs:384-430` and nothing else; `RENDER_HELD` starts
`[false, false]` and only that function stores into it. It is the crate's standing pattern — `hold_builds_for_tests` (`:2849`),
`hold_start_bursts_for_tests` (`:2860`), `hold_pass_bursts_for_tests` (`:2870`) and nine more plain `pub` doors. What the product pays
is one relaxed load of a static per pushed burst and one per commit (`:2904`). A test that forgets its gate stops nothing for ever:
the stand ends on the player's `stop` (`:2908`), and t4813 lets go on a panic too (`LetGo`, `:386-394`).

## (3) t4813

- **Red on the old pass by construction.** Scene 1 (`:423-426`): the thread stands before the commit, the seek lands, the stand's reset
  is waited for while it stands, then the thread is let go — the old commit happens regardless, nothing later drops it, and the first
  frame after the mark is frame 0 of the place before the seek. Scene 2 (`:428-430`): on the old code the running pass never ends in the
  stand (its device has no clock), so what follows the second mark is the first place going on. Both are named by the test's own message
  (`:440`, the assert `:443`), as the author's 200 of 200 say.
- **No empty range can pass it.** Each mark is followed by a wait for a ring and two quanta of frames (`:419`), so the ranges the check
  walks (`:437-439`) are never empty.
- **Green after, for the reason the fix names.** Scene 2's seek lands before the check of `:3916` (the gate stands at `:3908`): the burst
  is not pushed. Scene 1's lands before `:3938`: the pass is not committed. The stand's re-base is needed for the new place's decode to be
  asked at all (`:133-140`, `:144`).
- **What it cannot reach: A2.**

## (4) The stand

The gate's place is the same for a play without a jump: before it was `from + what was heard`, now `base + since`, and `base` is taken
again only at a drop of the ring or a jump of the transport (`:133-140`). The pop is still a whole quantum with `consumed_frames` grown by
it (`:149-154`); `hear_to` still waits for the seek's drain before it listens (`:180`); t4202 has no gate at all (`:231`). So t3919b
(`:193`), t4202 (`:226`), t4500 (`:281`) and t4501's straight plays (`:334`, `:348`, `:355`) read as untouched; only t4501's "sought while
playing" (`:358-370`) changes, by its gate opening after a jump. By the numbers: the file holds five tests now, all in the author's 729 of
729; my count of the merged tree is 732 `#[test]` less 3 ignored, the same 729 (orch has 731 less 3). t4502 is no `fn` of the tree — the
order's "t4500–t4502" names one test that is not there.

## The rows 857, 1260, 1261 — what they must carry

Beyond the sha, read and not judged: `2e024ed0` (08:16) rewrites row 857 and adds rows 1260 and 1261; `484e73c5` merges orch into the
branch; the three files of the sha are byte-identical on the tip; the trial merge of the tip into orch `0ffc6e12` is clean (tree
`a8abbae4`).

**Row 857.** Carries, as written there: the sha, the branch and the author; the cure read against each symptom of its description; the
red and the green with the gates named where the old status cell named `PASS_BURST_HOLD_MS`; which half cures the hang ("the stand alone
cured nothing: 6 hangs in 160"); the counts. It must also carry three things it has not (A3): what remains by construction (A1's window);
that the program's half is by reading and by a device without a clock, not by a run with the product's callback; that the CI's own green
and the Windows runner's first run of t4813 wait for the next push of master.

**Row 1260.** Carries the condition, its evidence split into what was seen and what is read, the program's case ("a render slower than
the device"), "not reproduced in the program", and that a seek alone is cut since 857. It must also carry (A4): the meter's publish and
the pass's prefetch asks among what is read, not only the fold and the two branches; what the person hears meanwhile and what happens when
the pass ends; the door that reproduces it on any machine.

**Row 1261.** Carries the three rows, the header and the two cures. It must carry the width (A5): by a count on orch `0ffc6e12` it is
253 rows of that table, not three.

## Advisories

- **A1. The window that stays, by construction.** Between a pass's last push of the old place and the store of `:3949` a callback can
  hand out one fill of the old place: the callback swaps the flag first and fills after (`audio_out.rs:163-166`, `:201-202`), and a fill is
  up to `MAX_CALLBACK_FRAMES` (`:698`). The window is the generation read of `:3927` or `:3942` and `live_m.maybe_publish` (`:3934`) —
  microseconds, against a whole ring and a pass that never ended before. No store in `seek_all` can close it: the push comes after both.
  **Fix, words:** one sentence of it in row 857's state cell, and the store may stand where the cut is seen (`:3916`, `:3927`, `:3942`)
  instead of after `:3934`. A cure would be the consumer's own compare of generations — a change of its own, not this fix's.
- **A2. What t4813 cannot reach.** Three pieces of the fix are held by reading alone: the check after a push (`:3927-3930`), the cut's
  store (`:3946-3950`) and the second store of `seek_all` (`:2780`). By reading, remove the three and t4813 stays green: its seek lands
  before the check of `:3916`, so nothing is pushed and nothing needs the reset. **Fix, if the author wants them held:** a third gate
  standing after a push and before `:3927` (and after a commit's write, before `:3942`), with a seek inside it — the burst is then behind
  the consumer's drain and only `:3949` drops it; red without those lines. The second store of `seek_all` has no such place for a gate
  and stays by reading: row 857 should say so. Neither weakens a check today.
- **A3. Row 857's three sentences** (the list above): the window of A1; "in the program by reading and by the stand — the product's
  callback (`audio_out.rs:163`) swaps once per callback, the stand's device drains with no clock; no run of the program shows it"; "the CI's
  `test` job, where the red was seen, and the Windows runner's first run of t4813 are shown at the next push of master (the owner's alone);
  the numbers here are Linux's".
- **A4. Row 1260's three.** (a) The members by reading are more than the fold and the two branches: `live_m.maybe_publish` (`:3934`,
  after the loop) and the pass's prefetch asks (`:3615-3748`) stand at the head too. (b) What the person gets: the former direction's or
  coordinate's sound goes on until the pass ends; then the ring is dropped (`:3517`, `:3555`) and the sound restarts from the playhead —
  nothing of the former stays; the meter's reading stands meanwhile. (c) The door: the gates of this commit land a sign change or a flip
  inside a pass on any machine (`RenderHold::Push` stands the thread before a push; set the rate's sign or the loop there), and
  `PASS_BURST_HOLD_MS` makes a pass that does not end. And the crate's note (`CLAUDE.md:122`) could name the row where it says "nothing
  of them stays in the ring".
- **A5. Row 1261's width.** On orch `0ffc6e12`, by a split of every row on unescaped pipes: the Internal table (`:144`, five columns —
  `#`, Item, Where, State, Verdict) has 412 rows, of which **253 carry six cells** in the first table's shape (a cell of their own for
  what a person suffers; from `:158`, row 74, through the newest — 1209, 1211, 1255 and 1259 among them), 121 carry five, 35 carry four, 1013 carries
  three, 847 seven, 571 eight (a `|` inside a code span splits its State cell). The first table (`:18`, six columns) is even: 121 rows of
  six. So "rows 1257–1259" is three of 253, and neither cure is free as the row writes it: a six-column header shifts the 121 five-cell
  rows (their Where under "What a person suffers", their Verdict under "State"); dropping the third cell loses the suffering text of 253
  rows. **Fix, words:** the counts by script in the row, and the cure named as one shape for every row of that table, made by script with
  the counts before and after — the orchestrator's decision, the file being hers. Until then every six-cell row's last cell is not shown
  on GitHub — the verdicts of 253 rows.

## Not verified — what a run would tell

- The CI's `test` job, where the red was seen, and the `windows-test` job's first run of t4813: at the next push of master.
- t4813 and t4501 under wine on the orchestrator's stand (the filter reaches the tool with `-E`).
- The author's numbers (200 of 200 each way, the stands of 2000, 729 of 729) are the author's; not one was run again here.
- The program's callback after a seek inside a pass: by reading only.
