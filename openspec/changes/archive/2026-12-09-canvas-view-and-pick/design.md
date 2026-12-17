# Design: canvas-view-and-pick

## Context

- The graph (`node_editor.rs`) had no view: "zoom" switched chips ↔ nodes, a middle drag panned horizontally in the
  detailed level only, and Ctrl+wheel was read through the canvas response's `hovered()` — false whenever the pointer was
  over a node (a child UI), so it worked "only aimed into emptiness". `GraphKey::Fit` reset a view whose only state was
  the level and the pan: nothing visible happened.
- The preview (`viewer.rs`) zooms in steps (25…400 %) with no animation; the wheel pans only when zoomed.
- The numpad: with NumLock on, X11 turns Shift+KP0 into KP_Insert, so egui's logical key is `Insert` and the table's
  `Shift+0` (`PreviewFit`) never matches; the physical key is still the digit.
- A node's name label alone selected it.

## D1. One view: `CanvasView`

`canvas_view::CanvasView { scale, center, target, … }` maps content points to the canvas rectangle. `input(ui, rect,
content)` reads, while the POINTER is in the rectangle (`rect_contains_pointer`, never a response's `hovered`): the zoom
delta (Ctrl+wheel, a pinch) → a new target scale anchored at the pointer; the wheel → a pan when the content exceeds the
view on that axis (else the parent scrolls; a consumed scroll is taken out of the input); a middle drag → a pan with the
grabbing cursor. The view moves toward its target by an exponential approach (analytic, τ = 60 ms, any frame time: R.9's
rule) and asks a frame only while it moves (idle-cpu). `frame_all(content)` sets the target that fits the content with a
margin. Keys reach it through the table (`ZoomIn`/`ZoomOut`/`ZoomFit`/`PreviewFit`) scoped to the canvas under the pointer.

Rejected: an egui layer transform for the graph (its accessibility rectangles stay untransformed — the harness and the live
scenarios press nodes by them — and popups opened inside it are placed by untransformed rectangles).

## D2. The graph zooms by its layout

The layout stays in content units; the draw maps every rectangle through the view and scales the type of a node's child UI
by the scale. Chips and detailed nodes are levels of detail chosen by the scale (below `CHIP_SCALE` chips). The canvas is a
viewport of its own height (the content's at Fit, bounded), so zooming does not grow the window.

## D3. The preview

`Viewer2d` keeps its meaning (Fit or a percent of the project's pixels) on the shared view: the percent is continuous,
the menu's steps are targets, the corner shows the rounded percent; Fit is `frame_all`.

## D4. The numpad

`controls::lookup` retries with the event's physical key when the logical one is a navigation key a numpad digit gives
under Shift (Insert, End, ArrowDown, PageDown, ArrowLeft, ArrowRight, Home, ArrowUp, PageUp, Delete) and the physical one is
a digit: the person pressed the digit.

## D5. Arm-and-pick

One behaviour for every control that arms a pick: a drag completes on its release over a target, a click arms and waits
for a click on one; Esc (among the cascade's first steps), a right click and a click on empty space put it down; the
crosshair; the target tinted and outlined (3 points), a refused one in the error colour with its reason before the
release or the click; a thing a window covers is no target. Waiting for a click, the source pick's layer under the
windows takes the clicks the timeline and the bin would take (a click that picks does not also select or move the
playhead).

## Class walk

**Canvases.** The preview (on the shared view: continuous zoom, glide, Ctrl+wheel anywhere, the wheel and a middle drag
when zoomed, Fit); the effect graph (its own reading through `hovered()`, no real zoom — parked on `canvas-graph-wip`,
built from spec-features' `canvas-view` design); the automation curves (their own scale; with `canvas-view`); the
timeline (its own wheel table by style, `controls::Wheel`: not a canvas of this class, left); the EQ's response graph
(no zoom: left); the mask editor and the gizmos over the preview (they take the preview's canvas rectangle: follow it).

**Picks** (the walk in full: the source dot, the colour pipette, the mask tools and the wand, the parameter link):
- the source dot (graph nodes, the home dot, the generator's Hears): drag only, its own Esc after which the cascade also
  closed the window, no cursor, a faint outline under windows, the kind and the owner refused only after the release,
  a target under a window accepted, the vectors dot past the canvas's edge, a dead dot in the morpher's patch — all fixed;
- the pipette: click only, a drag on the layer kept it armed, no right click — a drag out of the button takes the colour
  at its release, a right click puts it down, a ring at the pointer;
- the wand: a press that moved kept no seed — it seeds at the press; the other mask tools draw by a drag already;
- the parameter link (R.61): a menu, no pick — nothing to do.
- **Left as a follow-up**: picking a morpher patch's source by mouse (the patch has no owner the pick names yet).
