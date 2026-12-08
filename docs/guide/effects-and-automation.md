# Effects and automation

Double-click an event (or choose **Effects…** in its menu) to open its effects window.
A video event with its linked audio opens as one window with one graph: the picture's effects on top and
the sound's below.

## The chain

The effects of an event are a small **graph of nodes** joined by wires, in the order they run:
the picture's effects on top and, for a linked pair, the sound's below. Each node has its own
switch, a cross to remove it and two or three of its main sliders; its whole form stands under
the graph when the node is selected. Drag a node onto another to change the order. **Ctrl+wheel**
over the graph shows the full nodes or small chips, **Frame all** shows the whole graph, and with
the mouse over it **Delete**, the mute key and the zoom keys act on the graph instead of the
timeline. The master switch turns the whole chain off.

**+ effect…** opens the picker, **Preset…** saves or applies a whole chain, and the copy and paste
icons move chains between events (curves included). The first node of a video event is
**Geometry** — position, zoom, rotation, crop and anchor — and it cannot be removed. The boxes
after the event's own effects are what else changes it: the morpher layers over it and its
track's effects; double click one to open its window.

**Ctrl+Shift+click** a node (or right click it → **Show the picture after this effect**) to see the
event as it looks right after that effect; **Esc** brings the full picture back.

![The video effect gallery](../images/video-fx.webp)

### Branches and Merge

The graph can branch. Every node has a dot on its right (its
output) and on its left (its input):

- drag from an output to **empty space**: the picker opens there, and the effect you pick
  starts a branch — a row under the chain. A node that does not reach **Out** is dim and is
  not applied;
- **Merge** is the first row of the picker. It stands before Out with the chain as its
  **Background**; the branch you dragged from goes to its **Foreground**. Its **Mode** and
  **Mix** are in the node: the blend modes of tracks for a picture, Sum or Crossfade for
  sound. A third dot, **Matte**, takes a branch whose brightness (or transparency, or the
  inverse of either) says where the Foreground shows;
- drop a wire on a dot to connect it; pull a wire off a Foreground or Matte dot to take it
  off; drop a wire that comes from an unused branch on **Out** to make that branch the result;
- drop a node on a wire to put it there; in a chain that branches the picker adds after the
  selected node;
- a compressor on a sound chain has a **Key** dot: wire a branch into it and it reacts to
  that branch.

Each gesture is one step of Undo. Slowed+Reverb, Datamosh or a pitch effect in a branch reads
the footage a second time — the node says *Reads the source again*, and the event shows a
second line of what is ready over its own. A layer makes at most four reads and holds at most
four branches at once; the first Geometry always stands before the first branch.

The picker is a gallery: each video effect and each preset variant is previewed on the
event's own frame. Type to filter.

**Video:** Geometry, Mirror, Corner Pin, Blur, Sharpen, Radial Blur, Greenscreen, Drop
Shadow, Edges, Noise, VHS, EventGrid, Vignette, Pixelate, Halftone, Glow, Pan 3D,
Cylinder 3D, Color Grade, Duotone, Posterize, Chromatic Aberration, Lens Distort, Twirl,
Ripple, Kaleidoscope, the [simulations](#simulations) VHS Tape, Camera ISP and Datamosh —
and Slowed+Reverb, which slows the picture too.

Every colour field has a **pipette**: press it and click a colour anywhere in the program. An
effect with a centre (Radial Blur) shows a crosshair on the preview to drag.

**Audio:** Gain, Slowed, Slowed+Reverb, Pitch Shift, Filter, EQ, Distortion, Bitcrusher, Tremolo,
AutoPan, Vibrato, Chorus, Flanger, Phaser, Delay, Compressor, Gate, Limiter, Stereo
Width. Effects that look ahead (the limiter, pitch shift) are latency-compensated, so
the sound stays in sync with the picture.

## Greenscreen

Press **Analyze** beside the key colour: five moments of the event are looked at, the green or
blue screen is found, and the colour, **Tolerance**, **Softness** and **Despill** are set in one
undo step. A parameter with a curve keeps it. With no green or blue area in the picture nothing
changes, and the status line says so. The same button works on a layer and on a track, where it
reads the event under the cursor.

- **Tolerance** is how far from the screen's colour a pixel may lie and still go; **Softness**
  is the part of it that fades.
- **Automatic balance** weighs the two other channels by the screen: a blue screen and a green one
  key alike. Switch it off to set **Balance** yourself.
- **Despill** takes the screen's light off the subject. *Keep brightness* gives the luma back (light
  hair stays light), *Replace with colour* fills with the colour you pick, *Subtract only* does
  neither.
- **Edge choke** moves the rim in (positive) or out, **Edge soften** blurs it, both in pixels.

To see what the key leaves, Ctrl+Shift+click its node: the badge over the preview offers
*Composite*, *Matte* (the transparency as grey), *Status* (what is almost black or almost white is
tinted, so that dirt shows) and *Screen* (what the key takes for its screen). Every video node
has the first three. Esc ends it; a render never holds it.

## Slowed

**Slowed** is the event's speed alone, with no reverb: the pitch follows the speed, as a record played
slower. Ctrl+drag an event's edge on the timeline to set it by the length; the effect holds the speed,
and a speed chip after the event's name shows it. An event has one speed: Slowed and Slowed+Reverb do
not sit on one event together.

## Slowed+Reverb

![Slowed+Reverb with automated rate and mix](../images/slowed-reverb-automation.webp)

- **Rate** slows the material (0.86 is a classic "slowed" feel).
- **Mix** sets how much reverb is heard.
- **Delay, Damp, Decay, Wet, Pre-delay and Width** shape the reverb itself.

On a linked pair the picture slows down with the sound. The video side has its own
switch in the chain, so you can slow only the sound.

The rate is a real time map. The event's filmstrip and waveform show the material it
actually plays, and the timeline cursor stays in sync with them.

## Automation curves

Any numeric parameter can change over time:

1. Press **+ curve** under the parameters and pick the parameter. It appears as a
   coloured button above the graph.
2. Click on the graph to add keys and drag them with the mouse. The parameter field
   always shows the value at the playhead; editing the field edits the key under the
   playhead.
3. Each key sets the shape of the segment after it:
   - linear, smooth, ease in, ease out;
   - hold (a step);
   - zigzag (triangle, square or sine, with periods and amplitude);
   - a formula.

   A curve can also be *linked* to another property, with an expression.
4. Select several keys (Shift+click, or drag across the segments) and drag one: they all move by
   the same time and value.
5. Switch **Graph** / **Table** to edit the same keys as numbers.
6. **Copy the envelope** / **Paste the envelope** move curves between parameters, events
   and even different effects. Matching fields are pasted silently; for the rest you
   choose.

Keys are stored in the time of the source material. Trimming or moving an event never
shifts its automation relative to the picture.

The same curves drive transitions, generators (an animated title is just curves on the
title), the Geometry node and published reel parameters.

## Masks

A mask decides where a picture, an effect or a track shows.

- **On the event's picture:** select one video event under the playhead, right-click the
  preview → **Mask** → **Rectangle**, **Ellipse** or **Pen**, and draw on the picture. The
  mask follows the event when you move, scale or rotate it. Its list is the **Masks** group
  of the Geometry slot.
- **On one effect:** the **Masks** group under that effect's parameters in the effects
  window. The effect then works only inside the mask — a blur on a face, a colour in a
  corner.
- **On a track:** the **Masks** group of the track window. A track's masks do not animate.

Drawing: drag for a rectangle or an ellipse (<kbd>Shift</kbd> — a square or a circle,
<kbd>Alt</kbd> — from the centre). With the pen, click for a corner point, click and drag
for a smooth one; click the first point or press <kbd>Enter</kbd> to close the path,
<kbd>Backspace</kbd> removes the last point, <kbd>Esc</kbd> cancels. Afterwards drag the
points, the handles, the body, the feather handle; <kbd>Alt</kbd>+click a point switches it
between corner and smooth, double-click the outline adds a point, <kbd>Delete</kbd>
removes the selected one. **Edit on the picture** brings a mask's points back to the
preview.

**Magic wand** (right-click the preview → **Mask** → **Magic wand**, or the button in a **Masks** group) selects a
region by its colour: click the picture and the region of that colour around the point becomes the mask; click again to
add more, <kbd>Ctrl</kbd>+click to take a region away, <kbd>Backspace</kbd> drops the last point, <kbd>Esc</kbd> ends.
Drag a point to move it, drag the ring around it to widen the **Tolerance**. Its row adds **Every matching pixel** (not
only the region touching the point), what is compared (**Colour**, **Brightness** or **Hue**) and **Fill holes**. The
outline is found anew on every frame from the picture under the mask, so it follows the object while its colour holds; a
point can be keyed to follow it. It works on an event, on a track and on a composition.

Each mask has **Mode** (Add, Subtract, Intersect, Difference — how it combines with the
masks above it; they combine from the top down), **Invert**, **Opacity**, **Feather** with
a **Falloff** (Smooth or Linear) and **Expansion**. Opacity, feather and expansion take
curves like any parameter. The stopwatch **Animate the shape** keys the whole shape at the
playhead; after that, dragging a point at another moment keys the shape there.

A project with masks is saved as `.ktren` format 2; older versions of the program cannot
open it.

## Simulations

These effects (the **Simulation** category of the picker) model the device and its
process; the look follows from the causes. Their noise and defects are the same on every
play, seek and render.

**VHS Tape** writes the picture to a tape the way a VHS deck does — brightness on an FM
carrier, colour on a low colour-under carrier, slanted tracks from heads on a spinning
drum — and plays it back. Its panel is a deck: PAL or NTSC, SP, LP or EP, 2 or 4 heads,
Play or Still, TBC, Dropout compensator, Comb filter, tracking. Click a head on the drawn
drum to set it Clean, Dirty, Clogged or Chipped. **Two decks** records on one and plays on
another. Presets: Good deck, Dirty heads, Clogged head, Chipped head, 4-head still, Worn
rental tape, LP. The older **VHS** effect is a quick look without the process.

**The sound of the tape.** Put VHS Tape on an event with linked audio and the audio gets
**VHS Tape** too — the same deck, one panel: its **Sound** section chooses **Hi-Fi**,
**Normal (linear)** or **Mix**, mono or stereo linear tracks, **Dolby B**, the audio head's
gap and dirt, the bias and the record level. Hi-Fi is FM written by the drum's heads: a
clogged or dirty head, mistracking or a dropout breaks the sound in the same field the
picture loses. The linear track is read by a still head at the tape's speed: LP is duller,
the narrow stereo tracks hiss more, and the capstan's flutter wobbles the pitch. Its checkbox
in the audio's chain lets the deck's sound out or keeps the event's own.

**Camera ISP** treats the frame as a developed picture: it undoes the source camera into a
scene, films it through a simulated lens (defocus, distortion, chromatic aberration,
vignetting, colour shading) onto a colour mosaic (RGGB and its phases, Quad Bayer,
X-Trans, RGBW, RGB-IR) and a sensor that counts electrons with real noise, then develops
it with the camera's processor: black level, row/column correction, defect pixels, green
equalisation, raw denoise, lens shading, white balance, demosaic, distortion and CA
correction, colour matrix, tone curve, denoise, sharpening, YUV. Every block can be
switched off or set wrong; **View** shows the picture after any stage. Presets: Phone at
night, Cheap webcam, Security cam, IR, Cinema raw, Wrong CFA phase, No IR-cut filter.

**The sound of the camera.** Put Camera ISP on an event with linked audio and the audio gets
**Camera ISP** too: the event's sound is filmed again through the device's **Microphone** —
the last block of the panel. The scene's level and the wind reach an acoustic port (a real
resonator: its diameter, length and cavity set its peak), the capsule adds its noise and
overloads, the **Automatic gain control** lifts quiet moments so the room breathes between
words, **Noise suppression** takes the floor down and leaves its artefacts when pushed, and
the device's codec finishes it: AAC, 16 kHz PCM or 8 kHz G.711. The looks set all of it:
Phone at night, Cheap webcam and Security cam each sound like the device they film with.
Cinema raw and the two defect presets keep a plain camera microphone.

**Datamosh** encodes the clip with its own small video codec — motion search, a
prediction loop, quantised detail, keyframes — and breaks it on purpose. The encoding runs on the
graphics card, or through Vulkan on the processor when there is no card. **Mosh** drops the
keyframes, so the previous shot is dragged by the new shot's motion; **Bloom** repeats one
frame's motion; **Freeze reference** holds the picture being moved; the vectors can be
scaled, turned, swapped or taken from the track above or below (**Vectors from**); detail
or whole blocks can be lost. These take curves: switch the mosh on and off on the beat, or
put a **Reset** key where the picture should start clean. A new Datamosh is **Sharp**: the codec
decides the break at its own size and the picture is carried at the project's size; untick it for the
soft picture of the codec's size. Presets: Cut mosh, Bloom,
Transplant, Melt. A frame looks the same whether you play up to it, jump to it or render
it.

**The sound of the stream.** Put Datamosh on an event with linked audio and the audio gets
**Datamosh** too: the sound is coded by a small audio codec into the same stream and broken
at the same moments. A dropped keyframe takes its audio packet with it — the decoder patches
the gap and the sound smears until the next intact keyframe, so a **Reset** key heals both;
**Bloom** repeats a packet, **Freeze reference** holds the codec's prediction, **Residual**
and **Loss** act on the sound as on the picture. The panel adds the **audio bitrate** and
**spectral prediction**.

## Track effects and ducking

Every track has its own chain in the track window (right-click the header). VHS Tape and Camera ISP
may stand on a whole video track: their sound is played by that track's audio track, the one of the
same number or the one you pick in **Device sound**. Datamosh works on events and on morpher layers. The
compressor has a sidechain key: put it on the music track, key it from the dialog track,
and the music ducks under speech — that is the **Audio ducking** section of the track
window.

Next: [The morpher](morpher.md).
