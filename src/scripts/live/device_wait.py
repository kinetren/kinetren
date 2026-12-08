#!/usr/bin/env python3
"""Live scenario found-defects 1176 P1: a Play whose sound device is slow to open says so, and Stop works.

The stand's wall-clock device is given a slow open (`KT_AUDIO_OPEN_DELAY_MS`), as a busy sound server answered the
live stands after up to 49 s. The program's time stands before the device's first frame by design; before, nothing
said why, and the bell said "Playback froze … picture or sound did not arrive in time". Now the preview says
"Waiting for the sound device…" where Loading is, after two seconds, the bell stays quiet about it, and Stop is taken
while the open still stands.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True
# longer than the two seconds before the preview speaks, short enough for the scenario
OPEN_DELAY_MS = 6000


def main(out):
    require_tools()
    # the stand's own device only: the system's would not take the delay
    os.environ.pop("KT_LIVE_REAL_AUDIO", None)
    os.environ["KT_AUDIO_OPEN_DELAY_MS"] = str(OPEN_DELAY_MS)
    proj = project_with_clips(os.path.join(out, "device_wait.otio"), [(0.0, 20.0, "synth:Ramp")])
    with Live("device_wait", out, project=proj, own_process=True) as app:
        app.step("open", "the project is open, nothing played")
        h0 = app.playhead()
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        # two seconds into the open the preview names what the play waits for
        app.expect(app.until(lambda: app.has_probe("preview.device_wait", tries=2), timeout=30.0),
                   "the preview says it waits for the sound device")
        app.step("waiting", "Play pressed, the device still opening: \"Waiting for the sound device…\" in the preview")
        app.expect(app.playhead() == h0, "the time ran before the device's first frame")
        # Stop, the open still standing: taken at once
        app.key("space")
        app.expect(app.until(lambda: not app.playing(), timeout=10.0), "Stop was not taken while the device opened")
        app.expect(app.until(lambda: not app.has_probe("preview.device_wait", tries=2), timeout=30.0),
                   "the waiting text stayed after Stop")
        app.step("stopped", "Stop pressed during the open: the play stopped, the text is gone")
        app.expect(app.geom().get("stalls") == 0, f"the bell called the device's wait a freeze: {app.geom().get('stalls')}")
        # a Play after the device opened runs at once
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        app.wait_playhead(lambda t: t != h0, "the play runs once the device is open", timeout=60.0)
        app.key("space")
        app.until(lambda: not app.playing(), timeout=10.0)
        app.step("played", "the device opened: the play runs, no waiting text")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
