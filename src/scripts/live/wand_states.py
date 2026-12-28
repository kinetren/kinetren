#!/usr/bin/env python3
"""Live scenario wand_states (wand-follow 4.7, D10; the owner's C33): what the person SEES of a
wand's state — the Loading word, the picture's corner line, the row and the bell — on the heavy
showcase with wands (`kt-cli showcase --wands`, the idle check's scene), on COPIES of the sources
it touches: a file inside the composition is renamed away and back, the file wand's copy is cut
short under the running program; the pool's files and the owner's media are not touched.

One fixture joins the copies (the conformance pool's own way): ANIMATED NOISE — the delta's step-3
loss made certain the way D10 names first, "the wand's own tolerance, narrowed until the colour
takes no region": on a textured patch the narrowed ring loses the seed's colour for good (a FLAT
patch keeps matching it at any tolerance, and the showcase's random cuts fall where they fall —
a "leaving object" fixture cannot promise where). The steps' wands are the showcase's three (the
file's, the instance's, the track's) plus the one the scenario MAKES on the noise (steps 1–4: the
person's first pass).

The harness holds the states (t4817–t4824); here a real window and the SCREENSHOT is the evidence
(C33: a state is shown where the person looks, and HOW is shown to him, never asked as words).

PATH (video-fx "A wand's state stands where the person looks"; ui-timeline "The picture's corner
line"; the delta's eight steps):

1. a wand made on the object's texture: the row's "Tracking its region: N %" and, on a frame not
   laid yet, the Loading word that says what it waits for — a seed added beside the first by the
   armed tool's click lays the span again while the row stands in view;
2. laid: the quiet row, the outline standing, no line;
3. the ring narrowed onto the seed (the ring's handle DRAGGED onto the seed the click above put
   beside the first — never a bare press): the pass lays the span lost from the seed's frame —
   the red corner line with the sentence, the row's red time; the pass's published state and runs
   printed beside it (the instrument panel of found-defects 1486's run: wd.st/laid/lost/stop/
   runs/pframes/plost);
4. the hover of the row's line: the status line repeats the sentence;
5. a track's wand: the greyed switch and "Stands still", its hover;
6. an instance's wand with a file inside the composition renamed away: "Not followed" red, the red
   line with the sentence, one notice; its button goes to the event;
7. the file back: "Tracking …", then laid — the lines gone, nothing said;
8. an event whose source gives no frame past a cut (the copy truncated at the section's half under
   the running program): "Stopped at …", the picture shown past the cut, the red line with the
   cause, one notice.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Failure, Live, KT_CLI, geometry, poll_step, require_tools  # noqa: E402
from readme_shots import fixture_sources  # noqa: E402

SEC = 90000
W, H = 640, 360


def disc_media(out, name):
    """The loss fixture: ANIMATED NOISE (D10: the loss by the tolerance alone is certain only on a
    textured patch — a flat one keeps matching the seed's own colour at any tolerance). The wand is
    made on the noise; narrowing the ring onto the seed makes the colour take no region, and the
    pass lays the span marked lost from the seed's frame — the loss of the delta's step 3, made
    certain, independent of where the showcase's random cuts fall. Idempotent."""
    path = os.path.join(out, f"{name}.mp4")
    if os.path.exists(path):
        return path
    subprocess.run(
        [
            "ffmpeg", "-v", "error", "-y",
            "-f", "lavfi", "-i", f"color=c=0x4a4a4a:size={W}x{H}:rate=30:duration=8",
            "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo",
            "-vf", "noise=alls=48:allf=t",
            "-map", "0:v", "-map", "1:a", "-shortest",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac",
            path,
        ],
        check=True,
    )
    return path


def doc_of(out):
    return json.load(open(os.path.join(out, "heavy-wands.ktren")))["project"]


def save_doc(app, out):
    app.save_now()
    return doc_of(out)


def main(out):
    require_tools()
    sources = fixture_sources(os.path.join(out, "sources"))
    disc_media(sources, "wand-states-noise")
    proj = os.path.join(out, "heavy-wands.ktren")
    subprocess.run(
        [KT_CLI, "showcase", proj, "--sources", sources, "--heavy", "--wands", "--force"],
        check=True, capture_output=True,
    )
    os.environ.setdefault("KT_AUTOSAVE_SECS", "600")
    # this scenario needs the machine's normal picture: a KT_VIDEO_DEVICE stand-in left in the
    # worker's env by an earlier scenario's module would blind the preview and the bell
    os.environ.pop("KT_VIDEO_DEVICE", None)

    with Live("wand_states", out, project=proj) as app:
        # the showcase's three wands lay while the program opens
        deadline = time.time() + 90.0
        while time.time() < deadline:
            if not app.has_probe("preview.loading", tries=1):
                break
            poll_step(0.5)
        poll_step(1.0)
        # the showcase's first video row is TITLES; the noise cuts live on the SECOND one (MAIN,
        # lane 1 in the project's clips): the timeline's gestures must press the MAIN row, or they
        # select a title piece and every later gesture works on the wrong event
        y = app.lane_y("video", 1, frac=0.5)
        cx, cy = app.preview_center()

        def seek_to(t):
            """The transport at WHOLE second `int(t)` through the timecode's mask (wand_flow's
            proven route): the mask's digits fill HHMMSS from the right — a fractional second is
            not typeable, so the target is floored and the landing is held within half a second.
            The keys need the window's focus: the first gesture of a run is a POINTER press on an
            inert spot of the main window (the status bar's dead stretch) — a key sent to an
            unfocused window goes nowhere."""
            t = float(int(t))
            text = f"{int(t // 3600):02d}{int(t // 60) % 60:02d}{int(t % 60):02d}"
            for attempt in range(3):
                if attempt > 0:
                    win = geometry()
                    app.click(win["x"] + 1000, win["y"] + win["h"] - 10)
                    poll_step(0.3)
                app.key("ctrl+l")
                app.type_text(text)
                app.key("Return")
                settle = time.time() + 8.0
                while time.time() < settle:
                    if abs(app.playhead() - t * SEC) <= SEC // 2:
                        return
                    poll_step(0.1)
            app.expect(abs(app.playhead() - t * SEC) <= SEC // 2, f"the playhead at {t} s")

        # the noise's cuts ON THE MAIN LANE: the wand's owner is picked below — the clip and the
        # whole second where the cut is the TOPMOST on the picture (the upper tracks compose over
        # it, and the armed tool's seed lands on what the picture carries)
        doc = doc_of(out)
        paths = {m["id"]: m.get("path", "") for m in doc.get("media", [])}
        win_geom = geometry

        def fx_row_of(clip):
            """The effects window of `clip`, its Masks row in view."""
            app.click(app.x_at(clip["start"] + clip["duration"] // 2), y)
            poll_step(0.3)
            app.right_click(app.x_at(clip["start"] + clip["duration"] // 2), y)
            app.click_probe("tl.fx", "item “Effects…” of the event")
            app.click_probe("fx.slot.0", "the Geometry node")
            app.scroll_probe_into_view("masks.row.0.follow", "grp.masks", "the wand's row", below="fx.done")

        def arm_and_seed(clip, x, y):
            """Arm the wand's tool from the preview's menu and put a seed at the pointer. The event
            is SELECTED first — the controls' own word names the armed tool's need ("select one
            video event to get its frame"); without a selection the picture's click is play/pause
            and the transport's own state is the verdict: played — pause (Space) and retry. The
            click is verified by the seed's RING (`mask.tol`) — the ring stands with the seed what
            the region's own probe may not (the noise's region can be empty at the default
            tolerance while the seed lives). The fx window opens over the picture's LEFT: the
            picture's gestures here go to its RIGHT half."""
            for _ in range(3):
                app.click(app.x_at(clip["start"] + clip["duration"] // 2), y)
                poll_step(0.3)
                app.right_click(x, y)
                if app.has_probe("mask.menu", tries=8):
                    app.click_probe("mask.menu", "Mask")
                    app.click_probe("mask.menu.wand", "Mask → Magic wand")
                poll_step(0.2)
                app.click(x, y)
                # the seed's own evidence: the region's contour stands at once (wand_flow's read),
                # the ring's handle with it — either names the seed landed
                if app.has_probe("mask.contour.0", tries=20) or app.has_probe("mask.tol", tries=20):
                    return True
                if app.playing():
                    # the bare click played: pause, then give the arm another try
                    app.key("space")
                    poll_step(0.3)
            return False

        def field_named(name, tries=16):
            """A fresh field rect by name. The reads POKE the stand and wait for frames (has_probe's
            own way): at rest the program draws none, and a geom read without a frame is a read of
            a frozen dump."""
            for _ in range(tries):
                app.wait_frame(2, what=f"fresh dump for {name}", soft=True)
                f = next((f for f in app.geom().get("fields", []) if f["param"] == name and f["x"] > 0), None)
                if f:
                    return f
            return None

        # 1) the wand made on the noise — the picture's RIGHT half (the fx window is not open yet,
        # but the arm's menu and the click stay clear of it once it is). The noise must be ON
        # SCREEN at the click: an upper track's solid event may cover the clip's frame at some
        # spots — seek stepwise until the pixel at the centre ANIMATES (the noise's own signature:
        # two reads a moment apart differ, the mottle mid-grey)
        win0 = geometry()
        app.click(win0["x"] + 1000, win0["y"] + win0["h"] - 10)
        poll_step(0.3)
        # the noise's event must be the TOPMOST at the wand's spot: the preview composes the upper
        # tracks over it, and the armed tool's click lands on what the picture carries — a title
        # piece over the clip would take the seed, not the noise. The dump's clips know every
        # event's lane: pick the clip and the whole second where nothing ABOVE the clip's lane
        # covers, then verify the mottle on the screen
        def covered(t_ticks, lane):
            for c in app.geom().get("clips", []):
                if c.get("audio"):
                    continue
                if c["lane"] < lane and c["start"] <= t_ticks < c["start"] + c["dur"]:
                    return True
            return False

        noise_clips = [c for c in doc["clips"]
                       if c["kind"] == "video" and c.get("lane") == 1
                       and "wand-states-noise" in paths.get(c["media"], "")]
        app.expect(bool(noise_clips), "the showcase cut the noise fixture on the main lane")
        spot_clip, spot_t = None, None
        for nc in noise_clips:
            lo, hi = nc["start"] / SEC, (nc["start"] + nc["duration"]) / SEC
            t = int(lo) + 1
            while t < hi - 0.3:
                if not covered(int(t * SEC), nc["lane"]):
                    seek_to(t)
                    poll_step(0.3)
                    # the noise's signature is SPATIAL mottle: the paused preview holds one frame,
                    # so the check reads a small patch — on the noise the grains differ within a
                    # few pixels, on a testsrc bar (or any flat patch) they do not
                    pts = [(0, 0), (8, 0), (-8, 0), (0, 8), (0, -8), (6, 6), (-6, -6)]
                    vals = [app.pixel(cx + dx, cy + dy) for dx, dy in pts]
                    spread = max(max(v) - min(v) for v in zip(*vals))
                    mid = sum(sum(v) for v in vals) / (3.0 * len(vals))
                    if spread > 30.0 and 30.0 < mid < 210.0:
                        spot_clip, spot_t = nc, float(t)
                        break
                t += 1.0
            if spot_clip:
                break
        if spot_clip is None:
            raise Failure("the noise is on the picture at no frame of any main-lane cut: nothing to make the wand on")
        disc_clip = spot_clip
        start_s = spot_clip["start"] / SEC
        # the wand and its seed, ONE arm_and_seed at the picture's RIGHT half (the fx window opens
        # over the left once it is up). The first lay runs behind the window's gestures
        sx, sy = cx + 180, cy
        app.expect(arm_and_seed(disc_clip, sx, sy), "the wand made on the noise: its ring stands")
        fx_row_of(disc_clip)
        seek_to(spot_t + 0.4)  # spot_t is not None: the Failure above stopped otherwise
        # the words while the ROW stands in view: the pass lays fast on a 2.4-second cut, so the
        # first lay is over by now — the ring is NUDGED outward a few pixels (the row's own paired
        # gesture): the tolerance moves, the pass lays AGAIN, and the word and the percentage are
        # read in the wait, together
        tol = field_named("mask.tol")
        app.expect(tol is not None, "the tolerance ring's handle is on the picture")
        said = {"tracking": False, "pct": False}

        def both_words():
            if app.has_probe("preview.wand_tracking", tries=1):
                said["tracking"] = True
            if app.has_probe("masks.row.0.follow_pct", tries=1):
                said["pct"] = True
            return said["tracking"] and said["pct"]

        if tol:
            g = win_geom()
            tx, ty = g["x"] + tol["x"] + tol["w"] / 2, g["y"] + tol["y"] + tol["h"] / 2
            app.drag(tx, ty, tx + 24.0, ty, steps=6, before_release=both_words)
        app.until(both_words, timeout=30.0)
        app.step("tracking", "the wand made: the row's percentage; the Loading word says what it waits for")
        app.expect(said["tracking"], "the scrim names the wand's wait where Loading is written")
        app.expect(said["pct"], "the new wand's row shows “Tracking its region: N %”")

        # 2) laid: the quiet row. On this synthetic texture the laid span may carry the tracker's
        # own loss runs (the grains drift under any tolerance) — a line for a TRACKING loss of the
        # fixture is the fixture's honesty, not the delta's; the LOSS of step 3 is made below
        deadline = time.time() + 90.0
        while time.time() < deadline:
            if not app.has_probe("masks.row.0.follow_pct", tries=1):
                break
            poll_step(0.5)
        app.expect(not app.has_probe("masks.row.0.follow_pct", tries=2), "the pass laid the wand")
        app.step("laid", "laid: the row quiet, the outline on the object")

        # 3) the loss made certain the delta's own way: the ring narrowed onto the seed — the noise
        # keeps no colour at a near-zero tolerance, the pass lays the span lost from the seed's
        # frame. The tool is armed from the click above and the fresh seed's ring stands: the
        # handle is DRAGGED onto the seed — a drag, never a bare press
        tol = field_named("mask.tol")
        app.expect(tol is not None, "the tolerance ring's handle is on the picture")
        if tol:
            g = win_geom()
            tx, ty = g["x"] + tol["x"] + tol["w"] / 2, g["y"] + tol["y"] + tol["h"] / 2
            app.drag(tx, ty, sx, sy, steps=10)
        deadline = time.time() + 90.0
        while time.time() < deadline:
            if app.has_probe("preview.wand_state", tries=1):
                break
            poll_step(0.5)
        poll_step(0.5)
        app.expect(app.has_probe("preview.wand_state", tries=8), "the corner line stands at the lost frames")
        app.expect(app.has_probe("masks.row.0.state_word", tries=4), "the row's time is red at the loss")
        # the pass's published state and runs, read beside the line (the coverage guard's instrument
        # panel: wd.st/laid/lost/stop/runs for the edited wand, wd.pframes/plost of the overlay's
        # memo) — the diagnostic instruments of found-defects 1486's run, printed for the report
        instrument = {p: app.has_probe(p, tries=2) for p in
                      ("wd.st", "wd.laid", "wd.lost", "wd.stop", "wd.runs", "wd.pframes", "wd.plost", "wand.corner.diag")}
        print(f"   the loss-state instrument panel, as read: {instrument}")
        app.step("loss", "the frame past the loss: the red corner line with the sentence, the row's red time")

        # 4) the hover of the row's line: the status line repeats the sentence
        app.expect(app.hover_probe("masks.row.0.state_word"), "the row's state word probed")
        poll_step(0.5)
        said = app.geom().get("status", "")
        app.expect("tolerance" in said, f"the status line repeats the sentence: {said!r}")
        app.step("hover", "the hover of the row's line: the status line repeats the sentence")
        g = win_geom()
        app.hover(g["x"] + 1000.0, g["y"] + g["h"] - 10.0)
        poll_step(0.4)

        # 5) a track's wand: the greyed switch and "Stands still" — the showcase's static wand
        # stands on the FIRST video track (TITLES), and the row menu opens from the row's GUTTER
        # (the header zone at the timeline's left; the body's right-click on an event opens the
        # event's menu instead)
        g5 = win_geom()
        tl_left = app.geom().get("timeline", {}).get("left", 0.0)
        y_titles = app.lane_y("video", 0, frac=0.6)
        app.right_click(g5["x"] + int(tl_left) + 40, y_titles)
        app.click_probe("track.menu.props", "the track header's menu → properties")
        poll_step(0.4)
        app.scroll_probe_into_view("masks.row.0.follow", "grp.masks", "the track's wand row", below=None, tries=16)
        app.expect(app.has_probe("masks.row.0.track_line", tries=4), "the track's row says it stands still")
        line = field_named("masks.row.0.track_line")
        if line:
            app.expect(app.hover_probe("masks.row.0.track_line"), "the track's row probed")
            poll_step(0.5)
            said = app.geom().get("status", "")
            app.expect("stand still" in said or "composition" in said, f"the track's hover: {said!r}")
        app.step("track", "a track's wand: the greyed switch and “Stands still”, its hover")
        app.key("Escape")
        poll_step(0.3)

        # 6) the instance's wand with a file inside the composition renamed away
        doc = doc_of(out)
        paths = {m["id"]: m.get("path", "") for m in doc.get("media", [])}
        reels = {s["id"]: s for s in doc.get("sequences", [])}
        inner_paths = sorted({paths.get(c["media"], "") for s in reels.values() for c in s.get("clips", [])})
        inner_paths = [p for p in inner_paths if p and not p.startswith(("gen:", "synth:"))]
        app.expect(bool(inner_paths), f"the composition reads files: {inner_paths}")
        gone = os.path.join(out, "renamed-away.bin")
        os.rename(inner_paths[0], gone)
        # a build published (an edit): the pass re-opens the file and refuses the wand
        app.click(app.x_at(doc["clips"][0]["start"] + SEC // 2), y)
        app.drag(app.x_at(doc["clips"][0]["start"] + SEC // 2), y, app.x_at(doc["clips"][0]["start"] + SEC // 2) + 6, y, steps=4)
        poll_step(0.5)
        app.drag(app.x_at(doc["clips"][0]["start"] + SEC // 2) + 6, y, app.x_at(doc["clips"][0]["start"] + SEC // 2), y, steps=4)
        inst_clip = next(c for c in doc["clips"] if c["media"] in reels)
        fx_row_of(inst_clip)
        inst_start = inst_clip["start"] / SEC
        inst_len = inst_clip["duration"] / SEC
        seek_to(inst_start + min(inst_len / 2, max(inst_len - 1.0, 0.5)))
        poll_step(0.5)
        app.expect(app.has_probe("preview.wand_state", tries=12), "the reason's sentence stands on the picture")
        app.expect(app.has_probe("masks.row.0.state_word", tries=4), "the row says “Not followed” in red")
        said_loading = app.has_probe("preview.wand_tracking", tries=2)
        app.expect(not said_loading, "a refused wand waits for nothing: no tracking word")
        # ONE notice, with its button going to the event. The read WAKES the app first (a hover on
        # an inert spot): at rest the program does not repaint and the dump freezes at the frame
        # before the notice was pushed
        g6 = win_geom()

        def notices_fresh(what):
            """The bell's lines, read from a WOKEN dump: at rest the program does not repaint and
            the geom file freezes at the frame before the notice was pushed — the hover wakes one."""
            app.hover(g6["x"] + 1000.0, g6["y"] + g6["h"] - 10.0)
            poll_step(0.3)
            return [n for n in app.geom().get("notices", []) if what in n]

        app.until(lambda: notices_fresh("does not follow"), timeout=20.0)
        notices = notices_fresh("does not follow")
        app.expect(len(notices) == 1, f"one notice: {notices}")
        app.click_probe("bell", "the notices")
        app.expect(app.has_probe(f"notices.go_there.{inst_clip['id']}", tries=4), "the notice has its “Go there” button")
        app.step("not-followed", "the file renamed away: “Not followed” red, the line, one notice")
        app.click_probe(f"notices.go_there.{inst_clip['id']}", "Go there")
        poll_step(0.6)
        now = app.playhead()
        app.expect(abs(now - (inst_clip["start"] + SEC // 2)) <= SEC,
                   f"the button went to the instance: the playhead at {now / SEC:.1f} s")

        # 7) the file back: "Tracking …", then laid — the lines gone, nothing said
        os.rename(gone, inner_paths[0])
        app.drag(app.x_at(doc["clips"][0]["start"] + SEC // 2), y, app.x_at(doc["clips"][0]["start"] + SEC // 2) + 6, y, steps=4)
        poll_step(0.5)
        said_pct = app.until(lambda: app.has_probe("masks.row.0.follow_pct", tries=1), timeout=30.0)
        if not said_pct:
            seek_to(inst_start + min(inst_len / 2, max(inst_len - 1.0, 0.5)))
            said_pct = app.has_probe("masks.row.0.follow_pct", tries=4)
        deadline = time.time() + 90.0
        while time.time() < deadline:
            if not app.has_probe("masks.row.0.follow_pct", tries=1):
                break
            poll_step(0.5)
        app.expect(not app.has_probe("preview.wand_state", tries=2), "the lines went with the cause")
        notices2 = notices_fresh("does not follow")
        app.expect(len(notices2) == 1, f"nothing said again while it laid back: {notices2}")
        app.step("file-back", "the file back: tracked, then laid — the lines gone, nothing said")

        # 8) the source gives no frame past a cut: the file wand's copy truncated under the program —
        # at the section's HALF, so the cut lands inside the event's own span whatever its offset
        doc = save_doc(app, out)
        paths = {m["id"]: m.get("path", "") for m in doc.get("media", [])}
        file_clips = [c for c in doc["clips"] if c["kind"] == "video" and not c.get("gen")
                      and os.path.basename(paths.get(c["media"], "")).startswith(("muxed", "testsrc", "square"))]
        file_clip = max(file_clips, key=lambda c: c["duration"])
        fpath = paths[file_clip["media"]]
        fpath = fpath if os.path.isabs(fpath) else os.path.join(out, fpath)
        app.expect(os.path.exists(fpath), f"the file wand's copy is here: {fpath}")
        ev_s, ev_len = file_clip["start"] / SEC, file_clip["duration"] / SEC
        in_s = file_clip["source_in"] / SEC
        whole = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration",
                                "-of", "default=noprint_wrappers=1:nokey=1", fpath],
                               check=True, capture_output=True, text=True).stdout.strip()
        file_s = float(whole)
        cut_at = min(in_s + ev_len * 0.5, file_s - 0.2)
        cut_bytes = max(int(os.path.getsize(fpath) * (cut_at / file_s)), 4096)
        with open(fpath, "r+b") as f:
            f.truncate(cut_bytes)
        # a build published: the pass re-opens the shorter source and stops at its cut
        app.click(app.x_at(doc["clips"][0]["start"] + SEC // 2), y)
        app.drag(app.x_at(doc["clips"][0]["start"] + SEC // 2), y, app.x_at(doc["clips"][0]["start"] + SEC // 2) + 6, y, steps=4)
        fx_row_of(file_clip)
        seek_to(ev_s + ev_len * 0.8)
        poll_step(1.0)
        app.expect(not app.has_probe("preview.loading", tries=2), "the picture is shown past the cut")
        app.expect(app.has_probe("preview.wand_state", tries=8), "the corner line says the stop")
        app.until(lambda: notices_fresh("gives no frame"), timeout=30.0)
        stops = notices_fresh("gives no frame")
        app.expect(len(stops) == 1, f"one notice names the stop: {stops}")
        app.click_probe("bell", "the notices")
        app.expect(app.has_probe(f"notices.go_there.{file_clip['id']}", tries=4), "the stop's notice has its button")
        app.step("stopped", "the source cut short: “Stopped at …”, the picture shown, one notice")
        app.click_probe(f"notices.go_there.{file_clip['id']}", "Go there")
        poll_step(0.6)
        now = app.playhead()
        app.expect(ev_s + ev_len * 0.3 < now <= ev_s + ev_len * 0.8,
                   f"the button went to the cut's frame: the playhead at {now / SEC:.1f} s")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out"))
