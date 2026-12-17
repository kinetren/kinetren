#!/usr/bin/env python3
"""Live scenario R.72, S1: “a convenient way to 'stop' an event: I want a freeze frame, and then
continue it”; since frame-hold-kinds the owner's H30: the hold is the event's OWN pause (synced, no copy), it keeps the
event's length, and the key H holds at the playhead too (checklist 41). The menu item is pressed for real; the holds are
read from the project file Ctrl+S wrote, the played picture from the screen: it stands for 2 s and goes on from the same
frame.

Stage 2 (frame-hold-kinds D2, D4): the hold's submenu, "As a picture" and Copy frame.

PATH (ui-timeline "The hold keeps the event's length", "The hold is a key at the playhead", plugins/ui-reach "A picture
hold", "Copy frame"):
1. click the ruler at 4 s → right-click the event → "Copy frame Ctrl+Alt+C" in its menu → hover "Hold frame at playhead"
   → "Synced H" (the status line: it keeps its length) → click: one event of 10 s with a hold 4–6 s shaded on it; the
   picture stands in it and goes on after;
2. click the event, click the ruler at 8 s → H: a second hold, the event still 10 s long;
3. Ctrl+Z: the second hold goes; Ctrl+Z: no hold, one event as before;
4. right-click the event → "Hold frame at playhead ▸ As a picture" → "saving the frame …" over the preview, then the
   event in two halves with a 2 s picture between them at 4–6 s, the event 10 s long in all;
5. right-click the preview → "Copy frame" → "Frame copied — paste it with Ctrl+V" → Ctrl+V: a 2 s event of that frame.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

SEC = 90000


def events(app):
    """The events of the project file Ctrl+S wrote: (start, duration, number of holds), by start."""
    doc = json.loads(app.saved_text())
    found = []

    def walk(v):
        if isinstance(v, dict):
            if "source_in" in v and "duration" in v and "start" in v:
                found.append((v["start"], v["duration"], len(v.get("holds", []))))
            for x in v.values():
                walk(x)
        elif isinstance(v, list):
            for x in v:
                walk(x)

    walk(doc)
    return sorted(found)


def main(out):
    require_tools()
    proj = project_with_clips(os.path.join(out, "freeze.otio"), [(0.0, 10.0, "synth:Ramp")])
    with Live("freeze_frame", out, project=proj) as app:
        app.click(app.x_at(4 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 4 * SEC) < 3000, "the cursor stands at 4 s")
        app.step("cursor", "the cursor on the event at 4 s")

        y = app.lane_y("video", 0, frac=0.6)
        app.right_click(app.x_at(7 * SEC), y)
        app.hover_probe("clip.copy_frame", "Copy frame")
        app.hover_probe("clip.hold_frame", "Hold frame at playhead")
        app.hover_probe("clip.hold_synced", "Synced")
        app.step("menu", "the event's menu: “Copy frame Ctrl+Alt+C”, “Hold frame at playhead ▸ Synced H”; the status line says it keeps its length")
        app.click_probe("clip.hold_synced", "Synced")
        app.settle()
        clips = app.live_clips()
        app.expect(clips == [(0, 10 * SEC)], f"one event, its length kept, no copy: {clips}")
        ev = events(app)
        app.expect(ev == [(0, 10 * SEC, 1)], f"one hold on the event: {ev}")
        app.step("held", "one event; the hold's window 4–6 s shaded on it with the pause sign")

        # the picture stands inside the hold and moves after it
        centre = app.preview_center()
        app.click(app.x_at(4 * SEC + SEC // 2), app.ruler_y())
        app.settle()
        a = app.pixel_settled(centre)
        app.click(app.x_at(5 * SEC + SEC // 2), app.ruler_y())
        app.settle()
        b = app.pixel_settled(centre)
        app.expect(a == b, f"the picture must stand in the hold: {a} vs {b}")
        app.click(app.x_at(8 * SEC), app.ruler_y())
        app.settle()
        app.step("after", "after the hold the picture goes on")

        # the key at the playhead: the selected event, the playhead at 8 s
        app.click(app.x_at(2 * SEC), y)
        app.click(app.x_at(8 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 8 * SEC) < 3000, "the cursor stands at 8 s")
        app.key("h")
        app.expect(app.until(lambda: events(app) == [(0, 10 * SEC, 2)]), f"H held at the playhead: {events(app)}")
        app.step("key", "H at 8 s: a second hold; the event still 10 s long")

        app.key("ctrl+z")
        app.expect(app.until(lambda: events(app) == [(0, 10 * SEC, 1)]), "Ctrl+Z took the second hold back")
        app.key("ctrl+z")
        app.expect(app.until(lambda: events(app) == [(0, 10 * SEC, 0)]), "Ctrl+Z took the first hold back")
        app.step("undone", "two undos: the event as before, no hold")

        # 4. As a picture (D2): the frame at 4 s rendered alone into the frames folder, standing 2 s between the halves
        frames = os.path.join(os.path.dirname(app.project), os.path.splitext(os.path.basename(app.project))[0] + " frames")
        app.click(app.x_at(4 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 4 * SEC) < 3000, "the cursor stands at 4 s")
        app.right_click(app.x_at(7 * SEC), y)
        app.hover_probe("clip.hold_frame", "Hold frame at playhead")
        app.hover_probe("clip.hold_picture", "As a picture")
        app.step("picture_menu", "“Hold frame at playhead ▸ As a picture”; the status line says the picture never changes and the event keeps its length")
        app.click_probe("clip.hold_picture", "As a picture")
        app.expect(
            app.until(lambda: events(app) == [(0, 4 * SEC, 0), (4 * SEC, 2 * SEC, 0), (6 * SEC, 4 * SEC, 0)]),
            f"the halves and the picture between them: {events(app)}",
        )
        app.expect(os.path.isdir(frames) and any(n.endswith(".png") for n in os.listdir(frames)), f"the picture lies in {frames}")
        app.step("picture", "the event in two halves, a 2 s picture between them at 4–6 s; the event 10 s long in all")

        # 5. Copy frame (D4) from the preview's menu, pasted with Ctrl+V
        pngs = len([n for n in os.listdir(frames) if n.endswith(".png")])
        app.click(app.x_at(2 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 2 * SEC) < 3000, "the cursor stands at 2 s")
        cx, cy = app.preview_center()
        app.right_click(cx, cy)
        app.click_probe("preview.copy_frame", "Copy frame")
        app.expect(
            app.until(lambda: len([n for n in os.listdir(frames) if n.endswith(".png")]) > pngs),
            "Copy frame wrote its picture",
        )
        app.step("copied", "“Frame copied — paste it with Ctrl+V” in the status line; a still card in the bin")
        app.click(app.x_at(11 * SEC), app.ruler_y())
        app.wait_playhead(lambda t: abs(t - 11 * SEC) < 3000, "the cursor stands at 11 s")
        app.key("ctrl+v")
        app.expect(app.until(lambda: (11 * SEC, 2 * SEC, 0) in events(app)), f"Ctrl+V laid the 2 s frame at 11 s: {events(app)}")
        app.step("pasted", "the copied frame pasted as a 2 s event at 11 s")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
