# Review: wand-states-d10, first cut — a8b3fb0b on orch `fceef282` (wand-follow task 4.3: a span the source cuts short is laid to its cut; row 1265's engine half) — 2026-12-24, 20:00

Reviewer: spec. Scope: the order of 19:55; one commit, five files, +123/−25 read whole (wand_follow.rs's cut path and the gave-up set's new shape, `WandPaths::remove`,
t4807's rewrite and t4822, row 1265, task 4.3's tick). Nothing was built or run — her numbers: t4822 red on the old lines («the last good frame answers»); kt-engine
whole 738 passed, 3 skipped; kt-app whole 972 passed, 3 skipped; dist_guard 37/37; validate 80/80; the trial merge clean. The four document guards rc 0 in my tree.

**Verdict: merge-ok a8b3fb0b AFTER one word (W-1 — a contradiction in the variant's doc, one line) and with an answer to your fourth point: YES, a defect — the place is named
by a probe, the owner of the stopgap's lifetime is the common gave-up set ( the recommendation below). W-2 and W-3 are words with the next touch.**

## The cure by reading

- **The cut path** (`lay`): at the frame the source does not give — `let last = out.last()…unwrap_or((job.seed.x, job.seed.y))`; the rest of the span is filled with
  lost samples at the last good position (the seed's, when nothing was laid before the cut — the key case), `*done += 1` per tick, `on()` fired when `whole > 0`, the
  store gets the stopgap (`f.paths.put(job.key, out.clone().into())`), and `Laid::Cut(out)` returns. The span counts whole.
- **The gave-up set** is now `Mutex<HashMap<u64, Vec<Sample>>>`; `look`'s held check puts the copy back when the store's bytes dropped it (`paths.put` + `holds`
  again), `st.given_up |= skip.contains_key(&key)`, and the ask-suppression reads the map; `run()` at a build change removes the gave-up keys from the store and
  clears — the next build lays the span again. `Laid::Failed` is gone from the cut (kept for... `Cut(Vec<Sample>)` derives PartialEq — the tests compare).
- **t4807 rewritten, t4822 red first**: the seed at frame 50 lost at frame 39's position, 41 frames read, not one more, the new build asks once more (51); t4822 —
  "the last good frame answers" red on the old lines (frame 39 answered nothing), green after; the wand family 7 of 7. The helper renamed `wand_shown` (`wand` is
  the mask builder's name). Row 1265 — five cells, **open — the engine half landed**, the person's half waiting for 4.1/4.2/4.4/4.5. Task 4.3 ticked.

## W-1 — the `Laid::Cut` doc contradicts the code (fix before the merge, one line)

`Laid::Cut`'s doc says "kept in the gave-up set only (NOT in the store, NOT in the folder)" — the v1 leftover; the code and `lay`'s inline comment say the store
holds the stopgap FOR THIS BUILD (not in the folder) with a copy in the gave-up set. One line: "kept in the store for this build and copied into the gave-up set;
not in the folder — the next build lays the span again".

## W-2 — `lay_for`'s doc is stale (with the next touch)

`lay_for`'s doc still ends "`false` — `keep_going` stopped it, or a span's frame was not to be had, with spans left" — a cut no longer returns false. (The inner
`lay_found`'s doc was updated; the outer's was not.)

## W-3 — `WandPaths::remove` skips the ledger accounting (with the next touch)

`put` ends with `s.account.get_or_insert_with(…WandPaths…).set(b)`; `remove` subtracts the bytes and bumps the generation but never `set`s — between a build
change's stopgap removal and the next put, the ledger's `WandPaths` tenant is overstated. One line in `remove`: `s.account…set(s.bytes)`.

## (4) The export-laid stopgap — YES, a defect; the owner is the common gave-up set

**Your reading is right, and the probe of the sequence holds by the code**: the export's `lay_for` runs on its own thread with a LOCAL skip; `lay` on a cut puts the
stopgap into the SHARED `f.paths`; the pass's `look` sees it held (`holds(key, len)` true) with `given_up = skip.contains_key` false — the row says "lost at …";
`run()`'s removal loop reads `f.gave_up` — the export's key is not there → the stopgap survives builds; the span is not re-laid until the store's eviction drops it
(on a small project that is never). The spec scenario "the file whole — the row tracks, then is laid" does not hold in that window. Not an edge case I would wave
through: an export is a user action, and the sequence needs only an export started between a build change and the pass's wake.
- **Recommendation — the shared gave-up set owns the lifetime**: `lay`'s cut path inserts into `f.gave_up` itself (`f.gave_up.lock().insert(job.key, out.clone())`),
  so `run()`'s removal covers export-laid stopgaps too and the next build re-lays the span. The export's local skip map stays as its own bookkeeping. One look tweak
  makes the row's word consistent in the export-only window: `st.given_up |= skip.contains_key(&key)` → also fire when `f.gave_up.contains_key(&key)` (look has
  `&self`). Alternative (a stopgap flag on the store's entry) touches the entry shape and `holds` — wider; not recommended.
- The export showing the stopgap's picture ("KEPT … the picture is shown there") — agreed, not a dispute.
- The fix wants a test on the merged-tree sequence (export lays a cut → the build moves → the span is re-laid, the row tracks again) — with the next touch of the
  branch, before the person's half.

## Not verified — what a run would tell

The lost-fill's cost (a cut span counted whole — the row's "Tracking its region" for the ticks past the cut? the row rests by 1255's rule for given_up; a Cut span
now counts whole — what the row shows between the cut and the next build is the UI half 4.1/4.2); the stand r13 side is the orchestrator's.

## Re-check — the fix `3239dca0` (merged by the orchestrator's reading) — 2026-12-24, 22:22

**merge-ok `3239dca0`** — the five points, each read at the tip: W-1 `Laid::Cut`'s doc rewritten ("the stopgap is kept in the store for THIS build and copied into the
gave-up set; never in the folder — the next build lays the span again"); W-2 `lay_for`'s doc updated (a cut goes into the pass's gave-up set, the next build lays it
again); W-3 `WandPaths::remove` ends with `let b = s.bytes; …account…set(b)`; the case (4) — **the pass's set owns a stopgap's life**: `lay_for` holds
`self.gave_up` for the look alone and hands the same mutex to `lay_found` ("THE PASS'S SET OWNS A STOPGAP'S LIFE" — the comment names my (4)), `lay`/`look`/`lay_found`
untouched otherwise; the export's local map is gone. The locks do not nest (lay_for's guard drops after the look; `lay_found` locks the set itself on a Cut) — no
deadlock by reading. **t4841** — bare `WandFollow::default()` (no pass thread): the export lays, 41 frames, the stopgap answers frames 40–50 lost at the cut's
position, the SECOND `lay_for` re-asks nothing and the mask state says `given_up && laid` with `lost_at` = the cut — red on `a8b3fb0b` with the exact message, green
0.086 s. Her numbers: kt-engine whole 739/3sk, dist_guard 37/37, validate 80/80.

## Re-check — task 4.1 `29b4d02d` (the row's state words; NOT merging, four points) — 2026-12-24, 23:02

**Verdict: NOT merge-ok — W-1 confirmed by reading, the rest checked and added.**

- **W-1 confirmed.** The engine sets `given_up` and `lost_at` = the cut TOGETHER (`wand_follow.rs:350-356`); the "Lost at" block (`masks.rs:341-347`) reads
  `st.and_then(|s| s.lost_at)` with NO `given_up` guard, and the new "Stopped at" block is guarded by `given_up && lost_at` — a cut span shows **"Lost at T" AND
  "Stopped at T", both in the error style, both clickable to T**. The width measures ONE of each template (PCT 100, Lost timecode, Stopped timecode) — two lines in
  the narrow panel wrap (rule 3). My vote: **(b) now** — the "Lost at" line guarded by `!given_up` (after 4.3 `lost_at` implies `given_up`, and "Stopped at"
  supersedes it; keep the block alive for a future genuine `lost_at` WITHOUT the cut); **(a)** — the engine splitting `lost_at` (a genuine loss of tracking) from
  `stopped_at` (the cut) — is the right feature IF a row-level mid-span loss is ever wanted, its test first. Neither touches the 4.3 shared set's locks (MaskState's
  fields are plain; the deadlock question was re-locking the set inside `lay_found` — both options add none).
- **W-2 confirmed.** The memo key is `(font size, family, pixels-per-point)` — no language; the measured words are the catalogue's (translated lengths differ), and
  the mid-session switch (`prefs_window.rs:117` → `set_lang_ctx`) keeps the OLD language's width: narrow → the line wraps under Stopped/Lost, wide → not wrapped
  under the percentage (rule 3) until restart. The cure: the language in the key, or the memo cleared in `set_lang_ctx`; a test switching the language inside
  itself. The fps omission is fine: `format_timecode(Tick(0), fps)` is "00:00:00.000 F00" at any fps.
- **W-3 — my word: the line should sense.** The old hover was the whole row's width; the new is the greyed checkbox's rect, and the standing line "Stands still" in
  the reserved place is NOT sensed — a person hovers the STATE WORDS, not the small grey box. The masks.rs comment says "the hover keeps the long sentence" — the
  design's 4.1 words name the hover without fixing its area; this is a real shrink a person feels. My lean: the reserved-place line senses the hover too (the state
  is what the person points at); the design's owner decides. Not a blocker; with the next touch.
- **W-4 confirmed.** The static sits between `/// The label of a mask row …` and `pub fn row_label` (`masks.rs:17-23`) — row_label's doc glues to the static.
  Move the static above its own doc (or below `row_label`).
- **Check (1) — intended, as built.** The track branch's greyed switch carries the SAME probe name (`masks.row.{i}.follow`, `masks.rs:256-257`) as the live
  switch — a live scenario clicking a track wand's switch now finds the greyed box, and the click is inert (add_enabled false). That is the design's word (a
  track's wand has no switch to flip; the greyed switch is SHOWN), and the shared probe name lets a live scenario ASSERT the greyed state. Fine.
- **Check (2) — no reverse lock order in the tree.** `STATE_LINE_WIDTH`'s Mutex is taken at exactly ONE site (the memo block); nothing in the tree takes egui's
  lock and then ours — the reverse order does not occur. The harness deadlock of row 1268's cell was the measure under egui's `data_mut` directly (before the
  memo); the memo makes the measure once per (size, family, scale) — the FIRST measure still runs inside the frame, and the cell is honest about where the
  deadlock stood.
- Her numbers (kt-app whole 973 passed on her tree from `fceef282`, dist_guard 37/37, validate 80/80) — taken as hers.
