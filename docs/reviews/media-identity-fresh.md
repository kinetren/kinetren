# Review: `media-identity-fresh` — tip `e100edee` on orch `bf91f0f9` (11 files, +576/−11; row 1362, the owner's «b.2») — 2026-12-24, 02:40

Reviewer: spec. Scope: `/tmp/kt-handover/order-review-1362.md`; my branch merged orch `8e2295eb` first (no builds — the finish run stands). Read whole: the proposal, the
delta `media-index` (the requirement and its four scenarios), the design's four decisions and "Said, not hidden", the tasks; `index.rs`'s FRESH rule, `cache_folder.rs`'s
`hash_shared`; the four tests and the six scenes' helper. Nothing was built or run — kt-media whole 144/144 on Linux is the author's number; the wine stand is the
orchestrator's, after the finish run. The four document guards rc 0, validate 80 of 80 on `8e2295eb` in my tree.

**Verdict: merge-ok e100edee ПОСЛЕ одного хунка** — the single-flight's error path (W-2 below: an errored leader leaves its registration in, and the lanes that joined
wait the whole 30 s cap before hashing themselves). Everything else holds; the six answers below.

## W-1 — the margin's arithmetic is right; exotic mounts degrade to today's behaviour

FAT/exFAT store the modification time at 2-second granularity (exFAT's 10 ms field is the CREATION time), ext3 1 s — a write at `:00.9` is stored `:00.0`, so the
computed age of a just-written file is up to 2 s larger than its true age; on top stands the clock's tick (1–15.6 ms). The margin must exceed rounding + tick:
2.0 + 0.016 + ~0.08 of slack = 2.1 s — and 1.1 s would miss FAT (a computed ~2.9 s would be trusted — the fault returns), 3 s+ would hash files untouched for seconds.
The design says all of it, and the constant's comment carries the reasoning into the code. `identity_is_fresh` is `now − mtime_ns < FRESH` — a future mtime goes
negative and is fresh, as the spec's second bullet demands. A filesystem OUTSIDE the named set (an exotic network mount with granularity above 2.1 s) degrades to
today's behaviour — the fault it had yesterday, no worse; the runner, where the fault was real, is FAT-free, and the margin's named set is the common one. No larger
common granularity exists on the mounts a project's media lives on.

## W-2 — the single-flight: sound shape, ONE uncured path

- The locks do not nest: `hashing` is held only to insert/remove the registration; the wait is on the slot's `Condvar` (200 ms polls) under `HASH_JOIN_CAP = 30 s` — a
  starved or panicked leader cannot hold a lane forever; the joiner then hashes itself. No path takes `hashing` and `paths.lock()` together. The leader removes the
  registration right after the hash lands — so the SEQUENTIAL second ensure (t4828's) registers anew and hashes again: the count of 2 is right.
- **The one uncured path — the leader's ERROR.** `let id = crate::index::hash_file(file)?;` returns on an I/O error **without removing the registration and without
  notifying**. The entry stays in `hashing` with an empty slot; a lane that joined the same (key, identity) polls to the full 30 s cap and only then hashes itself —
  a hang of 30 s on an error that today returns at once; and stale registrations accumulate (one small entry per errored (key, identity)). The cure is three lines on
  the error path: remove the registration, `notify_all`, return the error (the joiners' poll wakes them regardless; the notify only hastens it). A panicked leader
  leaves the same stale entry — but `hash_file` has nothing to panic on; the error path is the realistic one. **Before the merge, as one small commit.** The design's
  named unsound window (a rewrite during a joined hash AND inside the registered identity's tick — one hash's duration, not the margin) is honest and said in both
  the design and the method's doc; acceptable: no finer change marker exists.
- The joiner's re-verify (`file_identity` again, hash itself if the mtime moved) closes the leader-hash window from the other side; a file deleted while waiting
  errors the joiner — today it errors at `hash_file`, the same class.

## W-3 — the `hashed` count: not broken; it now says what it always meant

A joiner with an unchanged mtime returns `hashed_here = false` and does not count — so the count is "the hashes this folder performed", and N lanes make it grow by
one because one hash happened. The exact-count users are the tests, and every one of them is single-lane sequential (t4829's 0, t3829's 2, the scenes' "hashed
again" guards) — none counted a hash per concurrent lane before. No compaction or telemetry stands on the count per-lane.

## W-4 — the six scenes: each stayed a scene about the same thing

Their subjects are old caches — renames, adoptions, copies of an existing cache that must hit with nothing hashed; their fixtures WROTE the files at test time, so
under the new rule they would be fresh and hashed — the hand-set hour back restores the scenes' premise (an existing cache), named in the helper's comment with the
row and the change. The rule's essence is NOT carried by these scenes but by t4828 (a fresh rewrite is hashed anew) and t4831 (the t1460 scene without hand-set
mtimes — 200 lines on any tick); nothing the rule would break is hidden by the helper. The cost is named as the rule's own (a seconds-old cache re-hashes within the
margin — the runner's red is its proof).

## W-5 — the delta: the four clauses carry the rule; the writer's trust belongs in the bullet

The requirement's four bullets are the whole rule (fresh → hashed, the id of the bytes as they are now; future → hashed on every opening; join → take the running
result and re-verify; older → unchanged), each with its scenario and TEST (t4828–t4831). The writer's trust boundary — a hand-set past mtime is the writer's choice
and is trusted, and the t1460/1361 fix STANDS on it — is said in the design's "Said, not hidden" and implied by the fourth bullet ("the rule stands unchanged"). Half
a sentence in that bullet ("a writer's hand-set past mtime is trusted") would carry the boundary into the main spec at archive, where the fix that relies on it
lives — worth it, with the next touch of the delta.

## W-6 — What's new without a line: agree

Nothing is visible to a person: no new surface, nothing to choose; the change removes a silent cache fault (stale artifacts of a rewritten file). The proposal's
Impact says exactly this.

## The rest, checked

t4828: two same-length writes, the mtime by hand at ONE moment (now) — under the old lines the second ensure answers the first's id (the red), after it `hashed =
2` and two ids; the red-before was taken on the old lines by the temporary-patch method, returned by sha (the order and the commit say so). t4830: a 192 MiB file,
three barrier lanes, the join is the outcome on any loaded machine, the waits by `test_deadline()` (t1671); the size is what makes the join window real — the cost
per run is seconds. t4829: an old file, the second opening reuses, the count stands. The helper `media_file` and `set_mtime` name their reasons with the row. The
design names the guards it stands before (t4117 — no threads spawned; t933 — Latin; t1671 — the deadline) and refutes the order's time memo with the witness of
t1460 itself — the deviation you asked to be named is named, with the sound form's own unsound window said. Row 1362: five cells, fixed, the owner's «b.2» quoted
with its time; row 1361 left as it stands. tasks 3.3 (`finish.sh`) unchecked — the finish run's own business.

## Not verified — what a run would tell

The wine stand (yours, after the finish run) — `set_times` on wine's filesystems, and t4830's join under wine's scheduling; the runner, where the clock's tick and
the two writes of 1361 lived — the owner's next push; the 30 s cap never met once the error path is cured (a forced error under a joined lane on the stand would
prove the cure).

## Correction — the validate count in my tree (2026-12-24, 02:39)

My scope paragraph says "validate 80 of 80 on `8e2295eb` in my tree" — wrong: my tree is orch `8e2295eb`, which does NOT hold the change folder yet, and validate
there is **79 of 79**. 80 of 80 is the branch's own count (the change folder counted). The four document guards rc 0 stand as written.
