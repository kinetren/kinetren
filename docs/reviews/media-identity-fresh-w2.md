# Review: the W-2 hunk and the t4832 fix — `media-identity-fresh` tip `a5e45228` (`629de052` ← `b5da3af7` ← `a5e45228` on `fd8014cd`) — 2026-12-24, 04:02

Reviewer: spec. Scope: the order of 04:00; the three commits read whole, `hash_shared`'s final form traced through both exit paths and both arrival windows. Nothing
was built or run — the author's run of 03:48–03:49 on the tip (t4832 green 0.006 s after her own three names fell to compilation and were fixed; the filter t4828–
t4833, t1460, t3829: 8 of 8; kt-media whole 146 passed, 1 skipped, 27.1 s; guards rc 0, validate 80/80) is her number, and the orchestrator's wine stand follows. The
four document guards rc 0 in my tree.

**Verdict: merge-ok a5e45228** — the whole branch to the tip. **Your question — the `done` flag is not dead weight; keep it: it is load-bearing twice.** The truth
commit's mechanism is accepted and is sharper than my W-2's wording; one word (W-A) on t4833's second bound.

## The W-2 hunk (`629de052`) — the cure as ordered, in the right order

The leader no longer leaves its registration behind: `let hashed = hash_file(file)` — the result captured, no `?`; then `done.store(true)` → `remove(&(key, ident))`
→ and only then the match: Ok — `*got = Some(id)`, notify, `Ok((id, true))`; Err — `drop(got)`, notify, the error returned. The removal before the wake in BOTH
paths, so no lane ever sees a ghost entry; the waiters' loop exits on `done` and hashes on its own. The design and the method's doc say the panic of the hash is not
guarded — nothing there to panic with, and a guard would duplicate the release path; named, as I asked. t4833: a directory stands at the media path (metadata
answers, the hash errs), two barrier lanes, both must return within `test_deadline()`, and the third ensure must not join a ghost and hang for the cap.

## The truth commit (`a5e45228`) — the mechanism said right, and accepted

The design now tells the truth the author's run exposed: the first cut's bare `?` made the registration a LEAK (every erroring identity left an entry forever), and
its waiters were never woken — later lanes led themselves (the slot was empty, the loop's condition false), so the condvar loop of the first cut was dead code and
the cap-long poll stood only for the lanes already blocked on the slot; my W-2's wording ("joined lanes poll 30 s") named the second half, and the observable is the
folder's in-flight count. t4833 asserts it directly: `in_flight_for_tests() == 0` after the error ("the errored leader's registration stayed in the folder"), then
the next ensure errs at once. The direct assert is better than my timing-shaped ask. The `set_mtime_epoch` and `MediaEntryStatus` paths of t4832 are the author's
own compilation fixes, before the run. b5da3af7 is my place on t4832 taken exactly (both lines `db.folder().hashed_for_tests()`), task 2.5's text says its first
run waited for the word.

## Your question — keep the `done` flag: it is load-bearing twice

1. **The error path's joiner.** A lane that blocked on the slot while the leader hashed acquires the slot after the leader's `drop(got)`: it sees `None`, and
   without `done` it would enter the wait loop and poll to the whole cap — nobody will ever fill that slot (the registration is removed). `done` is what takes it
   out at once.
2. **The detached-entry window.** The registration is removed BEFORE the leader's exit. A lane that cloned the entry before the removal and acquires the slot after
   it sees `None` on a DETACHED entry; without `done` it would lead that detached entry — set its slot, notify nobody, and its own `remove(&(key, ident))` could
   remove a NEW registration another lane just made. `done` closes the window: the lane skips the leader branch and hashes on its own.

So the flag is the mechanism, not weight; the design's decision 3 now says the whole of it.

## W-A — a word

t4833's third ensure asserts `started.elapsed() < 5 s` — a bound by the clock beside the `test_deadline()` bound the lanes above already carry. The deadline assert
catches the hang; the 5 s adds a flake surface on a loaded machine for an error path that touches only metadata and a failed open. Keep the deadline, drop the 5 s
(or make it a print) — with the next touch of the test.

## Checked

The sharing still works: the leader holds the slot guard through its hash, so a joiner blocks on the mutex, then sees `Some`, takes it, and re-verifies the mtime —
t4830 stands. The counts: only a lane that hashed counts (`hashed_here`), one hash one count. The design's decision 3, the tasks' 2.6, and the method's doc all tell
the same story as the code. Row 1362 unchanged since the 02:39 verdict.

## Not verified — what a run would tell

The orchestrator's wine stand (t4828–t4833, t1460, t3829 on `a5e45228`) — running; the runner — the owner's next push; the forced-error cure under a truly joined
lane (t4833 is the proof by construction, a stand run of it beside a real hash would be the direct one).
