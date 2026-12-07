#!/usr/bin/env python3
"""Live scenario kkt-26.12.07 J1 and J3: a selection moves everything it caught, the frame stays in time
under the wheel, and the frame steps draw a region.

The owner's claims (kkt-26.12.07, verbatim in docs/ktprompts/kkt-26.12.07.txt):

- J1: a Ctrl+frame selects the morpher, but a move carries only the main events; a frame begun at one zoom stays
  on the screen when the wheel turns, it must follow the timeline;
- J3: Ctrl+A / Ctrl+D do not step frames, only Ctrl+click on the button does; stepping frames should also draw
  a region.

What the real window shows here and the harness (t3762-t3764) cannot: XTest's Ctrl held through a
real drag and a real wheel, and the keys arriving as X key events with their modifier in its own
frame.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000
FRAME = SEC // 30


def build(dest):
    """c1 0-4 s, c2 6-10 s, a morph block 6.5-8.5 s on a morph row above the video."""
    project_with_clips(dest, [(0.0, 4.0, "synth:Ramp"), (6.0, 4.0, "synth:Dc")])
    with open(dest) as f:
        doc = json.load(f)
    kt = doc["metadata"]["kt"]
    kt["morph_lanes"] = 1
    kt["lane_order"] = [["morph", 0], ["video", 0], ["audio", 0]]
    kt["morphers"] = [
        {
            "id": 1,
            "lane": 0,
            "start": int(6.5 * SEC),
            "duration": int(2.0 * SEC),
            "patch": {"video_fx": [{"kind": "edges", "threshold": 24}]},
        }
    ]
    kt["v"] = 4
    with open(dest, "w") as f:
        json.dump(doc, f, indent=2)
    return dest


def morph_start(p):
    return p.doc["metadata"]["kt"]["morphers"][0]["start"]


def main(out):
    require_tools()
    proj = build(os.path.join(out, "selection_carry.otio"))

    with Live("selection_carry", out, project=proj) as app:
        vy = app.lane_y("video", 0, frac=0.72)
        my = app.lane_y("morph", 0, frac=0.5)
        app.step("open", "two events and a morph block over the second")
        p = app.project_now()
        app.expect(p.clip("c2").start == 6 * SEC and morph_start(p) == int(6.5 * SEC), f"scene: {p.clips}")

        # J1 a: Ctrl+frame from the gap (5 s, video row) to 9 s on the morph row catches c2 and the morpher
        app.drag(app.x_at(5 * SEC), vy, app.x_at(9 * SEC), my, mods=("ctrl",))
        app.step("frame", "a Ctrl+frame over the second event and the morph block: both lit")

        # ... and a drag of c2 by 2 s carries the morpher by the same 2 s
        app.drag(app.x_at(8 * SEC), vy, app.x_at(10 * SEC), vy)
        p = app.saved_project()
        app.near(p.clip("c2").start, 8 * SEC, 27000, "the grabbed event moved by 2 s")
        app.near(morph_start(p) - p.clip("c2").start, int(0.5 * SEC), 3000, "the morph block went with the event")
        app.step("carried", "the event dragged 2 s to the right: the morph block travelled with it")

        # J1 b: with the selection tool, a frame from the gap at 6 s to 7 s catches nothing (c2 now starts at 8 s);
        # the wheel in the middle of it slides the view by seconds, and the pointer goes back to 7 s. A corner kept on
        # the SCREEN point would now stand seconds later, over c2; kept in time it stays at 6 s, over nothing
        app.click_probe("tb.select_tool", "the selection tool button")
        view0 = app.geom()["view_start"]

        def scroll_back_to_seven():
            app.wheel(app.x_at(7 * SEC), vy, ticks=2)
            g = app.geom()
            slid = g["view_start"] - view0
            app.expect(slid > 2.5 * SEC, f"scene: the wheel slid the view by {slid / SEC:.1f} s; over 2 s bring a "
                       "screen-kept corner over the second event")
            # 7 s must stay right of the track headers, or the release lands on them
            app.expect(app.x_at(7 * SEC) - app.x_at(int(g["view_start"])) > 200,
                       "scene: 7 s slid under the track headers")
            app.hover(app.x_at(7 * SEC), vy)
            app.step("scrolled-mid-frame", "the wheel in the middle of the frame: the view slid, the frame still "
                     "spans 6-7 s")

        app.drag(app.x_at(6 * SEC), vy, app.x_at(7 * SEC), vy, before_release=scroll_back_to_seven)
        n0 = len(app.live_clips())
        app.key("Delete")
        app.wait_frame(2, what="the frame after Delete", soft=True)
        app.expect(len(app.live_clips()) == n0, "the frame caught the second event after the wheel: its corner stayed "
                   "on the screen point, not on 5 s, and Delete removed what it reached")
        app.step("nothing-caught", "the frame let go: nothing selected, Delete removes nothing")
        app.click_probe("tb.select_tool", "the selection tool button, off again")
        # the plain drags of this scene drew no region; whatever stands, Esc clears it before the steps
        if app.geom().get("region"):
            app.key("Escape")
            app.expect(app.until(lambda: app.geom().get("region") is None, timeout=10), "Esc did not clear the region")

        # J3: frame steps from the keys, and Shift with them draws the region
        # from the project's start: the frame grid's zero, so the steps' ticks are exact
        app.key("shift+Home")
        app.wait_playhead(lambda t: t == 0, "Shift+Home did not go to the project's start")
        t0 = 0
        for _ in range(3):
            app.key("ctrl+d")
        app.wait_playhead(lambda t: t == t0 + 3 * FRAME, "Ctrl+D did not step three frames")
        app.key("ctrl+a")
        app.wait_playhead(lambda t: t == t0 + 2 * FRAME, "Ctrl+A did not step a frame back")
        app.step("ctrl-d", "Ctrl+D three times, Ctrl+A once: two frames on")
        app.key("ctrl+shift+d")
        app.key("ctrl+shift+d")
        app.wait_playhead(lambda t: t == t0 + 4 * FRAME, "Ctrl+Shift+D did not step")
        r = app.geom().get("region")
        app.expect(r == [t0 + 2 * FRAME, t0 + 4 * FRAME], f"Ctrl+Shift+D did not draw the region over the two frames: {r}")
        app.step("region-drawn", "Ctrl+Shift+D twice: the region over the two frames stepped")
        app.key("shift+Left")
        app.wait_playhead(lambda t: t == t0 + 3 * FRAME, "Shift+Left did not step back")
        app.until(lambda: app.geom().get("region") == [t0 + 2 * FRAME, t0 + 3 * FRAME], timeout=10)
        r = app.geom().get("region")
        app.expect(r == [t0 + 2 * FRAME, t0 + 3 * FRAME], f"Shift+Left did not pull the end back: {r}")
        app.step("region-shorter", "Shift+Left: the region one frame shorter, its end at the playhead")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/selection_carry"))
