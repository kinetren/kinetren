# Design: bin-alt-playhead

## D1. The landing

`BinLanding::start(under, playhead, moment, len)`: Moment — `under − moment` (unchanged); Start — `playhead`; End —
`playhead − len`. The track stays the one under the mouse. A file from the system has no length before it opens: its
end is placed when the file answers (`MediaThen::AddClip { ends }`), its ghost uses the 3 s mark.

## D2. Modifiers during a foreign drag

A drag from another program gives the window no key events: Alt and Shift are read where the pointer is (X11: the
`QueryPointer` mask; Windows: `GetKeyState`), the same place `dnd_pointer_pos` reads the pointer.

## D3. Class walk — "a simple placement is a gesture with a modifier at the playhead"

| Path that places media or a clip on the timeline | Alt / Alt+Shift |
|---|---|
| a bin card dragged to a track | start / end at the playhead (here) |
| a file dragged from the system | the same (here) |
| a generator or a composition card in the bin | the same: they are bin cards (`BinDrag`) |
| paste (Ctrl+V) | already at the playhead, on the selected track |
| "Place at playhead" in a card's menu | kept as a second way |
