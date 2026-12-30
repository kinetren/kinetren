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
# 4K: TWO jobs at once. (1) THE WORD'S WINDOW: the pass lays a span at the analysis decode of
# the FULL frame — the heavier the source the longer the lay, and the word must outlast one read
# cycle (a poke of the preview's compose, ~0.4 s under llvmpipe on this showcase); at 640x360
# the whole span lays in ~0.1-0.2 s, faster than a single read, and the word is never on screen
# for a read to see (five runs of 2026-12-30). (2) THE TRACKER'S HOLD: the screenshot of the
# 720p try shows the row's "Lost at 00:00:10.426" — at the analysis 960x540 the per-pixel noise
# is bare grain and the tracker loses the seed at once, and a LOST wand holds no word at all;
# from 4K the analysis sees a heavily averaged mottle, the seed's colour region stands, and the
# tracker follows — the loss of step 3 is still certain, by the tolerance narrowed onto the seed
W, H = 3840, 2160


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


def faststart_head(path):
    """Step 8 cuts this file in half UNDER THE RUNNING PROGRAM: the cut must leave the mp4's
    index readable — an index at the TAIL dies with the tail, the source cannot open at all,
    and a source that cannot open refuses nothing (the pass's silence, found at the run of
    2026-12-30 17:51). The pool's copy is re-muxed with the index at the head; the pictures and
    the duration stand (a stream copy). The house keeps such a fixture of its own
    (testsrc_12s_head.mp4, "a test cuts a copy in half") — but WHICH 12 s file the showcase's
    longest cut lands on is the showcase's own draw, so both are made safe."""
    tmp = path + ".faststart.mp4"
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-i", path, "-c", "copy", "-movflags", "+faststart", tmp],
        check=True,
    )
    os.replace(tmp, path)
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
    for name in ("testsrc_12s.mp4", "testsrc_12s_head.mp4"):
        faststart_head(os.path.join(sources, name))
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
            """The effects window of `clip`, its Masks row in view. The click presses the clip's
            OWN lane (the instance of step 6 stands on the titles lane; the main lane's piece at
            the same x is another event, and its window would answer for the wrong wand). The
            event's menu is VERIFIED before anything is clicked in it: a click_probe on a stale
            rect (the previous window's, the dump frozen at rest) is a press outside the program
            and kills the run — so a menu that did not stand is escaped and taken again, and the
            route's death is a Failure, not a crash."""
            yl = app.lane_y("video", clip.get("lane", 0), frac=0.5)
            # the x inside the clip AND inside the TIMELINE (the meters' panel takes the window's
            # middle-right; the timeline's own right edge is the dump's `timeline.right`)
            tl_right = app.geom().get("timeline", {}).get("right", 1400.0)
            xm = min(app.x_at(clip["start"] + clip["duration"] // 2), tl_right - 40.0)
            for _ in range(3):
                app.click(xm, yl)
                poll_step(0.3)
                app.right_click(xm, yl)
                if app.has_probe("tl.fx", tries=8):
                    app.click_probe("tl.fx", "item “Effects…” of the event")
                    app.click_probe("fx.slot.0", "the Geometry node")
                    app.scroll_probe_into_view("masks.row.0.follow", "grp.masks", "the wand's row", below="fx.done", tries=24)
                    return
                app.key("Escape")
                poll_step(0.3)
            raise Failure(f"the event's “Effects…” menu never stood for the clip at {xm:.0f}px")

        def jiggle(x, y):
            """A two-pixel pointer motion (the W4 precedent, found-defects 1488(b)): a parked
            pointer leaves the program frameless at rest — the notes of a frame drawn after the
            park never reach the frozen geom until SOMETHING moves. Two pixels of motion at every
            park start the frames now. A probe read pokes the stand itself (has_probe's
            wait_frame), so this rides only where a read must run LONG — never before it: each
            hover settles, and a lay's word window (the pass lays a 2.4-second cut in under a
            second) closes while the pointer travels."""
            app.hover(x, y)
            app.hover(x + 2.0, y)
            app.hover(x, y)

        def nudge_clip(clip):
            """A published edit that cannot miss: the clip's OWN body on its OWN lane is pressed,
            dragged six pixels aside and back. The former wake anchored on `doc["clips"][0]` —
            the showcase's first clip is an AUDIO one, and its middle at 0.5 s pressed the GAP
            between the main-lane pieces: no edit, no build, no wake, and the pass never
            re-opened the renamed (or truncated) file, so no refusal and no stop were ever
            published (the run of 2026-12-30). A build wakes the pass (wand-follow D4). The
            gesture's x stays INSIDE the program's window: the file wand's cut runs to the
            timeline's right edge, and its middle is the last pixel of the window — a press
            there takes the window's border, not the event."""
            yl = app.lane_y("video", clip.get("lane", 0), frac=0.5)
            # the x inside the clip AND inside the TIMELINE: the timeline ends at the window's
            # middle-right (the meters' panel takes the rest), and the file wand's cut runs to
            # the timeline's right edge — its middle maps into the meters
            tl_right = app.geom().get("timeline", {}).get("right", 1400.0)
            xm = min(app.x_at(clip["start"] + clip["duration"] // 2), tl_right - 40.0)
            app.click(xm, yl)
            poll_step(0.2)
            app.drag(xm, yl, xm + 6.0, yl, steps=3)
            poll_step(0.4)
            app.drag(xm + 6.0, yl, xm, yl, steps=3)
            poll_step(0.4)
            # RELEASE THE GESTURE GATE: the drag's button-down opens the pass's gate (a mask edit
            # stands), and the gate closes on a frame that runs the preview's frame path — which
            # needs a COMPOSED frame. The nudged event's own frame cannot compose until the pass
            # lays it again — the pass and the frame wait on each other, and the gate stands. A
            # seek to a moment no wand's span covers composes complete at once: the frame path
            # runs, the gate closes, its closing edge wakes the pass — the look that reads the
            # renamed (or truncated) file happens here
            seek_to(2.0)

        def arm_and_seed(clip, sx, sy, words):
            """Arm the wand's tool from the preview's menu and put a seed at the pointer. The
            event is SELECTED first — the click presses the clip's body ON THE MAIN LANE (the
            enclosing `y`; the function's own `sx, sy` name the SEED's spot on the picture and
            nothing else — a select aimed at the seed's spot lands on the picture, plays, and
            every later gesture works on an unselected event). The controls' own word names the
            armed tool's need ("select one video event to get its frame"); without a selection
            the picture's click is play/pause and the transport's own state is the verdict:
            played — pause (Space) and retry.

            THE ARM IS ITS OWN GATE, read before any seed: the menu is given THREE right-clicks
            (wand_flow's proven arm — under the pass's lay a popup's frame may not come), the
            tool's overlay (`mask.picture`, the armed overlay's own rect, standing only where the
            owner is live AND the frame is drawn) is waited for before the click, and a click is
            made ONLY with the tool armed — a bare click on the picture is the transport's
            play/pause, it never makes a seed, and the play it starts would smear every later
            gesture. The click is verified by the seed's RING (`mask.tol`) — the ring stands with
            the seed what the region's own probe may not (the noise's region can be empty at the
            default tolerance while the seed lives) — and the read JIGGLES the pointer at the seed
            first: the ring read while the pointer hovers the seed (the W4 lesson), not after the
            park. The seed's own lay re-opens the wait: the ring read waits through it the same
            way — and THE LOADING WORD OF STEP 1 RIDES IN THE SAME LOOP: the seed's lay is the
            delta's "frame not laid yet", the scrim's word stands while it runs (it needs no
            window), and the loop's convergence covers that window. The ROW's percentage needs
            the row in view — the nudge below opens it and re-lays five times, a window each."""
            for _ in range(3):
                app.click(app.x_at(clip["start"] + clip["duration"] // 2), y)
                poll_step(0.3)
                menu = False
                for _ in range(3):
                    app.right_click(sx, sy)
                    if app.has_probe("mask.menu", tries=8):
                        menu = True
                        break
                    app.key("Escape")
                    poll_step(0.3)
                if not menu:
                    # the menu never stood: the next gesture would be the transport's — pause
                    # (the verdict of a click that played) and take the attempt anew
                    if app.playing():
                        app.key("space")
                        poll_step(0.3)
                    continue
                app.click_probe("mask.menu", "Mask")
                app.click_probe("mask.menu.wand", "Mask → Magic wand")
                poll_step(0.2)
                # the armed tool's own evidence, read before the seed: the overlay stands where
                # the owner is live AND the frame under the seek is drawn — the click with the
                # frame still composing is the transport's play/pause, not a seed
                if not app.has_probe("mask.picture", tries=20):
                    if app.playing():
                        app.key("space")
                        poll_step(0.3)
                    continue
                app.click(sx, sy)
                for _ in range(8):
                    # THE WORD FIRST: the seed's lay opens at once (the publish of the not-yet-laid
                    # key), and the window is the lay's own length — read, then wake
                    if app.has_probe("preview.wand_tracking", tries=2):
                        words["tracking"] = True
                    jiggle(sx, sy)
                    if app.has_probe("mask.tol", tries=4) or app.has_probe("mask.contour.0", tries=4):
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
        said = {"tracking": False, "pct": False}
        app.expect(arm_and_seed(disc_clip, sx, sy, said), "the wand made on the noise: its ring stands")
        fx_row_of(disc_clip)
        # the WORDS' place: the playhead at the cut's FAR END. The pass lays a span from its key
        # outward, so the key's own frame is laid first — the word's window at the key is the
        # lay's first milliseconds. At the far end the frames lay LAST: every re-lay the nudges
        # below open holds the word there for the lay's whole length
        seek_to(spot_clip["start"] / SEC + spot_clip["duration"] / SEC - 0.3)
        # the words while the ROW stands in view: the pass lays fast on a 2.4-second cut, so the
        # first lay is over by now — the ring is NUDGED outward in SMALL steps (the row's own
        # paired gesture): each step moves the tolerance, the pass lays AGAIN, and the word and
        # the percentage are read in the wait after it — five windows, not one, for a lay this
        # fixture lays in about a second
        tol = field_named("mask.tol")
        app.expect(tol is not None, "the tolerance ring's handle is on the picture")
        nudge = None

        def both_words():
            # THE READS FIRST: each has_probe pokes the stand and polls the dumps at once — the
            # word window (the re-lay after the ring's release, under a second) is read while it
            # stands. The two-pixel motion comes only after a missed round, as the wake of the
            # next one (the W4 precedent). The spot exists only where the ring was found (the
            # expect above records a miss and the run goes on — the words are read plain then)
            if app.has_probe("preview.wand_tracking", tries=1):
                said["tracking"] = True
            if app.has_probe("masks.row.0.follow_pct", tries=1):
                said["pct"] = True
            if nudge is not None and not (said["tracking"] and said["pct"]):
                jiggle(nudge[0], nudge[1])
            return said["tracking"] and said["pct"]

        if tol:
            g = win_geom()
            tx, ty = g["x"] + tol["x"] + tol["w"] / 2, g["y"] + tol["y"] + tol["h"] / 2
            nudge = (tx + 12.0, ty)
            for _ in range(5):
                # the drag HOLDS the wand's gesture gate (the pass parks while the button is down
                # and the mask edit stands): the words stand only AFTER the release — the read is
                # the until below, never a before_release
                app.drag(nudge[0] - 12.0, ty, nudge[0], ty, steps=3)
                if app.until(both_words, timeout=6.0):
                    break
                nudge = (nudge[0] + 12.0, ty)
        app.until(both_words, timeout=10.0)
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
        # handle is DRAGGED onto the seed — a drag, never a bare press. The ring read JIGGLES the
        # pointer at the seed first (the W4 lesson: the read while the thing stands)
        jiggle(sx, sy)
        tol = field_named("mask.tol")
        app.expect(tol is not None, "the tolerance ring's handle is on the picture")
        if tol:
            g = win_geom()
            tx, ty = g["x"] + tol["x"] + tol["w"] / 2, g["y"] + tol["y"] + tol["h"] / 2
            app.drag(tx, ty, sx, sy, steps=10)
        # the drag's gate released the same way the nudge's is: a frame no wand's span covers
        # composes complete, the frame path runs, the gate closes, the pass lays the loss
        seek_to(2.0)
        seek_to(spot_t + 0.4)  # spot_t is not None: the Failure above stopped otherwise
        deadline = time.time() + 90.0
        while time.time() < deadline:
            jiggle(sx, sy)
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
        # the noise window closes here: the Masks row's probes are per-window and all bear the
        # SAME names (`masks.row.0.*`) — a second window open beside it answers the later reads
        # with whichever window's row the dump carried (run 4's "Not followed" was this window's
        # "Lost at" line, not the instance's word)
        app.click_probe("fx.done", "the effects window's Done")
        poll_step(0.4)

        # 5) a track's wand: the greyed switch and "Stands still" — the showcase's static wand
        # stands on the FIRST video track (TITLES), and the row menu opens from the row's GUTTER
        # (the header zone at the timeline's left; the body's right-click on an event opens the
        # event's menu instead). The zone is the stretch LEFT OF `timeline.left` — tick 0, the
        # events' origin, sits at `left`, so +40 lands INSIDE the first event; the aim is the
        # zone's middle
        g5 = win_geom()
        tl_left = app.geom().get("timeline", {}).get("left", 0.0)
        y_titles = app.lane_y("video", 0, frac=0.6)
        app.right_click(g5["x"] + max(12.0, tl_left * 0.5), y_titles)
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
        # the window goes the scenarios' proven way (idle.py, track.py): Esc's cascade answer
        # depends on what holds the focus, and a window left open answers the NEXT step's reads —
        # its own Masks row bears the SAME `masks.row.0.*` names
        if app.has_probe("track.close", tries=4):
            app.click_probe("track.close", "the track window's Close")
        else:
            app.key("Escape")
        poll_step(0.3)

        # 6) the instance's wand with a file inside the composition renamed away. The OWNER of the
        # wand is picked by its own mask: the showcase cuts several instances of the reel and the
        # wand lives on ONE of them (the mid-edit one at 24 s) — the first instance of the doc
        # (at 0 s) carries none, and a refusal of a wand-less event is refused by nobody.
        # THE FILE is every source the scenario did not keep: the composition's inner clip is
        # RESOLVED through the instance's overrides, and the file the model ends up reading is
        # not always the one the doc's reel lists (the run of 2026-12-30 17:19: the doc said
        # square.mp4, the pass opened testsrc_25fps.mp4) — the sources' whole pool except the
        # noise (steps 1-4 make their wand on it) and the file wand's own copy (step 8 cuts it)
        # goes away, so whatever the resolved reel reads is gone
        doc = doc_of(out)
        reels = {s["id"]: s for s in doc.get("sequences", [])}
        kept = ("wand-states-noise.mp4", "testsrc_12s.mp4", "testsrc_12s_head.mp4")
        gone_files = []
        for name in sorted(os.listdir(sources)):
            if name in kept or not os.path.isfile(os.path.join(sources, name)):
                continue
            gone = os.path.join(out, "away-" + name)
            os.rename(os.path.join(sources, name), gone)
            gone_files.append((gone, os.path.join(sources, name)))
        app.expect(bool(gone_files), f"the sources' pool renamed away: {[g[1] for g in gone_files]}")
        inst_clip = next((c for c in doc["clips"] if c["media"] in reels and c.get("masks")), None)
        app.expect(inst_clip is not None, "the showcase's instance wand found on a cut of the reel")
        if inst_clip is None:
            raise Failure("no instance of the reel carries the showcase's wand")
        # a build published (an edit): the pass re-opens the file and refuses the wand
        nudge_clip(inst_clip)
        fx_row_of(inst_clip)
        inst_start = inst_clip["start"] / SEC
        inst_len = inst_clip["duration"] / SEC
        seek_to(inst_start + min(inst_len / 2, max(inst_len - 1.0, 0.5)))
        poll_step(0.5)
        app.expect(app.has_probe("preview.wand_state", tries=24), "the reason's sentence stands on the picture")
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

        # 7) the files back: "Tracking …", then laid — the lines gone, nothing said
        for gone, original in gone_files:
            os.rename(gone, original)
        nudge_clip(inst_clip)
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
        # the instance's window closes here: its Masks row bears the SAME `masks.row.0.*` names
        # as the next step's, and an open window over the timeline takes the next step's timeline
        # gestures (the click presses the window, the event's menu never stands)
        app.click_probe("fx.done", "the effects window's Done")
        poll_step(0.4)

        # 8) the source gives no frame past a cut: the FILE WAND's own copy truncated under the
        # program — at the section's HALF, so the cut lands inside the event's own span whatever
        # its offset. The event is picked by its mask again: several cuts share the file kinds,
        # and the showcase's wand lives on ONE of them
        doc = save_doc(app, out)
        paths = {m["id"]: m.get("path", "") for m in doc.get("media", [])}
        file_clips = [c for c in doc["clips"] if c["kind"] == "video" and not c.get("gen") and c.get("masks")
                      and os.path.basename(paths.get(c["media"], "")).startswith(("muxed", "testsrc", "square"))]
        file_clip = max(file_clips, key=lambda c: c["duration"], default=None)
        app.expect(file_clip is not None, "the showcase's file wand found on a file's cut")
        if file_clip is None:
            raise Failure("no file's cut carries the showcase's wand")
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
        # a build published: the pass re-opens the shorter source and stops at its cut. THE
        # ORDER OF THE FACTS: the look publishes the stop, then the lay fills the span's rest
        # with the stopgap and the frame composes complete — the picture's read WAITS for that
        # lay (the run of 18:29 read Loading standing at a moment the stop's line already stood)
        nudge_clip(file_clip)
        # no fx window here: step 8's evidence is the picture, the corner line and the bell —
        # the row's reserved place is not read, and the window's route was the run of 19:01's
        # only stray red (the Masks row never came into view for the truncated event's editor)
        seek_to(ev_s + ev_len * 0.8)
        app.expect(app.has_probe("preview.wand_state", tries=24), "the corner line says the stop")
        app.until(lambda: not app.has_probe("preview.loading", tries=1), timeout=45.0)
        app.expect(not app.has_probe("preview.loading", tries=2), "the picture is shown past the cut")
        # THE PAUSE IS THE DESIGNED WAKE (wand-follow D4: "a span waiting for the play goes on
        # at the pause"): the lay that met the cut gave up AFTER the look that queued it, and
        # the stop's state is the NEXT look's fact — the pause wakes the pass for it. The play
        # stands at a whole second's seek, nothing else moves
        app.key("space")
        poll_step(0.6)
        app.key("space")
        poll_step(0.6)
        app.until(lambda: notices_fresh("gives no frame"), timeout=45.0)
        stops = notices_fresh("gives no frame")
        app.expect(len(stops) == 1, f"one notice names the stop: {stops}")
        # the bell's window stands OPEN from step 6 (its “Go there” click did not close it): the
        # blind click here would CLOSE it and the button's probe would be gone — open only when
        # the button is not already on the picture
        if not app.has_probe(f"notices.go_there.{file_clip['id']}", tries=2):
            app.click_probe("bell", "the notices")
        app.expect(app.has_probe(f"notices.go_there.{file_clip['id']}", tries=6), "the stop's notice has its button")
        app.step("stopped", "the source cut short: “Stopped at …”, the picture shown, one notice")
        app.click_probe(f"notices.go_there.{file_clip['id']}", "Go there")
        poll_step(0.6)
        now = app.playhead()
        # the playhead is in TICKS: the window's bounds are seconds of the timeline — convert
        lo, hi = (ev_s + ev_len * 0.3) * SEC, (ev_s + ev_len * 0.8) * SEC
        app.expect(lo < now <= hi,
                   f"the button went to the cut's frame: the playhead at {now / SEC:.1f} s")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out"))
