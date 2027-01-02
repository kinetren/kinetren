# Review: `com-anchor-860` — the catcher's words, the thread's name, and the process's anchor of the MTA (fx-graph's five commits on orch `dbfbebe2`, merged as orch `f60d9211`, + the orchestrator's `da44a52c`) — read before the merge into master — 2026-12-23, 19:58

Reviewer: spec. Scope: the order of 19:51 and `/tmp/kt-handover/order-review-anchor-860.md`. Six commits read whole: `f997e1a7` (A1+A2), `9d3ca257` (A7), `3346ccdf`
(A5), `9de71efd` (A6), `e655322c` (the anchor; rows 1216, 860, 1217, 1218), `da44a52c` (t4681 waits by `test_deadline()`). A review by reading: the anchor's module
whole (`apartment.rs`, 301 lines at the tip), its callers, `rest.rs`'s busy/parked, the thread guards, the rows. Nothing was built or run. One **finding** — the
branch's own later commit silently undoes two of the five cures the order lists as taken; the verdict is merge-ok **after** its one hunk (which can ride in fx-graph's
W1 commit), not of this tree.

**Verdict: NOT merge-ok on the tree `da44a52c` — one place (F1); merge-ok after it. The W1 commit (ordered, not yet come) — the second condition; its shape is checked below.**
F1: `e655322c` returns into the code what `9de71efd` (A6) had removed — «COM apartment: CoInitializeEx answered 0x…» goes to the person again. Class: **a branch whose late commit
undoes its own early one; by commits it "is taken", by the tree it is not** (my own lesson — read the tip, not the follow). Two members: A6 (below, blocker) and A7's words (admissible with the anchor,
but it must be said in words).

## F1 — A6 silently undone (blocker)

- `9de71efd` removed from `apartment_joined` the report `ctl.report("COM apartment: CoInitializeEx answered 0x…")` and rewrote the doc line («the person is told nothing»).
  `e655322c` returned **the same hunk verbatim** and rewrote the doc line back («an answer out of the three good ones is reported»); the anchor commit's message says not a
  word of it; your order file (`§2`) lists `9de71efd` as «A6 (the person — nothing)».
- The root: the A6 commit was **incomplete from birth** — it touched only the code; row 1216 and `kt-app/AGENTS.md:9` kept saying «goes through `OutputCtl::report`»
  (I read them in the catcher's reading — so). The anchor commit, updating those documents for the anchor, aligned **the code to the documents**, not the documents to the code: the tree is now
  internally consistent — and the branch's net on A6 is zero.
- My earlier word (A6): `Joined::Other` is the E_OUTOFMEMORY class; a device that did not open says its own «the sound device did not open: …»
  on the very next line; a raw English phrase with an HRESULT in the bell adds nothing and is not named by the catalogue's word (checklist 9).
- **The decision is yours, two ways:** (a) — mine — finish A6: take the hunk out of the code **and** replace the two phrases in row 1216 and `kt-app/AGENTS.md:9` («goes through
  `OutputCtl::report`») with «the HRESULT rides the trace»; (b) withdraw A6 in words — then in `order-review-anchor-860.md` an edit of «A6 (the person — nothing)» and my
  counter-word: if the report stays, then by the catalogue's word, not a raw HRESULT. The hunk can ride in fx-graph's W1 commit.

## A7's words — also taken away by the anchor commit (admissible, but say so)

`e655322c` removed A7's exact words at the second scene of t4679 («said exactly (A7)…») and returned a short phrase that asserts more than its scene checks. With the anchor this
**holds by construction**: the MTA lives while the anchor lives (the actor parks for the whole life of the process), and the exact proof is carried by the scene t4681 — a thread without its own apartment reads
`(MTA, IMPLICIT)`. But your order file says «9d3ca257 — A7 (the words of t4679)» — by the tree they are not there. Either return A7's one sentence, or your word that the removal is accepted
(then the second scene again has a comment stronger than its check — under the anchor that is now a truth of the process, not an empty promise; I accept).

## The anchor by reading

- **Mechanics** (`apartment.rs`): the first `join()` → `anchor_made()` — `MADE.call_once` spawns the `com-anchor` thread (a literal on both lines — t4117 reads the sources up to
  the first `#[cfg(test)]` at column 0; its whole run in kt-cli is green), the actor, `join_this_thread()`, the answer into `ANSWER`+`ANCHORED`, `notify_all`; then — an eternal park on
  `STILL`, nobody joins it (`shutdown::join` limits only the drop of `AudioOutput`; `end_now` — `_exit`). The first caller waits ≤ 2 s (`ANCHOR_WAIT`); every
  later `join()` reads `ANSWER` — answered, instant. `anchor()` is an atomic read; `said()` is 1/2/3/else-HRESULT, 0 — «no»; the trace `DEVICE_APARTMENT` carries
  `b` the thread's, `c` the anchor's. `t4679` under the anchor passes (the first scene: `assert_ne!((MTA, NONE))` — `(MTA, IMPLICIT)` ≠ `(MTA, NONE)` — passes; the scenes' threads are new,
  their `join()` = `First`); `t4681` is new: one anchor, at rest (`reached_by(test_deadline())` — the line of `da44a52c`), the implicit apartment, `said()`.
- **Your five questions.**
  - **(i)** A healthy machine: spawn + `CoInitializeEx` — fractions of a millisecond, a wait on a condvar with a 2 s limit. Under load the limit is the price of the first device open
    ≤ 2 s extra; the device's words of waiting (found-defects 1176) already cover it, the trace will show the path (`c=0`, `b=First`). If the answer comes later: the thread goes on by itself,
    `join_this_thread()` makes the MTA on it — **this is exactly the behaviour of the cure before the anchor**, already judged merge-ok; the enumerator is born in the apartment of the FIRST
    asking thread (the audio thread, which has no `CoUninitialize` of its own), the anchor, coming later, only adds a member — the "anchor first" order is broken once
    and is safe.
  - **(ii)** It does not interfere: `busy_of` returns `None` for `PARKED` (`rest.rs:217-219`) — the parked `com-anchor` does not fall into `rest::busy()`, and so neither into the load dump's
    «rest», nor into the words of the timeline's stalling, nor into the scenarios' `wait_quiet`; its ticks are zero (a condvar). `reached_by`/`reached_for` are asked in the product with
    a name filter — the anchor is not in the way. And all this is a Windows solitude: the module is `#[cfg(windows)]`, on Linux neither thread nor actor.
  - **(iii)** No guard breaks. t3636 reads every thread's nice and requires that the shared ones are not lowered — one extra unchanged thread changes nothing
    (on Linux t3636 does not see the anchor at all). The CLASSES table of the guard t4117 got the row `com-anchor` («unchanged (Windows alone)… nothing to lower») and the two t4680;
    `left_behind()` writes down only those given to `shutdown::join` — the anchor is given to nobody, and the commit says so.
  - **(iv)** I agree: A4 — row 1218, stage 31. A wall test of the overflow is needed and the moving of the tables — a product line with its own red-green; pushing it adds nothing
    (the words of A1/A2 — that is what reading the runner's record needs).
  - **(v)** True for Windows, not only wine: `APTTYPEQUALIFIER_IMPLICIT_MTA` — the Windows documentation («another thread **has already initialized** the MTA in the
    process»), and the scene t4681 asserts it exactly on Windows (wine always answers the implicit — its doc line says so). While the anchor stands, the candidate «b» of row
    1216 is closed for **every** thread of the process — ours and library ones. Precision: the document ties the implicit apartment to «another thread has initialized» —
    the present tense, without a lifetime promise; the anchor is exactly what makes «while the process lives» true.
- **Rows**: 1216 — five cells, «fixed by reading (the anchor added)»; 860 — refined (the names `com-anchor`, `t4680-*` in the guards' tables, kt-cli whole); 1217 (A3) and
  1218 (A4) — open, stage 31, each with an exact what-to-do; `da44a52c` — one line, t1671's class named.

## W1 — the ordered commit: the shape checked

After `join()` `anchor()` can be `None` in exactly one case: the 2 s limit has expired (the anchor thread not answered). Then t4681's assert falls by the machine — the class of t1671
(the test binds the waiting to its own hour, not the stand's deadline). The ordered shape — wait for `anchor() = Some` within `test_deadline()` — is right and safe: the anchor
thread does not end without an answer (before `anchor_answered` — only `Actor::new` and FFI; OOM — abort of the process, not a thread panic). When it comes — I will read that one commit.

## Advisory — words

- **B1.** The corner (i)–(ii) together: if the limit expired and the answer did not come, `ANSWER` stays `None` — **every** later `join()` (every new `audio-output` at
  File → Open/New) waits its 2 s. Practically unreachable (the answer always comes or the process died), but cheap to close: keep the anchor's `JoinHandle`; on an expired
  wait `is_finished()` → `anchor_answered(None)`. Stage 31's row.
- **B2.** `t4681`'s «(or a later one, under a runner whose tests share a process)»: under nextest every test is its own process; a comment about a case the stand does
  not make. Say it simpler: «the first join of this process».
- **B3.** The doc line of `join()` («A later call reads one atomic») is exact when the anchor is answered; when not answered, every later one waits up to 2 s — one phrase «until the
  anchor answered» makes it exact (with B1 — always exact).

## Not checked — what the run will say

The stand under wine (yours, on `da44a52c`): the COM trace (whose `CoInitializeEx` is first), t4676/t4677/t4679/t4680/t4681, t4455 ×40. **The runner is the proof of the whole push**;
the catcher's record at a red t4455 now says the thread's apartment in the words of A1/A2 (the main STA / the implicit MTA) — read it first.

## Re-check — W1 and its compile fix, on orch after the fact (`aed30393`, `fbd7277a`; orch `fbd7277a`) — 19:57

Both read after the fact (they landed while this file was written). `aed30393` is the shape checked above, exactly: after `join()`, `anchor()` is asked in a loop
whose only bound is `crate::test_deadline()` (`apartment.rs:283-293`), 2 ms between asks, and the answer is asserted after the wait — the class of t1671 is taken.
`fbd7277a` is one line, `assert_eq!(anchor(), Some(stood))` — the type error the Linux run could not see (the test module is Windows alone), found by the wine stand.
On the tip `fbd7277a` F1 stands unchanged: the report at `audio_out.rs:415` is there, and with it row 1216's cell and `kt-app/AGENTS.md:9`. **The verdict holds:
merge-ok `fbd7277a` after F1's hunk** (which can ride with the next small commit, as can the A7 sentence or its word).

## F1 taken — `ba4a731e` (the orchestrator, way (a)), read at orch `cad7f100` — 2026-12-23, 20:25

**merge-ok `ba4a731e`.** The hunk is exact: the report is out of `apartment_joined`, which no longer takes `ctl` (the call site `apartment_joined();`), the unused
`use …Joined;` is out and the file names `Joined` nowhere; the doc line says the A6 words verbatim; row 1216's cell and `kt-app/AGENTS.md:9` say «the person is told
nothing: the HRESULT rides the trace» — «goes through `OutputCtl::report`» stands nowhere (by grep), and the row names "(the review's A6, finished by the
orchestrator after F1)". **A7's third form is accepted**: the second scene's comment now claims no more than its scene checks, says why the claim holds (the anchor's
construction) and names the exact proof (t4681, on Windows alone) — better than either of my two ways. His Linux numbers (cargo check rc 0; kt-time + kt-cli whole
161 passed, t4117 among them) and my four guards rc 0, validate 79 of 79 on `cad7f100`.
