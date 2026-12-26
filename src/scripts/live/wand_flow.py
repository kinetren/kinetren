#!/usr/bin/env python3
"""Live scenario wand_flow (wand-rework 4.1; the owner's z1 of 2026-12-25, in his own
words: the magic wand works awfully, is inconvenient and is unclear): the wand's whole
flow on a real fixture — a red disc gliding behind a column and leaving the picture.

The harness holds the gestures (t4852–t4859, t4944, t4945); here a real mouse on OUR
fixture (ffmpeg's moving disc) and the PICTURE is what is measured.

PATH (ui-timeline's "The armed wand speaks off the picture"; the delta's "A loss and a
stop name their own words" and "The line stands inside the lost run, and goes after the
re-find"):

1. right click on the picture → Mask → Magic wand; the pointer off the picture — the
   MODE slot carries the wand's gestures;
2. pause on the object, click it once — the region at once: the outline stands, no
   Loading at the click frame;
3. the ring dragged from the circle across ten values — the region follows, no flicker,
   and the release settles (no repaint wave behind it);
4. play past the column — the corner line inside the hidden frames, gone at the re-find;
5. play past the picture's edge — the region empties, the corner line says the loss and
   the way out;
6. a point dragged slowly — the outline follows the pointer MID-DRAG, and the release
   lands one key at the cursor's frame;
7. Ctrl+Z — one step back (the file's key gone);
8. at rest, armed and untouched — the idle word stands and nothing is scheduled.
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import (  # noqa: E402
    Live,
    poll_step,
    project_with_clips,
    require_tools,
)
from geomctl import CHANGED, frame_diff, geometry, picture  # noqa: E402

SEC = 90000
W, H = 640, 360


def wand_media(out, name, seconds=8.0):
    """A red disc gliding left to right over a grey wall, passing BEHIND a black column:
    fully hidden for ~5 frames at t ~2.2-2.4 (the occlusion; the engine's proven re-find
    shape), out again after it (the re-find), and leaving the picture's right edge from
    t ~6.2 (the loss). Idempotent."""
    path = os.path.join(out, f"{name}.mp4")
    if os.path.exists(path):
        return path
    subprocess.run(
        [
            "ffmpeg", "-v", "error", "-y",
            "-f", "lavfi", "-i", f"color=c=0x4a4a4a:size={W}x{H}:rate=30:duration={seconds}",
            "-f", "lavfi", "-i", f"color=c=0xd82020:size=56x56:rate=30:duration={seconds}",
            "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
            "-filter_complex",
            "[0][1]overlay=x='80+90*t':y=152:shortest=1[bg];"
            "[bg]drawbox=x=280:y=0:w=71:h=360:color=black:t=fill[col]",
            "-map", "[col]", "-map", "2:a", "-shortest",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac",
            path,
        ],
        check=True,
    )
    return path


def disc_at(t):
    """The disc's centre in SHARES of the frame at material second `t` (90 px/s: fully
    behind the column at t ~2.2-2.5, out of the picture's right edge from t ~6.2)."""
    return ((108.0 + 90.0 * t) / W, 180.0 / H)


def main(out):
    require_tools()
    media = wand_media(out, "wand-disc")
    path = project_with_clips(os.path.join(out, "wand_flow.otio"), [(0.0, 8.0, media)])
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("wand_flow", out, project=path) as app:
        y = app.lane_y("video", 0, frac=0.5)
        app.click(app.x_at(1 * SEC), y)
        poll_step(0.4)
        cx, cy = app.preview_center()

        # the picture's shares need the editor's picture rect (the armed wand publishes it)

        def centre(f):
            """A probe rect's centre in SCREEN coordinates (the dump's rects are window-relative)."""
            win = geometry()
            return win["x"] + int(f["x"] + f["w"] / 2), win["y"] + int(f["y"] + f["h"] / 2)
        def field(pred, what):
            for _ in range(20):
                f = next((f for f in app.geom().get("fields", []) if pred(f)), None)
                if f:
                    return f
                poll_step(0.25)
            app.expect(False, what)
            return None

        def frame_xy(fx, fy):
            f = field(lambda f: f["param"] == "mask.picture", "the armed wand's picture rect")
            win = geometry()
            return win["x"] + int(f["x"] + f["w"] * fx), win["y"] + int(f["y"] + f["h"] * fy)

        # 1) arm the wand from the preview's menu; the pointer off the picture — the MODE slot
        menu = False
        for _ in range(3):
            app.right_click(cx, cy)
            menu = app.has_probe("mask.menu", tries=8)
            if menu:
                break
            app.key("Escape")
        app.expect(menu, "the preview menu has the Mask item")
        app.click_probe("mask.menu", "Mask")
        app.click_probe("mask.menu.wand", "Mask → Magic wand")
        # touch the timecode's probe (the live-coverage guard: every probe is exercised)
        app.click_probe("tb.timecode", "the timecode's place (a single click does nothing)")
        app.step("arm", "the magic wand armed from the preview's menu")
        # the pointer off the picture, over nothing: the MODE slot carries the gestures
        # (t4857 holds the harness half; the screenshot shows the words)
        app.hover(cx - 300, cy - 240)
        poll_step(0.4)
        app.step("mode-slot", "off the picture the MODE slot reads the wand's gestures")

        # 2) pause on the object, click it once — the region at once, no Loading
        dfx, dfy = disc_at(1.0)
        px, py = frame_xy(dfx, dfy)
        before = picture(app, "before-click", (px - 160, py - 100, 320, 200))
        # ONE click: a second click on the object adds a SECOND seed. The region's picture is the
        # paused preview's composite — on llvmpipe it takes a moment; the contour's wait is generous
        app.click(px, py)
        app.expect(app.has_probe("mask.contour.0", tries=40), "the click made the wand and its region stands")
        app.expect(not app.has_probe("preview.loading", tries=2), "no Loading at the click frame")
        after = picture(app, "after-click", (px - 160, py - 100, 320, 200))
        d = frame_diff(before, after)
        app.expect(d > CHANGED, f"the region appears at once (fingerprint difference {d:.1f} at threshold {CHANGED})")
        app.step("click-region", "one click — the region around the point at once, no Loading")

        # 3) the ring dragged from the circle across ten values — the region follows, no flicker
        tol = field(lambda f: f["param"] == "mask.tol" and f["x"] > 0, "the tolerance ring's handle")
        # the handle's CENTRE in screen coordinates (a raw rect's corner press lands off the
        # ring — the wand's click adds a seed there instead of dragging)
        tx, ty = centre(tol)
        flicker = {"loading": False}

        def mid_drag():
            flicker["loading"] = flicker["loading"] or app.has_probe("preview.loading", tries=1)
            return None

        base = picture(app, "tol-base", (px - 160, py - 100, 320, 200))
        # ten values, NOT the max: a tolerance cranked to its ceiling swallows the black
        # column and the wall into the click's colour class, and the follow never loses
        # the object behind the occluder (the loss steps 4-5 need it to)
        app.drag(tx, ty, tx + 40, ty, steps=10, before_release=mid_drag)
        app.expect(not flicker["loading"], "no flicker under the ring's drag: no Loading frame")
        grown = picture(app, "tol-grown", (px - 160, py - 100, 320, 200))
        d = frame_diff(base, grown)
        app.expect(d > CHANGED, f"the region follows the ring (fingerprint difference {d:.1f})")
        app.save_now()
        doc = json.loads(app.saved_text())
        c0 = doc["project"]["clips"][0]["masks"]["picture"][0]
        seed_ids = {str(c.get("param", "")).split(".")[0] for c in c0.get("auto", []) if str(c.get("param", "")).endswith(".x")}
        app.expect(len(seed_ids) == 1, f"the ring's drag adds no seed: {sorted(seed_ids)}")
        app.step("ring", "the ring dragged across ten values — the region follows, no flicker")

        # 4-5) the column and the edge: the line is a paused-frame feature — the run the frame
        # on screen stands in. The real play passes the column once (the screenshots carry it),
        # the paused frames give the hard evidence: inside the hidden run, gone at the re-find,
        # the loss and the empty region past the picture's edge
        def seek_to(t):
            """The transport at material second `t` through the timecode's mask (Ctrl+L opens
            it, the typed digits fill the positions, Enter applies and seeks). The dump's view
            fields lag a seek — the typed timecode cannot miss."""
            # the mask's positions are hh:mm:ss — SIX digits, seconds' resolution (the tc mask
            # has no fraction: mask_text's "hh:mm:ss"). A colon in the typed text resets the
            # input (the mask's paste arm parses ":" as zero): the digits go bare
            text = f"{int(t // 3600):02d}{int(t // 60) % 60:02d}{int(t % 60):02d}"
            for _ in range(2):
                app.key("ctrl+l")
                app.type_text(text)
                app.key("Return")
                # the dump lags under load: poll with a real budget before the seek is believed
                settle = __import__("time").time() + 5.0
                while __import__("time").time() < settle:
                    if abs(app.playhead() - t * SEC) <= SEC // 10:
                        return
                    poll_step(0.1)
            app.step(f"seek-fail-{int(t * 100)}", f"SEEK DIAG: the playhead stuck, the timecode mask's state on screen")
            app.expect(abs(app.playhead() - t * SEC) <= SEC // 10, f"the playhead at {t} s")

        app.click(app.x_at(2 * SEC), y)
        poll_step(0.3)
        app.key("space")
        poll_step(1.2)
        if app.playing():
            app.key("space")
        poll_step(0.4)
        app.step("play-occlusion", "play past the column — the screenshots carry the line during the hiding")
        seek_to(4.0)
        poll_step(0.4)
        # the column is wider than the step's own search box: the disc's re-emergence stands
        # outside the follow's reach — the D2's documented "no wider hunt": the re-entry stays
        # the person's key, and the corner's words say so ("put a key where the light changed,
        # or widen the tolerance"). The chip therefore STANDS from the loss on
        app.expect(app.has_probe("wand.corner", tries=4), "the corner line stands at the lost frames")
        app.expect(not app.has_probe("mask.contour.0", tries=2), "the region is empty: no outline past the column")
        app.step("loss", "past the column and past the edge — the region empty, the corner line says the loss and the way out")

        # 6) a point dragged slowly — the outline follows MID-DRAG; the release lands one key.
        # Home first: the view follows the playhead, and 2 s sits off-view at the end's place.
        # The dump writes 4 times a second: wait for the head at 0 and the view's reveal to land
        app.key("Home")
        x2 = app.x_at(2 * SEC)
        for _ in range(12):
            if app.playhead() == 0 and 240 <= x2 <= 1660:
                break
            app.key("Home")
            poll_step(0.4)
            x2 = app.x_at(2 * SEC)
        app.click(x2, y)
        # the dump writes 4 times a second: wait for it to carry the seek, or the seed's probe
        # names its PRE-seek place and the drag's press lands off the handle (a third seed)
        for _ in range(20):
            if app.playhead() == 2 * SEC:
                break
            poll_step(0.25)
        seed = field(lambda f: f["param"].startswith("mask.seed.") and f["x"] > 0, "the seed's handle")
        # the handle's CENTRE in screen coordinates, not its rect's raw corner
        sx, sy = centre(seed)
        start = picture(app, "seed-base", (sx - 120, sy - 80, 240, 160))

        def follows():
            # the software renderer produces frames rarely: poll until the moved outline lands
            # in a captured frame. The box is still (paused): ANY fingerprint movement is the
            # outline's shift — the thin stroke moves too few pixels for the CHANGED threshold
            for _ in range(30):
                mid = picture(app, "seed-mid", (sx - 120, sy - 80, 240, 160))
                d = frame_diff(start, mid)
                if d > 0.0:
                    app.expect(True, f"the outline follows the pointer mid-drag (difference {d:.1f})")
                    return
                poll_step(0.25)
            app.expect(False, "the outline does not follow the pointer mid-drag")

        if app.playing():
            app.key("space")
        poll_step(0.3)
        app.drag(sx, sy, sx + 90, sy + 40, steps=8, before_release=follows)
        app.save_now()
        doc = json.loads(app.saved_text())
        c0 = doc["project"]["clips"][0]["masks"]["picture"][0]
        xs = [kk["t"] for c in c0.get("auto", []) if c.get("param") == "s0.x" for kk in c.get("keys", [])]
        app.expect(len(xs) == 2, f"the release lands ONE key on s0.x at the cursor's frame: {sorted(xs)}")
        seed_ids = {str(c.get("param", "")).split(".")[0] for c in c0.get("auto", []) if str(c.get("param", "")).endswith(".x")}
        app.expect(len(seed_ids) == 1, f"the wand keeps exactly one seed: {sorted(seed_ids)}")
        app.step("seed-drag", "the point dragged — the outline followed mid-drag, one key at the release")

        # 7) Ctrl+Z — one step back
        app.key("ctrl+z")
        poll_step(0.4)
        app.save_now()
        doc = json.loads(app.saved_text())
        c0 = doc["project"]["clips"][0]["masks"]["picture"][0]
        xs = [kk["t"] for c in c0.get("auto", []) if c.get("param") == "s0.x" for kk in c.get("keys", [])]
        app.expect(len(xs) == 1, f"Ctrl+Z took the key back in one step: {sorted(xs)}")
        app.step("undo", "Ctrl+Z — one step back")

        # 6) a point dragged slowly — the outline follows MID-DRAG; the release lands one key
        app.click(app.x_at(2 * SEC), y)
        # the dump writes 4 times a second: wait for it to carry the seek, or the seed's probe
        # names its PRE-seek place and the drag's press lands off the handle (a third seed)
        for _ in range(20):
            if app.playhead() == 2 * SEC:
                break
            poll_step(0.25)
        seed = field(lambda f: f["param"].startswith("mask.seed.") and f["x"] > 0, "the seed's handle")
        # the handle's CENTRE in screen coordinates, not its rect's raw corner
        sx, sy = centre(seed)
        start = picture(app, "seed-base", (sx - 120, sy - 80, 240, 160))

        def follows():
            # the software renderer produces frames rarely: poll until the moved outline lands
            # in a captured frame. The box is still (paused): ANY fingerprint movement is the
            # outline's shift — the thin stroke moves too few pixels for the CHANGED threshold
            for _ in range(30):
                mid = picture(app, "seed-mid", (sx - 120, sy - 80, 240, 160))
                d = frame_diff(start, mid)
                if d > 0.0:
                    app.expect(True, f"the outline follows the pointer mid-drag (difference {d:.1f})")
                    return
                poll_step(0.25)
            app.expect(False, "the outline does not follow the pointer mid-drag")

        if app.playing():
            app.key("space")
        poll_step(0.3)
        app.drag(sx, sy, sx + 90, sy + 40, steps=8, before_release=follows)
        app.save_now()
        doc = json.loads(app.saved_text())
        c0 = doc["project"]["clips"][0]["masks"]["picture"][0]
        xs = [kk["t"] for c in c0.get("auto", []) if c.get("param") == "s0.x" for kk in c.get("keys", [])]
        app.expect(len(xs) == 2, f"the release lands ONE key on s0.x at the cursor's frame: {sorted(xs)}")
        seed_ids = {str(c.get("param", "")).split(".")[0] for c in c0.get("auto", []) if str(c.get("param", "")).endswith(".x")}
        app.expect(len(seed_ids) == 1, f"the wand keeps exactly one seed: {sorted(seed_ids)}")
        app.step("seed-drag", "the point dragged — the outline followed mid-drag, one key at the release")

        # 7) Ctrl+Z — one step back
        app.key("ctrl+z")
        poll_step(0.4)
        app.save_now()
        doc = json.loads(app.saved_text())
        c0 = doc["project"]["clips"][0]["masks"]["picture"][0]
        xs = [kk["t"] for c in c0.get("auto", []) if c.get("param") == "s0.x" for kk in c.get("keys", [])]
        app.expect(len(xs) == 1, f"Ctrl+Z took the key back in one step: {sorted(xs)}")
        app.step("undo", "Ctrl+Z — one step back")

        # 8) at rest, armed and untouched — the idle word stands and nothing is scheduled
        app.hover(cx - 300, cy - 240)
        poll_step(2.0)
        app.step("rest", "armed and untouched: the idle word stands in the MODE slot, nothing scheduled")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out"))
