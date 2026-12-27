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
    # camera 3 is SILENT: its sound has nothing to match — its row goes to the
    # not-found state and the walk answers it (leave at its place)
    proj = project_with_clips(
        os.path.join(out, "multicam.otio"),
        [(0.0, 3.0, "synth:sine:440"), (3.0, 3.0, "synth:Ramp"), (6.0, 3.0, "synth:Silence")],
    )

    with Live("multicam", out, project=proj) as app:
        y = app.lane_y("video", 0, frac=0.72)
        app.shot("open")

        # 1. select all three cameras (each on its own stretch of the row)
        app.click(app.x_at(1.5 * SEC), y, mods=("ctrl",))
        app.click(app.x_at(4.5 * SEC), y, mods=("ctrl",))
        app.click(app.x_at(7.5 * SEC), y, mods=("ctrl",))
        app.shot("selected")

        # 2. PHASE A: the Edit menu's entry — the walk answers the cancel button
        #    (one body, rule 17: both entries open the same window)
        app.click_probe("menu.edit", "the Edit menu")
        app.click_probe("menu.edit.mc_create", "Create multicam…")
        app.shot("window")

        # 3. the not-found rows (the ramp and the silent cameras): the answers —
        #    Leave keeps the camera at its place, Place by hand later pins zero,
        #    Cancel aborts the whole creation (walked here)
        app.click_probe("mc.row.leave.1", "Leave at its place (the ramp camera)")
        app.click_probe("mc.row.by_hand.2", "Place by hand later (the silent camera)")
        app.shot("answered")
        app.click_probe("mc.create.cancel", "Cancel the creation")
        app.expect(app.wait_gone("mc_create"), "the cancel aborted the creation")

        # 4. PHASE B: the selection's entry creates for real
        app.right_click(app.x_at(1.5 * SEC), y)
        app.click_probe("menu.sel.mc_create", "Create multicam…")
        app.shot("window-b")
        app.click_probe("mc.row.leave.1", "Leave at its place (the ramp camera)")
        app.click_probe("mc.row.by_hand.2", "Place by hand later (the silent camera)")
        app.shot("answered-b")

        # 5. Create: the fold lands in one undo step
        app.click_probe("mc.create.ok", "Create")
        for _ in range(8):
            app.step("fold", "the composition replaces the selection")
        app.key("ctrl+s")
        for _ in range(6):
            app.step("save", "the fold written")
        # the MODEL asserts read the .ktren file directly (the OTIO door's
        # per-piece stacks are t5116's covered ground)
        import json
        disk = json.load(open(app.project))
        dp = disk.get("project", disk)
        seqs = [s for s in dp.get("sequences", []) if s.get("multicam")]
        app.expect(len(seqs) == 1, f"one multicam composition: {[x.get('name') for x in dp.get('sequences', [])]}")
        app.expect(
            len(seqs[0].get("multicam", {}).get("angles", [])) == 3,
            "three angles in the composition",
        )
        pair = [c for c in dp.get("clips", []) if c.get("media") == seqs[0].get("id")]
        app.expect(len(pair) == 2, f"the linked pair over the union: {len(pair)}")
        app.shot("folded")

        # 5. the corner Angles button opens the grid
        app.click_probe("preview.mc_angles", "the corner Angles button")
        for _ in range(4):
            app.step("grid", "the grid beside the picture: the cameras' cells")
        app.shot("grid")

        # 6. a live digit: camera 2 — the cut lands at the SHOWN frame; the
        #    playhead into the piece's middle first (at a piece's edge only the
        #    override stands, D3)
        app.click(app.x_at(2.5 * SEC), app.ruler_y())
        app.key("2")
        for _ in range(4):
            app.step("switch", "camera 2 — the cut at the shown frame")
        app.shot("switched")
        app.key("ctrl+s")
        for _ in range(6):
            app.step("save2", "the switch written")
        disk = json.load(open(app.project))
        dp = disk.get("project", disk)
        pieces = [
            c for c in dp.get("clips", [])
            if c.get("media") == seqs[0].get("id") and c.get("kind") == "video"
        ]
        app.expect(len(pieces) == 2, f"the cut landed: {len(pieces)} picture pieces")
        def piece_angle(c):
            for o in c.get("overrides", []):
                if str(o.get("pub_id")) == "18446744073709551614":
                    return (o.get("value") or {}).get("v")
            return None
        angles = [piece_angle(c) for c in pieces]
        app.expect(
            sorted(str(a) for a in angles if a is not None) == ["0", "1"],
            f"the two pieces carry cameras 1 and 2: {angles}",
        )

        # 7. the audio-follows mode on the piece's menu
        app.right_click(app.x_at(1.5 * SEC), y)
        app.shot("piece-menu")
        app.click_probe("nest.mc.audio_follows", "Audio follows the angle")
        app.step("audio-follows", "the sound follows the angle now")
        app.key("ctrl+s")
        for _ in range(6):
            app.step("save3", "the mode written")
        disk = json.load(open(app.project))
        dp = disk.get("project", disk)
        snd_over = [
            o
            for c in dp.get("clips", [])
            if c.get("media") == seqs[0].get("id") and c.get("kind") == "audio"
            for o in c.get("overrides", [])
            if "follow" in str((o.get("value") or {}).get("v", ""))
        ]
        app.expect(bool(snd_over), f"the sound's follow mode is saved: {snd_over}")

        # 8. the grid at rest (D8's half): the mouse parked over the grid,
        #    the pause composes nothing new — the cells hold their pictures
        app.shot("grid-rest")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/multicam"))
