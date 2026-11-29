#!/usr/bin/env python3
"""Live scenario timeline-gestures-f1-f5 (kkt-26.11.29 F1-F5): the owner's five timeline remarks of 29.11,
in the real window on our fixtures.

1. F4: an event with a fade-out is lengthened by its right edge, below the top strip; the fade stays;
2. F5: the fade's inner edge is dragged into the event's corner: the fade is gone;
3. F1: two events are Ctrl+clicked and one is dragged a row: both go to the other video track;
4. F2: an event is clicked, then a region is set over parts of both: Ctrl+C copies the region's two parts;
5. F3: Ctrl+X takes the region's interior away; Edit › Paste puts the two parts at 9 s.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, color_media, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def events(app):
    """The live model's events: id → (start, dur, lane, fades)."""
    return {c["id"]: (c["start"], c["dur"], c.get("lane"), c.get("fades")) for c in app.geom().get("clips", [])}


def with_fade_out_and_second_track(path, seconds):
    """A fade-out of `seconds` after the first video event, and an empty second video track."""
    with open(path) as f:
        doc = json.load(f)
    track = next(t for t in doc["tracks"]["children"] if t.get("kind") == "Video")
    first = next(i for i, c in enumerate(track["children"]) if c.get("OTIO_SCHEMA", "").startswith("Clip"))
    rt = lambda v: {"OTIO_SCHEMA": "RationalTime.1", "value": v, "rate": 90000.0}  # noqa: E731
    track["children"].insert(first + 1, {
        "OTIO_SCHEMA": "Transition.1", "name": "", "transition_type": "SMPTE_Dissolve",
        "in_offset": rt(round(seconds * SEC)), "out_offset": rt(0.0), "metadata": {},
    })
    second = {k: v for k, v in track.items() if k != "children"}
    second["children"] = []
    doc["tracks"]["children"].insert(doc["tracks"]["children"].index(track) + 1, second)
    with open(path, "w") as f:
        json.dump(doc, f, indent=4)


def main(out):
    require_tools()
    red = color_media(out, "red", "C81E1E", seconds=10)
    teal = color_media(out, "teal", "1E8C8C", seconds=10)
    path = project_with_clips(os.path.join(out, "timeline_gestures.otio"), [(1.0, 3.0, red), (6.0, 2.0, teal)])
    with_fade_out_and_second_track(path, 1.0)
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("timeline_gestures", out, project=path) as app:
        ev = events(app)
        a, b = sorted(ev, key=lambda i: ev[i][0])
        app.expect(ev[a][3] == 1, f"the first event has its fade-out: {ev}")
        # the events' track and the empty one, as the program numbers them
        lane = ev[a][2]
        other = 1 - lane
        y = app.lane_y("video", lane, frac=0.75)
        app.step("open", "two events on V1, the first with a fade-out of a second")

        # --- 1. F4: the right edge with the fade, below the top strip ------------------------------
        app.drag(app.x_at(4 * SEC), y, app.x_at(5 * SEC), y)
        app.expect(app.until(lambda: abs(events(app)[a][1] - 4 * SEC) < SEC // 10), f"the event grew to 4 s: {events(app)[a]}")
        app.expect(events(app)[a][3] == 1, "the fade stays")
        app.step("lengthened", "F4: the event with a fade is a second longer, its fade-out at its new end")

        # --- 2. F5: the fade's inner edge into the corner ------------------------------------------
        app.drag(app.x_at(4 * SEC), y, app.x_at(5 * SEC) - 1, y)
        app.expect(app.until(lambda: events(app)[a][3] == 0), f"the fade is gone: {events(app)[a]}")
        app.step("fade-gone", "F5: the fade pushed into the corner is gone")

        # --- 3. F1: two selected events a row down -------------------------------------------------
        app.click(app.x_at(2 * SEC), y)
        app.click(app.x_at(7 * SEC), y, mods=("ctrl",))
        app.drag(app.x_at(2 * SEC), y, app.x_at(2 * SEC), app.lane_y("video", other, frac=0.6))
        app.expect(app.until(lambda: events(app)[a][2] == other and events(app)[b][2] == other), f"both on the other track: {events(app)}")
        app.step("moved", "F1: the two selected events went to the other video track together")

        # --- 4. F2: an event clicked, then a region over parts of both: the region is copied --------
        y2 = app.lane_y("video", other, frac=0.75)
        app.click(app.x_at(int(7.5 * SEC)), y2)
        app.click(app.x_at(2 * SEC), app.ruler_y())
        app.key("i")
        app.click(app.x_at(7 * SEC), app.ruler_y())
        app.key("o")
        app.key("ctrl+c")
        app.expect(app.until(lambda: app.geom().get("clipboard") == 2), f"the region's two parts: {app.geom().get('clipboard')}")
        app.step("copied", "F2: the event clicked before the region; Ctrl+C copied the region with both its parts")

        # --- 5. F3: Ctrl+X, then Ctrl+V at 10 s --------------------------------------------------------
        app.key("ctrl+x")
        inside = lambda: [c for c in app.live_clips() if c[0] < 7 * SEC and c[0] + c[1] > 2 * SEC]  # noqa: E731
        app.expect(app.until(lambda: not inside()), f"the region's interior is empty: {app.live_clips()}")
        app.step("cut", "F3: Ctrl+X took the region's interior away, the parts outside it stay")
        n = len(app.live_clips())
        app.click(app.x_at(9 * SEC), app.ruler_y())
        # the virtual screen may have no system clipboard: Edit › Paste is the same path (rule 17)
        app.click_probe("menu.edit", "the Edit menu")
        app.click_probe("edit.paste", "Edit › Paste")
        app.expect(app.until(lambda: len(app.live_clips()) == n + 2), f"Ctrl+V put the two parts: {app.live_clips()}")
        app.step("pasted", "F3: Edit › Paste put the cut parts at the playhead")
        # the paste selected what it put first: Edit › Cut takes it away whole
        app.click_probe("menu.edit", "the Edit menu")
        app.click_probe("edit.cut", "Edit › Cut")
        app.expect(app.until(lambda: len(app.live_clips()) == n + 1), f"Edit › Cut took the selected event: {app.live_clips()}")
        app.step("menu-cut", "F3: Edit › Cut took the selected pasted event away")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/timeline_gestures"))
