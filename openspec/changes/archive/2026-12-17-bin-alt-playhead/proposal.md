# Proposal: bin-alt-playhead

## Why

The owner, kkt-26.12.06 I1 (verbatim in `docs/ktprompts/kkt-26.12.06.txt`): "no this is shit... make a note for the agents
that all these menu items in such simple things are not applicable, it is quite obvious one can hold some button and
set it by the start at the cursor. I THINK I EVEN ASKED TO DO IT THAT WAY. SO THAT THERE IS A BUTTON FOR THE START AND A BUTTON FOR THE END!!!!"
On 18.11 (kkt-26.11.18b line 32, U9) he said "and if alt was held then the event's start will be under the cursor", and it was built as
"under the mouse". "Cursor" in his words is the timeline's cursor, the playhead.

## What Changes

- Dragging a bin card or a file from the system over a track: Alt puts the clip's start at the playhead, Alt+Shift its
  end; the track follows the mouse; the ghost stands there before the release; the status line says so (×5).
- Without a modifier the scrubbed moment still lands under the mouse. "Place at playhead" stays as a second way.
- The guide's getting-started and shortcuts lines; kt-app's UI checklist item 41.

## Capabilities

### Modified Capabilities

- `ui-timeline`: the bin card's landing with Alt and Alt+Shift.

## Impact

kt-app (`timeline.rs` `BinLanding`, `app.rs` system drops and the X11/Windows modifier read), catalogs ×5, the guide.
t3118 is inverted by the owner's decision.
