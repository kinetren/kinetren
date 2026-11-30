# Design: project-scale

> DESIGN ONLY, revision 2 (spec-engine, 2026-11-30, base orch `de970e81`). Revision 1 (2026-11-20) asked Q70/Q71. The owner
> answered Q71 (a) and Q70 (b) "and a streaming format", with breaking changes welcome. D2–D5 are new; D1 is kept, D6–D9
> are rewritten.

## Context

- **`.kt` today** (`src/libs/kt-model/src/project_file.rs`, 299 lines): the pretty serde JSON of
  `Envelope { kinetren, otio, project }`, with versions 1–11 by content.
  - Read: `from_str::<Value>`, then `from_value::<Envelope>`, then `normalize`, then `validate`, so the text, the DOM and the
    model are in memory at once.
  - Write: `to_text` clones the project; kt-app's `project_text_of` clones it once more to relativise paths.
  - `is_project_file` parses the whole file to see the marker.
- **Open** (`kt-app/src/app.rs`):
  1. `ask_open` reads the text on the media lane.
  2. `parse_project_text` runs ON THE UI THREAD.
  3. `open_loaded` builds the player (`project.clone()`) and `TimelineModel::new` (a second clone), starts the index,
     thumbnails and watchdog, and runs `load_sources`.
  4. The first engine build walks every reel: `gen_sources`, `effective_clips`, and `content_hash` (the Debug text of a whole
     reel).
- **The model** (`shared-events`, merged): one flat `Events<T>` per kind for the whole project, with the lane a field of the
  event; each reel holds its own vectors.
  - Every cell is an `Arc` with a fingerprint.
  - Undo snapshots copy pointers.
  - The timeline draws `EventIndex::hits(view)`, local to the view already, but `EventIndex::of` is rebuilt over all clips on
    every revision.
- **Measured** (rows 192, 641, `build_cost.rs` t2062): up to 41 357 events. An edit cost 1.3 ms of the UI thread after
  `shared-events` at 13 k events. There is no open-time number and nothing above 41 k.
- **The owner's earlier constraint** (R.70, `project-format` "its own format"): text, line by line, deterministic, "against
  binary junk". Binary, compression and single-line JSON are forbidden. G4 does not lift that: he asked for streaming, not for
  binary. D2 keeps the reason behind the rule: a diff in units of lines per entity.

## D1. The measurement (kept)

`kt-cli scale <dir> --events N --shape flat|nested|copies` writes a synthetic project (generators for media, so no files are
needed). It prints a row per path with wall time on the release build, allocations and peak resident memory:

- read (the view phase and the whole, separately);
- open (to the view, and to the whole: normalize, validate, the first builds);
- write / autosave;
- edit, undo;
- the middle view;
- the full view;
- the bin;
- the OTIO export.

The table at 10 k / 100 k / 1 M per shape goes into revision 3 of this design, with the commit it was taken on. Each path
over the budget (D5), or growing faster than linear, gets a found-defects row:

- the file's own paths are fixed here;
- edit and undo go to the model's owner;
- the view and `EventIndex` per revision go to `ui-frame-cost`;
- `content_hash` of a whole reel goes to the engine.

## D2. The record stream (version 12)

One record per line, each a compact JSON object with a fixed key order. Lines appear in this order:

```
{"kinetren":12,"head":{"settings":{…},"otio":…}}          line 1: the marker, the version, the settings, the passthrough
{"track":{…}}                                              one per track, in order
{"media":{…}}                                              one per media item
{"marker":{…}}                                             one per marker, sorted
{"reel":{"r":1,"id":…,"own":{…},"events":N,"longest":T}}   one per reel (the root is r 0), in the model's order
{"chain":{"h":"<16 hex>","fx":[…],"auto":{…},…}}           a chain used by ≥ 2 carriers, sorted by h
{"ev":{"r":0,"t":1234,"id":…,"kind":"clip",…}}             every event of every kind, sorted by (r, t, kind order, id)
{"keys":{"of":"<id or h>","path":"…","n":2,"k":[…]}}       continuation of a long curve, right after its owner's line
```

Keys `r` and `t` come first in an `ev` line, so a probe reads them without parsing the rest.

- **Why one line per entity.** R.70's measurable promise is "editing one event SHALL change units of lines". One line per
  event keeps it exactly: a move changes one line (deleted and added at its new sorted place). A 12-line pretty event becomes
  one line of about 150 bytes, so the file is about 40 % smaller. The rule's text forbids "single-line (compact) JSON" for
  the FILE; the delta rewrites it to "one entity a line" (its intent: no whole-file line).
- **Why curves in chunks.** A formula layer or a hand curve of 18 000 keys on one line would make every key's edit a line of
  hundreds of KB in a diff. Chunks of 64 keys keep a key's edit local. Chunks follow their owner, so the stream stays in
  order.
- **Why sorted events and no index.** A table of byte offsets (revision 1's "index at the end") goes stale on any hand edit
  and must be trusted or rebuilt. Sorted lines ARE the index: a binary search over byte positions (seek, skip to the next
  `\n`, read `r` and `t`) finds a time in O(log N) reads, and a hand edit that breaks the order costs only the fast view
  (D4), never correctness.
- **`longest`.** The longest event of a reel lets the view search start at `view_start − longest`. It is a hint: a wrong one
  (a hand edit) can only miss an event in the view phase, which the whole read then corrects (D4).
- **Deterministic.** The same model gives the same bytes:
  - fixed key order;
  - sorted maps (the passthrough's foreign order kept, as today);
  - sorted chains;
  - events by a total order.
- **What is not in the file.** The view (scroll, zoom, playhead). It is remembered per project path in the program's data
  folder, beside the recents, so scrolling never dirties the file or a diff.

## D3. Chains once (Q71 a)

As revision 1's D3, in record form:

- **A chain:** the slots, the bypass flags, their curves and the master switch of one carrier (an event, a track, either chain
  of a morpher patch). Its key is xxh3-64 of its canonical record text.
- **Shared chains.** A chain used by two or more carriers is a `chain` record (with its own `keys` chunks), and each carrier
  writes `"chain":"<h>"` in place of its fields. A chain used once stays inline in its carrier's line.
- **Read.** Every reference expands into an independent copy (the owner's option a: in the program every copy stays its own).
  An unknown key is a named error with the carrier's address.
- **Sharing in memory (allowed, not required).** The model may hold the expanded copies as one `Shared` cell until a copy is
  edited (`shared-events`' copy-on-write), which makes 10 k copies × 100 effects one chain in memory too.
- **The owner's case** (10 k copies of an event with 100 effects, ten with curves): 161 MB today, about 2.9 MB in revision 1's
  estimate, less with one-line events. The measurement states it (task 2.5).

## D4. Opening: the view first, then the whole

1. **Head.** Read line 1 (the version is checked before anything else; newer means `TooNew` naming it), then the records up to
   the first `ev` or `keys` line. This covers settings, tracks, media, markers, reels and chains: small next to the events.
2. **View.** Take the remembered view of this path, or the start. For the root reel, binary-search
   `(0, view_start − longest)`, then read forward while `t < view_end + margin` (the margin is one screen each side). Do the
   same for each reel an instance in that window places, recursively, bounded by the reel depth rule. Morphers and cameras
   are events in the same stream, so the window brings the ones that act there. Links point to partners that overlap in time.
3. **The view's project.** Head plus the window's events, normalised and validated as a project. The player plays it, and the
   timeline draws it with the status "opening — N %".
   - It is never saved, autosaved or offered to undo.
   - An edit gesture or Ctrl+S waits for the whole, with the progress at the place of the gesture. It is not dropped and does
     not freeze the window.
4. **The whole.** On a background thread from the start (in parallel with steps 1–3), read every line, expand the chains,
   build the model, `normalize`, `validate`, and run the first engine build. Then replace the view's project, which becomes
   the project with its undo baseline. Kept composites and the kept mix are keyed by moment, so the view's work carries over
   where the moments are equal.
5. **Order check.** If a probe finds the lines out of order (a hand edit, a merge), the view phase is skipped: the window waits
   for the whole, as today, with the progress. The whole read sorts what it reads, and the next save writes in order. The
   trace says which happened.
6. **Errors.** An error found by the whole read (a broken line, a missing chain, a validation error) closes the opening with
   the error, as today. The view's project was never presented as the project.

**Why edits wait in this round.** Applying edits to the view's project and replaying them onto the whole (commands are by
id) is possible: a ripple is computed again on the whole, and the visible part matches. But it doubles the undo work for a
window of at most eight seconds. It is the next step if the measurement shows the whole over its budget.

## D5. Budgets

On the reference machine (the mini-PC with the AMD iGPU), release build, a flat project of 1 M events:

- the view in 2 s from the click (head plus window plus the first picture);
- the whole in 10 s;
- afterwards any edit, scroll or zoom (also zoomed fully out) in 16 ms;
- autosave CPU under 2 s on its thread (t815's rule).

Tests guard counts, not time (t1671): the view phase reads O(window + log N) lines (t4184). The wall times are rows of the
measurement table.

## D6. Old forms go through import

- **The reader.** It reads version 12 only. A file of version ≤ 11 (the pretty JSON form, in `.kt` or `.ktren`) is refused
  by "Open", naming its version and `File › Import older Kinetren project…` (R.67).
- **The import.** The current JSON reader moves into kt-otio's import door as a branch for project files ≤ 11, with the
  fix-ups table for the versions it covers. The result is an unnamed document whose `save_hint` is `<stem>.ktren`.
- **Shortcuts.** The recents, the last project and recovery open an old file through the import in one click, as
  `project-extension-ktren` D3 does.
- **No speed promise for old files.** An old file reads whole; its first save converts it.
- **Detection.** `is_project_file` reads line 1 only. The legacy detection keeps its own path.

## D7. With `.ktren` (G10) and with fractional frame rates (G11)

- **`project-extension-ktren` lands FIRST and alone.** The owner chose "the nearest release", over "together with another
  incompatibility".
  - It changes the name, not the content.
  - Its `.ktren` files are version 11 JSON, and after this change they go through the import once, like `.kt`: one click
    per project, which the recents do themselves.
  - The extension does not change again.
- **`fractional-frame-rate` takes the same version 12.** Its finer tick multiplies every time value in the file, so it is a
  breaking file change too.
  - Two breaking versions back to back would mean two imports per project. One version means one.
  - The two changes touch different crates (kt-time and the engine against kt-model's file code), so they can be built in
    parallel. They are released together, with the version raised once.
  - Whichever merges first writes version 12; the import door's ≤ 11 branch does the ×4 of time values (`fractional-frame-rate`
    D4).

## D8. Class walk: "a path linear in the project before the window shows anything"

| Path | Today | After |
|---|---|---|
| The file read | Whole, DOM then model, on the UI thread | Head and window first (D4); the whole in the background, typed, one pass |
| `is_project_file` | Parses the whole file | Line 1 |
| `version_for` on write | A walk per version predicate | Constant 12 |
| `to_text` / `project_text_of` | Two clones | A borrowing writer; the relativised paths are written through a map, not a cloned project |
| normalize / validate | Whole, before the window | On the window's project, then on the whole in the background |
| The first engine build (`gen_sources`, `effective_clips`, `content_hash`) | Whole, before the picture | On the window's project; the whole in the background. `content_hash` of a reel is a measurement row (D1) |
| `EventIndex::of` per revision | O(N log N) per edit | A measurement row; `ui-frame-cost` |
| `TimelineModel::new`'s bench clone | O(N) pointers | Unchanged (pointers); measured |
| Autosave / recovery | Same format, whole | Same format (records), whole, on its lane; measured against t815 |
| Clipboard, presets, OTIO export | Their own forms | Unchanged; OTIO writes every chain in full (t3928) |
| kt-cli `load_project_file` | Whole | Whole (no view phase), one pass |

## D8b. A save costs what changed

This idea was taken from spec-features' version of D4 (caab5f12: "unchanged chunks copied, changed ones written anew").

- **The memo.** Every event, chain and reel is a `shared-events` cell with a fingerprint (`fp()`). The writer keeps a memo
  from `fp` to the record's line bytes (and its curve chunks), bounded by the project.
- **The save.** It formats only the cells whose fingerprint is not in the memo, then concatenates the lines in sorted order.
  An autosave after one edit formats one line, and the rest is a copy of bytes.
- **No index needed.** The memo is keyed by what determines the text (CLAUDE.md's cache rule), and it lives only in memory.

## D9. Idle

Nothing at rest. The background read is finite and ends with the file. The chain table is computed only while a file is
written (on the save lane), and expanded only while one is read.

## Rejected

- **A table of byte offsets (revision 1's index at the end, and spec-features' hashed chunk index of caab5f12).** A hand edit or
  a merge makes it lie, and the hashes only detect that. Sorted lines give the same search with nothing to trust or re-index.
- **Edits outside the loaded chunks running during the stream (caab5f12).** A ripple's footprint is known only on the whole.
  Waiting at most the whole's 10 s is simpler, and it is the honest rule. Replay is the next step (D4).
- **A lazy model (event bodies loaded on demand).** The engine's first build, links, morpher layers, validation and the undo
  baseline all walk every event today (the inventory in D8). The whole is cheap enough once it is off the UI thread. Recorded
  for a measured need above 1 M.
- **A folder project (a file per reel).** It breaks one-file copying, the atomic write and the side lock (`durability`).
- **Binary, compression, SQLite.** Forbidden by the owner (R.70), and not needed for the budgets.
- **Event templates (Q71 b).** The owner chose (a).
- **Writing the view into the file.** Scrolling would dirty the project and its diffs.
- **Editing the view's project and replaying.** The next step, not this round (D4).
