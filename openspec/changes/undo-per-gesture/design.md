# Design: undo-per-gesture

## D1. Where the step ends

The model coalesces while `last_gesture` equals the token. The token stays the window's (its Cancel needs its
snapshot); what ends a step is the person's gesture, seen once for the whole program at the frame's END, after
the frame wrote the gesture's last value: a released button, Enter or Tab, a focus that moved. A drag that ends in
a frame writes its last value in that frame and then the step closes. The model knows nothing of the UI; it gets
`end_gesture`.

## D2. Class walk (every editor that coalesced a session)

| Place | Before | After |
|---|---|---|
| Effects window: slots, sliders, curves (`automation::draw`), the graph, the Geometry form, masks, generator head | one step per session | one per gesture |
| Morpher window | one per session | one per gesture |
| Transition window, camera window | one per session, Cancel by the token | one per gesture, Cancel a step |
| Track window (props, chain, ducking) | one per session | one per gesture |
| Composition parameters head (`pubparam`) | one per session | one per gesture |
| Geometry frame over the picture, mask drawing (`geomctl`, `maskctl`) | one per gesture already | unchanged |
| Timeline drags (move, trim, level, fades) | a batch on release | unchanged |

The old rule was written in specs (ui-timeline, ui-reach, generators, compositions) and in three tests
(t743, t775, t1219); the specs' clauses are replaced by this change's requirement, the tests rewritten.

## D3. Cancel

Cancel applies the window's opening snapshot. With per-gesture steps it is a step of its own: Ctrl+Z after Cancel
gives back the last gesture's state. Undoing to the opening mark instead would also undo edits made meanwhile
outside the window.
