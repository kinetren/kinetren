#!/usr/bin/env python3
"""Live scenario picture-check: the edit's and the render's findings, each check with its own switch.

His words (`v26.10` T15, translated): is there no such assessment for the video, something that helps against frequent
mistakes; `kkt-26.11.30` G6: every check gets its own tick in the render, in a compliance section; G5: the findings go
on the ruler as the program's markers, never mixed with his.

PATH (ui-reach "A flash frame and a gap found and marked", "Two checks off, one marked twice"):

1. an edit with a one-frame leftover after a cut and a gap of black;
2. Edit → Check the edit: the Diagnostics window's Edit check section lists the gap and the flash frame;
3. Mark all: red triangles over the findings on the ruler;
4. File → Render…: the Compliance card lists the checks with ticks; untick Flashing;
5. Render: the result lists the black of the gap; Mark beside it: its triangle on the ruler;
6. the saved project holds the findings as Check markers and the person's marker as his.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True
SEC = 90000


def main(out):
    require_tools()
    os.makedirs(out, exist_ok=True)
    target = os.path.join(out, "checked.mp4")
    if os.path.exists(target):
        os.remove(target)
    # 0–2 s, a one-frame leftover at 2 s, a gap of a second, 3–4 s
    proj = project_with_clips(
        os.path.join(out, "compliance.otio"),
        [(0.0, 2.0, "synth:Ramp"), (2.0, 1.0 / 30.0, "synth:Ramp"), (3.0034, 1.0, "synth:Ramp")],
    )
    with open(proj) as f:
        doc = json.load(f)
    doc["tracks"]["markers"] = [{
        "OTIO_SCHEMA": "Marker.2", "name": "mine", "color": "GREEN", "comment": "", "metadata": {},
        "marked_range": {"OTIO_SCHEMA": "TimeRange.1",
                         "duration": {"OTIO_SCHEMA": "RationalTime.1", "value": 0, "rate": 90000.0},
                         "start_time": {"OTIO_SCHEMA": "RationalTime.1", "value": 45000, "rate": 90000.0}},
    }]
    with open(proj, "w") as f:
        json.dump(doc, f, indent=4)
    was = os.environ.get("KT_FILE_PICK")
    os.environ["KT_FILE_PICK"] = target
    try:
        with Live("compliance", out, project=proj, own_process=True) as app:
            app.click_probe("menu.edit", "the Edit menu")
            app.click_probe("menu.edit.check", "Edit → Check the edit")
            app.expect(app.has_probe("diag.edit_check"), "the Diagnostics window shows the Edit check section")
            app.expect(app.has_probe("diag.edit_found.1"), "the section lists two findings or more")
            app.step("edit-check", "Edit → Check the edit: the gap and the flash frame listed in Diagnostics")
            app.click_probe("diag.edit_found", "the first finding: the playhead goes there")
            app.click_probe("diag.edit_found.mark.gaps", "Mark beside the gaps: only the gaps on the ruler")
            app.click_probe("diag.edit_found.mark_all", "Mark all")
            app.expect(app.until(lambda: any(f["param"].startswith("tl.marker.checks.") for f in app.geom().get("fields", []))),
                       "the findings stand on the ruler as Check markers")
            app.step("marked", "Mark all: red triangles over the findings on the ruler")
            # off the ruler again, all at once, and back (the owner's H17: they could be put, not removed)
            app.expect(app.has_probe("diag.edit_found.clear_marks"), "the list has Clear markers beside Mark all")
            app.click_probe("diag.edit_found.clear_marks", "Clear markers")
            app.expect(app.until(lambda: not any(f["param"].startswith("tl.marker.checks.") for f in app.geom().get("fields", []))),
                       "Clear markers took every compliance marker off the ruler")
            app.step("cleared", "Clear markers: the red triangles are gone, the person's marker stays")
            app.click_probe("diag.edit_found.mark_all", "Mark all again")
            app.expect(app.until(lambda: any(f["param"].startswith("tl.marker.checks.") for f in app.geom().get("fields", []))),
                       "marked again")
            # Esc undoes the newest state first (UI checklist item 36): the event a finding's click selected, then the window
            app.key("Escape")
            if not app.wait_gone("diag.edit_found", timeout=3):
                app.key("Escape")
            app.expect(app.wait_gone("diag.edit_found"), "Esc closed Diagnostics after the selection it made")

            app.click_probe("menu.file", "the File menu")
            app.click_probe("file.render", "File → Render…")
            app.expect(app.has_probe("render.start"), "the settings window offers Render…")
            app.scroll_probe_into_view("render.check.flashing", "render.audio", "the Compliance card comes into view",
                                       below="render.start")
            app.expect(app.has_probe("grp.compliance"), "the settings window has the Compliance card")
            app.step("compliance", "the Compliance card: a tick per check under Edit, Picture and Sound")
            app.scroll_probe_into_view("render.edit_found", "render.audio", "the edit's findings in the card come into view",
                                       below="render.start")
            app.click_probe("render.edit_found.0", "the card's first edit finding: the playhead goes there")
            app.click_probe("render.edit_found.mark.flash_frames", "Mark beside the flash frame in the card")
            app.scroll_probe_into_view("render.edit_found.mark_all", "render.audio", "the card's Mark all in view", below="render.start")
            app.click_probe("render.edit_found.mark_all", "Mark all in the card")
            app.expect(app.has_probe("render.edit_found.clear_marks"), "the card has Clear markers beside Mark all")
            app.expect(app.has_probe("render.edit_found.0.ignore"), "a finding of the card has Ignore")
            app.scroll_probe_into_view("render.check.flashing", "render.audio", "the Flashing tick back in view", below="render.start")
            app.click_probe("render.check.flashing", "untick Flashing")
            app.click_probe("render.start", "Render… in the settings")
            app.expect(app.has_probe("render.close", tries=240), "the render finished")
            app.expect(app.has_probe("render.found.mark.black"), "the result lists the black of the gap with its Mark")
            app.step("render-found", "the render's findings: the black of the gap")
            app.click_probe("render.found.mark.black", "Mark beside the black")
            app.click_probe("render.found.mark_all", "Mark all of the render's findings")
            app.expect(app.has_probe("render.found.clear_marks"), "the render's findings have Clear markers too")
            app.click_probe("render.close", "Close")
            app.expect(app.wait_gone("render.close"), "the window closed")

            doc = json.loads(app.saved_text())
            kinds = [m.get("kind") for m in doc["project"].get("markers", []) if isinstance(m, dict)]
            checks = sorted({k["check"] for k in kinds if k and k.get("of") == "check"})
            app.expect({"flash_frames", "gaps", "black"} <= set(checks), f"the findings are Check markers of their checks: {checks}")
            mine = [m for m in doc["project"].get("markers", []) if isinstance(m, dict) and m.get("name") == "mine"]
            app.expect(len(mine) == 1 and not mine[0].get("kind"), f"the person's marker is his: {mine}")

            # a finding resolved from its marker's own menu: the marker goes (H17)
            marks = lambda: [f for f in app.geom().get("fields", []) if f["param"].startswith("tl.marker.checks.")]  # noqa: E731
            before = len(marks())
            app.right_click_probe(marks()[0]["param"], "right click a compliance marker")
            app.expect(app.has_probe("tl.marker_clear_checks"), "its menu offers Clear markers")
            app.click_probe("tl.marker_resolve", "Resolve")
            app.expect(app.until(lambda: len(marks()) == before - 1), "Resolve took that marker off")
            app.step("resolved", "Resolve on a compliance marker: it goes, the finding is no longer listed")
            # and brought back from the render window's card
            app.click_probe("menu.file", "the File menu")
            app.click_probe("file.render", "File → Render…")
            app.scroll_probe_into_view("render.edit_found.show_ignored", "render.audio", "“Ignored: N” in view", below="render.start")
            app.click_probe("render.edit_found.show_ignored", "Ignored: N — show again")
            app.expect(app.wait_gone("render.edit_found.show_ignored"), "the ignored finding is shown again")
            app.step("unignored", "Ignored: 1 — show again: the resolved finding is listed again")
            return app.done()
    finally:
        if was is None:
            os.environ.pop("KT_FILE_PICK", None)
        else:
            os.environ["KT_FILE_PICK"] = was


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/compliance"))
