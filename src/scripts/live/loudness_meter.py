#!/usr/bin/env python3
"""Live scenario loudness-meter (program-loudness-levels D1, D6; the owner's H26 of kkt-26.12.05): the program output is
measured while it plays, the readout under the meters says it in LUFS and dBTP, the mute stands in the monitor's own
row apart from it, and the readout opens the Loudness panel.

The project is OUR fixture: a tone with short pauses on one audio track.

PATH (ui-reach "The loudness readout says what it is and opens the Loudness panel"):
1. Space, three seconds → Space: the readout under the meters reads "-x LUFS · -y dBTP";
2. the monitor row under it: M mutes the preview, again unmutes;
3. click the readout: the Loudness panel opens;
4. Home, Space, Match the program: the bar waits for the play and says playing it through measures it too; Space:
   the line goes;
5. in Tracks, the first row's Match… → Music → Match: the row shows "≈-31";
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
        app.step("panel", "the Loudness panel beside the meters, the menu bar above it free")
        # the measuring job waits for the play, and says that playing it through measures it too (D5)
        app.key("Home")
        app.key("space")
        app.click_probe("program.match", "Match the program")
        app.expect(app.until(lambda: app.has_probe("program.play_measures", tries=1)), "the panel says the play holds the job and measures it too")
        # the analysis window's bar and line are in view, not clipped by a body fitted to nothing (spec-features' B2)
        app.expect(app.has_probe("analysis.play_measures"), "the analysis window says the play measures it too")
        bar = app._probe_rect("analysis.bar")
        app.expect(bar is not None and bar["h"] > 10, f"the analysis window's bar is seen: {bar}")
        line = app._probe_rect("analysis.play_measures")
        app.expect(line is not None and line["h"] > 6, f"the analysis window's play line is seen: {line}")
        app.step("waiting", "playing: the bar says it waits for the play, and that playing it through measures it too")
        app.key("space")
        app.expect(app.wait_gone("program.play_measures"), "stopped, the line goes and the job goes on")
        app.until(lambda: not app.has_probe("program.progress", tries=1), timeout=120)
        # 5) the track's own level
        app.click_probe("loud.track.0.match", "Match… on the first track's row")
        app.click_probe("match.music", "Music")
        app.click_probe("match.go", "Match")
        app.expect(app.until(lambda: app.has_probe("loud.track.0.mark", tries=1), timeout=120), "the track's row shows its mark")
        app.step("track", "the track matched to Music: its gain moved, its row shows the mark")
        # the track's own menu: Match track loudness… and Clear match (an empty spot of the row: the event ends at 8 s)
        app.right_click(app.x_at(app.seconds(10)), app.lane_y("audio", 0, 0.6))
        app.expect(app.has_probe("track.menu.match_track"), "the track's menu offers Match track loudness…")
        app.click_probe("track.menu.clear_match", "Clear match in the track's menu")
        app.expect(app.until(lambda: not app.has_probe("loud.track.0.mark", tries=1)), "Clear match took the track's mark away")
        app.click_probe("loud.track.0.match", "Match… on the row again")
        app.click_probe("match.music", "Music")
        app.click_probe("match.go", "Match")
        app.expect(app.until(lambda: app.has_probe("loud.track.0.mark", tries=1), timeout=120), "matched again")
        app.click_probe("loud.track.0.clear", "Clear match on the row")
        app.expect(app.until(lambda: not app.has_probe("loud.track.0.mark", tries=1)), "the row's Clear match took the mark away")
        # the selection: its reading, its match, its Clear match from the event's menu
        app.click(app.x_at(app.seconds(2)), app.lane_y("audio", 0))
        app.click_probe("loud.scope.region", "Measure over: Region")
        app.click_probe("loud.scope.selection", "Measure over: Selection")
        app.click_probe("loud.measure", "Measure")
        app.expect(app.until(lambda: app.has_probe("loud.reading", tries=1), timeout=120), "the selection's reading is said")
        app.step("reading", "the selection measured alone: its LUFS and dBTP, the stage not moved")
        app.click_probe("loud.scope.project", "Measure over: Project")
        app.click_probe("loud.sel.match", "Match loudness… for the selected event")
        app.click_probe("match.dialogue", "Dialogue")
        app.click_probe("match.go", "Match")
        app.expect(app.until(lambda: app.has_probe("loud.sel.clear", tries=1), timeout=120), "the matched event can be cleared")
        app.right_click(app.x_at(app.seconds(2)), app.lane_y("audio", 0))
        app.click_probe("clip.menu.clear_match", "Clear match in the event's menu")
        app.expect(app.until(lambda: not app.has_probe("loud.sel.clear", tries=1)), "the event's Clear match took its mark away")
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
