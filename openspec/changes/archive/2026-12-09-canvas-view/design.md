# Design: canvas-view

> DESIGN ONLY, revision 1 (2026-12-06), base orch `f205af6f`. The owner's z5/z6 of kkt-26.12.05; UI checklist 31.
> Implementation-ready for fx-graph.

## Context (read in the code)

| Canvas | File | Today |
|---|---|---|
| effect graph | `src/apps/kt-app/src/node_editor.rs` | no zoom: `View { detail: Option<bool>, pan: f32 }`; detailed nodes or chips wrapped into bands, `per_band` from the window width (~685); Ctrl+wheel flips the layout only on `canvas_resp.hovered()` (~731); a middle drag pans x in detail; a double click resets; the canvas height = content height (`allocate_exact_size`); nodes placed from `canvas.left()/top()` and `view.pan` |
| preview | `src/apps/kt-app/src/viewer.rs` (`Viewer2d`), `app.rs` ~5365 (middle drag) | `Zoom::Fit` or `Pct` of `STEPS` [25, 33, 50, 100, 200, 400]; `zoom_delta` gathered to steps of 10 %; the pan clamped to keep a tenth (`KEEP`); `canvas_rect` is the one rect the picture and every overlay (`geomctl`, `maskctl`, `handlectl`) use |
| curves | `src/apps/kt-app/src/automation.rs` (`AutoView.win`) | the time window zooms anchored under the pointer (~867–892); the value axis fits itself, frozen during a drag |
| timeline | `src/apps/kt-app/src/timeline.rs` ~2441–2530 | the style's wheel map (`controls.rs` `Wheel`); Ctrl+wheel anchored under the pointer; Shift+Ctrl+wheel the track heights anchored at the row; `view_start` + ticks per pixel |

The key table (`controls.rs`): `ZoomIn`, `ZoomOut`, `ZoomFit` (the timeline), `PreviewFit` (Shift+Num0 in every
style); the graph takes Fit/Detail/Chips through `GraphKey` while the pointer is over it.

egui facts that decide the design:
- a layer transform blurs text and egui's accessibility rects ignore it: the harness and the live scenarios press by
  those rects (the reason `node_editor.rs` gave for refusing a scaled layer);
- egui eases Ctrl+wheel `zoom_delta` over frames past the release of Ctrl (the timeline's comment ~2466);
- glyphs are rasterized per pixel size.

## D1. The widget

```rust
// src/apps/kt-app/src/canvas_view.rs
pub struct CanvasView {            // kept per canvas id in egui temp memory (not stored in the project)
    zoom: f64, pan: DVec2,         // screen px per canvas unit; the canvas point at the viewport's top-left
    to: Option<(f64, DVec2)>,      // the eased target
    pub fit: bool,                 // sticky: the view follows the viewport and the content (D1.5)
}
pub struct CanvasOpts { axes: Axes /* Both | X */, zoom: (f64, f64), plain_wheel: PlainWheel /* Parent | Pan */,
                        pad: f32 /* Frame all's margin, screen px */ }
pub struct Xf { scale: f64, origin: DVec2, viewport: Rect }   // canvas → screen
impl Xf { fn pos(&self, p: DVec2) -> Pos2; fn rect(&self, r: DRect) -> Rect; fn len(&self, l: f64) -> f32;
          fn canvas(&self, p: Pos2) -> DVec2; }
impl CanvasView {
    pub fn show(&mut self, ui: &mut Ui, id: Id, viewport: Rect, content: DRect, opts: &CanvasOpts) -> (Xf, Response);
    pub fn frame_all(&mut self, viewport: Rect, content: DRect, opts: &CanvasOpts, ease: bool);
    pub fn zoom_by(&mut self, factor: f64, anchor: Pos2, ...);   // a key, a pinch
    pub fn moving(&self) -> bool;
}
```

1. **f64 state.** The timeline's axis is ticks: ten hours is 3.2·10⁹ ticks, past f32's exact range. The screen
   coordinates out are f32.
2. **Ctrl+wheel and a pinch anywhere over the canvas.** The input is read when the pointer is in the viewport AND
   `ctx.layer_id_at(pointer) == ui.layer_id()`. A hovered child (a node, a slider) does not hide the canvas, and a
   popup or window above it does. The notches come from raw `Event::MouseWheel` with its modifiers, not from
   `zoom_delta`, so egui's own tail after Ctrl is released never zooms. A pinch is `Event::Zoom`. A used wheel event is
   consumed (`input_mut`), so the window body behind does not scroll as well.
3. **Smooth, about the pointer.**
   - A notch multiplies the TARGET zoom by 1.2 (a pinch by its factor), clamped to the range.
   - The target pan keeps the canvas point under the pointer fixed: `pan' = p_c − (p_s − origin)/zoom'`.
   - Each frame the shown zoom eases toward the target in log space with τ = 80 ms of `stable_dt`; the pan is derived
     from the same anchor each frame, so the anchor stays under the pointer during the ease, not only at its end.
   - The ease ends within 0.25 px and asks a repaint only while it moves (invariant 12; rule 12 of the root).
4. **Pan**: a middle drag (the wheel pressed is the middle button) pans both axes; `Axes::X` pans x only. A plain wheel
   follows `plain_wheel`. `Parent` leaves it to the window body: the graph's rule since kkt-26.11.18b, "a graph that
   ate the wheel stopped the form from scrolling". `Pan` scrolls the canvas, Shift for the other axis. The timeline
   keeps its style map (D5).
5. **Frame all**: the content rect plus `pad` fills the viewport, eased. `fit = true` after it; while `fit`, a change
   of the viewport or the content re-frames (no ease on a resize). Any zoom or pan sets `fit = false`. A double click
   on empty canvas is Frame all, as today in the graph.
6. **Keys**: the table's `ZoomIn`/`ZoomOut`/`ZoomFit` act on the canvas under the pointer (the `GraphKey` precedent,
   `KtApp::graph_keys`), about the pointer for in/out; with the pointer over no canvas they act on the timeline, as
   today. `PreviewFit` stays the preview's Frame all.
   - In every style that binds Shift+Num0 an alias row adds `Shift+Insert`, scoped to the pointer over a canvas and no
     focused text field. A numpad with NumLock on sends Shift+Num0 as Shift+Insert, which is the owner's z6.
   - `Plus`/`Minus` are the '+'/'−' keys in egui, the numpad's included (`Minus` is the main '−' key too): they join
     `ZoomIn`/`ZoomOut` beside each style's own keys, scoped the same way, and only bare or with Shift (spec-features'
     B1: with Ctrl, '−' is the interface's scale in four styles, and it shrank the interface AND zoomed the preview).
   - *Built (executor, 2026-12-06), instead of the alias row*: `controls::numpad_digit` (canvas-view-and-pick D4) reads
     the PHYSICAL digit where Shift turned a numpad digit into a navigation key, in `Controls::pressed`. Every
     numpad digit under Shift is then the digit in every table (no row per style), and a real Insert key stays Insert
     (an alias row made Shift+Insert, a paste in other programs, a Frame all over a canvas). Guard t4414. The +/− keys
     join the zoom keys over the preview (`KtApp::preview_keys`) and over the graph (`KtApp::graph_keys`), both through
     `add_plus_minus`, never with Ctrl or Alt: t4414 (Ctrl+'−' leaves the preview's zoom and scales the interface),
     t3002 (bare '+' zooms the graph, Ctrl+'+' does not).

## D2. The effect graph on the canvas, step by step

The 21 named constants at the top of `node_editor.rs` and the inline numbers (fx-graph counted 78 in all) stay as they
are: they become CANVAS UNITS. What changes is the origin, the paint, and the few that are screen tolerances.

1. **Split the layout from the paint.** A pure `fn graph_layout(edit, lanes, mode) -> GraphRects` returns, in canvas
   units with the origin (0, 0): every node, chip, context box, key box, the lane ends, the wire polylines and the drop
   zones. Today's code computes them from `canvas.left() + PAD − view.pan` and `canvas.top()` (6 places): those become
   `PAD` and `0`. *Guard t4441*: at zoom 1, pan 0, every rect `Xf::rect(r)` equals what the current code produced for
   the same chains, captured as a fixture before the change.
2. **Classify every number.**
   - Layout (canvas units): `NODE_W`, `NARROW_W`, `GAP`, `END_W`, `HEAD_W`, `HEADER_H`, `ROW_H`, `LABEL_W`,
     `NODE_PAD`, `LANE_GAP`, `CHIP_W`, `CHIP_H`, `CHIP_GAP`, `PAD`, `CTX_W`, `KEY_H`, `ARM_GAP`, `TRACK_H`, `BRANCH_ZONE`.
   - Screen tolerances (screen px, divided by the zoom when compared in canvas units): `WIRE_GRAB`, `SLOT_GRAB_PAD`,
     the drag thresholds, the socket hit radius.
   - The window-height share `DETAIL_SHARE` becomes the viewport's height bound (D2.6).
   - The inline numbers go through the same split. A literal that stays in the paint code is a defect, checked by
     review of the diff.
3. **Paint through the transform.**
   - Every `painter` call takes `xf.rect(…)` / `xf.pos(…)`.
   - A stroke is `xf.len(w).max(1.0)`.
   - Text is `FontId::proportional(base × zoom)` with the size QUANTIZED to whole screen px. The glyph atlas then holds
     at most one set per pixel size on the way (risk R1).
   - Widgets inside a node (a main row's slider, the switch, the cross) are placed with `ui.put(xf.rect(r), …)` inside
     `ui.scope`, whose `Style` scales the text styles, `spacing.interact_size` and the paddings by the zoom.
   - Interactive rects are screen rects, so `field_probe::note` and the harness stay true.
4. **Level of detail by zoom**, replacing the detail/chips switch:
   - zoom ≥ 0.75: the detailed node with its widgets;
   - 0.45–0.75: the node drawn with its name and its rows' values as text, no widgets (a click selects; the form below
     edits);
   - < 0.45: the chip (name, switch).
   The thresholds are hysteretic (±0.03), so the level does not flicker during an ease. The chip is drawn at the same
   place as its node; nothing jumps.
5. **The banded layout survives only as a fit.** When Frame all of the one-row layout would land below 0.45, Frame all
   picks the BANDED layout (today's `per_band` from the viewport width) and frames that. The layout mode is kept in the
   view state with `fit`:
   - while `fit`, a width change re-bands;
   - after the person zooms or pans, the bands are frozen, so a resize moves nothing (fx-graph's "chip rows tied to the
     window width" is gone).
   This keeps the owner's "so as not to scroll" for long chains (kkt-26.11.18b U7) at the opening.
6. **The viewport's height.**
   - At the window's first frame the graph's viewport takes the framed content's height, bounded by
     DETAIL_SHARE × the window's visible height, with no floor above the content; the banded overview is bounded too, by
     drawing its bands smaller in steps of 0.1 down to half (found-defects 937's walk: the morpher's twelve-chip patch
     stood 432 pt tall in its narrow window and pushed the curve graph under the fold; t4606). The fit starts over from
     full size only in a room larger than the one it started in; a smaller room keeps stepping down from where it is,
     so dragging a window's edge never shows the bands at full size again for a frame (t4607) (found-defects 937: the floor of
     four chip rows for a chain of one row pushed the form and its curve graph under the window's fold; t4603).
   - After that the height stays until Frame all or a change of the chain's row count (no per-frame growth: checklist
     3).
   - The graph pans vertically when zoomed in.
7. **Input on the graph**, in this order:
   - a node or socket drag (D2.2 tolerances);
   - then the canvas: Ctrl+wheel, a middle drag, a double click, the keys.
   The selection click, the drop on a wire, Delete and the mute key are unchanged.
8. **What goes**: `View.detail`, the `GraphKey::Detail/Chips` pair (Ctrl+wheel is the zoom now; `ZoomIn`/`ZoomOut`
   over the graph zoom it), the wrap-on-every-frame.

Risks, named:
- R1, glyph atlas growth: quantized sizes, LOD text off below 0.45. *t4442* sweeps the zoom 0.3 → 2 → 0.3 and bounds
  the atlas's growth to the pixel sizes passed.
- R2, egui widgets at small sizes cannot be hit: no widgets below 0.75 (D2.4).
- R3, harness tests that press nodes at absolute points: none, they press by `field_probe` names (to be checked by
  fx-graph when built); the fixture of D2.1 catches a layout drift.
- R4, drop targets computed in mixed units: one conversion, `xf.canvas(pointer)`, at the top of the input pass.
- R5, cost: the layout is a pure function of the chain and the mode. It is cached by the chain's revision and the
  mode (no allocation per frame in the draw path, invariant 12); only the transform runs per frame.

### D2, as built (fx-graph, 2026-12-06)

- **Top-left framing.** Frame all puts the graph at the viewport's top-left (`CanvasOpts::center = false`), no larger
  than its natural size (`fit_max = 1`): a centred chain moved every node when a window grew, and the form below reads
  from the left.
- **The banded overview is left by a zoom or a pan, not frozen.** Its chips stand at their natural size (scale 1), so a
  zoom of the bands would scale chips that stay chips. A Ctrl+wheel or a middle drag over the overview goes to the one
  row at scale 1, the node under the pointer in the viewport's middle; Frame all comes back to the bands. After that
  first zoom no resize moves a node (t4443 holds the scenario's consequence).
- **Three levels** as D2.4 names them: `Lod::{Widgets, Text, Chip}` at 0.75 and 0.45 with ±0.03. The text level draws a
  row's label and its value (`widgets::param_text`, the number `param_value` shows) and a Merge's mode and a matte's
  source by name; the header's switch and cross stay at every level (a chip has them too, R.33).
- **No re-framing under a pressed button**, and Frame all's fit taken from the last frame's natural size before the
  layout: a window opening grows over frames and a fit taken after the layout drew a frame behind it.
- **t4441's fixture** was captured from the layout at zoom 1 of this branch, whose numbers are the old constants times
  the zoom (an identity at 1); building the pre-change tree a second time to capture it was not worth its 14 GB.

## D3. The preview on the canvas

- `Viewer2d` keeps its meaning (canvas = the project's pixels; `canvas_rect` the one source for the picture and every
  overlay) and takes `CanvasView` as its state:
  - `Zoom::Fit` = `fit`;
  - `Pct(z)` = zoom z/100 × ppp;
  - the range 10–800 %.
- **Continuous**: Ctrl+wheel and a pinch zoom smoothly about the pointer (D1.3). The corner button shows the rounded
  percent. The menu and `ZoomIn`/`ZoomOut` over the preview go to the next or previous value of `STEPS`, eased.
- The texture filter rule stays (nearest from 200 %). The pan clamp `KEEP` stays.
- The overlays (`geomctl`, `maskctl`, `handlectl`, the title box) read `canvas_rect` every frame, so they follow the
  ease with no change. *t4444* checks a mask vertex stays on its picture point at every eased frame.
- Frame all: `PreviewFit` (Shift+Num0) and its alias Shift+Insert (D1.6), the corner menu's Fit, and a double click
  with the middle button. The double LEFT click detaches the preview (unchanged).
- Not stored (A26), as today.

## D4. The curves

`AutoView.win` (time) becomes a `CanvasView` with `Axes::X`. Ctrl+wheel eases about the pointer (the existing anchor
formula ~886–892 is D1.3's), and a middle drag pans time. The "fit" request (~828) is Frame all, eased. The value axis
keeps its own fit and its freeze during a drag.

## D5. The timeline

- The timeline keeps its model (`view_start`, ticks per pixel, the style's `Wheel` map, the track heights).
- The zoom about the pointer goes through `CanvasView` with `Axes::X`: a Ctrl+wheel notch (or the style's zoom
  modifier) eases about the pointer; a middle drag pans time and tracks. `ZoomFit` is Frame all over the project's
  range, eased.
- **Follow during playback**: an eased zoom anchors at the pointer. Following is cancelled by a manual window move
  (item 14 of round 6), so a zoom made while following is such a move only when the anchor is not the playhead: then
  follow is cancelled as today. With the pointer outside the lanes, the anchor is the playhead and follow stays.
- Invariant 8: an eased zoom asks no decode. Peaks come from the pyramid and reel previews are keyed by neither zoom nor
  scroll; *t4446* counts zero decode requests over an ease.

## D6. The registry and its guard

`CANVASES` in `canvas_view.rs` lists each canvas (graph, preview, curves, timeline) with a harness opener and its probe
name. *t4447* runs every gesture on every entry, asserting the CONSEQUENCE, the content's screen rect:
- Ctrl+wheel over a child and over empty space (the rect scales about the pointer);
- a middle drag (moves);
- Frame all by key and by double click (the content fits);
- Shift+Insert where Shift+Num0 is bound;
- nothing repaints a frame after the ease.
A new zoomable view joins the list (checklist 31) or the guard cannot be green.

## D7. Class walk — "a view that zooms in steps, jumps, or ignores the pointer"

| Place | Today | Here |
|---|---|---|
| effect graph (effects window, morpher window, track window) | layout switch, hover-gated | D2 |
| preview, attached and detached | stepped | D3 |
| curve editor (every automation lane) | anchored, not eased | D4 |
| timeline | anchored, not eased | D5 |
| the meters, the perf panel graphs | not zoomable | not a canvas: no change |
| the bin's cards, the effect gallery, the guide | scroll only | not a canvas: no change |
| the interface scale (Ctrl+Alt+=) | the whole UI | not a canvas: no change |

### D7b, found while building — "a middle drag read as the primary's gesture"

egui's `drag_started()`/`dragged()` answer for any button. Where a canvas pans by the middle button, a widget under it
that reads them took the same drag for its own gesture.

| Place | Found | Now |
|---|---|---|
| curve editor | a middle drag swept segments; their shape row appeared and grew the window under the hand | the lane returns before its gestures while the middle button is down (t4445) |
| timeline | a middle drag started the primary's press: moved an event, trimmed, drew a rubber band | the press needs no middle button; a middle drag pans time and tracks (t4446) |
| effect graph, mask editor, handles, picks | `drag_started_by(Primary)` already | — |
| equalizer graph | a middle drag moved a band's point | the primary's only |
| transport speed slider | a middle drag changed the speed | the primary's only |
| status line (window move) | a middle drag moves the window | kept: the window manager's own convention, not a canvas |

## Rejected

- **A layer transform** (`Context::set_transform_layer`): blurred text, accessibility rects untransformed (the reason
  given in `node_editor.rs`).
- **Keeping the detail/chips switch beside a zoom**: two ways to the same change of size (rule 9), and the switch is the
  jump he named.
- **The plain wheel zooming the graph**: it took the window's scroll before, and he complained.
