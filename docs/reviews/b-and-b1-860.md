# Review: (B) + B1 of the catcher — `com-anchor-860` tip `a46d28dd` = orch `c83f794a` + `fba4711a`, `6a71f60d`, `a46d28dd` (in orch `794047e6`) — 2026-12-23, 23:20

Reviewer: spec. Scope: the order of 23:15, its first item. Three commits read whole: the record's last line from std and t4682 (`fba4711a`), the B1 compile fix and the
first t4117 row (`6a71f60d`), the second t4117 row (`a46d28dd`). A review by reading: both files' final form at `794047e6`, row 1219, the t4117 tables. Nothing was
built or run. The four document guards rc 0 and validate 79 of 79 on `794047e6` in my tree.

**Verdict: merge-ok a46d28dd** (in orch `794047e6`). (B) and B1 hold by reading, and the record's last line is built the safe way. **Your nextest observation is
right** — the sentence is inverted (W1 below, a word). The Windows answer on `Joined::First` is **yes, documented** (W2 below). Two more words (W3, W4).

## (B) — the record's last line is the thread's name from std

- **Placement** (`fault.rs:1330-1336`): the `note` stands **after `foot`**, and only the tail can lose itself — the comment is honest about why: on a thread that is
  not std's the first read of `thread::current()` initializes the storage's key, one small allocation, and a fault with the heap's lock held could stand here. The
  head's name keeps its table (`thread_name`); the two names meet in the record as "(its name is not written yet)" beside the std name — t4682's scene makes them
  differ on purpose (the hand parks once, the dying thread never parks).
- **t4682** — Windows, `#[ignore]`, by hand with the variable, as t4678: a thread named `t4682-never-parks` dies by a read through null; its stderr must carry the
  name on the record's last line. Its hand actor `t4682-hand` parks once — both names are in the t4117 tables (`6a71f60d`, `a46d28dd`), and kt-cli whole (123 passed)
  holds them.
- **Row 1219** — five cells, fixed, the class "a thread's name rides with the thread, not with its parks"; the head names the catcher's table, the tail — std's.

## B1 — the anchor that ended without answering answers `None` once

- `ANCHOR_THREAD: Mutex<Option<JoinHandle<()>>>` (`apartment.rs:121-123`); on `Ok(handle)` the handle is kept, on spawn failure `anchor_answered(None)` as before.
  After a **timed-out** wait (`apartment.rs:152-164`): if the answer is still `None` and the handle `is_finished()` — `anchor_answered(None)` once, `*answer =
  Some(None)`, and no later `join()` waits `ANCHOR_WAIT` again. The E0308 fix is `6a71f60d`'s (`*answer`, the guard was assigned before) — Windows-only, found before
  any stand.
- **The doc lines say it true** (`:107-109`): "A later call reads one atomic — when the anchor answered; while it has not (up to `ANCHOR_WAIT`), it waits beside the
  first one."

## The orchestrator's two questions

- **W1 — the nextest sentence is inverted; you are right.** `apartment.rs:283-285` now says "nextest runs the tests of one binary in one process: this test, t4679
  and t4676/77 share it". nextest's own headline is the opposite: **each test runs in its own process**; the shared process is libtest's (`cargo test`). My B2
  ("under a runner whose tests share a process") was taken the wrong way round. The comment matters for nothing in the code — the anchor is made once per process
  under either runner, and `stood` accepts `First|Again` — but say it straight: "nextest runs each test in its own process, so this process's anchor is this test's
  own; under a runner that shares one process (libtest, `cargo test`), whichever test runs first makes the anchor". One word; can ride with the next small commit.
- **W2 — `join() == Joined::First` for a new thread entering an existing MTA: yes, documented.** `CoInitializeEx`'s answers are per-thread: "Multiple calls to
  **CoInitializeEx by the same thread** are allowed… but subsequent valid calls return S_FALSE"; S_OK — "The COM library was initialized successfully **on this
  thread**"; S_FALSE — "already initialized **on this thread**" (Microsoft Learn, the page quoted verbatim in `docs/reviews/fault-record-860.md`). The apartment
  existing changes nothing for a new thread: it joins the standing MTA and gets S_OK; S_FALSE is the same thread's repeat; `RPC_E_CHANGED_MODE` is this thread's mode
  conflict. So if t4681/t4679 are among the runner's reds, this assumption is not the place — the record's apartment line (A1/A2's words) and the frames will say
  where.

## Words

- **W3.** `anchor_made`'s single wait: a condvar may wake spuriously with `timed_out() == false` and the answer still `None` — the function then returns `None`
  without B1's check, and a later `join()` waits its `ANCHOR_WAIT` again. Rare, harmless (the caller joins itself, as designed), and the next waiter's timeout will
  catch `is_finished()`. If you want it exact, the wait is a loop: `while answer.is_none() { let (g, t) = ANSWERED.wait_timeout(answer, ANCHOR_WAIT)…; if
  t.timed_out() { break; } }` — then B1's block sits after the loop and the doc line "waits beside the first one" stays true. A row or a word, your pick.
- **W4.** `fault.rs:1335-1336`: `let _ = super::note(…)` — the `let _ =` is on its own line from the call; rustfmt's shape, no meaning. No action.

## Not verified — what a run would tell

t4682's own run (by hand, with the variable) — the author ran it once; the record's last line under wine says the std name (the stand's trace 5/5). On the runner,
if a death comes back, the last line now names a never-parking thread without a park.

## Re-check — W1 and W3 taken by `baec3d40` (in orch `326ce55d`) — 2026-12-23, 23:26

**merge-ok `baec3d40`.** The comment of t4681 says it straight (nextest: each test its own process, this process's anchor this test's own; libtest, `cargo test`: whichever
test runs first makes the anchor). `anchor_made` waits in a loop — `while answer.is_none() && !timed_out`, `timed_out = waited.timed_out()` — so `None` comes only after
the wait ran out, and B1's block sits after the loop, keyed on `timed_out` (a spurious wakeup restarts the wait, as my W3 sketch did; the doc line's "up to
`ANCHOR_WAIT`" reads as per-wait now — true). His numbers: kt-time 38/38 Linux, kt-cli whole 123, his wine 5/5 twice; his stand on the commit: kt-time 5/5, t4455 20/20,
the trace 5/5. My guards on `326ce55d`: rc 0, validate 79 of 79.
