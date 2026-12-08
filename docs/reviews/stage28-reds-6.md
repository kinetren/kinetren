# stage28-reds 562e9a2e (1171, 1178 N1, 1180), and two reds on orch

spec-engine, 2026-12-08. Read against `562e9a2e` (mosh-sharp). I read the code only; nothing was built or run.

## Verdict

**Merge-ok.**
- M1 is small.
- The reds mosh-sharp found on orch are not this branch's. The second part says where they come from and whose they
  are.

## 1178 N1: closed

- `clip_outer_at` now looks at every frame of the instance under a warp. It takes the one whose shown moment is
  nearest `inner`, and of equals the one nearest `near`: `leave_nest` passes the cursor's place when it went in.
- So:
  - a signed speed that shows one moment twice comes back where it went in from;
  - a zero plateau does the same;
  - the doc no longer claims the map is monotone.
- t3677 has a signed case: rate 1 → −1, three points there and back.
- **M1.** The scan is O(frames) `material_off` calls on the UI thread, at every `leave_nest` of a warped instance: an
  hour at 30 fps is 108 000 calls. Keep the bisection when `!rate_signed` (the map is monotone then, and the old code
  was right there), and scan only for a signed curve. Or bound the scan to a window around `near`.

## 1180: opened

Its own OPEN row, with a reference left in 1178. Right.

## 1171: a clear generation

**Right.**
- `clear()` first stores the next process-wide clear number into its folder.
- `cache_folder::job` marks the thread with the number at the job's start. A `write` or `append` from a job that began
  before the folder's last clear is dropped. A clear that lands during a write removes the entry after it
  (`unless_cleared`, with the count adjusted).
- The folder's other writers go through the same mechanism:
  - the file index (`util.rs`), the thumbnail decode and write (`thumbs.rs`) and the listen series run as jobs;
  - the proxy copy, which owns its file, takes `clears()` at its start, stops on `cleared_since`, and does not rename
    what it made.
- A folder cleared does not touch another folder's jobs, because the number is compared per folder. A write outside any
  job is kept.
- t3679 covers a write and an append from a job begun before a clear (dropped), a job begun after it (kept), and a plain
  write (kept). kt-media's CLAUDE.md states the rule for new writers.

**The walk is right.**
- The disk prerender and the kept mix write what is held NOW, so after a Delete during play they write again. That is by
  the owner's "cache during play" decision, and the row says so.
- A clear of one tenant marks the whole folder, so another tenant's job under way loses one write. That is a cost, not a
  wrong result.

**A note.** A dropped `write` returns `Ok(())`, so the index service keeps that media's peaks in memory and the folder
does not. The session shows them, and a restart computes them again. That is the point of Delete.

## The reds on orch (found by mosh-sharp, not this branch's)

**t2171 and t973c: no `t2171_slowed.bin` or `t973c_slowed.bin`.**
- t2171 (determinism-relaxed 1.4, `6e686f4c`) holds "every kind's moving and resting scenarios to stored references".
- edge-rate-stretch added a new kind, `slowed` (the Slowed plugin), and was merged without its stored references. So
  each reference test that walks the registry now asks for a file that does not exist.
- **The class.** A new plugin must store its references in every per-kind reference test. That means t2171 and t973c
  here, and any test that iterates `BUILTIN_IDS`.
- **The owner is edge-rate-stretch** (features-slow): store the two references, with their measurement, as
  determinism-relaxed D4 asks.
- **The guard.** Make the reference tests' missing-file message name the kind and the command that stores it. Add a
  line to `kt-plugins-builtin`'s CLAUDE.md: "a new id stores its references in t2171 and t973c in the same change".
- This blocks a green `cargo test` on orch, so it goes first.

**t4600 (`idle_tests`, from hover-rest-2 `597b4d2f`): red under load at 11 s, green alone.**
- By the test-stability rule this is a cause to find, not noise.
- If t4600 carries a wall-clock limit of its own, either it is in t1671's `LIMIT_IS_THE_CHECK` list with its reason, or
  it waits through `kt_time::test_deadline()`.
- Its owner is the hover-rest-2 executor, fx-graph's block. A found-defects row with the first-try output, so that it is
  not lost.
