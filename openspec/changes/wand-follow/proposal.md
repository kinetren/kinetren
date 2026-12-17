# Proposal: wand-follow

> DESIGN ONLY (spec session, 2026-12-05, base orch `bca9f4ce`). Code starts on the orchestrator's go. Tests: t4620–t4626.

## Why

The owner, `docs/ktprompts/kkt-26.12.05.txt` line 27 (H23), whole: "когда я просил сделать magic wand - я имел ввиду
нормальный wagic wand который работает в реальном времени... ты пользователю предлагаешь каждый кадр выделять? или ты не
доделал другой режим где маска автоматическая - а сейчас добавлен только очень простой вариант?"

**What the built wand does over a moving shot** (`magic-wand-mask`, merged in stage 26). The region IS found again on every
frame, from that frame's picture (`kt_fx::wand::contours`). But it is found around the SEEDS, and a seed is a mask row
standing where it was clicked (`Seed { x, y }` in `MaskShape::Wand`) unless the person keys it. Over a pan or a moving
object the click point falls off the object within a few frames, and the region becomes whatever colour now stands
under it: the background, or nothing.

The only way to hold the object today is to key the seed by hand frame after frame. The design said so: "a contiguous
wand holds in motion only when its seed follows the object (keys now, `point-tracker` later)". So his reading is right:
the automatic part was left for later. This change builds it.

The note: F-MSK-010.

## What Changes

- **A seed follows the picture by default.** From the frame where it was put, or from each of its keys, a seed is
  carried forward and backward through the event. Each step tracks the seed's region box, whose edge has texture, and
  then finds the seed again by colour inside the moved box. The region stays the per-frame wand.
- **The seed's keys are the reference frames.** Dragging a seed at a frame keys it there (the existing gesture), and
  the following starts again from there in both directions up to the neighbouring keys.
- **The path is a cache, not project content.** It is a pure function of the frames, the seeds and their keys, the
  tolerance and the colour space. It is computed by a background pass in time order, and keyed and bounded by the
  persistent cache's rules. The project file gains only a seed's `follow: false`, for the person who wants a still
  seed.
- **What is not followed yet is said.** The span shows cold on the coverage bars. The pass shows its progress in the
  mask row and the status line; it runs while playing, at background priority (D4). A seed lost at a frame (the confidence falls) holds
  its last good place, and its row names the time in the error style.
- **Export waits for the path,** as it waits for a stream stage's history, and says so in its progress.

## Capabilities

### Modified Capabilities

- `video-fx`: a wand seed's position over time.

## Impact

- kt-fx: the follow step (a region box ZNCC over a luma pyramid, then a colour re-find), sharing `point-tracker`'s
  matcher (D3). Built here first if that change has not landed; `point-tracker` then calls it.
- kt-engine: the follow job (scheduler `Background`, its own offline source, invariant 5); the path store (a memo plus
  a disk tier in the persistent cache); the order asks a path span as it asks frames (invariant 4).
- kt-model: `Seed.follow` (default true, written only when false; format by content).
- kt-app: the seed's path ±1 s on the paused preview, the row's progress and lost mark, "Follow the picture" in the
  row.
