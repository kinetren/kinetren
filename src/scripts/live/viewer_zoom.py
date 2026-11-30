#!/usr/bin/env python3
"""Live scenario preview-canvas-and-gizmos: the preview zooms out past the frame, and its handles live on the grey.

His words (`kkt-26.11.01b` B9, translated): when you try to fix the pan's zoom in the preview there is no way to
zoom the preview out to fix a large zoom, or to set the rotation — no proper control of the effect in the
preview, it looks cheap.

PATH (ui-timeline "A 3× pan is edited at 33 %", ui-reach "Twirl and Corner Pin by their handles"):

1. a striped event zoomed 2×, selected: its frame runs off the preview;
2. Ctrl+wheel down over the preview: the canvas shrinks, grey around it, the frame and its handles in view;
3. a corner of the frame is dragged inward on the grey: the zoom follows;
4. the rotation handle is dragged: the layer turns;
5. Shift+0: the whole picture again (Fit);
6. a Corner Pin is added in the effects window: four corners stand on the preview, the bottom right one is dragged;
7. the saved project holds the smaller zoom, the turn and the moved corner.
"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, pattern_media, poll_step, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def field(app, name):
    return next((f for f in app.geom().get("fields", []) if f["param"] == name), None)


def centre(f):
    win = geometry()
    return win["x"] + int(f["x"] + f["w"] / 2), win["y"] + int(f["y"] + f["h"] / 2)


def inside(outer, f):
    cx, cy = f["x"] + f["w"] / 2, f["y"] + f["h"] / 2
    return outer["x"] <= cx <= outer["x"] + outer["w"] and outer["y"] <= cy <= outer["y"] + outer["h"]


def saved_geometry(text):
    doc = json.loads(text)
    for c in doc["project"].get("clips", []):
        if c.get("geometry"):
            return c["geometry"]
    return {}


def main(out):
    require_tools()
    bars = pattern_media(out, "bars", 6)
    path = project_with_clips(os.path.join(out, "viewer_zoom.otio"), [(0.0, 6.0, bars)])
    # the event zoomed 2×: its frame runs off the preview at Fit, and at 25 % it is whole with its rotation handle
    with open(path) as f:
        doc = json.load(f)
    for t in doc["tracks"]["children"]:
        for c in t.get("children", []):
            if c.get("OTIO_SCHEMA", "").startswith("Clip"):
                c["metadata"]["kt"]["geometry"] = {"zoom": 2.0}
    with open(path, "w") as f:
        json.dump(doc, f, indent=4)
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("viewer_zoom", out, project=path) as app:
        app.click(app.x_at(2 * SEC), app.lane_y("video", 0, frac=0.5))
        app.expect(app.has_probe("geom.frame"), "the selected event's frame is drawn")
        pv = field(app, "preview.frame")
        br = field(app, "geom.br")
        app.step("zoomed", "the 2× event selected: its frame runs off the preview")
        if not (pv and br):
            return app.done()
        cx, cy = centre(pv)

        # Ctrl+wheel down until the frame's corners are on screen
        for _ in range(6):
            app._mods(["ctrl"], True)
            app.wheel(cx, cy, ticks=1)
            app._mods(["ctrl"], False)
            poll_step(0.2)
            zoom = field(app, "preview.zoom")
            area = zoom and field(app, "geom.frame")
            if area and field(app, "geom.br") and field(app, "geom.rot"):
                win = geometry()
                if all(inside({"x": 0, "y": 0, "w": win["w"], "h": win["h"]}, field(app, n)) for n in ("geom.br", "geom.rot")):
                    break
        app.expect(app.has_probe("preview.zoom"), "the zoom's button stands at the preview's corner")
        canvas = field(app, "preview.frame")
        app.expect(canvas and pv and canvas["w"] < pv["w"] * 0.9, f"the canvas shrank: {canvas} from {pv}")
        app.step("zoomed-out", "Ctrl+wheel down: the canvas is small, grey around it, the frame and its handles in view")

        before = saved_geometry(app.saved_text())
        br = field(app, "geom.br")
        if br:
            x, y = centre(br)
            app.drag(x, y, x - 40, y - 25)
            app.step("corner", "a corner of the frame dragged inward on the grey: the layer is smaller")
        rot = field(app, "geom.rot")
        if rot:
            x, y = centre(rot)
            app.drag(x, y, x + 60, y + 20)
            app.step("turned", "the rotation handle dragged: the layer turned")
        g = saved_geometry(app.saved_text())
        app.expect(g.get("zoom", 1.0) < before.get("zoom", 3.0) - 1e-3, f"the corner's drag shrank the zoom: {before} → {g}")
        app.expect(abs(g.get("rot", 0.0)) > 1.0, f"the rotation handle turned the layer: {g}")

        # the corner's menu: one step from it, then Shift+0
        if app.click_probe("preview.zoom", "the zoom's button"):
            app.expect(app.has_probe("preview.zoom.25"), "the zoom's menu lists the steps")
            app.click_probe("preview.zoom.25", "the 25 % item")
            app.expect(app.until(lambda: (lambda f: f is not None and f["w"] < canvas["w"] + 1)(field(app, "preview.frame"))),
                       "the menu's 25 % shows the canvas at a quarter")
            app.step("menu", "the zoom's menu at the preview's corner: 25 %")
        app.key("shift+0")
        fit = app.until(lambda: (lambda f: f is not None and pv is not None and abs(f["w"] - pv["w"]) < 2)(field(app, "preview.frame")))
        app.expect(fit, f"Shift+0 brought the whole picture back: {field(app, 'preview.frame')} vs {pv}")
        app.step("fit", "Shift+0: the whole picture again")

        # a Corner Pin's corners
        app.double_click(app.x_at(3 * SEC), app.lane_y("video", 0, frac=0.5))
        app.expect(app.has_probe("fxreg.add"), "the effects window opened")
        if not app.click_probe("fxreg.add", "the picker button"):
            return app.done()
        for ch in "corner":
            app.key(ch)
        cell = app.until(lambda: app.has_probe("fxreg.tpl.corner_pin", tries=1), timeout=10.0)
        app.expect(cell, "the gallery shows Corner Pin")
        if not cell or not app.click_probe("fxreg.tpl.corner_pin", "the Corner Pin cell"):
            return app.done()
        app.expect(app.has_probe("fx.handle.quad.x3"), "the Corner Pin's corners stand on the preview")
        # the bottom right one: the effects window stands over the top left
        c0 = field(app, "fx.handle.quad.x3")
        app.step("corners", "Corner Pin added: four corners on the preview")
        if c0:
            x, y = centre(c0)
            app.drag(x, y, x - 50, y - 30)
            app.step("pinned", "the bottom right corner dragged inward: the picture is pinned there")
        # a Twirl's ring and dial
        if app.click_probe("fxreg.add", "the picker button"):
            for ch in "twirl":
                app.key(ch)
            if app.until(lambda: app.has_probe("fxreg.tpl.twirl", tries=1), timeout=10.0):
                app.click_probe("fxreg.tpl.twirl", "the Twirl cell")
        app.expect(app.has_probe("fx.handle.radius.radius") and app.has_probe("fx.handle.angle.angle"),
                   "the Twirl's ring and dial stand on the preview")
        ring, dial = field(app, "fx.handle.radius.radius"), field(app, "fx.handle.angle.angle")
        app.step("twirl", "Twirl added: its ring and dial on the preview")
        if ring:
            x, y = centre(ring)
            app.drag(x, y, x + 40, y)
        if dial:
            x, y = centre(dial)
            app.drag(x, y, x + 35, y + 35)
            app.step("twirled", "the ring dragged outward, the dial turned: the twist is wider and stronger")
        text = app.saved_text()
        app.expect(re.search(r'"radius":\s*(0\.8[1-9]|0\.9|1\.)', text) is not None, "the saved Twirl's radius grew")
        x3 = re.search(r'"x3":\s*(-?[0-9.]+)', text)
        app.expect(x3 is not None and float(x3.group(1)) < 0.99, f"the saved corner moved: {x3.group(1) if x3 else None}")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/viewer_zoom"))
