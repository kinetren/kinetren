#!/usr/bin/env python3
"""Live scenario mass-edge-edits (tasks 5.4): the owner's example on our fixture — one file cut into words, two of them
copied, and the copies turned into the words before them by two edge drags — then Extend to playhead on the selection.

The owner's claim (kkt-26.12.07 J2): an edit of many events at once — extending copies at the left and shortening them
at the right had to be done by hand, one event and one edge at a time. The fixture's numbers (four words of 0.6, 0.9,
0.5 and 1.1 s, the 2nd and 4th copied) are the example's, not a rule (design D8).

What the real window shows here and the harness (t4470-t4476) cannot: the splits, the copy and the paste made by the
real keys, the edges pressed by the real pointer, and the cut steps of two edges on the screenshot.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000
WORDS = [0.6, 1.5, 2.0]  # where the phrase is cut: words of 0.6, 0.9, 0.5 and 1.1 s


def sec(t):
    return int(round(t * SEC))


def main(out):
    require_tools()
    proj = project_with_clips(os.path.join(out, "mass_trim.otio"), [(0.0, 3.1, "synth:Ramp")])

    with Live("mass_trim", out, project=proj) as app:
        vy = app.lane_y("video", 0, frac=0.72)
        ry = app.ruler_y()
        starts = lambda: [s for s, _ in app.live_clips()]  # noqa: E731
        app.step("open", "one 3.1 s event: the phrase")

        # cut the phrase into words: the playhead to each boundary, S splits what lies under it
        for t in WORDS:
            app.click(app.x_at(sec(t)), ry)
            app.wait_playhead(lambda p, t=t: abs(p - sec(t)) < 3000, f"the playhead did not go to {t} s")
            app.key("s")
        app.expect(app.until(lambda: len(app.live_clips()) == 4, timeout=20), f"four words: {app.live_clips()}")
        app.step("words", "the phrase cut into four words")

        # the 2nd and 4th copied and pasted at 6 s
        app.click(app.x_at(sec(1.0)), vy)
        app.click(app.x_at(sec(2.5)), vy, mods=("ctrl",))
        app.key("ctrl+c")
        app.click(app.x_at(sec(6.0)), ry)
        app.wait_playhead(lambda p: abs(p - sec(6.0)) < 3000, "the playhead did not go to 6 s")
        app.click_probe("menu.edit", "the Edit menu")
        # the paste through Edit › Paste, the same body as Ctrl+V (Xvfb gives the program no clipboard event)
        app.click_probe("edit.paste", "Edit › Paste")
        app.expect(app.until(lambda: len(app.live_clips()) == 6, timeout=20), f"the two copies: {app.live_clips()}")
        app.step("pasted", "the 2nd and 4th words pasted at 6 s")
        copies = sorted(s for s in starts() if s >= sec(5.0))
        app.expect(len(copies) == 2, f"scene: the copies start at {copies}")
        c2, c4 = copies

        # both copies selected, one copy's left edge dragged left: each steps one cut back in its own material
        app.click(app.x_at(c2 + sec(0.3)), vy)
        app.click(app.x_at(c4 + sec(0.3)), vy, mods=("ctrl",))
        app.drag(app.x_at(c2) + 2, vy, app.x_at(c2 - sec(0.6)) + 2, vy)
        p = app.saved_project()
        got = sorted((c.start, c.source_in) for c in p.clips if c.start >= sec(5.0))
        app.expect(got == [(c2 - sec(0.6), 0), (c4 - sec(0.5), sec(1.5))],
                   f"the left edges did not step one cut back each: {got}")
        app.step("left-edges", "one left edge dragged: both copies now start at the word before their own")

        # one copy's right edge dragged left (the second's: the two copies now touch at the first's end): each ends where
        # its own word began
        c2s, c4s = c2 - sec(0.6), c4 - sec(0.5)
        app.drag(app.x_at(c4s + sec(1.6)) - 2, vy, app.x_at(c4s + sec(0.5)) - 2, vy)
        p = app.saved_project()
        got = sorted((c.start, c.duration, c.source_in) for c in p.clips if c.start >= sec(5.0))
        app.expect(got == [(c2s, sec(0.6), 0), (c4s, sec(0.5), sec(1.5))], f"the copies are not words 1 and 3: {got}")
        app.step("odd-words", "one right edge dragged: the copies are now the 1st and 3rd words")

        # Extend to playhead on the selection: each event's nearer edge to 7.6 s — both copies' ends (the first's by 1.6 s,
        # the second's by 0.2 s); 7.6 s lies away from the edges, which a click on the ruler would catch
        app.click(app.x_at(sec(7.6)), ry)
        app.wait_playhead(lambda p: abs(p - sec(7.6)) < 3000, "the playhead did not go to 7.6 s")
        app.click_probe("menu.edit", "the Edit menu")
        app.click_probe("menu.extend_to_playhead", "Extend to playhead")
        p = app.saved_project()
        spans = sorted((c.start, c.end) for c in p.clips if c.start >= sec(5.0))
        app.expect(spans == [(c2s, sec(7.6)), (c4s, sec(7.6))], f"Extend did not bring the nearer edges to 7.6 s: {spans}")
        app.step("extended", "Extend to playhead: both copies' nearer edges, their ends, at 7.6 s")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/mass_trim"))
