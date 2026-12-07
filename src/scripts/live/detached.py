#!/usr/bin/env python3
"""Live scenario detached-windows (t3901–t3903): a tool window stands outside the main window, in the program's own
style, and costs nothing while the main window plays.

The owner's claim (`docs/ktprompts/v26.10.txt` line 65, W2): FX and other windows out of the main window, without
losing speed, in the window's own style. His answers: Q66 (a) — the tools, the project settings and the render's progress stand outside;
Q67 (a) — on Wayland too, the system places them.

PATH (ui-reach "Detach the effects window and play", on OUR fixture):

1. double-click an event → the effects window → drag its title past the main window's edge;
2. it is a window of its own: its title row has the dock button and the cross; dragged by its title over the main
   window it moves and stays outside; its hints stand in the main status line; its buttons hold under the pointer;
3. an effect and a curve added in it land in the project (Ctrl+S pressed in it saves);
4. Space in the main window before the edit: the project plays, the still detached window paints nothing; after
   it, its automation graph follows the playhead;
5. its dock button: the window is back inside; out again, View › Reset window positions brings it back.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, pattern_media, poll_step, probe, project_with_clips, require_tools  # noqa: E402
from geomctl import CHANGED, frame_diff, picture  # noqa: E402

SEC = 90000
# while the main window plays, a still detached window is asked nothing; one pass of slack for a stamp read across
# the moment the play started
PLAY_PASSES = 1


def field(app, name):
    for _ in range(20):
        f = next((f for f in app.geom().get("fields", []) if f["param"] == name), None)
        if f:
            return f
        poll_step(0.25)
    return None


def main(out):
    require_tools()
    bars = pattern_media(out, "bars", seconds=8)
    path = project_with_clips(os.path.join(out, "detached.otio"), [(0.0, 8.0, bars)])
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("detached", out, project=path) as app:
        lane = app.lane_y("video", 0, frac=0.5)
        opened = False
        for _ in range(3):
            app.double_click(app.x_at(2 * SEC), lane)
            opened = app.has_probe("win.fx", tries=8)
            if opened:
                break
        app.expect(opened, "the effects window opened")
        app.expect(not app.has_probe("win.detach", tries=1), "no detach button: dragging out is the way (H3)")
        app.step("inside", "double click on the event: the effects window, inside the main window")

        # dragged by its title past the main window's edge, it stands outside (H3)
        win = geometry()
        f = field(app, "win.fx")
        tx, ty = win["x"] + int(f["x"] + 80), win["y"] + int(f["y"] + 10)
        app.drag(tx, ty, win["x"] + win["w"] + 160, ty + 40)
        app.expect(app.until(lambda: app.has_probe("out.fx", tries=2)), "dragged out, the effects window stands in a window of its own")
        app.expect(app.has_probe("win.dock"), "its title row has the dock button")
        app.expect(app.has_probe("win.out_close"), "its title row has the cross")
        app.step("outside", "the title dragged past the main window's edge: a window of its own, in the program's style")

        # moved by its title back over the main window, it moves and stays outside (H2)
        o = field(app, "out.fx")
        # its title where the screen shows it (the window may stand partly past the screen's edge)
        sx, sy = win["x"] + int(o["x"] + 40), win["y"] + int(o["y"] + 12)
        app.hover(sx, sy)
        probe.button(True, pause=0.0)
        # far enough left that the whole window, its dock button too, stands on the screen
        for i in range(1, 13):
            app.hover(sx - 75 * i, sy + 12 * i)
        probe.button(False, pause=0.0)
        moved = app.until(lambda: (field(app, "out.fx") or o)["x"] < o["x"] - 300)
        app.expect(moved, "the detached window moved by its title")
        app.expect(app.has_probe("out.fx"), "over the main window it stays a window of its own")
        app.step("moved-over-main", "dragged by its title over the main window: it moved and stayed outside")

        # its hints stand in the main status line (H4)
        app.hover_probe("win.dock", "the dock button of the detached window")
        app.expect(app.until(lambda: "inside the main window" in app.geom().get("status", "")),
                   f"the dock button's hint is not in the main status line: “{app.geom().get('status', '')}”")
        app.step("hint", "the pointer over the detached window's dock button: its hint in the main status line")

        # its buttons stay steady under a moving pointer (H5)
        done, cancel = field(app, "fx.done"), field(app, "fx.cancel")
        app.expect(done is not None and cancel is not None, "the detached window's buttons are published")
        if done and cancel:
            box = (win["x"] + int(done["x"]) - 4, win["y"] + int(done["y"]) - 4,
                   int(cancel["x"] + cancel["w"] - done["x"]) + 8, int(done["h"]) + 8)
            o = field(app, "out.fx")
            prints = []
            for k, (fx, fy) in enumerate(((0.3, 0.3), (0.7, 0.5), (0.5, 0.8), (0.9, 0.2))):
                app.hover(win["x"] + int(o["x"] + o["w"] * fx), win["y"] + int(o["y"] + o["h"] * fy))
                app.settle(timeout=2.0)
                prints.append(picture(app, f"buttons-{k}", box))
            worst = max(frame_diff(prints[0], q) for q in prints[1:])
            app.expect(worst < CHANGED, f"the detached window's buttons changed under a moving pointer (by {worst:.1f})")
        app.step("buttons", "the pointer moves over the detached window: its buttons stay as they are")

        def play(name, what):
            """Space in the main window: the main frames and the detached passes WHILE it plays (its start, the seek
            before it and its stop are news to the window once each, and are left out)."""
            app.click(app.x_at(1 * SEC), app.ruler_y())
            app.key("space")
            app.expect(app.until(lambda: app.geom().get("playing")), "Space started the play")
            # the passes the seek and the start still owe the window land first: count from a still counter
            g0 = app.geom()
            for _ in range(10):
                app.wait_frame(3, what="the detached window's late passes", soft=True)
                g = app.geom()
                if g.get("detached_passes", 0) == g0.get("detached_passes", 0):
                    break
                g0 = g
            p0 = app.geom().get("playhead", 0)
            app.wait_playhead(lambda t: t > p0 + SEC, "the project plays a second more")
            g1 = app.geom()
            app.key("space")
            app.expect(app.until(lambda: not app.geom().get("playing")), "Space stopped the play")
            drawn = g1.get("frame", 0) - g0.get("frame", 0)
            # the software rasterizer paints a few frames a second: the main window drawing at all is the point
            app.expect(drawn >= 5, f"the main window painted while it played ({drawn} frames)")
            passes = g1.get("detached_passes", 0) - g0.get("detached_passes", 0)
            app.step(name, f"{what}: while playing the main window painted {drawn} frames, the detached window {passes}")
            return drawn, passes

        # play over a still window (the Geometry node alone, no graph): the detached window paints nothing
        _, still = play("played-still", "Space over the detached window with nothing moving in it")
        app.expect(still <= PLAY_PASSES, f"the still detached window was painted {still} times while the main window played")

        # an edit in it reaches the project
        app.click_probe("fxreg.add", "the effects picker in the detached window")
        for ch in "radial":
            app.key(ch)
        app.click_probe("fxreg.tpl.radial_blur", "“Radial blur” in the picker")
        app.expect(app.until(lambda: "radial_blur" in app.saved_text()), "the effect added in the detached window is in the file")
        # a curve on it: the automation graph with the playhead line, in the detached window
        fields = lambda: [f["param"] for f in app.geom().get("fields", [])]  # noqa: E731
        add = next((k for k in fields() if k.startswith("auto.add.")), None)
        if add is None:
            app.click_probe("auto.add", "“+ curve” in the detached window")
            app.until(lambda: any(k.startswith("auto.add.") for k in fields()))
            add = next((k for k in fields() if k.startswith("auto.add.")), None)
        app.expect(add is not None, "the “+ curve” menu has a parameter")
        if add:
            app.click_probe(add, f"parameter “{add}”")
        app.expect(app.has_probe("auto.graph"), "the automation graph is shown in the detached window")
        app.step("edited", "an effect and its curve added in the detached window: the file has them, the graph is shown")

        # its automation graph shows the playhead: the detached window follows the play, as it does inside
        _, follows = play("played-graph", "Space over the detached window showing the automation graph")
        app.expect(follows > 3, f"the detached window's graph did not follow the playhead ({follows} passes)")

        app.click_probe("win.dock", "the dock button")
        app.expect(app.wait_gone("out.fx"), "the window is no longer outside")
        app.expect(app.has_probe("win.fx"), "it is back inside")
        app.step("docked", "the dock button: the effects window is back inside the main window")

        # out again, then View › Reset window positions brings it back (H6)
        f = field(app, "win.fx")
        tx, ty = win["x"] + int(f["x"] + 80), win["y"] + int(f["y"] + 10)
        app.drag(tx, ty, win["x"] + win["w"] + 160, ty + 40)
        app.expect(app.until(lambda: app.has_probe("out.fx", tries=2)), "out again")
        app.click_probe("menu.view", "View")
        app.click_probe("view.reset_windows", "View › Reset window positions")
        app.expect(app.wait_gone("out.fx"), "Reset window positions brought the window back inside")
        app.step("reset", "View › Reset window positions: every window back inside")

        # the same from File › Preferences (H6)
        f = field(app, "win.fx")
        tx, ty = win["x"] + int(f["x"] + 80), win["y"] + int(f["y"] + 10)
        app.drag(tx, ty, win["x"] + win["w"] + 160, ty + 40)
        app.expect(app.until(lambda: app.has_probe("out.fx", tries=2)), "out once more")
        app.click_probe("menu.file", "the File menu")
        app.click_probe("file.preferences", "File › Preferences…")
        app.click_probe("prefs.reset_windows", "Preferences › Reset window positions")
        app.expect(app.wait_gone("out.fx"), "Preferences' Reset window positions brought the window back inside")
        app.step("reset-prefs", "Preferences › Reset window positions: the window is back inside")
        # Preferences is the program's window, not the project's: left open it stood over the next scenario the stand
        # opened, which then was not clean (found-defects 1018: selection_carry and undo_gesture red after this one)
        app.click_probe("prefs.close", "Close (Preferences)")
        app.expect(app.wait_gone("prefs.window"), "Close closed Preferences")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/detached"))
