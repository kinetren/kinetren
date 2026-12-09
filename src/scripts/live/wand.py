#!/usr/bin/env python3
"""Live scenario magic-wand-mask (t3540): the magic wand in a real window, on OUR fixture (colour bars).

The owner's claim (`kkt-26.11.01.txt` lines 68–73, G1): a cool magic-wand mask mechanism; A20 (`kkt-26.11.20.txt` line
28): the defaults the most convenient and exact.

PATH (ui-reach "Select the sky by mouse", on bars instead of a sky):

1. click the video event → right click on the picture → Mask → Magic wand;
2. click in a bar: the picture outside that bar is gone, an outline runs along its edges;
3. drag the tolerance ring outward: the file's tolerance grows;
4. Ctrl+click in another place: the file holds a subtract seed;
5. Ctrl+Z: the subtract seed is gone; the seed's path stands over the paused frame; Esc ends the tool;
6. the Geometry node's Masks: the wand's row ticks every matching pixel and fill holes;
7. the row's "Track its region" unticked: the file says every seed stands at its keys (wand-follow D5, t4625).
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, pattern_media, poll_step, project_with_clips, require_tools  # noqa: E402
from geomctl import CHANGED, frame_diff, picture  # noqa: E402

SEC = 90000


def wand_in(text):
    doc = json.loads(text)
    for c in doc["project"].get("clips", []):
        for m in (c.get("masks") or {}).get("picture", []):
            if m.get("shape") == "wand":
                return m
    return None


def field(app, name):
    for _ in range(20):
        f = next((f for f in app.geom().get("fields", []) if f["param"] == name), None)
        if f:
            return f
        poll_step(0.25)
    return None


def frame_point(app, fx, fy):
    f = field(app, "mask.picture")
    app.expect(f is not None, "the mask editor's picture is published")
    win = geometry()
    return win["x"] + int(f["x"] + f["w"] * fx), win["y"] + int(f["y"] + f["h"] * fy)


def main(out):
    require_tools()
    bars = pattern_media(out, "bars", seconds=8)
    path = project_with_clips(os.path.join(out, "wand.otio"), [(0.0, 8.0, bars)])
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("wand", out, project=path) as app:
        lane = app.lane_y("video", 0, frac=0.5)
        app.click(app.x_at(2 * SEC), lane)
        cx, cy = app.preview_center()
        box = (cx - 280, cy - 150, 560, 300)
        base = picture(app, "base", box)

        menu = False
        for _ in range(3):
            app.right_click(cx, cy)
            menu = app.has_probe("mask.menu", tries=8)
            if menu:
                break
            app.key("Escape")
        app.expect(menu, "the preview menu has the Mask item")
        app.click_probe("mask.menu", "Mask")
        app.click_probe("mask.menu.wand", "Mask → Magic wand")
        app.step("armed", "right click on the picture → Mask → Magic wand")

        # a click in a bar: the region is that bar
        x, y = frame_point(app, 0.2, 0.3)
        app.click(x, y)
        app.expect(app.until(lambda: wand_in(app.saved_text()) is not None), "the click made a wand in the file")
        now = base
        for _ in range(20):
            poll_step(0.35)
            now = picture(app, "wand", box)
            if frame_diff(base, now) > CHANGED:
                break
        app.expect(frame_diff(base, now) > CHANGED, "the picture outside the bar is gone")
        app.expect(app.until(lambda: app.has_probe("mask.contour.0", tries=1)), "the outline is drawn over the paused frame")
        app.step("region", "a click in the bar: only that bar stays, its outline drawn")

        # the seed and its ring: the ring dragged outward, the tolerance grows
        app.hover_probe("mask.seed.0", "the wand's seed")
        app.hover_probe("mask.tol", "the tolerance ring's handle")
        ring = field(app, "mask.tol")
        app.expect(ring is not None, "the tolerance ring's handle is published")
        if ring:
            win = geometry()
            rx, ry = win["x"] + int(ring["x"] + ring["w"] / 2), win["y"] + int(ring["y"] + ring["h"] / 2)
            app.drag(rx, ry, rx + 40, ry)
        app.expect(app.until(lambda: (wand_in(app.saved_text()) or {}).get("tol", 0) > 20), f"the tolerance grew: {wand_in(app.saved_text())}")
        app.step("tolerance", "the ring dragged outward: a wider tolerance")

        # Ctrl+click: a subtract seed; Ctrl+Z takes it back
        x2, y2 = frame_point(app, 0.2, 0.7)
        app.click(x2, y2, mods=("ctrl",))
        subs = lambda: [s for s in (wand_in(app.saved_text()) or {}).get("seeds", []) if s.get("sub")]  # noqa: E731
        app.expect(app.until(lambda: len(subs()) == 1), "Ctrl+click made a subtract seed")
        app.step("subtract", "Ctrl+click: a subtract seed takes its region away")
        app.key("ctrl+z")
        app.expect(app.until(lambda: len(subs()) == 0), "Ctrl+Z took the subtract seed back")
        # the seed's path over the paused picture once the follow pass has laid it (wand-follow D5)
        app.expect(app.until(lambda: app.has_probe("mask.path.0", tries=1)), "the seed's path is drawn over the paused frame")
        app.hover_probe("mask.path.0", "the seed's path")
        app.key("Escape")
        app.step("undo", "Ctrl+Z: the subtract seed is gone; Esc ends the tool")

        # the row of the wand in the Geometry node's Masks group: every matching pixel, fill holes, the wand button
        opened = False
        for _ in range(3):
            app.double_click(app.x_at(2 * SEC), lane)
            opened = app.has_probe("fx.slot.0", tries=8)
            if opened:
                break
        app.expect(opened, "the effects window opened")
        app.click_probe("fx.slot.0", "the Geometry node")
        app.expect(app.has_probe("grp.masks"), "the Geometry node has its Masks group")
        app.scroll_probe_into_view("masks.row.0.range", "grp.masks", "the wand's row", below="fx.done")
        app.click_probe("masks.row.0.range", "Every matching pixel")
        app.expect(app.until(lambda: (wand_in(app.saved_text()) or {}).get("range") is True), "the file says every matching pixel")
        app.click_probe("masks.row.0.fill", "Fill holes")
        app.expect(app.until(lambda: (wand_in(app.saved_text()) or {}).get("fill") is True), "the file says fill holes")
        app.step("row", "the wand's row: every matching pixel and fill holes ticked")

        # following (wand-follow D2, D5): the seed was keyed on the frame it was put on, and the row's "Track its region"
        # switch, ticked by default, turns following off for every seed in one step
        keyed = lambda: '"s0.x"' in json.dumps(wand_in(app.saved_text()) or {})  # noqa: E731
        app.expect(keyed(), f"the seed is keyed where it was put: {wand_in(app.saved_text())}")
        app.scroll_probe_into_view("masks.row.0.follow", "grp.masks", "the wand's follow switch", below="fx.done")
        app.click_probe("masks.row.0.follow", "Track its region")
        stood = lambda: all(s.get("follow") is False for s in (wand_in(app.saved_text()) or {}).get("seeds", [{}]))  # noqa: E731
        app.expect(app.until(stood), f"the file says the seeds stand at their keys: {wand_in(app.saved_text())}")
        app.step("follow", "\"Track its region\" unticked: every seed stands where it was put")
        app.scroll_probe_into_view("masks.tool.wand", "grp.masks", "the mask tools", below="fx.done")
        app.click_probe("masks.tool.wand", "Magic wand in the Masks group")
        app.click_probe("fx.done", "Done")
        app.step("list-tool", "Magic wand armed from the Masks group")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/wand"))
