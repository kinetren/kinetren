# Getting started

This page takes you from an empty window to an exported MP4. For installation see the
[Install](../../README.md#install) in the README.

![The editor with a project open](../images/hero.webp)

## The window

- **Media bin** (left): every file, generator and reel of the project, with thumbnails
  and durations. Cards can be grouped and locked.
- **Preview** (centre) with the level meters and master fader on the right; under the meters
  the **program stage** — the loudness of the whole edit. Under the picture: the project frame
  rate, the preview resolution, the pitch engine, the preview quality and, beside it, the
  **persistent cache** (the disk).
- **Timeline** (bottom): the ruler with markers and the region, then the tracks — video
  first, then audio, then morph tracks. Track headers carry mute (M), solo (S) and lock.
- **Toolbar** (under the timeline): transport, timecode, speed, and the editing buttons
  — markers, adding tracks, split, copy/paste, delete, trims, zoom, region, loop, undo,
  render, search, diagnostics and save. In a narrow window the buttons that do not fit
  move into the **⋯** menu at the end of the row.
- **Status line** (bottom): zoom, region, cache, underruns, shown video fps, and on the
  right the hint for whatever is under the mouse.

## A first edit

1. **Add media.** Drop video or audio files on the window: a file dropped on the
   timeline lands where you drop it, a file dropped on the bin becomes a card you can
   drag in later. Hold **Alt** while you drag a card or a file over a track and its start
   lands at the playhead (**Alt+Shift** — its end), on the track under the mouse. A video
   with sound arrives as a linked pair — a video event and an audio event that move
   together.
2. **Play.** Tap **Space** to play and pause; hold Space to speed up towards 4×. Click
   the ruler to move the playhead; **A**/**D** (or **Home**/**End**) jump to the
   previous/next marker, region or event edge.
3. **Cut.** Put the playhead where the cut goes and press **S**. Drag events to move
   them; drag their edges to trim. Dragging an event onto its neighbour makes a
   crossfade.
4. **Add effects.** Double-click an event to open its effects window and press
   **+ effect…** — see [Effects and automation](effects-and-automation.md).
5. **Mark a region.** Drag on the ruler, or press **I** and **O** at the start and end.
   **L** loops it.
6. **Save.** **Ctrl+S** writes a `.ktren` project file. Autosave keeps a recovery copy in
   the background. If the program crashes, a window says so at once, with the error and
   the last lines of the log: **Restore the project** starts it again and offers the
   unsaved work; **File → Recover unsaved work…** does the same later.
7. **Render.** **File → Render…** — see [Export and kt-cli](export.md).

## Projects

**File → New** and **File → Open…** work with `.ktren` projects. Files from other
programs (`.otio`) and from older Kinetren versions (`.kt` and `.ktproj`) come in through
**File → Import older Kinetren project…**, which creates a new project and leaves the
original untouched. **File → Project settings…** sets frame rate, size, the rule for
fitting sources of another size (fit with transparent borders, fill, stretch, or as is) and the
[loudness target](export.md#loudness).

A project keeps its waveforms, filmstrips and prepared moments in a folder of its own beside it,
`<its name>.kinetren-cache`, written while you play, so a loop is kept after its first laps. Delete it
whenever you like: it costs time, never work. One folder
for every project is a choice in **File → Preferences… → Persistent cache**.

## Help and the tour

At start the welcome window shows three columns: **Start** (the tour, the templates drawn in
their frame's shape, the five lessons with your progress), **Recent** (your projects with a
picture of each) and **What's new**. Each column scrolls on its own, and the window can be made
as large as you like. **Enter** takes the highlighted tile. Whether the window opens at start
is set in **File → Preferences…**; **Help → Welcome window…** opens it at any time. **Help → Guide…** searches this guide from inside the program —
type what you want to do, or open a page. The results come best first, each with a line of its text and your words
marked; the page you open keeps them marked, and "Find on this page" above it counts them (Enter goes to the next). **Help → Start the tour** opens short lessons on a
demo project. What changed in each version: [What's new](whats-new.md).

## Preferences and language

**File → Preferences…** holds the program's own settings, the same for every project: whether
the welcome window opens at start, the **Language** (English, Spanish, Simplified Chinese,
Russian and Arabic; *Auto* follows the system), **Economy UI** (30 frames a second while
playing), the anonymous usage statistics, the daily check for a new version, where FFmpeg was
found, the [keys and panels style](shortcuts.md#other-styles) and the **Persistent cache**: every
cache folder with its project, its size, a limit and **Delete**, and the box **One cache folder
for every project** with **Change…** for its place.
Each switch lives there and nowhere else. The **View** menu keeps what changes the view: the
detached preview, Diagnostics and the notices.

## Heavy files and heavy places

**Heavy files play from lighter copies.** A 4K file, or one that decodes too slowly, gets a smaller
copy by itself while the program rests, at the size the preview plays; its card in the bin shows it.
A copy needs a hardware video encoder. **Use a camera's copy…** in the card's menu takes the small
file a camera wrote beside the big one. A render always reads the originals.

**A place too heavy to draw is kept on disk**: the moments worth keeping — the heavy ones and what the preview
already holds — at the preview's size, written while you play and at rest, by your card's encoder or, without one, the
processor's. Next time they play, and after a restart, their frames come from the disk; the rendered strip over the events
shows them in a darker green. An export neither reads nor fills it, and reusing earlier renders for an export is not built
yet.

The **persistent cache** switch beside the preview quality sets the size (as in the preview, 1/2 or
1/4 of the file) or turns both off.

In the media bin, move the mouse over a video's card to scrub it; the card writes the moment. Press
and drag from there: the file lands with that moment under the mouse (**Alt** — its start at
the playhead, **Alt+Shift** — its end at the playhead, on the track under the mouse).

## Diagnostics

When playback stutters, **View → Diagnostics…** (or the gauge button on the toolbar) shows
the Performance numbers — cache, underruns, shown video frames, decoding, the backend
(the GPU in use) — and four graphs: **Quality (FPS / hit%)**, **FFmpeg activity (/s)**, **Cache churn (/s)** on
one time axis, and **Disk cache**, sampled while the window is open: frames and mix restored from disk and missed, and
the time to encode and write a frame, with a line of what the folder holds and how fast it is read and written. **Save the playback journal** writes the recent
playback events and counters to a file. **Open the trace folder** opens the structured trace of
this run and the previous ones: that folder is what to send with a complaint; nothing leaves the
computer until you send it. The **Telemetry journal** under them lists what happened, with
**Mark the moment** to put a note of your own into it. Enlarge the window and the graphs grow.

Next: [The timeline](timeline.md).
