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
   the line goes.
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, _clip, project_with_clips, require_tools  # noqa: E402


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
    with Live("loudness_meter", out, project=proj) as app:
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
        app.step("panel", "the Loudness panel beside the meters")
        # the measuring job waits for the play, and says that playing it through measures it too (D5)
        app.key("Home")
        app.key("space")
        app.click_probe("program.match", "Match the program")
        app.expect(app.until(lambda: app.has_probe("program.play_measures", tries=1)), "the panel says the play holds the job and measures it too")
        app.has_probe("analysis.play_measures", tries=2)
        app.step("waiting", "playing: the bar says it waits for the play, and that playing it through measures it too")
        app.key("space")
        app.expect(app.wait_gone("program.play_measures"), "stopped, the line goes and the job goes on")
        app.key("Escape")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/loudness_meter"))
