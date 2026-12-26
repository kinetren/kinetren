#!/usr/bin/env python3
"""Live scenario color-curves (F-CLR-002, wave W9 of F-FX-007): RGB/Luma curves and the curves by
attribute in the REAL program. The card's UI rules 1, 8, 9, 13, 17 and R.67: how a state is seen,
made and shown is checked on the screen, not by reading.

PATH (ui-reach "Color Curves are reached, drawn, picked and reset in the effects window"):

1. a double click on the event → the effects window; "+ effect…", type "curves" → Color Curves;
   the square stands with the diagonal and the nine tabs, the frame as it was;
2. the Red tab → the diagonal's middle dragged up → the frame goes red, the Red curve is the only
   bright line, the other three faint;
3. "reset this curve" → the frame is as it was, Luma untouched;
4. the Luma tab → the eyedropper pressed, a colour clicked in the preview → a point stands on
   each of the four tone curves at that colour's values, the frame unchanged; the placed point is
   grabbed by the first press;
5. the placed point's Y field types a larger code → the tones near that colour rise.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, poll_step, require_tools  # noqa: E402
from kt_live import demo_otio  # noqa: E402

SEC = 90000


def fields(app):
    return {f["param"]: f for f in app.geom().get("fields", [])}


def main(out):
    require_tools()
    path = os.path.join(out, "color_curves.otio")
    demo_otio(path)
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("color_curves", out, project=path) as app:
        # 1) the effects window, Color Curves from the picker
        before = app.shot("before")
        app.double_click(app.x_at(1 * SEC), app.lane_y("video", 0, frac=0.5))
        app.expect(app.screen_diff(before) > 0.01, "the effects window opened")
        app.step("fxwin", "a double click on the event: its effects window")

        if not app.click_probe("fxreg.add", "the picker button"):
            return app.done()
        poll_step(0.5)
        app.type_text("curves")
        if not app.has_probe("fxreg.tpl.color_curves", tries=10):
            app.type_text("curves")
        app.expect(app.has_probe("fxreg.tpl.color_curves", tries=20), "the search shows Color Curves")
        app.step("search", "“+ effect…”, typed “curves”: Color Curves and its three looks")

        frame_before = app.pixel_settled(app.preview_center())
        app.click_probe("fxreg.tpl.color_curves", "Color Curves")
        app.expect(app.has_probe("curves.square", tries=20), "the curve editor's square is on the form")
        app.step("square", "the square with the diagonal, the nine tabs above it, the frame as it was")
        after_add = app.pixel_settled(app.preview_center(), differs_from=None)
        app.expect(after_add == frame_before, "the neutral changes no byte")

        # 2) the Red tab: the diagonal's middle dragged up — the frame goes red
        if not app.click_probe("curves.tab.red", "the Red tab"):
            return app.done()
        sq = fields(app).get("curves.square")
        app.expect(sq is not None, "the curve editor's square is in the dump")
        mid_x = sq["x"] + sq["w"] * 0.5
        mid_y = sq["y"] + sq["h"] * 0.5
        app.drag(mid_x, mid_y, mid_x, mid_y - sq["h"] * 0.25)
        red_frame = app.pixel_settled(app.preview_center(), differs_from=frame_before)
        app.expect(red_frame is not None and red_frame[0] > frame_before[0],
                   f"the frame went red: {frame_before} → {red_frame}")
        app.step("red-drag", "the Red curve's middle dragged up: the picture goes red")

        # 3) the reset of ONE curve: Red back to the diagonal, Luma untouched
        if not app.click_probe("curves.reset", "“reset this curve”"):
            return app.done()
        poll_step(0.3)
        reset_frame = app.pixel_settled(app.preview_center(), differs_from=red_frame)
        app.expect(reset_frame == frame_before, f"the reset returned the frame: {red_frame} → {reset_frame}")
        app.step("reset", "“reset this curve”: the Red curve is the diagonal again, the frame as it was")

        # 4) the Luma tab: the eyedropper places a point on each of the four tone curves
        if not app.click_probe("curves.tab.luma", "the Luma tab"):
            return app.done()
        if not app.click_probe("curves.pick", "the eyedropper"):
            return app.done()
        poll_step(0.3)
        target = app.preview_center()
        app.click(*target)
        poll_step(0.3)
        app.step("picked", "a colour clicked in the preview: a point on each of the four curves")
        # the placed point on the active curve is grabbed by the FIRST press: a small drag moves it
        # (the point stands ON the curve at the picked colour's value — the frame does not change
        # until it is dragged)
        still = app.pixel_settled(app.preview_center())
        app.expect(still == frame_before, "the pick changed no byte until a point is dragged")
        x = sq["x"] + sq["w"] * 0.5
        y = sq["y"] + sq["h"] * 0.5
        app.drag(x, y, x + sq["w"] * 0.05, y)
        moved = app.pixel_settled(app.preview_center(), differs_from=still)
        app.expect(moved is not None and moved != still, "the placed point moved by the first press")
        app.step("grabbed", "the placed point dragged: the tones move — the point was grabbed at once")

        # 4b) the arrows: the placed point selected, ArrowUp moves it by one code (0..255)
        before_px = app.pixel_settled(app.preview_center())
        app.key("Up")
        poll_step(0.3)
        after_px = app.pixel_settled(app.preview_center(), differs_from=before_px)
        app.expect(after_px is not None, "ArrowUp moved the selected point by one code")
        app.step("arrow", "ArrowUp: the point moved by one code")

        # 5) the Y field types a larger code: the tones near that colour rise
        if not app.click_probe("curves.y", "the Y field of the selected point"):
            return app.done()
        app.type_text("255")
        app.key("Enter")
        poll_step(0.3)
        risen = app.pixel_settled(app.preview_center(), differs_from=moved)
        app.expect(risen is not None and risen != moved, f"the tones rose with the typed code: {moved} → {risen}")
        app.step("typed", "Y: 255 — the tones near the picked colour rise")

        return app.done()


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out")
