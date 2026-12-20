## Why

Found-defects 1049 and the review's A1 on `win-paths-folders` (`docs/reviews/win-paths-folders.md`, 2026-12-15).
Both are left by the fix of 1044 (the carry of an untitled project's cache on the first save):

- **A lane that still holds the untitled folder makes it again.** `Folder::write`, `append` and every owner that
  writes its own files go through `made()`, which creates the folder when it is not there; `mark()` writes the
  three marks and no `owner`. The folder comes back WITHOUT an `owner` file, and `sweep_untitled` takes a folder
  only when its `owner` opens and locks free — one without the file is "a folder just being made" at every start,
  and stays for good. Small (what one late lane writes), permanent, and by a race at every first save.
- **A removal the system still refuses is met in silence.** `carry` ends with `let _ = remove_dir_all(…)`; the
  folder stays until the next start's sweep, as the design chose — but the spec's own "Why" names the silence as
  part of the defect ("and nothing said so").

## What Changes

- **A forgotten folder makes nothing.** `Folder::forget` retires every open folder under the place that moves or
  goes: through a retired folder an entry write keeps nothing (as a job that began before a clear keeps nothing),
  `made()` refuses with a reason, and the stamps are not saved. A folder opened by its path afterwards is a new
  one, with an owner.
- **A refused removal is said.** When the system refuses the untitled folder's removal after the carry, one
  `CacheFolder` record of the trace names the folder and the system's answer; `kt-cli trace` prints the line.
- **Found by the class walk, fixed here (found-defects 1251):** a removal that took `owner` first left an untitled
  folder no sweep ever took. The sweep now takes an untitled folder without an owner whose name is an hour old.
- **Specs:** `media-index`'s requirement "A folder the program removes is let go first" gains the two rules and
  two scenarios (t4804, t4805).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `media-index`: the requirement "A folder the program removes is let go first" — a refusal is said in the
  trace; a forgotten folder makes nothing under its old name; an old untitled folder without an owner is swept.

## Impact

- `src/libs/kt-media/src/cache_folder.rs`: `Folder::forget` (retires), `write`, `append`, `made`, `save_stamps`
  (obey it), `carry` (the record), `sweep_untitled` (a folder without an owner by its name's age), one seam for
  tests (`refuse_removal_for_tests`); `src/scripts/capture-guard.py` lists t4805.
- `src/libs/kt-time/src/trace.rs`: one `CacheFolder.aux` value (`REMOVE_REFUSED`); `src/apps/kt-cli/src/trace_query.rs`
  prints it.
- Tests: t4804, t4805 and t4806 (`src/libs/kt-media/tests/cache_folder.rs`).
- `docs/found-defects.md`: rows 1049 and 1251 (open → fixed) and 1044 (its verdict says where a refusal is said).
