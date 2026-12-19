# Design

Deltas only. The carry, its order and the owner lock are `openspec/specs/media-index/design.md`'s ("A folder the
program removes is let go first").

## D1. The refusal is a record of the trace, not a warning (the review's A1)

- **What a person loses by the refusal: nothing.** The cache is in the new folder; the old one goes at the next
  start's sweep. The index lane's errors are shown as "the media index could not be opened: …" (`k::msg::INDEX_FAILED`),
  which would be false here. So the answer goes where the program keeps what happened: one `CacheFolder` record,
  `aux` = `REMOVE_REFUSED`, `id` = the folder's name, `b` = the system's answer (its error code; 0 when it has
  none). `kt-cli trace` prints it in the cache folder's block, with what happens next ("it goes at the next start").
- **The seam.** The refusals need a handle another process holds, or a parent that takes no change — which root
  ignores, and the CI's containers run as root. `refuse_removal_for_tests(folder)` makes `carry` answer the removal
  of that folder as refused without a call (code 0): t4805 holds on every system. By name, so that a neighbour's
  carry of another folder in a shared process does not spend it. The test reads the process's trace: it is in the
  capture guard's list (`scripts/capture-guard.py`), finding its record by its own aux and its folder's name.

## D2. A forgotten folder makes nothing (found-defects 1049)

- **The rule.** `Folder::forget(dir)` — called by the carry for the untitled folder that moves — retires every
  open folder at or under `dir`. A retired folder: `write` and `append` answer `Ok(())` and keep nothing, as a job
  that began before a clear does (an owner takes it as "not kept"); `made()` answers an error ("the cache folder
  moved or was removed"), so an owner that writes its own files (the index's paths map, a copy, a reel) stops
  before it opens anything; `save_stamps` writes nothing. Reads and removals are not touched: there is nothing to
  read, and a removal of what the system left is the sweep's business.
- **Why refuse, and not make `owner` again in `made()`.** Nothing should be made under a name whose place moved:
  what a late lane would write there is lost to the project anyway. A folder opened by its path AFTER the carry
  (`Folder::open` of the old place) is a new folder and is made whole, with an owner — as the next untitled
  project's is (t3838's last lines).
- **Who calls `Folder::forget`.** The carry (the untitled folder that moves); tests that want a folder "not open
  here". Nothing else in the program.

## Class walk — "a folder forgotten while a lane still holds it"

| Place | Before | Here |
|---|---|---|
| `Folder::write`, `append` | `made()` created the folder again, without an owner | keep nothing through a retired folder |
| owners' own files (`index.rs` `note`, `compact`; `copy.rs`; reels) | `made()` then their own open | `made()` refuses; nothing is opened |
| `save_stamps` | wrote the ledger into the folder if it was there | writes nothing through a retired folder |
| `Folder::open` of the old place after the carry | a new folder with an owner | unchanged |
| the person's Delete of a titled folder while the program runs | the next write makes the folder again (with its marks) | unchanged: the design's choice ("a folder the person deleted is made again by the next write") |
| a partial removal that took `owner` first (Windows) | the folder stays without an owner: no sweep takes it | the sweep takes a folder without an owner whose name is an hour old (D3; found-defects 1251) |

## D3. A folder without an owner is "just being made" only while its name is young (found-defects 1251)

- **Found by D2's class walk.** `carry`'s removal takes what it can before a handle refuses it, and the order of
  a folder's entries is the system's: `owner` may go first and the folder stay with the rest. `sweep_untitled`
  took a folder only when its `owner` opened and locked free, so that folder stayed for good.
- **The rule.** The name of an untitled folder carries the moment it was made (`untitled-<pid>-<ms>`,
  `untitled()`). Without an `owner`, a folder named more than an hour ago (`OWNERLESS_STAYS`) is no folder being
  made and the sweep takes it; a younger one stays, as before; a name of another shape stays too.
- **Why not make `carry` remove `owner` last.** `remove_dir_all`'s order is the system's; to rule it the carry
  would walk the folder itself. The sweep's rule closes every way such a folder is left — a removal refused in
  the middle by any path, a folder copied by hand without its owner.
- **The test**, t4806: a folder named two hours ago without an owner goes at a sweep; one named a minute ago
  stays. Red on the code before: both stayed.

## Rejected

- **A notice in the status bar.** The person loses nothing; words would make them look for a loss (D1).
- **`made()` makes `owner` again for `Place::Untitled`.** It keeps a folder alive that the project left (D2).

## Not verified

- Built and run on the host (2026-12-17, branch `follow-ups-s28`): t4804, t4805 and t4806 red on the old code,
  green after; the whole of kt-media 140 of 140; the whole of kt-app 960 of 960; the Windows type-check green.
- The refusal by a real handle on Windows: t4805 stages it by a seam (D1); the wine run is the orchestrator's and
  shows the seam's path under Windows' file rules (the folder stays, the record is made), with the owner lock's
  rules in t3838 and t4806.
