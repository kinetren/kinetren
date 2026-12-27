#!/usr/bin/env python3
"""Live scenario device_recovery (video-device-recovery D12, tasks 6.1; the owner's check C32's
live half): the program restarts the video device by itself, and the words and the button say it.

A live scenario cannot lose a real device — the UI and the preview share the display's one — so
the stand-ins of D12 stand in its place, read in one place (`take_video_gpu`):
`KT_VIDEO_DEVICE=lost-after=120` — the executor dies after 120 composes, the machine's first
attempt brings the picture back by itself; `lost-for=5` — the five attempts' executors all die,
the machine gives up into the words and the button, and a click on the button brings the picture
back. The journal of the run holds the `GPU-LOSS` record and one `GPU-RESTART` line per attempt.

PATH (ui-timeline "The device lost in the middle of a session" and "The device is lost and
returns by itself", on OUR fixture):

1. a project plays with `lost-after=120`: the picture dies — the journal holds the GPU-LOSS
   block and the first attempt's GPU-RESTART line, and within seconds the picture is back
   with no click (the restart words gone). The words of the attempt are the harness's half
   (t4666): on the display's device a rebuild compiles nothing — this machine's journal
   names 16-17 ms a rebuild, shorter than a frame, and the spec's "A device on its way"
   puts Loading in the place while the build runs — so no frame of the words can stand
   here, and the scene reads the journal instead; ONE loss it is: the play runs past the
   restart and the machine lays no new loss on the healthy executor;
2. `lost-for=5`: the picture dies, the attempts run their words ("Restarting… attempt N of
   5" — the pauses between the attempts are seconds, the words stand there), then the place
   says "Video device lost — the picture is off" and the button stands under it; the journal
   holds the GPU-LOSS record; a click on the button: the picture is back and the words are
   gone.
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
from journal import records  # noqa: E402
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True

def picture_stands(app):
    """A picture is drawn in the preview's place."""
    return app.has_probe("preview.picture", tries=2)


def journal_kinds(path, kind):
    """The texts of the journal's lines of one record kind — a GPU-LOSS / GPU-RESTART line is
    a LOG line whose TEXT names the record (`+25.130  LOG    GPU-LOSS --- the video device …`)."""
    return [t for _, _, t in records(path) if t.split(" ", 1)[0] == kind]


def main(out):
    require_tools()
    path = project_with_clips(os.path.join(out, "device_recovery.otio"), [(0.0, 8.0, "synth:Ramp")])
    journal = os.path.join(out, "xdg", "kinetren", "telemetry-journal.log")

    # scene 1 — lost-after=120: ONE loss, the picture back BY ITSELF inside the window the
    # design gives, and the journal holds the block (the design: "the scenario reads it")
    os.environ["KT_VIDEO_DEVICE"] = "lost-after=120"
    with Live("device_recovery", out, project=path, own_process=True) as app:
        app.step("open", "the project plays; the stand-in's executor dies after 120 composes")
        app.key("space")  # play
        app.expect(app.until(lambda: picture_stands(app), timeout=90.0),
                   "the picture did not stand before the stand-in's death")
        app.expect(app.until(lambda: len(journal_kinds(journal, "GPU-LOSS")) >= 1, timeout=60.0),
                   "the journal never held the loss's block")
        app.expect(app.until(lambda: any("attempt 1 of 5" in t for t in journal_kinds(journal, "GPU-RESTART")),
                             timeout=60.0),
                   "the journal never named the machine's first attempt")
        app.step("lost", "the picture died: the journal holds the block and the first attempt's line")
        deadline = time.time() + 60.0
        app.expect(app.until(lambda: (not app.has_probe("preview.restarting", tries=2)) and picture_stands(app),
                             timeout=deadline - time.time() + 60.0),
                   "the picture did not come back by itself inside the window")
        app.step("back", "the picture is back by itself: the restart words are gone, no click")
        # ONE loss (D12: the stand-in "answers DeviceLost once"): the play runs past the
        # restart and past where a second loss would land if every rebuild were wrapped again
        # (the old code lost an executor every 120 composes, for ever — found-defects 1488's
        # walk): the journal holds exactly one block and one attempt's line
        app.wait_playhead(lambda t: t >= 9 * 90000, "the play ran past the restart", timeout=30.0)
        losses = journal_kinds(journal, "GPU-LOSS")
        restarts = journal_kinds(journal, "GPU-RESTART")
        app.expect(len(losses) == 1, f"one loss in the journal, not one every 120 composes: {len(losses)}")
        app.expect(len(restarts) == 1, f"one attempt's line, the rebuild came plain: {restarts}")

    # scene 2 — lost-for=5: the machine gives up into the words and the button; a click brings
    # the picture back
    os.environ["KT_VIDEO_DEVICE"] = "lost-for=5"
    with Live("device_recovery_giveup", out, project=path, own_process=True) as app:
        app.step("open", "the project plays; the start's executor is the loss, every attempt's dies")
        app.key("space")  # play
        # the attempts counted (the PATH "the place counts the attempts"): the pauses between
        # the attempts are 1, 2, 4, 8 s — seconds, so the words stand there, live
        app.expect(app.until(lambda: app.has_probe("preview.restarting", tries=2), timeout=60.0),
                   "the place never said the machine restarts the device")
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
