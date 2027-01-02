# Proposal: memory-breakdown

> DESIGN ONLY, revision 3 (2026-11-24, base `0c2a4065`): made implementation-ready against today's code (design D0);
> revision 2 had the owner's B12. Registry `v26.10-index.md` Q1–Q3. Tests: t3962–t3965, t4232–t4234. No open question.

## Why

The owner's items, whole:

- `v26.10.txt` lines 143–145:
  > 1. The RAM counter at the bottom of the main window is not equal to the RAM counter in the diagnostics window; do they really count different things or what?
  > 2. Even if they count different things - the kt process in general can occupy 4 GB or 10, and the counter shows only 500 MB, which is also strange
  > 3. in principle at the bottom of the window one wants to see a compact counter, and in the diagnostics window still some expanded
  > list-1d-graph of filling by sections - what is where and what; and I am not about the dumb reading of procinfo, we must not only output the basic
  > procinfo but also distribute in it the information on our memory management and the project's persistent memory, the
  > same ktindex.
- `kkt-26.11.20b.txt` lines 25–26 (B12): the counter — "to the current add vram, and remove the extra, well and show it in GB, and
  on hover - expand something else and show it"; the project's disk — "Only the project (Recommended)".

**The reading, checked.** "To the current add vram, and remove the extra": the current counter is two items, "frames: V/cap MB"
and "memory: P MB". The memory stays, VRAM joins, the frames pair is what goes (revision 2 dropped only the word
"memory"). "Expand on hover": by the standing rule there are no pop-ups (t83, the owner's R.8), and the one
hint's place is the status line; the counter's own hint expands there, and a click opens the section. "The same ktindex": since
project-cache-folder (merged 2026-11-24) `ktindex.db` is no more, its content is the `media/` part of the cache folder, so
the third bar is the folder's parts. Items 1 and 2 were closed by frames-cache-growth: both numbers are the process's.

## What Changes

- **Two new kinds in the ledger**, counted and never granted: open decoders' picture pools and the audio render's state.
- **A "Memory" section in Diagnostics**: one bar of the process's memory by section, the rest as "not counted"; a bar of
  video memory; a bar of the project's disk. A list under each. It takes the place of the one line "Caches: …".
- **The status bar**: "3.2 GB · VRAM 1.1 GB" alone; its hint expands the largest sections; a click opens the section.
- **Video memory is measured**, by the graphics library's own counters of every device the program opened.

## Capabilities

### Modified Capabilities

- `telemetry`: the sections, their arithmetic, the video memory's measure.
- `ui-timeline`: the requirement "The memory numbers say what they count…" (replaced by B12).
- `ui-reach`: the section's bars, the counter's hint and click.

## Impact

- kt-time `mem.rs`: `Tenant::{Decoders, AudioState}`, `KINDS` 10; `Tenant::on_device`.
- kt-gpu: wgpu's `counters` feature, `memory::video()`; kt-ffmpeg/kt-media: the decoders' account; kt-engine `fxstore.rs`:
  the audio state's.
- kt-model: `Project::approx_bytes`, `TimelineModel::memory`.
- kt-app: `mem_view.rs` (new), `app.rs`, i18n ×5.
- No format change. OTIO: nothing. Idle: nothing is read while neither the counter's hint nor the section is on screen, but
  the two numbers of the bar in frames drawn anyway, once a second, as today.

## Questions to the owner

None. Q1–Q2 as asked are in the git history of this file (800f7b45).
