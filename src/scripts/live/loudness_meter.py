#!/usr/bin/env python3
"""Live scenario loudness-meter (program-loudness-levels D1, D6; the owner's H26 of kkt-26.12.05): the program output is
measured while it plays, the readout under the meters says it in LUFS and dBTP, the mute stands in the monitor's own
row apart from it, and the readout opens the Loudness panel.

The project is OUR fixture: a tone with short pauses on one audio track.

PATH (ui-reach "The loudness readout says what it is and opens the Loudness panel"):
1. Space, three seconds → Space: the readout under the meters reads "-x LUFS · -y dBTP";
2. the monitor row under it: M mutes the preview, again unmutes;
3. click the readout: the Loudness panel opens; the first track's row shows the mark its file carries;
4. Home, Space, the play short of time, Match the program: the bar waits for the play and says playing it through
   measures it too; the pressure gone, the job lands during the play; Space, Home;
5. a selected event measured alone: its LUFS and dBTP (the owner's K5, kkt-26.12.09 line 18: the track row's Match…
   and "Match loudness…" are gone; the "Auto-level loudness" switch replaces them);
6. Home, Space, the project played to its end, Space → "Use the measurement of this play": the stage lands;
7. File › Render… → Normalize: the project's target → Render…: the result reads "Normalized: …".
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, _clip, project_with_clips, require_tools  # noqa: E402

# the render's file seam is read at start-up
OWN_PROCESS = True


def tone(out_dir):
    path = os.path.join(out_dir, "tone.wav")
    if not os.path.exists(path):
        expr = "0.3*sin(2*PI*700*t)*gt(sin(2*PI*1.5*t)\\,-0.6)"
        subprocess.run(
            ["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"aevalsrc={expr}|{expr}:s=48000:d=8",
             "-c:a", "pcm_s16le", path],
            check=True,
        )
    return path


def main(out):
    require_tools()
    os.makedirs(out, exist_ok=True)
    proj = project_with_clips(os.path.join(out, "loudness_meter.otio"), [(0.0, 8.0, "synth:Ramp")])
    with open(proj) as f:
        doc = json.load(f)
    doc["tracks"]["children"].append({
        "OTIO_SCHEMA": "Track.1", "name": "", "kind": "Audio",
        "children": [_clip(2, 8.0, tone(out), 2)],
        "source_range": None, "effects": [], "markers": [], "enabled": True, "metadata": {},
    })
    # a file of an earlier build carries match marks (K5 took the Match away; what a file carries still shows): one per
    # track id, given in row order on load, so the first audio row has one whatever the video rows before it
    doc["metadata"]["kt"]["matched"] = [
        {"target": {"track": i}, "target_lufs": -31.0, "measured_lufs": -24.0, "gain_before": 0.0, "sound": 0}
        for i in range(1, 5)
    ]
    with open(proj, "w") as f:
        json.dump(doc, f, indent=4)
    target = os.path.join(out, "normalized.mp4")
    if os.path.exists(target):
        os.remove(target)
    os.environ["KT_FILE_PICK"] = target
    with Live("loudness_meter", out, project=proj, own_process=True) as app:
        app.expect(app.has_probe("program.row"), "the readout stands under the meters")
        app.step("before", "before any play the readout reads LUFS…; the monitor row with M under it")
        app.key("space")
        app.wait_playhead(lambda t: t > app.seconds(3.0), "the project plays past three seconds", timeout=20.0)
        app.key("space")
        app.expect(app.until(lambda: app.has_probe("program.readout", tries=1)), "the readout says what the play measured")
        app.step("measured", "paused: the readout keeps the program output's LUFS and true peak, coloured against the target")
        app.click_probe("meters.mute", "M in the monitor row")
        app.step("muted", "M lit in the monitor's own row; the meters read MUTE; the readout is untouched")
        app.click_probe("meters.mute", "M again")
        app.click_probe("program.row", "the readout")
        app.expect(app.until(lambda: app.has_probe("program.on", tries=1)), "the readout opens the Loudness panel")
        app.expect(app.has_probe("program.win"), "the panel's frame is published")
        panel = app._probe_rect("program.win")
        menu = app._probe_rect("menu.help")
        app.expect(panel and menu and panel["y"] > menu["y"] + menu["h"], f"the panel stands clear of the menu bar: {panel} {menu}")
        app.expect(app.until(lambda: app.has_probe("loud.track.0.mark", tries=1)), "the file's mark shows on the first track's row")
        app.hover_probe("loud.track.0.mark", "the first track's mark")
        app.step("panel", "the Loudness panel beside the meters, the menu bar above it free; the track's row shows its mark")
        # a play alone holds the measuring job no longer, its pressure does (background-during-play D3): the bench's
        # seam holds the vote up, as a play short of time would, and the bar says so with the play's line under it.
        # (An idle stand raises no pressure: the job had landed unseen, and the wait for its words let the play roll
        # on and scroll the timeline away, the stage-28 red.)
        app.key("Home")
        app.key("space")
        app._wait_ctl(app._ctl("press", "1"))
        app.click_probe("program.match", "Match the program")
        app.expect(app.until(lambda: app.has_probe("program.play_measures", tries=1)), "the panel says the play's pressure holds the job and playing it through measures it too")
        # the analysis window's bar and line are in view, not clipped by a body fitted to nothing (spec-features' B2)
        app.expect(app.has_probe("analysis.play_measures"), "the analysis window says the play measures it too")
        bar = app._probe_rect("analysis.bar")
        app.expect(bar is not None and bar["h"] > 10, f"the analysis window's bar is seen: {bar}")
        line = app._probe_rect("analysis.play_measures")
        app.expect(line is not None and line["h"] > 6, f"the analysis window's play line is seen: {line}")
        app.step("waiting", "playing short of time: the bar says it waits for the play, and that playing it through measures it too")
        # the pressure gone, the job goes on while the play goes on
        app._wait_ctl(app._ctl("press", "0"))
        app.expect(app.until(lambda: not app.has_probe("program.progress", tries=1), timeout=120), "the pressure gone, the job landed")
        app.key("space")
        app.expect(app.wait_gone("program.play_measures"), "stopped, no play line stays")
        # the play moved the view with it: back to the start, where the next step clicks
        app.key("Home")
        # 5) the selection: its reading
        app.click(app.x_at(app.seconds(2)), app.lane_y("audio", 0))
        app.click_probe("loud.scope.region", "Measure over: Region")
        app.click_probe("loud.scope.selection", "Measure over: Selection")
        app.click_probe("loud.measure", "Measure")
        app.expect(app.until(lambda: app.has_probe("loud.reading", tries=1), timeout=120), "the selection's reading is said")
        app.step("reading", "the selection measured alone: its LUFS and dBTP, the stage not moved")
        app.click_probe("loud.scope.project", "Measure over: Project")
        app.expect(app.has_probe("loud.live"), "the live meter heads the panel")
        app.click_probe("loud.reset", "Reset of the live meter")
        # 6) a clean play of the whole project stands in for the pass
        app.key("Home")
        app.key("space")
        app.wait_playhead(lambda t: t > app.seconds(8.4), "the project played to its end", timeout=40.0)
        app.key("space")
        app.expect(app.until(lambda: not app.has_probe("loud.play_why", tries=1), timeout=10), "the play may stand in for the pass")
        app.click_probe("loud.use_play", "Use the measurement of this play")
        app.expect(app.until(lambda: app.has_probe("program.gain", tries=1)), "the play landed the program stage")
        app.step("use_play", "the program stage holds the play's measurement and its gain")
        # the readout closes the panel it opened (a second Esc may be a newer region's or selection's, item 36)
        app.click_probe("program.row", "the readout closes the panel")
        app.expect(app.wait_gone("program.on"), "the panel closed")
        # 7) a render normalized to the project's target
        app.click_probe("menu.file", "the File menu")
        app.click_probe("file.render", "File → Render…")
        app.click_probe("render.normalize", "Normalize")
        app.click_probe("render.normalize.custom", "its own target")
        app.expect(app.has_probe("render.normalize.target") and app.has_probe("render.normalize.ceiling"), "its own target has its numbers")
        app.click_probe("render.normalize", "Normalize")
        app.click_probe("render.normalize.off", "Off")
        app.click_probe("render.normalize", "Normalize")
        app.click_probe("render.normalize.project", "the project's target")
        app.step("normalize", "the render's settings: Normalize — the project's target")
        app.click_probe("render.start", "Render…")
        # the measuring pass before the export is short: seen when it is seen
        app.has_probe("render.measuring", tries=2)
        app.expect(app.until(lambda: app.has_probe("render.close", tries=1), timeout=900), "the render finished")
        app.expect(app.has_probe("render.normalized"), "the result says what its normalization did")
        app.step("rendered", "the render's result: Normalized — its gain to the target, what the limiter took")
        app.click_probe("render.close", "Close")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/loudness_meter"))
