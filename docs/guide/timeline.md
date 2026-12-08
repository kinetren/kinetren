# The timeline

![The timeline of the showcase project](../images/timeline.webp)

## Tracks

Video tracks are layers: the top track is drawn over the ones below it. Audio tracks
are mixed. Morph tracks hold [morphers](morpher.md). Camera tracks hold cameras that view
the Pan 3D layers on the tracks below; right-click the track for **Add
camera at the playhead**, double-click a camera for its properties. Every track has a name
(right-click the header → **Rename track…**), mute, solo and lock, its own effects,
opacity, blend mode and [masks](effects-and-automation.md#masks) (**Track properties…**
in the same menu). Drag a header to reorder tracks; drag its bottom edge to
change its height, right-click the edge to reset it. **Shift+wheel** scrolls tracks,
**Ctrl+Shift+wheel** changes all track heights.

## From the media bin to the timeline

To put a file so that it starts at the playhead, **click its card** in the media bin: the whole
file lands at the playhead on the first video track (its sound on the first audio track). The
card's right-click menu has the same command, **Place at playhead**.

Dragging a card puts the file where you drop it: the moment you scrubbed to on the card lands under
the mouse. Hold **Alt** while the card is over a track to put the file's start under the mouse
instead (**Alt+Shift**: its end).

## Events

| Gesture | Result |
|---|---|
| drag the body | move (hold **Ctrl** to switch the magnet off) |
| drag an edge | trim (on a selected event: every selected event's same edge) |
| double-click an edge | grow it to the neighbour, or to the end of its material |
| click / **Ctrl+click** / **Shift+click** | select / add to the selection / select the run up to it on its track |
| **Ctrl+drag** on empty space | rubber-band selection |
| double-click | the effects window |
| triple-click | region over this event and its linked partners (also **Shift+double-click**) |
| right-click | the event menu: split, reverse, fades, **Hold frame at playhead**, transitions, sync, **Match loudness…**, link/unlink… |
| drag a top corner | fade in or out at that edge |
| drag the level line | video opacity or audio gain down to mute (double-click resets it); a level other than the default is written after the event's name |

**Many events at once.** Select them (Ctrl+click, Shift+click or a rubber band) and drag
one edge: the same edge of every selected event moves. Each edge also catches the places
where its own file was cut, shown as a green line, and when the edge you drag lands on such
a cut, every other edge steps over the same number of cuts of its own file — so copies of
different words each turn into the word before them in one drag. The event that cannot go
further stops the others and turns red. **Trim start / end to playhead** and **Extend to
playhead** (Edit menu) act on the whole selection and say how many the playhead does not reach.

Linked audio and video move together. The filmstrip and the waveform always show the
material that actually plays — slowed, reversed or warped.

When a move is impossible, the obstacle is highlighted in red and the status line says
why; if the obstacle is off screen, an arrow points to it.

## Transitions

![The transition editor](../images/transitions.webp)

Drag one event over its neighbour to create a crossfade, or use **Transition with
next / previous** in the event menu. Drag a transition's edges to resize it, drag the cut
inside it to roll the edit. Double-click it (or **Transition properties…**) to choose one
of 33 kinds — its **Kind** field shows each as a picture of your own cut — and its parameters. The audio side always crossfades; only its curve changes
(equal power, linear, S-curve, exponential). A transition with nothing on one side is a
fade.

## Markers and the region

**M** toggles a marker at the playhead; drag a marker to move it, right-click it for **Note…**
(Enter keeps it, Ctrl+Enter starts a new line; point at the flag and the whole note shows under it) or to delete it. A range marker spans time and can be turned into the region by double-clicking its
band. The region is set by dragging on the ruler, by **I**/**O**, or with
a triple click (or **Shift+double-click**) on an event. **L** loops it, **C** cuts its interior out of every track it crosses; the render uses it when it
exists. With one event selected, **Ctrl+C** copies the part of it under the region.

## Navigation and zoom

The wheel scrolls along time, **Ctrl+wheel** zooms around the mouse. **Ctrl+L** (or a
double-click on the timecode) jumps to a typed timecode. **Ctrl+F** searches events,
markers and media by name. The speed control next to the timecode drags between −2× and
2×, including a freeze frame at zero; right-click it to type any speed up to 8×. All keys
and gestures: [Keyboard and mouse](shortcuts.md).

Next: [Effects and automation](effects-and-automation.md).
