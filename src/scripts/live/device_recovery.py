#!/usr/bin/env python3
"""Live scenario device_recovery (video-device-recovery D12, tasks 6.1; the owner's check C32's
live half): the program restarts the video device by itself, and the words and the button say it.

A live scenario cannot lose a real device — the UI and the preview share the display's one — so
the stand-ins of D12 stand in its place, read in one place (`take_video_gpu`):
`KT_VIDEO_DEVICE=lost-after=120` — the executor dies after 120 composes, the machine's first
attempt brings the picture back by itself; `lost-for=5` — the five attempts' executors all die,
the machine gives up into the words and the button, and a click on the button brings the picture
back. The journal of the run holds the `GPU-LOSS` record and one `GPU-RESTART` line per attempt.

PATH (ui-timeline "The device lost in the middle of a session", on OUR fixture):

1. a project plays with `lost-after=120`: the picture dies — the place says "Restarting the video
   device: attempt 1 of 5", and within seconds the picture is back with no click (the restart
   words gone);
2. `lost-for=5`: the picture dies, the attempts run their words, then the place says "Video
   device lost — the picture is off" and the button stands under it; the journal holds the
   GPU-LOSS record; a click on the button: the picture is back and the words are gone.
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True

def picture_stands(app):
    """A picture is drawn in the preview's place."""
    return app.has_probe("preview.picture", tries=2)


def main(out):
    require_tools()
    path = project_with_clips(os.path.join(out, "device_recovery.otio"), [(0.0, 8.0, "synth:Ramp")])

    # scene 1 — lost-after=120: the picture is back BY ITSELF inside the window the design gives
    os.environ["KT_VIDEO_DEVICE"] = "lost-after=120"
    with Live("device_recovery", out, project=path, own_process=True) as app:
        app.step("open", "the project plays; the stand-in dies the executor after 120 composes")
        app.key("space")  # play
        app.expect(app.until(picture_stands, timeout=90.0),
                   "the picture did not stand before the stand-in's death")
        deadline = time.time() + 60.0
        app.expect(app.until(lambda: app.has_probe("preview.restarting", tries=2), timeout=90.0),
                   "the place never said the machine restarts the device")
        app.step("lost", "the picture died: the words count the attempts")
        app.expect(app.until(lambda: (not app.has_probe("preview.restarting", tries=2)) and picture_stands(app),
                             timeout=deadline - time.time() + 60.0),
                   "the picture did not come back by itself inside the window")
        app.step("back", "the picture is back by itself: the restart words are gone, no click")

    # scene 2 — lost-for=5: the machine gives up into the words and the button; a click brings
    # the picture back
    os.environ["KT_VIDEO_DEVICE"] = "lost-for=5"
    with Live("device_recovery_giveup", out, project=path, own_process=True) as app:
        app.step("open", "the project plays; every rebuild's executor dies")
        app.key("space")  # play
        app.expect(app.until(lambda: app.has_probe("preview.device_lost", tries=2), timeout=120.0),
                   "the place never said the machine gave up")
        app.expect(app.until(lambda: app.has_probe("preview.restart", tries=2), timeout=30.0),
                   "the button does not stand under the words")
        app.step("given-up", "the five attempts failed: the words of giving up and the button")
        # a click on the button: the picture is back (the rebuilds come plain)
        app.click_probe("preview.restart", "the button under the words")
        app.expect(app.until(lambda: picture_stands(app) and not app.has_probe("preview.device_lost", tries=2),
                             timeout=90.0),
                   "the picture did not come back after the button")
        app.step("back", "the button pressed: the picture is back, the words are gone")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
