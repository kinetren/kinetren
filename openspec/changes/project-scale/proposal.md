# Proposal: project-scale

> DESIGN ONLY (spec session). Revision 2, 2026-11-30, base orch `de970e81`: redesigned around a streaming project file on
> the owner's answers G3/G4 (Q71 a, Q70 b with "a streaming format"). Registry `v26.10-index.md` C2a, C2c;
> `kkt-26.11.30-index.md` G3, G4. Tests: t3924–t3931 (kept), t4184–t4188.

## Why

The owner's requests:

- **`v26.10` CORE item 2a:** "a project of 10 million elements must not hang the system if we look only at the middle of the project, even if
  we zoomed out over the whole project … probably - like a random-stream".
- **Item 2c:** "if we imagine I took one event, hung 100 effects on it and copied it 1000 times … chain effects too
  could be made referential".
- **2026-10-30:** "hundreds of thousands - a million, a measurement is needed … it may be worth making breaking changes".
- **2026-11-30:**
  - Q71: "item 1. and I am for breaking changes". Chains with their curves are written once; each event keeps its own fields and a
    reference.
  - Q70: "item 2. and I do not understand why a "streaming" format cannot be made. I am for breaking changes". A project opens within
    2 s.

Today the open path does all of this before the window shows anything:

1. `from_text` parses the whole file into a `serde_json::Value`, then into the model.
2. `normalize` and `validate` run.
3. The first engine build runs.

At a million events the file is 240 MB of pretty JSON (870 MB with one effect and a curve each). Every copy of an event
writes its whole chain. Nothing has been measured above 41 357 events.

## What Changes

- **The project file becomes a record stream (version 12, breaking).**
  - Each entity (head, track, media item, marker, reel, shared chain, event) is ONE line of JSON.
  - A long curve continues on chunk lines of 64 keys right after its owner.
  - Events are written sorted by (reel, start, id), so the file is its own index: no table of offsets to go stale.
  - The file stays text, line-based and deterministic. An edit of one event changes one line.
- **Chains with curves written once (Q71 a).**
  - A chain used by two or more carriers is a `chain` record in the head, keyed by the hash of its text.
  - Its carriers refer to it.
  - The reader expands every reference into an independent copy.
- **View first, then the whole (Q70 b).**
  - Opening reads the head, then finds the remembered view's events by a binary search over the sorted lines, and shows and
    plays that view.
  - The whole file is read, validated and built on a background thread. When it completes, the full project replaces the
    view's project.
  - A partial project is never presented as complete: editing and saving wait for the whole, with its progress shown.
  - Budgets on the reference machine, release build, a million events:
    - the view in 2 s;
    - the whole in 10 s;
    - any edit, scroll or zoom in 16 ms afterwards.
- **The measurement (`kt-cli scale`, kept from revision 1)** times every path at 10 k / 100 k / 1 M in three shapes. Each path
  over its budget becomes a found-defects row.
- **Old files.** A file of version ≤ 11 (the pretty JSON of today, in `.kt` or `.ktren`) opens only through
  `File › Import older Kinetren project…` (R.67). The recents, the last project and recovery do that in one click.

## Capabilities

### Modified Capabilities

- `project-format`:
  - the project file's form (records a line, sorted events, chain records, version 12);
  - view-first opening, and the whole replacing it;
  - the old forms move to import;
  - the measurement and the growth guards.

## Impact

- **kt-model** (`project_file.rs`): the record writer and reader, the binary search over lines, the chain table. The pretty
  JSON reader moves to the import door.
- **kt-otio** (`legacy_import.rs`): a branch for project files of version ≤ 11.
- **kt-app:**
  - open in two phases (`open_text` → the view, `open_loaded` on the whole);
  - the "loading N %" state, during which edits and Ctrl+S wait;
  - the remembered view per project path in the data folder, never in the file.
- **kt-cli:** `scale`; `load_project_file` reads the whole as before.
- **Format:**
  - Version 12 is written for every project.
  - Older builds read the stream as malformed JSON, so they say "not a project" instead of "too new". This cannot be
    changed after the fact; What's new says it.
  - `fractional-frame-rate` takes the same version 12 (one import for a person, not two); see design D7.
  - `project-extension-ktren` lands first, alone (the owner chose "nearest release").
- **Idle:** nothing at rest; the background read ends when the file is read.
