#!/usr/bin/env python3
"""Live scenario t3278 (kkt-26.11.29 F6): in an open effects window Ctrl+Z takes back one gesture.

The owner: "я жму ctrl+z в кривых автоматизациях - а оно всё нахуй отменяет все мои шаги там.. это пиздец..".
A window's whole session was one history step. Here the Zoom field of the Geometry node is dragged twice in the
open effects window, Ctrl+Z is pressed: the file holds the first drag's value, the window is still open; a second Ctrl+Z
gives back the start.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from geomctl import saved_geometry  # noqa: E402
from kt_live import Live, geometry, project_with_clips, require_tools  # noqa: E402


def zoom(app):
    return round(saved_geometry(app.saved_text()).get("zoom", 1.0), 4)


def main(out):
    require_tools()
    proj = project_with_clips(os.path.join(out, "undo_gesture.otio"), [(1.0, 5.0, "synth:Ramp")])
    with Live("undo_gesture", out, project=proj) as app:
        y = app.lane_y("video", 0, frac=0.7)
        clip = app.project_now().clips[0]
        app.double_click(app.x_at(clip.start + clip.duration // 2), y)
        app.expect(app.has_probe("fx.slot.0"), "the effects window opened with its graph")
        app.click_probe("fx.slot.0", "the leading Geometry node")
        app.expect(app.until(lambda: app.has_probe("zoom", tries=2)), "the Geometry form shows its Zoom field")
        app.step("open", "the effects window, the Geometry node's form with Zoom")
        start = zoom(app)
        win = geometry()
        values = []
        for by in (60, 140):
            f = app._probe_rect("zoom")
            x, yy = win["x"] + int(f["x"] + f["w"] / 2), win["y"] + int(f["y"] + f["h"] / 2)
            app.drag(x, yy, x + by, yy)
            values.append(zoom(app))
        app.expect(start != values[0] != values[1], f"two drags, two values: {start} → {values}")
        app.step("dragged", f"Zoom dragged twice: {values[0]}, then {values[1]}")
        app.key("ctrl+z")
        app.expect(app.until(lambda: zoom(app) == values[0], timeout=10.0),
                   f"Ctrl+Z took back the second drag only: Zoom is {zoom(app)}, not {values[0]}")
        app.expect(int(app.geom().get("windows", 0)) > 0, "the effects window is still open")
        app.step("undone", f"one Ctrl+Z: Zoom is {values[0]} again, the window stays open")
        app.key("ctrl+z")
        app.expect(app.until(lambda: zoom(app) == start, timeout=10.0), "a second Ctrl+Z gives back the start")
        app.step("start", f"a second Ctrl+Z: Zoom is {start}")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
