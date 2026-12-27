#!/usr/bin/env python3
"""Live scenario multicam-convenience 3.5 (the owner's M1): the cameras fold
into one composition, the grid shows every angle, a digit cuts live, and the
not-found row is answered where the person looks.

The walk: select the cameras → Create multicam → the window's rows (the
not-found row carries the three answers) → Leave on the unmatched camera →
Create → the fold lands in one undo step → the corner Angles button opens the
grid → a live digit lands a cut at the shown frame → the audio-follows mode
switches on the piece's menu.

D8's idle halves: with the grid open and the mouse parked over it, the pause
runs nothing (the cells are composed; the grid at rest costs nothing).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def main(out):
    require_tools()
    # three cameras with DIFFERENT sounds (the by-sound match misses for two of
    # them — the not-found row is part of the walk) and their own starts
    proj = project_with_clips(
        os.path.join(out, "multicam.otio"),
        [(0.0, 3.0, "synth:sine:440"), (1.0, 3.0, "synth:Ramp"), (2.0, 3.0, "synth:sine:220")],
    )

    with Live("multicam", out, project=proj) as app:
        y = app.lane_y("video", 0, frac=0.72)
        app.shot("open")

        # 1. select all three cameras
        app.click(app.x_at(1 * SEC), y, mods=("ctrl",))
        app.click(app.x_at(2 * SEC), y, mods=("ctrl",))
        app.click(app.x_at(3 * SEC), y, mods=("ctrl",))
        app.shot("selected")

        # 2. Create multicam from the selection's right-click menu
        app.right_click_probe("menu.sel.mc_create", "the selection's Create multicam item")
        app.shot("menu")
        app.click_probe("menu.sel.mc_create", "Create multicam…")
        app.shot("window", "the create window: the cameras' rows and the not-found answers")

        # 3. the not-found rows carry the three answers: Leave keeps the camera
        #    at its place (its sound did not match the reference)
        app.click_probe("mc.row.leave.1", "Leave at its place (camera 2)")
        app.click_probe("mc.row.leave.2", "Leave at its place (camera 3)")
        app.shot("answered")

        # 4. Create: the fold lands in one undo step
        app.click_probe("mc.create.ok", "Create")
        for _ in range(8):
            app.step("fold", "the composition replaces the selection")
        saved = app.saved_project()
        seqs = [
            s for s in saved.doc.get("sequences", [])
            if s.get("multicam")
        ]
        app.expect(len(seqs) == 1, f"one multicam composition: {[s.get('name') for s in saved.doc.get('sequences', [])]}")
        app.expect(
            len(seqs[0].get("multicam", {}).get("angles", [])) == 3,
            "three angles in the composition",
        )
        pair = [
            c for c in saved.doc.get("clips", [])
            if c.get("media") == seqs[0].get("id")
        ]
        app.expect(len(pair) == 2, f"the linked pair over the union: {len(pair)}")
        app.shot("folded", "the pair replaced the three cameras")

        # 5. the corner Angles button opens the grid
        app.click_probe("preview.mc_angles", "the corner Angles button")
        for _ in range(4):
            app.step("grid", "the grid beside the picture: the cameras' cells")
        app.shot("grid", "the grid: the cells with the number and the name, the active stroked")

        # 6. a live digit: camera 2 — the cut lands at the shown frame
        app.key("2")
        for _ in range(4):
            app.step("switch", "camera 2 — the cut at the shown frame")
        app.shot("switched")
        saved = app.saved_project()
        pieces = [
            c for c in saved.doc.get("clips", [])
            if c.get("media") == seqs[0].get("id") and (c.get("kind") or "").endswith("video")
        ]
        app.expect(len(pieces) == 2, f"the cut landed: {len(pieces)} picture pieces")
        angles = [
            next(
                (o.get("v") for o in c.get("overrides", []) if o.get("pub_id") == "18446744073709551614"),
                None,
            )
            for c in pieces
        ]
        app.expect(
            sorted(a for a in angles if a is not None) == ["0", "1"],
            f"the incoming piece carries camera 2: {angles}",
        )

        # 7. the audio-follows mode on the piece's menu
        app.right_click_probe("menu.sel.mc_create", "the piece's menu")
        app.shot("piece-menu")
        app.click_probe("nest.mc.audio_follows", "Audio follows the angle")
        app.step("audio-follows", "the sound follows the angle now")
        saved = app.saved_project()
        snd_over = [
            o for c in saved.doc.get("clips", [])
            if c.get("media") == seqs[0].get("id") and (c.get("kind") or "") == "audio"
            for o in c.get("overrides", [])
            if "follow" in str(o.get("v", ""))
        ]
        app.expect(bool(snd_over), f"the sound's follow mode is saved: {snd_over}")

        # 8. the grid at rest (D8's half): the mouse parked over the grid,
        #    the pause composes nothing new — the cells hold their pictures
        app.shot("grid-rest", "the grid at rest")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/multicam"))
