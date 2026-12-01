#!/usr/bin/env python3
"""Live scenario marker-kinds: the program's markers never mix with the person's.

His words (`kkt-26.11.30` G5, translated): we should probably type the markers, so as not to get confused in my own
markers and make a mess; G18: a "Chapter" kind of marker.

PATH (ui-timeline "Shown kinds, navigation and the snap", "A kind is chosen by mouse"):

1. a project with the person's markers, a chapter and a check's finding: a flag, a pennant and a red triangle;
2. right click the ruler → Show markers › untick Checks: the triangle disappears;
3. right click a flag → Kind › Chapter: the flag becomes a pennant;
4. the saved project holds the chapter and keeps the hidden finding as the check's;
5. Show markers › Checks again: the triangle is back → right click it → Keep as mine: a plain flag, the person's in the file;
6. right click the other triangle → Remove every marker of this run: it goes, the kept flag stays.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, geometry, pattern_media, project_with_clips, require_tools  # noqa: E402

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


def main(out):
    require_tools()
    bars = pattern_media(out, "bars", 8)
    path = project_with_clips(os.path.join(out, "marker_kinds.otio"), [(0.0, 8.0, bars)])
    with open(path) as f:
        doc = json.load(f)
    doc["tracks"]["markers"] = [
        marker(1 * SEC, "intro"),
        marker(3 * SEC, "chapter one", {"of": "chapter"}),
        marker(5 * SEC, "", {"of": "check", "check": "black_frames"}),
        marker(6 * SEC, "outro"),
        marker(7 * SEC, "", {"of": "check", "check": "black_frames"}),
    ]
    with open(path, "w") as f:
        json.dump(doc, f, indent=4)
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("marker_kinds", out, project=path) as app:
        app.expect(app.has_probe(f"tl.marker.mine.{SEC}"), "the person's flag is drawn")
        app.expect(app.has_probe(f"tl.marker.chapters.{3 * SEC}"), "the chapter's pennant is drawn")
        app.expect(app.has_probe(f"tl.marker.checks.{5 * SEC}"), "the check's triangle is drawn")
        app.step("kinds", "a flag, a pennant and a red triangle on the ruler")

        # right click the ruler where no marker stands → Show markers › untick Checks
        app.right_click(app.x_at(int(2 * SEC)), app.ruler_y())
        app.expect(app.has_probe("tl.markers_show"), "the ruler's menu has Show markers")
        show = field(app, "tl.markers_show")
        if show:
            app.hover(*centre(show))
        app.expect(app.has_probe("tl.markers_show.checks"), "the Show menu lists the Checks")
        row = field(app, "tl.markers_show.checks")
        if row:
            app.click(*centre(row))
        app.key("Escape")
        app.expect(app.wait_gone(f"tl.marker.checks.{5 * SEC}"), "the hidden finding's triangle is gone")
        app.step("checks-hidden", "Show markers › Checks unticked: the triangle is gone, the flags stay")

        # right click the first flag → Kind › Chapter
        flag = field(app, f"tl.marker.mine.{SEC}")
        if flag:
            x, _ = centre(flag)
            app.right_click(x, app.ruler_y())
        app.expect(app.has_probe("tl.marker_kind"), "the marker's menu has Kind")
        kind = field(app, "tl.marker_kind")
        if kind:
            app.hover(*centre(kind))
        app.expect(app.has_probe("tl.marker_kind.chapter"), "Kind lists Chapter")
        ch = field(app, "tl.marker_kind.chapter")
        if ch:
            app.click(*centre(ch))
        app.expect(app.until(lambda: app.has_probe(f"tl.marker.chapters.{SEC}", tries=1)), "the flag became a pennant")
        app.step("chapter", "Kind › Chapter: the flag is a pennant now")

        text = app.saved_text()
        doc = json.loads(text)
        ms = {m["t"]: m.get("kind") for m in doc["project"].get("markers", []) if isinstance(m, dict)}
        app.expect(ms.get(SEC) == {"of": "chapter"}, f"the saved first marker is a chapter: {ms.get(SEC)}")
        app.expect(ms.get(5 * SEC) == {"of": "check", "check": "black_frames"}, f"the hidden finding is still the check's: {ms.get(5 * SEC)}")
        app.expect(ms.get(6 * SEC) is None, f"the person's other flag is still his: {ms.get(6 * SEC)}")

        # the Checks shown again; the finding kept as the person's own
        app.right_click(app.x_at(int(2 * SEC)), app.ruler_y())
        show = field(app, "tl.markers_show")
        if show:
            app.hover(*centre(show))
        row = app.has_probe("tl.markers_show.checks") and field(app, "tl.markers_show.checks")
        if row:
            app.click(*centre(row))
        app.key("Escape")
        app.expect(app.until(lambda: app.has_probe(f"tl.marker.checks.{5 * SEC}", tries=1)), "the finding's triangle is back")
        tri = field(app, f"tl.marker.checks.{5 * SEC}")
        if tri:
            x, _ = centre(tri)
            app.right_click(x, app.ruler_y())
        app.expect(app.has_probe("tl.marker_keep"), "a finding's menu offers Keep as mine")
        keep = field(app, "tl.marker_keep")
        if keep:
            app.click(*centre(keep))
        app.expect(app.until(lambda: app.has_probe(f"tl.marker.mine.{5 * SEC}", tries=1)), "the finding became the person's flag")
        app.step("kept", "Keep as mine: the triangle is a plain flag now")
        ms = {m["t"]: m.get("kind") for m in json.loads(app.saved_text())["project"].get("markers", []) if isinstance(m, dict)}
        app.expect(ms.get(5 * SEC) is None, f"the kept finding is the person's in the file: {ms.get(5 * SEC)}")

        # the other finding's menu removes every marker of the run; the kept one is the person's and stays
        tri = field(app, f"tl.marker.checks.{7 * SEC}")
        if tri:
            x, _ = centre(tri)
            app.right_click(x, app.ruler_y())
        app.expect(app.has_probe("tl.marker_clear_run"), "a finding's menu offers to remove the run's markers")
        clear = field(app, "tl.marker_clear_run")
        if clear:
            app.click(*centre(clear))
        app.expect(app.wait_gone(f"tl.marker.checks.{7 * SEC}"), "the run's last finding is gone")
        app.expect(app.has_probe(f"tl.marker.mine.{5 * SEC}"), "the kept finding stayed")
        app.step("cleared", "Remove every marker of this run: the triangle is gone, the person's flags stay")
    return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/marker_kinds"))
