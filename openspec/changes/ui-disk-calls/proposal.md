# No gesture of the interface waits for the disk

## Why
Found-defects 911 and 1002: after the journal and the small files (833) some gestures still made a disk call in their
frame — a preset's save (two fsyncs), the last render settings, Locate…, the flight log, the presets' first read, the
project's lock at a Save As, the recovery list. On a disk that stands each froze the window for as long. 837: a title's
frame drawn with a substitute font stayed on disk under the key of the frame with the font. 907: a live scenario could
end green beside a FAILURE it printed.

## What Changes
- `KtApp::disk`: a job on a lane of its own, its answer landed within the frame or in a later one. Every disk call of a
  gesture goes there, to `later`, or to the lane that had it; the presets are read at the program's start.
- A save waits for the project's lock without freezing: it says so, goes on when the lock answers, and after 10 s without it.
- The system's fonts are asked off the UI thread; a title's identity knows the font file it is drawn with.
- The guard t3730: a disk call in kt-app stands in a job or in a list saying which thread runs it.
- The rig ends a process that printed a FAILURE with 1; the guard of the scenarios refuses a dropped verdict.

## Impact
Specs `durability`, `generators`, `distribution`. kt-app, kt-text, kt-media, the live scripts. No format change.
