# Proposal: geometry-curves

> Found-defects 838 and 912, taken by the orchestrator's order (2026-11-25). Tests t3258–t3261.

## Why

838: a person CAN make a formula or a link on a row of the leading Geometry node: its form draws the same
curve block as an effect's, with the formula field and the list of leaders. The model stored it, checked
nothing and resolved nothing, so the row played its keys.

The mechanism: **an event's curves lie in four lists, and each rule about "the event's curves" names the
lists it remembers.**

915, found by 912: the prerender and the source copies park while an export runs, and the export's end woke
nobody. (t2985 hung behind another test's vote; t2984 hid it with a kick of its own.)

912: six tests of one file read the process's one trace, and `cargo test` runs the file's tests as threads
of one process.

## What Changes

- `ClipEvent::curves` / `curves_mut` are the one list; the rules ask it.
- A Geometry row follows its formula or link in the render, in the frame over the picture, and its link is
  checked against the reel's boundary. A file that holds one with no leader opens: its keys play, as before.
- A cut of a warped event moves the Geometry's keys; a layer's other source and "a trim stretches the
  automation" move every list's.
- An export's end wakes the threads that parked under it.
- The tests of `render_cache.rs` that capture the trace run in a process of their own.

## Capabilities

- `automation`, `video-plan`.
