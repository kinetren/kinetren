#!/usr/bin/env python3
"""Live scenario chapters-from-markers (t4369): chapter markers become the file's chapters and a YouTube list.

The owner's channel (`kkt-26.11.20-channel.txt`): the extended videos are watched by chapters; Q89 (kkt-26.11.30
line 23): a "Chapter" kind of marker.

PATH (ui-reach "From markers to a copied list by mouse", "A list without a chapter at its start offers the fix"):

1. a project with three plain flags at 0:00, 0:04 and 0:10;
2. File → Render…: the Chapters line says there are no chapter markers in this range;
3. right click the flag at 0:10 → Kind › Chapter: a pennant; right click the flag at 0:04 → Copy chapter list
   (whole project): the clipboard holds "00:10 Export", the program says so;
4. Kind › Chapter on the flag at 0:04;
5. File → Render…: "Chapters: 2 from markers", red lines name no chapter at 00:00 and 00:04 Import — 6 s;
   Add a chapter marker at the start: the flag at 0:00 is a chapter; Copy chapter list: the three on the clipboard;
6. Render…: the finished render reads "Chapters written: 3" beside Copy chapter list; the file holds the three;
7. the saved project holds three Chapter markers.
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, pattern_media, poll_step, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True
SEC = 90000


def field(app, name):
    return next((f for f in app.geom().get("fields", []) if f["param"] == name), None)


def centre(f):
    win = geometry()
    return win["x"] + int(f["x"] + f["w"] / 2), win["y"] + int(f["y"] + f["h"] / 2)


def marker(t, name, kind=None):
    m = {
        "OTIO_SCHEMA": "Marker.2",
        "name": name,
        "color": "GREEN",
        "marked_range": {
            "OTIO_SCHEMA": "TimeRange.1",
            "duration": {"OTIO_SCHEMA": "RationalTime.1", "value": 0, "rate": 90000.0},
            "start_time": {"OTIO_SCHEMA": "RationalTime.1", "value": t, "rate": 90000.0},
        },
        "comment": "",
        "metadata": {},
    }
    if kind is not None:
        m["metadata"] = {"kt": {"kind": kind}}
    return m


def clipboard():
    """The X CLIPBOARD's text as the program owns it (python-xlib: a selection conversion into a window of ours)."""
    from Xlib import X, Xatom, display
    d = display.Display(os.environ["DISPLAY"])
    try:
        w = d.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
        clip, utf8, prop = d.intern_atom("CLIPBOARD"), d.intern_atom("UTF8_STRING"), d.intern_atom("KT_CLIP")
        w.convert_selection(clip, utf8, prop, X.CurrentTime)
        d.flush()
        for _ in range(100):
            while d.pending_events():
                e = d.next_event()
                if e.type == X.SelectionNotify:
                    if e.property == X.NONE:
                        return None
                    r = w.get_full_property(prop, X.AnyPropertyType)
                    return r.value.decode() if r and isinstance(r.value, bytes) else None
            poll_step(0.05)
        return None
    finally:
        d.close()


def said(app, before, count):
    """The notices moved since `before` and the newest (first) names the count: the status line itself shows a hover
    first, and a repeated notice is merged with the one before it."""
    n = app.geom().get("notices", [])
    return n != before and bool(n) and count in n[0]


def kind_chapter(app, x, what):
    """Right click the ruler at `x` → Kind › Chapter."""
    app.right_click(x, app.ruler_y())
    app.hover_probe("tl.marker_kind", f"Kind in the menu of {what}")
    app.click_probe("tl.marker_kind.chapter", f"Kind › Chapter on {what}")


def flag_x(app, t):
    f = field(app, f"tl.marker.mine.{t}")
    return centre(f)[0] if f else app.x_at(t)


def main(out):
    require_tools()
    bars = pattern_media(out, "bars", 12)
    path = project_with_clips(os.path.join(out, "chapters.otio"), [(0.0, 12.0, bars)])
    with open(path) as f:
        doc = json.load(f)
    doc["tracks"]["markers"] = [marker(0, "Intro"), marker(4 * SEC, "Import"), marker(10 * SEC, "Export")]
    with open(path, "w") as f:
        json.dump(doc, f, indent=4)
    target = os.path.join(out, "chapters.mp4")
    if os.path.exists(target):
        os.remove(target)
    os.environ["KT_AUTOSAVE_SECS"] = "600"
    os.environ["KT_FILE_PICK"] = target
    try:
        with Live("chapters", out, project=path) as app:
            app.expect(app.has_probe(f"tl.marker.mine.{4 * SEC}"), "the person's flags are drawn")
            app.step("markers", "three plain flags: Intro, Import, Export")

            # no chapter yet: the render window says so on its Chapters line
            app.click_probe("menu.file", "the File menu")
            app.click_probe("file.render", "File → Render…")
            app.scroll_probe_into_view("render.chapters.none", "render.audio", "the Chapters line comes into view", below="render.start")
            app.hover_probe("render.chapters.none", "no chapter markers in this range")
            app.step("none", "the File group: Chapters: no chapter markers in this range")
            app.key("Escape")
            app.expect(app.wait_gone("render.start"), "the settings window closed")

            # Export a chapter by mouse; the marker menu's Copy gives the one chapter
            x10 = flag_x(app, 10 * SEC)
            kind_chapter(app, x10, "the flag at 0:10")
            app.expect(app.until(lambda: app.has_probe(f"tl.marker.chapters.{10 * SEC}", tries=1)), "the flag at 0:10 became a pennant")
            x4 = flag_x(app, 4 * SEC)
            before = list(app.geom().get("notices", []))
            app.right_click(x4, app.ruler_y())
            app.click_probe("tl.marker_copy_chapters", "Copy chapter list (whole project)")
            app.expect(app.until(lambda: said(app, before, "1")), f"the program says the list was copied: {app.geom().get('notices', [])[:2]}")
            app.expect(clipboard() == "00:10 Export\n", f"the marker menu's Copy put the list on the clipboard: {clipboard()!r}")
            app.step("copied", "Copy chapter list (whole project): the one chapter on the clipboard, the program says so")

            kind_chapter(app, x4, "the flag at 0:04")
            app.expect(app.until(lambda: app.has_probe(f"tl.marker.chapters.{4 * SEC}", tries=1)), "the flag at 0:04 became a pennant")
            app.step("chapter", "Kind › Chapter: the flags at 0:04 and 0:10 are pennants")

            # the render window: no chapter at 00:00 and short chapters, all named; the fix is a click
            app.click_probe("menu.file", "the File menu")
            app.click_probe("file.render", "File → Render…")
            app.scroll_probe_into_view("render.chapters.count", "render.audio", "the Chapters line comes into view", below="render.start")
            app.expect(app.has_probe("render.chapters.in_file"), "the Chapters line has the in-the-file tick")
            app.expect(app.has_probe("render.chapters.finding"), "the breaks are named in red")
            app.step("render-line", "Chapters: 2 from markers; red: no chapter at 00:00, 00:04 Import — 6 s")
            app.click_probe("render.chapters.add_start", "Add a chapter marker at the start")
            app.expect(app.until(lambda: app.has_probe("tl.marker.chapters.0", tries=1)), "the flag at 0:00 became a chapter")
            app.expect(not app.has_probe("render.chapters.add_start", tries=2), "the fix is offered after it was made")
            want = "00:00 Intro\n00:04 Import\n00:10 Export\n"
            app.scroll_probe_into_view("render.chapters.copy", "render.audio", "Copy chapter list in view", below="render.start")
            app.click_probe("render.chapters.copy", "Copy chapter list in the window")
            app.expect(app.until(lambda: clipboard() == want), f"the window's Copy put the list on the clipboard: {clipboard()!r}")
            app.step("render-copied", "Add a chapter marker at the start made Intro a chapter; Copy gives the three")

            # the render writes them, and its result says so
            app.click_probe("render.start", "Render…")
            app.expect(app.until(lambda: app.has_probe("render.close", tries=1), timeout=900), "the render finished")
            app.hover_probe("render.chapters.written", "Chapters written: 3")
            app.click_probe("render.chapters.copy_done", "Copy chapter list in the finished render")
            app.expect(app.until(lambda: clipboard() == want), "the finished render's Copy gives the list")
            app.step("written", "the finished render: Chapters written: 3 beside Copy chapter list")
            probe = subprocess.run(["ffprobe", "-v", "error", "-show_chapters", "-of", "json", target], capture_output=True, text=True)
            got = [(c.get("tags", {}).get("title"), round(float(c["start_time"]))) for c in json.loads(probe.stdout or "{}").get("chapters", [])]
            app.expect(got == [("Intro", 0), ("Import", 4), ("Export", 10)], f"the file's chapters: {got}")
            app.click_probe("render.close", "Close")

            doc = json.loads(app.saved_text())
            kinds = {m["t"]: m.get("kind") for m in doc["project"].get("markers", []) if isinstance(m, dict)}
            for t in (0, 4 * SEC, 10 * SEC):
                app.expect(kinds.get(t) == {"of": "chapter"}, f"the saved marker at {t} is a chapter: {kinds.get(t)}")
        return app.done()
    finally:
        os.environ.pop("KT_FILE_PICK", None)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/chapters"))
