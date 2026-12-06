#!/usr/bin/env python3
"""Live scenario R.72, S1: “a convenient way to 'stop' an event: I want a freeze frame, and then
continue it”; since frame-hold-kinds the owner's H30: the hold is the event's OWN pause (synced, no copy), it keeps the
event's length, and the key H holds at the playhead too (checklist 41). The menu item is pressed for real; the holds are
read from the project file Ctrl+S wrote, the played picture from the screen: it stands for 2 s and goes on from the same
frame.

PATH (ui-timeline "The hold keeps the event's length", "The hold is a key at the playhead"):
1. click the ruler at 4 s → right-click the event → "Hold frame at playhead" (the status line: it keeps its length) → click:
   one event of 10 s with a hold 4–6 s shaded on it; the picture stands in it and goes on after;
2. click the event, click the ruler at 8 s → H: a second hold, the event still 10 s long;
3. Ctrl+Z: the second hold goes; Ctrl+Z: no hold, one event as before.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def events(app):
    """The events of the project file Ctrl+S wrote: (start, duration, number of holds), by start."""
    doc = json.loads(app.saved_text())
    found = []

    def walk(v):
        if isinstance(v, dict):
            if "source_in" in v and "duration" in v and "start" in v:
                found.append((v["start"], v["duration"], len(v.get("holds", []))))
            for x in v.values():
                walk(x)
        elif isinstance(v, list):
            for x in v:
                walk(x)

    walk(doc)
    return sorted(found)


def main(out):
    require_tools()
    proj = project_with_clips(os.path.join(out, "freeze.otio"), [(0.0, 10.0, "synth:Ramp")])
    with Live("freeze_frame", out, project=proj) as app:
        app.click(app.x_at(4 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 4 * SEC) < 3000, "the cursor stands at 4 s")
        app.step("cursor", "the cursor on the event at 4 s")

        y = app.lane_y("video", 0, frac=0.6)
        app.right_click(app.x_at(7 * SEC), y)
        app.hover_probe("clip.hold_frame", "Hold frame at playhead")
        app.step("menu", "the event's menu with “Hold frame at playhead H”; the status line says it keeps its length")
        app.click_probe("clip.hold_frame", "Hold frame at playhead")
        app.settle()
        clips = app.live_clips()
        app.expect(clips == [(0, 10 * SEC)], f"one event, its length kept, no copy: {clips}")
        ev = events(app)
        app.expect(ev == [(0, 10 * SEC, 1)], f"one hold on the event: {ev}")
        app.step("held", "one event; the hold's window 4–6 s shaded on it with the pause sign")

        # the picture stands inside the hold and moves after it
        centre = app.preview_center()
        app.click(app.x_at(4 * SEC + SEC // 2), app.ruler_y())
        app.settle()
        a = app.pixel_settled(centre)
        app.click(app.x_at(5 * SEC + SEC // 2), app.ruler_y())
        app.settle()
        b = app.pixel_settled(centre)
        app.expect(a == b, f"the picture must stand in the hold: {a} vs {b}")
        app.click(app.x_at(8 * SEC), app.ruler_y())
        app.settle()
        app.step("after", "after the hold the picture goes on")

        # the key at the playhead: the selected event, the playhead at 8 s
        app.click(app.x_at(2 * SEC), y)
        app.click(app.x_at(8 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 8 * SEC) < 3000, "the cursor stands at 8 s")
        app.key("h")
        app.expect(app.until(lambda: events(app) == [(0, 10 * SEC, 2)]), f"H held at the playhead: {events(app)}")
        app.step("key", "H at 8 s: a second hold; the event still 10 s long")

        app.key("ctrl+z")
        app.expect(app.until(lambda: events(app) == [(0, 10 * SEC, 1)]), "Ctrl+Z took the second hold back")
        app.key("ctrl+z")
        app.expect(app.until(lambda: events(app) == [(0, 10 * SEC, 0)]), "Ctrl+Z took the first hold back")
        app.step("undone", "two undos: the event as before, no hold")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
