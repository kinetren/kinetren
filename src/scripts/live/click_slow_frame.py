#!/usr/bin/env python3
"""Live scenario t3277 (found-defects 924): a click in a slow frame lands where it happened.

`nestparam` lost its ruler click once in sixty-four runs: one slow frame read the move to the ruler, the
click and the move away to the media bin, and egui judged the click where the pointer ended up. A person who
clicks and moves on while the program is busy lost the click the same way. The bench's `ui_stall` holds a
frame; meanwhile the pointer goes to the ruler, clicks and leaves at once. The cursor must stand where the
ruler was clicked. On this machine the X server hands those events to more than one frame, so the old code
passes here too: the harness test t3277 feeds them in one frame and is red on it; this is the path a person
takes, and it shows the click lands.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, demo_project, geometry, pause, probe, require_tools  # noqa: E402

SEC = 90000
# how long the bench holds the frame that reads its command (`ui_stall`)
STALL_MS = 1500


def main(out):
    require_tools()
    path = demo_project(os.path.join(out, "click_slow_frame.otio"))
    with Live("click_slow_frame", out, project=path) as app:
        app.click(app.x_at(SEC), app.ruler_y())
        app.expect(app.until(lambda: abs(app.playhead() - SEC) < SEC // 10), "the cursor stands at 1 s")
        app.step("ready", "the demo project, the cursor at 1 s")
        win = geometry()
        b = app.geom()["bin"]
        away = (win["x"] + int((b["left"] + b["right"]) / 2), win["y"] + int(b["bottom"]) - 10)
        for lap, want in enumerate((3 * SEC, 5 * SEC)):
            x, y = app.x_at(want), app.ruler_y()
            seq = app._ctl("ui_stall", str(STALL_MS))
            # the frame that reads the command stands; what follows lands in one frame. Nothing of the
            # program can be waited for here: the standing frame writes nothing until it ends, so the
            # gesture goes in a quarter into the stall, its duration computed from the stall's
            pause(
                STALL_MS / 4000,
                "the stand's held frame reports nothing until it ends: the gesture must land inside it",
            )
            app._move(x, y)
            probe.button(True, pause=0.0)
            probe.button(False, pause=0.0)
            # and on at once to the next gesture: a right click on the bin, as `nestparam` makes
            app._move(*away)
            probe.button(True, 3, pause=0.0)
            probe.button(False, 3, pause=0.0)
            app._wait_ctl(seq)
            app.expect(
                app.until(lambda: abs(app.playhead() - want) < SEC // 10, timeout=20.0),
                f"click {lap + 1} on the ruler in a slow frame moved the cursor to it (it is at {app.playhead()})",
            )
            app.key("Escape")
        app.step("clicked", "two ruler clicks made while a frame stood, the pointer gone at once: the cursor at 5 s")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
