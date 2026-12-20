#!/usr/bin/env python3
"""Live scenario lost-device-words (found-defects 1188's open half; the owner's answer C29 to its question): the
place says in words when no picture can come.

The program starts the way a machine with no video device shows it (`KT_VIDEO_DEVICE=none`, read in one place: the
engine's build is not started, and the bell says why). The preview's place is empty — no picture, no Loading — and
says "No video device — the picture and the render are off" where Loading is written; at the smallest window the
words stay inside the frame; the preview detached into a window of its own says the same. The words of a LOST device
never stand in this state (a negative aim: live-coverage counts both places).

PATH (ui-timeline "No video device at all" and "The words at any size, in every language"; on OUR fixture):

1. a project opens with no video device: the preview's place says there is no video device — no picture, no Loading;
2. the window at 640 × 640: the words are inside the preview's frame;
3. a double click on the preview: it stands in a window of its own and says the same.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True


def field(app, name):
    return next((f for f in app.geom().get("fields", []) if f["param"] == name), None)


def words_inside(app):
    """The words' own rect is inside the canvas of the preview (the picture's place, with or without a picture)."""
    w, c = field(app, "preview.no_device"), field(app, "preview.picture")
    return (w is not None and c is not None and w["w"] > 0
            and w["x"] >= c["x"] - 1 and w["x"] + w["w"] <= c["x"] + c["w"] + 1)


def main(out):
    require_tools()
    # the program of a machine with no video device (the stand's adapter stays the window's own)
    os.environ["KT_VIDEO_DEVICE"] = "none"
    path = project_with_clips(os.path.join(out, "no_device_words.otio"), [(0.0, 8.0, "synth:Ramp")])
    with Live("no_device_words", out, project=path, own_process=True) as app:
        app.step("open", "the project is open; this machine has no video device")
        app.expect(app.until(lambda: app.has_probe("preview.no_device", tries=2), timeout=60.0),
                   "the preview's place does not say there is no video device")
        # the words of a LOST device do not stand here: a negative aim (live-coverage counts it)
        app.expect(app.until(lambda: not app.has_probe("preview.device_lost", tries=2), timeout=30.0),
                   "the place says the device is lost where there is none")
        app.expect(app.until(lambda: not app.has_probe("preview.loading", tries=2), timeout=30.0),
                   "Loading stands in a place where nothing can come")
        app.expect(app.until(lambda: not app.has_probe("preview.frame", tries=2), timeout=30.0),
                   "a picture's frame is drawn with no video device")
        app.expect(words_inside(app), f"the words stand outside the preview's frame: "
                                       f"{field(app, 'preview.no_device')} in {field(app, 'preview.picture')}")
        app.step("words", "no video device: the preview's place is empty and says so, where Loading is written")
        # the smallest window: the words stay inside the frame (cut with an ellipsis when long)
        app.resize(640, 640)
        app.expect(app.until(lambda: words_inside(app), timeout=30.0),
                   f"the smallest window: the words stand outside the preview's frame: "
                   f"{field(app, 'preview.no_device')} in {field(app, 'preview.picture')}")
        app.step("small", "the window at 640 × 640: the words inside the preview's frame")
        app.resize(1440, 860)
        # a double click on the preview: a window of its own, the same words
        app.double_click_probe("preview.picture", "the preview's canvas")
        app.expect(app.until(lambda: app.has_probe("preview.no_device", tries=2), timeout=30.0),
                   "the detached preview does not say there is no video device")
        app.step("detached", "the preview in a window of its own: the same words")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
