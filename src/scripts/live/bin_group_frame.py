#!/usr/bin/env python3
"""Live scenario bin-group-frame (the owner's H29 of kkt-26.12.05, UI checklist item 33): the empty bin says what to do in
a place of its own; a bin group moves by its frame, and a card of the group does not carry it off.

PATH (ui-reach "A text says what the person cannot see, a button what it does"):

1. a new project, the welcome window closed: the bin is a dashed place with a video icon and "empty — drop media files on the window" centred in it;
2. a project with one file: right click its card › Group, Enter: a frame with its name stands around the card;
3. the card is dragged down inside the bin: it stays where it was, and the status line says to drag the group by its frame;
4. the frame is dragged down: the frame and the card move together.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, color_media, geometry, project_with_clips, require_tools  # noqa: E402


def field(app, name):
    return next((f for f in app.geom().get("fields", []) if f["param"] == name), None)


def main(out):
    require_tools()
    with Live("bin_group_frame_empty", os.path.join(out, "empty")) as app:
        app.until(lambda: app.has_probe("bin.empty", tries=1))
        # a new project opens over the welcome window: it covers the bin
        if app.has_probe("welcome.news_top", tries=2):
            app.key("Escape")
            app.wait_gone("welcome.news_top")
        app.expect(app.has_probe("bin.empty"), "the empty bin has its place")
        app.step("empty", "the empty bin: a dashed place, a video icon and where to drop files")
        if app.done():
            return 1

    teal = color_media(out, "teal", "1E8C8C", seconds=4)
    path = project_with_clips(os.path.join(out, "bin_group_frame.otio"), [(0.0, 2.0, teal)])
    os.environ["KT_AUTOSAVE_SECS"] = "600"
    with Live("bin_group_frame", out, project=path) as app:
        app.until(lambda: field(app, "bin.file") is not None)
        app.right_click_probe("bin.file", "the file's card")
        app.click_probe("bin.menu.group", "Group (lock this card)")
        app.key("Return")
        app.until(lambda: app.has_probe("bin.group.0", tries=1))
        frame = field(app, "bin.group.0")
        app.expect(frame is not None, "the group's frame is drawn")
        if not frame:
            return app.done()
        app.step("grouped", "the card stands in a frame with the group's name")
        win = geometry()
        card = field(app, "bin.file")
        cx, cy = win["x"] + int(card["x"] + card["w"] / 2), win["y"] + int(card["y"] + card["h"] / 2)
        app.drag(cx, cy, cx, cy + 40, steps=6,
                 before_release=lambda: app.step("card-held", "a grouped card dragged in the bin: the status line says in red to drag the group by its frame"))
        app.settle()
        after = field(app, "bin.file")
        app.expect(after is not None and abs(after["y"] - card["y"]) < 2, f"a card of the group stays: {card['y']} -> {after and after['y']}")
        app.step("card", "the card dragged inside the bin: the group does not move")
        fx, fy = win["x"] + int(frame["x"] + frame["w"] / 2), win["y"] + int(frame["y"] + frame["h"] / 2)
        app.drag(fx, fy, fx, fy + 40, steps=6)
        app.until(lambda: (field(app, "bin.file") or card)["y"] > card["y"] + 10)
        moved = field(app, "bin.file")
        app.expect(moved is not None and moved["y"] > card["y"] + 10, f"the frame carries its card: {card['y']} -> {moved and moved['y']}")
        app.step("frame", "the frame dragged down: the frame and its card moved together")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/bin_group_frame"))
