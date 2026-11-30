#!/usr/bin/env python3
"""Live scenario t3280 (kkt-26.11.29 F12): the timeline's vertical scrollbar looks like the media bin's.

The owner asked whether the timeline's bar was something custom: it was, a 6-point gray bar of its own. Now it is
painted from the same scroll style as the bin's: thin at rest, full under the pointer. A low window and taller rows (Ctrl+Shift+wheel)
give the demo project's rows more height than it has; the bar is photographed at rest and under the pointer, beside the bin.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, demo_otio, require_tools  # noqa: E402


def width(app, name):
    f = next((f for f in app.geom().get("fields", []) if f["param"] == name), None)
    return f and f["w"]


def main(out):
    require_tools()
    path = os.path.join(out, "scrollbar_look.otio")
    demo_otio(path)
    with Live("scrollbar_look", out, project=path) as app:
        app.resize(1300, 600)
        # Ctrl+Shift+wheel over the rows makes them taller than the window holds: the rows scroll
        y = app.lane_y("video", 0, 0.5)
        for _ in range(4):
            if app.has_probe("tl.vscroll.handle", tries=1):
                break
            app._mods(("ctrl", "shift"), True)
            app.wheel(app.x_at(5 * 90000), y, -5)
            app._mods(("ctrl", "shift"), False)
            app.settle()
        app.expect(app.until(lambda: app.has_probe("tl.vscroll.handle", tries=2)), "a low window: the timeline's rows scroll")
        # the pointer over the preview, away from the timeline
        cx, cy = app.preview_center()
        app.hover(cx, cy)
        app.settle()
        rest = width(app, "tl.vscroll.handle")
        app.expect(rest is not None and rest <= 4.0, f"at rest the bar is thin, as the bin's: {rest}")
        app.step("rest", "the timeline's bar at rest: a thin line, as the bin's")
        app.hover_probe("tl.vscroll.handle", "the timeline's scrollbar")
        app.settle()
        hot = width(app, "tl.vscroll.handle")
        app.expect(hot is not None and hot >= 8.0, f"under the pointer the bar is full: {hot}")
        app.expect(bool(app.geom().get("status", "")), "the bar says what it is in the status line")
        app.step("hover", "under the pointer the bar widens as the bin's does")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
