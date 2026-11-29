#!/usr/bin/env python3
"""Live scenario t3631/t3632 (found-defects 986, 987; the owner, kkt-26.11.29 F7, F8): a composition's timeline
keeps its own markers, region and loop.

1. the project: a marker at 0.5 s (M), a loop region over the second clip (I, O, L);
2. the middle clip collapsed into a composition and entered (Enter twice): no project marker on its ruler, the
   player loops nothing; a marker at 1 s inside;
3. Esc leaves: the project's ruler holds only its marker, and the player loops the project's region again.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def markers(app):
    return [m[0] for m in app.geom().get("markers", [])]


def nest(app):
    return app.geom().get("nest", {})


def main(out):
    require_tools()
    path = os.path.join(out, "nest_timeline.otio")
    proj = project_with_clips(
        path, [(0.0, 2.0, "synth:sine:440"), (2.0, 2.0, "synth:ramp"), (4.0, 2.0, "synth:sine:660")]
    )
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("nest_timeline", out, project=proj) as app:
        y = app.lane_y("video", 0, 0.6)
        # --- 1. the project's marker and loop ------------------------------------------------
        app.click(app.x_at(SEC // 2), app.ruler_y())
        app.key("m")
        app.until(lambda: markers(app) == [SEC // 2])
        app.click(app.x_at(4 * SEC + SEC // 4), app.ruler_y())
        app.key("i")
        app.click(app.x_at(5 * SEC + SEC // 2), app.ruler_y())
        app.key("o")
        app.key("l")
        app.expect(app.until(lambda: nest(app).get("loop") is not None), "the project's loop is held by the player")
        root_loop = nest(app)["loop"]
        app.step("project", "a marker at 0.5 s and a loop region over the third clip")

        # --- 2. into the composition ---------------------------------------------------------
        app.click(app.x_at(3 * SEC), y)
        app.right_click(app.x_at(3 * SEC), y)
        app.click_probe("nest.collapse", "collapse item")
        app.until(lambda: len(app.live_clips()) == 3 and nest(app).get("depth") == 0)
        app.click(app.x_at(3 * SEC), y)
        app.key("Return")
        app.key("Return")
        app.expect(app.until(lambda: nest(app).get("depth") == 1), f"Enter twice entered: {nest(app)}")
        app.expect(markers(app) == [], f"the project's marker shows inside the composition: {markers(app)}")
        app.expect(nest(app).get("loop") is None, f"the project's region loops in the composition: {nest(app)}")
        app.click(app.x_at(SEC), app.ruler_y())
        app.key("m")
        app.expect(app.until(lambda: markers(app) == [SEC]), f"a marker inside: {markers(app)}")
        app.step("inside", "inside: the ruler holds the composition's marker alone, nothing loops")

        # --- 3. Esc leaves --------------------------------------------------------------------
        app.key("Escape")
        app.until(lambda: nest(app).get("depth") == 0)
        if nest(app).get("depth") != 0:
            app.key("Escape")
        app.expect(app.until(lambda: nest(app).get("depth") == 0), "Esc left the composition")
        app.expect(markers(app) == [SEC // 2], f"the project's ruler: {markers(app)}")
        app.expect(nest(app).get("loop") == root_loop, f"the project's loop came back to the player: {nest(app)}")
        app.step("back", "back in the project: its marker alone, and its region loops")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
