#!/usr/bin/env python3
"""Live scenario detached-windows (t3901–t3903): a tool window stands outside the main window, in the program's own
style, and costs nothing while the main window plays.

The owner's claim (`docs/ktprompts/v26.10.txt` line 65, W2): "окна fx и прочие окна не должны ограничиваться основным
окном приложения, хочется их выдвигать и за пределы основного окна, без потери производительности, и с полностью тем
же стилем самого окна." His answers: Q66 (a) — the tools, the project settings and the render's progress stand outside;
Q67 (a) — on Wayland too, the system places them.

PATH (ui-reach "Detach the effects window and play", on OUR fixture):

1. double-click an event → the effects window → its detach button (left of the cross);
2. it is a window of its own: its title row has the dock button and the cross;
3. an effect and a curve added in it land in the project (Ctrl+S pressed in it saves);
4. Space in the main window before the edit: the project plays, the still detached window paints nothing; after
   it, its automation graph follows the playhead;
5. its dock button: the window is back inside.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, pattern_media, project_with_clips, require_tools  # noqa: E402

SEC = 90000
# while the main window plays, a still detached window is asked nothing; one pass of slack for a stamp read across
# the moment the play started
PLAY_PASSES = 1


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
            opened = app.has_probe("win.detach", tries=8)
            if opened:
                break
        app.expect(opened, "the effects window has its detach button")
        app.step("inside", "double click on the event: the effects window, the detach button left of its cross")

        app.click_probe("win.detach", "the detach button")
        app.expect(app.until(lambda: app.has_probe("out.fx", tries=2)), "the effects window stands in a window of its own")
        app.expect(app.has_probe("win.dock"), "its title row has the dock button")
        app.expect(app.has_probe("win.out_close"), "its title row has the cross")
        app.step("outside", "the detach button: the effects window is a window of its own, in the program's style")

        def play(name, what):
            """Space in the main window: the main frames and the detached passes WHILE it plays (its start, the seek
            before it and its stop are news to the window once each, and are left out)."""
            app.click(app.x_at(1 * SEC), app.ruler_y())
            app.key("space")
            app.expect(app.until(lambda: app.geom().get("playing")), "Space started the play")
            g0 = app.geom()
            app.wait_playhead(lambda t: t > 2.0 * SEC, "the project plays")
            g1 = app.geom()
            app.key("space")
            app.expect(app.until(lambda: not app.geom().get("playing")), "Space stopped the play")
            drawn = g1.get("frame", 0) - g0.get("frame", 0)
            app.expect(drawn > 10, f"the main window painted while it played ({drawn} frames)")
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
        app.expect(app.has_probe("win.detach"), "it is back inside with its detach button")
        app.step("docked", "the dock button: the effects window is back inside the main window")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/detached"))
