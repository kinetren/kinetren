#!/usr/bin/env python3
"""Live scenario ripple-and-trim-modes (t3425): the post-edit ripple from the Edit menu, the auto-ripple button and a
region cut that closes its hole, and a slip by Shift-drag.

The owner's claim (★1 of kkt-26.11.01: auto-ripple as a button with a red indicator; F-TL-001, F-TL-002): what a delete or a cut
frees closes up on a command or in an armed mode, never by itself; the armed mode is seen where the eye already is.

What the real window shows here and the harness (t3422-t3424, t3427) cannot: the menu and the toolbar pressed by the
real pointer, XTest's Shift held from the press through a real drag, and the red of the armed mode on the screenshot.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def main(out):
    require_tools()
    # three butt-joined events: c1 0-4 s, c2 4-8 s, c3 8-12 s
    proj = project_with_clips(
        os.path.join(out, "ripple.otio"),
        [(0.0, 4.0, "synth:Ramp"), (4.0, 4.0, "synth:Dc"), (8.0, 4.0, "synth:Ramp")],
    )

    with Live("ripple", out, project=proj) as app:
        vy = app.lane_y("video", 0, frac=0.72)
        app.step("open", "three events end to end")
        starts = lambda: [s for s, _ in app.live_clips()]  # noqa: E731
        app.expect(starts() == [0, 4 * SEC, 8 * SEC], f"scene: {app.live_clips()}")

        # a delete leaves its gap: the mode is off
        app.click(app.x_at(6 * SEC), vy)
        app.key("Delete")
        app.expect(app.until(lambda: starts() == [0, 8 * SEC], timeout=20), f"Delete: {app.live_clips()}")
        app.step("deleted", "the middle event deleted: a 4 s gap, the third event stays at 8 s")

        # Edit › Ripple after the edit › Affected tracks: the tail closes the gap
        app.click_probe("menu.edit", "the Edit menu")
        app.hover_probe("menu.ripple", "Ripple after the edit")
        app.step("submenu", "the submenu: three scopes, the first with its key F")
        app.click_probe("menu.ripple.tracks", "Affected tracks")
        app.expect(app.until(lambda: starts() == [0, 4 * SEC], timeout=20), f"the ripple: {app.live_clips()}")
        app.step("rippled", "the third event moved left into the gap")

        # one Undo gives back both
        app.key("ctrl+z")
        app.expect(app.until(lambda: starts() == [0, 4 * SEC, 8 * SEC], timeout=20), f"Undo: {app.live_clips()}")
        app.step("undone", "one Ctrl+Z: the middle event and the gap's tail back where they were")

        # the other two scopes, each after a fresh delete and each undone with the delete
        def ripple_scope(click_scope, name):
            app.click(app.x_at(6 * SEC), vy)
            app.key("Delete")
            app.expect(app.until(lambda: starts() == [0, 8 * SEC], timeout=20), f"Delete: {app.live_clips()}")
            app.click_probe("menu.edit", "the Edit menu")
            app.hover_probe("menu.ripple", "Ripple after the edit")
            click_scope()
            app.expect(app.until(lambda: starts() == [0, 4 * SEC], timeout=20), f"{name}: {app.live_clips()}")
            app.key("ctrl+z")
            app.expect(app.until(lambda: len(starts()) == 3, timeout=20), f"Undo after {name}: {app.live_clips()}")

        ripple_scope(lambda: app.click_probe("menu.ripple.tracks_refs", "with markers and areas"), "tracks and refs")
        ripple_scope(lambda: app.click_probe("menu.ripple.all", "all tracks"), "all tracks")
        app.step("scopes", "the markers-and-areas scope and the all-tracks scope did the same here, each undone")

        # the auto-ripple button: armed, the outline and the playhead red, the status line says how to turn it off
        app.click(app.x_at(2 * SEC), vy)
        app.click_probe("tb.auto_ripple", "the auto-ripple button")
        app.step("armed", "auto-ripple armed: the selection's outline and the playhead are red, the status line names "
                 "the mode and where it is turned off")

        # a region over 5-6 s and C: the hole closes, the tail moved left by 1 s
        app.drag(app.x_at(5 * SEC), app.ruler_y(), app.x_at(6 * SEC), app.ruler_y())
        app.expect(app.until(lambda: app.geom().get("region") is not None, timeout=10), "no region drawn")
        app.key("c")
        app.expect(
            app.until(lambda: sorted(starts()) == [0, 4 * SEC, 5 * SEC, 7 * SEC], timeout=20),
            f"the rippled region cut: {app.live_clips()}",
        )
        app.step("region-cut", "C with the mode armed: the 1 s hole closed, the third event now at 7 s")

        # three more presses: through both other modes back to off
        for _ in range(3):
            app.click_probe("tb.auto_ripple", "the auto-ripple button")
        app.step("off", "three more presses: the mode is off, the colours are the normal ones")

        # close gaps from the Edit menu touches its item; nothing is selected and the playhead's track has no gaps
        app.click_probe("menu.edit", "the Edit menu")
        app.click_probe("menu.close_gaps", "Close gaps before the selected events")

        # a slip: Shift held from the press, the first event's material moves under it, its place stays (right: its
        # entry starts at the material's start, and a slip left stops there at once)
        before = app.saved_project().clip("c1")
        app.drag(app.x_at(2 * SEC), vy, app.x_at(3 * SEC), vy, mods=("shift",))
        p = app.saved_project()
        c1 = p.clip("c1")
        app.expect(c1.start == before.start and c1.end == before.end, f"the slip moved the event: {c1} from {before}")
        app.expect(c1.source_in != before.source_in, f"the slip did not move the material: {c1}")
        app.step("slipped", "Shift-drag on the first event: it stays in place, its picture moved under it")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/ripple"))
