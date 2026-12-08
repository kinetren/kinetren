#!/usr/bin/env python3
"""Live scenario edge-rate-stretch (tasks 3.3): Ctrl+drag of an event's edge stretches it — the speed follows the
length, the chip shows it — and one Ctrl+Z gives it back.

The owner's claim (kkt-26.12.07 J4): as in VEGAS, Ctrl and a pull on an event's edge slows the event down or speeds it
up; the speed set the length nowhere, and a person did length ÷ rate by hand.

What the real window shows here and the harness (t4458-t4463) cannot: XTest's Ctrl held from the press through a real
drag, the edge snapping with the magnet on while Ctrl is down, and the chip on the screenshot.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def main(out):
    require_tools()
    proj = project_with_clips(os.path.join(out, "edge_stretch.otio"), [(0.0, 4.0, "synth:Ramp")])

    with Live("edge_stretch", out, project=proj) as app:
        vy = app.lane_y("video", 0, frac=0.72)
        app.step("open", "one 4 s event at its own speed")
        app.expect(app.live_clips() == [(0, 4 * SEC)], f"scene: {app.live_clips()}")

        # Ctrl held from the press on the right edge, dragged to 8 s: twice as long, half the speed
        app.drag(app.x_at(4 * SEC) - 2, vy, app.x_at(8 * SEC) - 2, vy, mods=("ctrl",))
        app.expect(app.until(lambda: app.live_clips()[0][1] > 7 * SEC, timeout=20), f"the stretch: {app.live_clips()}")
        start, dur = app.live_clips()[0]
        app.near(dur, 8 * SEC, 6000, "the event is twice as long")
        app.expect(start == 0, f"the start moved: {start}")
        app.step("stretched", "Ctrl+drag of the right edge: the event twice as long, the chip ×0.50 after its name")

        # one Ctrl+Z gives the 4 s event back
        app.key("ctrl+z")
        app.expect(app.until(lambda: app.live_clips() == [(0, 4 * SEC)], timeout=20), f"Undo: {app.live_clips()}")
        app.step("undone", "Ctrl+Z: the 4 s event back, no chip")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/edge_stretch"))
