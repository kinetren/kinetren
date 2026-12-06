#!/usr/bin/env python3
"""Live scenario fx-graph v1b (kkt-26.11.18b U3, U7, U8): the effects chain as a node editor.

The owner asked for a compact graph in place of the chain strip, one style in every window, fitting
without scrolling, with two or three sliders in a node and a big device kept small. The scene is
OURS (R.67): a video event and its linked audio under a morpher layer carrying Blur and VHS Tape on
the picture and a Gain on the sound, and a second event carrying Camera ISP.

PATH (ui-reach spec, "Every effect chain is edited in one node editor that fits its window"):
1. double click the morpher block → its window: the node editor, Blur and VHS Tape on the picture
   lane, Gain and the tape's sound on the sound lane, the tape's two halves in one column;
2. drag Blur onto VHS Tape → Blur stands after the tape (one lane, one undo step);
3. double click the audio event → its effects window: its nodes, then the layer's box and the track's
   box with its key → double click the track's box → the track's window with the key box under its
   compressor → double click the layer's box → the layer's window;
4. double click the Camera ISP event → its effects window: the ISP node with its main sliders, the
   whole ISP panel below;
5. Ctrl+Shift+click the Geometry node → the preview shows the picture before the ISP with the badge
   "Viewer: Geometry" → Esc → the whole picture, the window stays.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, require_tools  # noqa: E402

SEC = 90000


def scene(dest):
    clip = lambda i, kind, start, fx: {  # noqa: E731
        "id": i, "link_group": 1 if i < 3 else None, "kind": kind, "lane": 0, "start": start,
        "duration": 6 * SEC, "source_in": 0, "media": 1, "gain_db": 0.0, "fx": fx,
    }
    project = {
        "format_version": 1,
        "settings": {"fps": 25, "width": 640, "height": 360, "sample_rate": 48000},
        "media": [{"id": 1, "path": "synth:ramp"}],
        "clips": [
            clip(1, "video", 0, []),
            clip(2, "audio", 0, []),
            clip(3, "video", 8 * SEC, [{"kind": "camera_isp"}]),
        ],
        # the audio track ducks under the music track: its compressor's key is the slot's source, track 4
        # (second-source-input: the former `key` row opens only through the import door)
        "tracks": [
            {"id": 1, "kind": "video"},
            {"id": 2, "kind": "audio", "fx": [{"kind": "compressor"}], "fx_in": [{"source": {"of": {"track": 4}}}]},
            {"id": 3, "kind": "morph"},
            {"id": 4, "kind": "audio"},
        ],
        "morphers": [{
            "id": 1, "lane": 0, "start": 0, "duration": 6 * SEC,
            "targets": {"on": "clips", "ids": [1, 2]},
            "patch": {
                "video_fx": [{"kind": "blur", "radius": 4}, {"kind": "vhs_tape"}],
                "audio_fx": [{"kind": "gain"}],
            },
        }],
        "overlap_layers": True,
    }
    with open(dest, "w") as f:
        json.dump({"kinetren": 13, "project": project}, f, indent=2)
    return dest


def field(app, name):
    return next((f for f in app.geom().get("fields", []) if f["param"] == name), None)


def patch(text):
    doc = json.loads(text)
    found = []

    def walk(node):
        if isinstance(node, dict):
            if isinstance(node.get("patch"), dict):
                found.append(node["patch"])
            for v in node.values():
                walk(v)
        elif isinstance(node, list):
            for v in node:
                walk(v)

    walk(doc)
    return found[0] if found else {}


def kinds(chain):
    return [s.get("kind") for s in chain or []]


def main(out):
    require_tools()
    proj = scene(os.path.join(out, "node_graph.ktren"))

    with Live("node_graph", out, project=proj) as app:
        app.double_click(app.x_at(3 * SEC), app.lane_y("morph", 0, frac=0.5))
        app.expect(app.until(lambda: field(app, "fx.slot.3") is not None), "the morpher's node editor shows four nodes")
        app.step("morpher", "double click on the morpher block → the node editor: picture lane over sound lane, the tape's halves in one column")
        tape, snd = field(app, "fx.node.1"), field(app, "fx.node.3")
        app.expect(tape is not None and snd is not None, "the tape's two nodes are drawn")
        if tape and snd:
            app.expect(abs(tape["x"] - snd["x"]) < 1.5 and snd["y"] > tape["y"], f"the halves stand in one column: {tape} / {snd}")
        graph = field(app, "fx.graph")
        app.expect(graph is not None, "the graph publishes its place")

        blur, vhs = field(app, "fx.slot.0"), field(app, "fx.slot.1")
        if blur and vhs:
            win = geometry()
            app.drag(win["x"] + int(blur["x"] + blur["w"] / 2), win["y"] + int(blur["y"] + blur["h"] / 2),
                     win["x"] + int(vhs["x"] + vhs["w"] / 2), win["y"] + int(vhs["y"] + vhs["h"] / 2))
        app.expect(app.until(lambda: kinds(patch(app.saved_text()).get("video_fx")) == ["vhs_tape", "blur"]),
                   "Blur dragged onto VHS Tape stands after it")
        app.step("reordered", "Blur dragged onto VHS Tape → it stands after the tape; the sound lane is untouched")
        p = patch(app.saved_text())
        app.expect(kinds(p.get("audio_fx")) == ["gain", "vhs_tape_sound"], f"the sound lane kept its order: {kinds(p.get('audio_fx'))}")
        # the graph is a canvas (canvas-view D2): Ctrl+wheel over a node eases it larger about the pointer
        node = field(app, "fx.node.1")
        if node:
            win = geometry()
            cx, cy = win["x"] + int(node["x"] + node["w"] / 2), win["y"] + int(node["y"] + node["h"] / 2)
            app.ctrl_wheel(cx, cy, -2)
            app.expect(app.until(lambda: (field(app, "fx.node.1") or {}).get("w", 0) > node["w"] * 1.3),
                       "Ctrl+wheel over a node zoomed the graph about it")
            app.step("zoomed", "Ctrl+wheel up over VHS Tape → the graph grows smoothly around it, its sliders larger")
        app.click_probe("fx.graph.fit", "Frame all")
        app.step("framed", "Frame all → the whole graph in view again")
        app.key("Escape")

        # the preview is the same canvas (canvas-view D3): Ctrl+wheel zooms it, Shift and the numpad's 0 fit it
        pic = field(app, "preview.picture")
        app.expect(pic is not None, "the preview publishes its picture")
        if pic:
            app.hover_probe("preview.picture", "the preview's picture")
            win = geometry()
            app.ctrl_wheel(win["x"] + int(pic["x"] + pic["w"] * 0.7), win["y"] + int(pic["y"] + pic["h"] * 0.6), -2)
            app.expect(app.until(lambda: (field(app, "preview.picture") or {}).get("w", 0) > pic["w"] * 1.3),
                       "Ctrl+wheel zoomed the preview")
            app.step("preview-zoomed", "Ctrl+wheel up over the preview → the picture grows smoothly around the pointer")
            app.key("shift+KP_Insert")
            app.expect(app.until(lambda: abs((field(app, "preview.picture") or {}).get("w", 0) - pic["w"]) < 1.0),
                       "Shift with the numpad's 0 fitted the preview")
            app.step("preview-fit", "Shift + the numpad's 0 → the whole picture again")

        # what applies after the event: the layer's box and the track's box with its key
        # above the volume rail (a double click on it resets the level)
        app.double_click(app.x_at(3 * SEC), app.lane_y("audio", 0, frac=0.15))
        # the pair is ONE graph (fx-graph D10): the picture lane's layer box (0), the sound lane's layer
        # box (1) and its track's box with the key (2)
        app.expect(app.until(lambda: field(app, "fx.ctx.2") is not None), "the pair's graph shows both lanes' layer boxes and the track's box")
        app.step("context", "double click on the audio event → one graph of the pair: each lane's layer box, the sound lane's track box with its key")
        app.double_click_probe("fx.ctx.2", "the track's box")
        app.expect(app.until(lambda: field(app, "fx.key.0") is not None), "the track's window draws the key under its compressor")
        app.hover_probe("fx.key.0", "the key box")
        app.step("track-window", "double click on the track's box → the track's window: the key box wired into the compressor")
        app.double_click_probe("fx.ctx.0", "the layer's box")
        app.expect(app.until(lambda: field(app, "fx.head") is not None), "the layer's box opened the morpher's window")
        app.step("layer-window", "double click on the layer's box → the morpher's own window")
        for _ in range(3):
            app.key("Escape")
        # three windows, three Esc: one left open publishes its own nodes under the same names, and the
        # clicks below would go to it (found-defects 905)
        app.expect(app.until(lambda: field(app, "fx.graph") is None), "three Esc closed the three windows")

        app.double_click(app.x_at(11 * SEC), app.lane_y("video", 0, frac=0.5))
        app.expect(app.until(lambda: field(app, "fx.graph") is not None and field(app, "fx.node.1") is not None),
                   "the ISP event's node editor")
        app.step("isp", "double click on the Camera ISP event → its node: the look's main sliders; the whole panel below")
        node = field(app, "fx.node.1")
        app.hover_probe("fx.graph", "the graph's canvas")
        app.click_probe("fx.node.1", "the ISP node")
        app.step("isp-selected", "a click on the ISP node selects it; its whole panel stays below")
        if node:
            app.expect(node["h"] <= 22 + 3 * 22 + 4 + 1, f"the ISP node stays small: {node['h']} px")

        # the Viewer (fx-graph D11): the picture after the Geometry node, before the ISP; the node is
        # read once the program has settled (the step before opened the ISP's whole panel)
        app.settle()
        geo = field(app, "fx.slot.0")
        if geo:
            win = geometry()
            app.click(win["x"] + int(geo["x"] + geo["w"] / 2), win["y"] + int(geo["y"] + geo["h"] / 2), mods=("ctrl", "shift"))
        app.expect(app.until(lambda: field(app, "preview.viewer") is not None), "Ctrl+Shift+click on the Geometry node turned the Viewer on")
        app.step("viewer", "Ctrl+Shift+click on Geometry → the preview shows the picture before the ISP, the badge “Viewer: Geometry”")
        app.key("Escape")
        app.expect(app.until(lambda: field(app, "preview.viewer") is None), "Esc gave the whole picture back")
        app.expect(field(app, "fx.graph") is not None, "the effects window stayed open")
        app.step("viewer-off", "Esc → the whole picture again, the effects window stays")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out"))
