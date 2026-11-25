#!/usr/bin/env python3
"""Live scenario chroma-key-upgrade (kkt-26.11.01b B3): the key sets itself from the picture, and its
matte is looked at.

His words (line 4, translated): the chroma key is poor, and a button of auto-analysis is wanted so that
one need not pick everything by hand.

PATH (ui-reach "A key is analyzed and inspected where it is edited"), on OUR fixtures — a coloured
figure over a green screen, the same over a blue one, a grey picture with no screen:

1. the green event's effects window → "+" → Greenscreen → "Analyze" → the saved key is the screen's
   green and the background is gone from the preview;
2. Ctrl+Shift+click the key's node → the Viewer's badge with four chips → Status → a black and white
   matte; Screen; Matte; Composite → the picture again; Esc ends the Viewer;
3. the blue event → "Analyze" → a blue key; the status says blue;
4. the grey event → "Analyze" → the saved key is the default one: nothing was set;
5. the track's FX badge → "+" → Greenscreen → the same form; the cursor past the events → "Analyze" → a
   red line: no event under the cursor.
"""
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, poll_step, project_with_clips, require_tools  # noqa: E402
from geomctl import CHANGED, frame_diff, picture  # noqa: E402

SEC = 90000


def screen_media(out, name, color):
    """A figure (skin, a white shirt) over a flat screen of `color`, lossless."""
    path = os.path.join(out, name + ".mp4")
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"color=0x{color}:s=640x360:r=30:d=4",
         "-vf", "drawbox=x=250:y=60:w=140:h=110:color=0xD29A78:t=fill,drawbox=x=200:y=170:w=240:h=190:color=0xE6E2DC:t=fill",
         "-c:v", "libx264", "-qp", "8", "-pix_fmt", "yuv444p", path],
        check=True,
    )
    return path


def keys_in(text):
    """Every greenscreen's key colour of the saved project, in the file's order."""
    rows = [re.findall(rf'"{n}":\s*([0-9.]+)', text) for n in ("key_r", "key_g", "key_b")]
    return [tuple(float(v) for v in rgb) for rgb in zip(*rows)]


def add_key(app, at_s):
    app.click(app.x_at(int(at_s * SEC)), app.ruler_y())
    app.double_click(app.x_at(int(at_s * SEC)), app.lane_y("video", 0, frac=0.5))
    app.expect(app.has_probe("fxreg.add"), "the effects window opened")
    if not app.click_probe("fxreg.add", "the picker button"):
        return False
    for ch in "green":
        app.key(ch)
    app.expect(app.until(lambda: app.has_probe("fxreg.tpl.greenscreen", tries=1)), "the gallery shows Greenscreen")
    if not app.click_probe("fxreg.tpl.greenscreen", "the Greenscreen cell"):
        return False
    app.expect(app.has_probe("fx.key.analyze"), "Analyze stands beside the key colour")
    return True


def box_of_preview(app):
    f = next(f for f in app.geom()["fields"] if f["param"] == "preview.viewer")
    win = geometry()
    return (win["x"] + int(f["x"]), win["y"] + int(f["y"]), int(f["w"]), int(f["h"]))


def main(out):
    require_tools()
    green = screen_media(out, "green", "1FB240")
    blue = screen_media(out, "blue", "2040C8")
    grey = screen_media(out, "grey", "707070")
    path = project_with_clips(os.path.join(out, "key.otio"), [(0.0, 4.0, green), (4.0, 4.0, blue), (8.0, 4.0, grey)])
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("key", out, project=path) as app:
        # 1) Analyze on a green screen
        if not add_key(app, 2):
            return app.done()
        app.step("greenscreen", "Greenscreen added: the key colour row with Analyze, the balance, the despill mode")
        app.click_probe("fx.key.analyze", "Analyze")

        def found(i, near):
            ks = keys_in(app.saved_text())
            return len(ks) > i and all(abs(a - b) <= 14 for a, b in zip(ks[i], near))

        app.expect(app.until(lambda: found(0, (0x1F, 0xB2, 0x40)), timeout=120), f"the key is the screen's green: {keys_in(app.saved_text())}")
        app.step("analyzed", "Analyze: the key colour is the screen's green, the background is gone, the status line names it")

        # 2) the Viewer's views on the key's node (the leading Geometry stands before it)
        app.settle()
        node = next((f for f in app.geom()["fields"] if f["param"] == "fx.slot.1"), None)
        app.expect(node is not None, "the key's node is drawn")
        if node:
            win = geometry()
            app.click(win["x"] + int(node["x"] + node["w"] / 2), win["y"] + int(node["y"] + node["h"] / 2), mods=("ctrl", "shift"))
        app.expect(app.has_probe("preview.viewer.view.screen"), "the badge has four chips on a key")
        app.settle()
        box = box_of_preview(app)
        was = picture(app, "viewer", box)
        app.step("viewer", "Ctrl+Shift+click the key's node: the badge “Viewer: Greenscreen” with four chips")

        def looks(what, name):
            nonlocal was
            app.until(lambda: frame_diff(was, picture(app, "wait", box)) > CHANGED)
            app.settle()
            now = picture(app, name, box)
            app.expect(frame_diff(was, now) > CHANGED, f"{what} changed the picture ({frame_diff(was, now):.1f})")
            was = now

        app.click_probe("preview.viewer.view.status", "Status")
        looks("Status", "status")
        app.step("status", "Status: the figure white, the screen black")
        app.click_probe("preview.viewer.view.screen", "Screen")
        looks("Screen", "screen")
        app.step("screen", "Screen: what the key takes for its screen")
        app.click_probe("preview.viewer.view.matte", "Matte")
        looks("Matte", "matte")
        app.step("matte", "Matte: the alpha as grey")
        app.click_probe("preview.viewer.view.composite", "Composite")
        looks("Composite", "composite")
        app.key("Escape")
        app.expect(app.wait_gone("preview.viewer"), "Esc ended the Viewer")
        app.expect(app.has_probe("fx.key.analyze"), "Esc kept the effects window")
        app.step("composite", "Esc: the composite, the window stays")
        app.expect("matte_view" not in app.saved_text(), "the project never held the view")
        app.click_probe("fx.done", "Done")

        # 3) a blue screen
        if not add_key(app, 6):
            return app.done()
        app.click_probe("fx.key.analyze", "Analyze of the blue event")
        app.expect(app.until(lambda: found(1, (0x20, 0x40, 0xC8)), timeout=120), f"the key is the screen's blue: {keys_in(app.saved_text())}")
        app.step("blue", "a blue screen is found as well")
        app.click_probe("fx.done", "Done")

        # 4) no screen
        if not add_key(app, 10):
            return app.done()
        app.click_probe("fx.key.balance_auto", "Automatic balance off")
        app.click_probe("fx.key.balance_auto", "Automatic balance on")
        # a second press closes the list: Esc here closes the whole window (`escape_action` does not see a combo)
        app.click_probe("fx.key.despill", "the despill mode")
        app.settle()
        app.click_probe("fx.key.despill", "the despill mode's list closes")
        app.settle()
        app.click_probe("fx.key.analyze", "Analyze of the grey event")
        app.until(lambda: any("No saturated" in n for n in app.geom().get("notices", [])), timeout=120)
        app.expect(any("No saturated" in n for n in app.geom().get("notices", [])), "the status says there is no screen")
        app.step("no-screen", "a red line: no saturated green or blue area in this picture")
        poll_step(0.3)
        ks = keys_in(app.saved_text())
        app.expect(len(ks) == 3 and ks[2] == (0.0, 255.0, 0.0), f"nothing was set: {ks}")
        app.click_probe("fx.done", "Done")

        # 5) a key on the whole track: its window draws the same form; past the events there is nothing to look at
        app.click(app.x_at(13 * SEC), app.ruler_y())
        app.click_probe("track.v1.fx", "the track's FX badge")
        app.click_probe("fxreg.add", "the picker button in the track's chain")
        for ch in "green":
            app.key(ch)
        app.expect(app.until(lambda: app.has_probe("fxreg.tpl.greenscreen", tries=1)), "the gallery shows Greenscreen for a track")
        app.click_probe("fxreg.tpl.greenscreen", "the Greenscreen cell")
        app.expect(app.has_probe("fx.key.analyze"), "the track's window draws the key's form")
        app.settle()
        app.step("track-form", "the track's window with the key's form under the graph")
        app.scroll_probe_into_view("grp.track.params", "fxreg.add", below="track.close")
        app.click_probe("grp.track.params", "the Parameters group, folded")
        app.expect(app.wait_gone("fx.key.analyze"), "the group folds")
        app.settle()
        app.scroll_probe_into_view("grp.track.params", "fxreg.add", below="track.close")
        app.click_probe("grp.track.params", "and unfolded")
        app.expect(app.has_probe("fx.key.analyze"), "the group unfolds")
        app.settle()
        app.scroll_probe_into_view("fx.key.analyze", "fxreg.add", below="track.close")
        app.click_probe("fx.key.analyze", "Analyze on the track")
        app.until(lambda: any("No event under" in n for n in app.geom().get("notices", [])))
        app.expect(any("No event under" in n for n in app.geom().get("notices", [])), "the status says there is no event under the cursor")
        app.step("track", "the track's window: the key's form under the graph; Analyze past the events says why not")
        app.click_probe("track.close", "the track's window closed")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/key"))
