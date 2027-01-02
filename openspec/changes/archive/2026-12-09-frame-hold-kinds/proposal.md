# Proposal: frame-hold-kinds

> DESIGN ONLY (spec session, 2026-12-05, base orch `bca9f4ce`). Depends on `save-frame` (D1 the export's frame, D13 the
> still card). Tests: t4420–t4427.

## Why

The owner, `docs/ktprompts/kkt-26.12.05.txt` line 39 (H30), whole: "\"insert frame hold\" is made very strangely and crudely -
we seem to have discussed two kinds of freeze-frame holds. also - I cannot hold compositions, and also - why insert specifically?
is that really more convenient? well let it be so, but I would like the ability also to \"take\" a freeze frame, so I could from the buffer
paste it elsewhere."

The "two kinds" he discussed are Q90 (`kkt-26.11.30.txt` line 25, G20): a classic still that never changes, and an OPTIONAL
synced one, "without piling up in the ui". That answer was designed for a saved frame (`save-frame` D13) and never reached the
hold.

**What the hold does today** (`KtApp::insert_frame_hold`, `Command::FrameHold`, `frame_hold_piece`):
- It splits the event at the playhead and puts a 2 s piece there: a COPY of the event with its speed set to 0. Then the
  rest follows, shortened by 2 s, so the event keeps its length (rule 20).
- The piece copies the chain at that moment. An edit of the event's effects afterwards does not reach the held frame,
  and a picture edit inside a composition cannot reach it either, so it is neither synced nor a true picture.
- A composition is refused in the menu ("a composition has no frame of its own to stand on", `timeline.rs`).
- The name says "Insert" but nothing is inserted: nothing after the event moves. The name lies (rule 18).

## What Changes

- **"Hold frame at playhead ▸" with two kinds**, the event's right-click menu, one submenu:
  - **Synced** (the default line): the event itself pauses on that frame for 2 s. No copy is made: its effects, masks,
    curves and, for a composition, everything inside keep acting on the held frame, and every later edit reaches it.
  - **As a picture**: the frame is rendered by the export's own pass (`save-frame` D1), saved beside the project, and
    stands in the event for 2 s. It never changes. Its card in the bin carries `save-frame` D13's sync row, should the
    person later want it to follow.
- **Compositions hold** in both kinds: a synced hold pauses the composition's own time, and a picture holds its
  rendered frame.
- **Insert or overwrite follows the ripple mode** (`ripple-and-trim-modes`):
  - ripple off (the default): the hold takes the next 2 s of the event, which keeps its length and moves nothing, as
    now;
  - ripple on: the hold is inserted, the event grows by 2 s and what follows on its tracks moves.
  - The item is named for what it does: "Hold frame at playhead".
- **"Copy frame"** takes a still into the clipboard. The frame at the playhead is rendered as a picture (`save-frame` D1,
  D13 "Into the bin", sync Off) and its card added to the bin; the clipboard holds a 2 s event of it. Ctrl+V pastes it
  wherever events paste. It is offered in the preview's menu and the event's menu, with the copy key's Alt variant
  where the key style leaves it free.

## Capabilities

### Modified Capabilities

- `ui-timeline`: the hold's menu, kinds and naming; Copy frame.


## Impact

- kt-model: `ClipEvent.holds: Vec<Hold>` and the material map, `clip_slice`, trims and split carrying holds;
  `FrameHold` replaced by `AddHold`; the picture kind through `save-frame`'s still. Format by content; old files' copy
  pieces stay ordinary events.
- kt-engine: the video frame map and the audio (silence over a hold, t1638's rule) read the holds; a composition's
  instance map too.
- kt-app: the submenu, Copy frame, the ripple branch, i18n ×5.
