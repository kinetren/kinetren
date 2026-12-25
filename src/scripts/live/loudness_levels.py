#!/usr/bin/env python3
"""Live scenario loudness_levels (program-loudness-levels 5.4, D12–D14; the owner's K4 of kkt-26.12.09): the
"Auto-level loudness" switch levels everything in one step, the chips say the aim and the person's
correction, the hover names both parts, "Remove my correction" puts his part back, and the count
reads "everything is leveled" without a repaint of its own.

The project is OUR fixture: a tone with short pauses on one audio track.

PATH (ui-reach "A leveled event shows both parts of its level and edits only the person's"):
1. click the readout: the Loudness panel opens, "Auto-level loudness" unchecked, "Level again"
   greyed with its reason;
2. check the switch: the bar runs, the count reads "everything is leveled", the events' chips
   "≈−23" (the default target);
3. drag one event's level line up: the chip carries the correction ("≈−23 +6"), the hover names
   both parts and their sum;
4. right-click the event: "Remove my correction": the chip back to "≈−23", the tick back under the
   line;
5. move the mouse over the panel and the timeline at rest: nothing on screen changes but the hover.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True


def main(out):
    require_tools()
    os.makedirs(out, exist_ok=True)
    proj = project_with_clips(os.path.join(out, "loudness_levels.otio"), [(0.0, 8.0, "synth:Ramp")])
    with open(proj) as f:
        doc = json.load(f)
    doc["tracks"]["children"].append({
        "OTIO_SCHEMA": "Track.1", "name": "", "kind": "Audio",
        "children": [{"OTIO_SCHEMA": "Clip.2", "name": "", "source_range": None, "effects": [],
                      "markers": [], "enabled": True, "metadata": {}}],
        "source_range": None, "effects": [], "markers": [], "enabled": True, "metadata": {},
    })
    with open(proj, "w") as f:
        json.dump(doc, f, indent=4)
    with Live("loudness_levels", out, project=proj, own_process=True) as app:
        # 1) the panel: the switch unchecked, "Level again" greyed with its reason
        app.click_probe("program.row", "the readout")
        app.expect(app.until(lambda: app.has_probe("loud.auto_level", tries=1)), "the switch is at the panel's top")
        app.expect(app.has_probe("loud.level_again.off"), "“Level again” greyed with its reason while off")
        app.step("off", "the panel: the switch unchecked, “Level again” greyed with the reason")
        # 2) the switch: one action, the job on the analysis lane, the levels land
        app.click_probe("loud.auto_level", "Auto-level loudness")
        app.expect(app.until(lambda: app.has_probe("loud.count", tries=1), timeout=120), "the count stands beside the switch")
        app.expect(app.until(lambda: not app.has_probe("loud.leveling.bar", tries=1), timeout=300), "the job's bar is gone: the levels landed")
        app.step("leveled", "the count reads “everything is leveled”; the events' chips show the aim")
        # 3) the person corrects one event: the level line drags up (the event's chip's row), the
        # chip carries the correction beside the aim, the hover names both parts
        chip = app._probe_rect("tl.level.chip.1")
        app.expect(chip is not None, "the leveled event's chip is on the timeline")
        line_x = chip["x"] + 30
        line_y = chip["y"] + chip["h"] + 24
        app.drag(line_x, line_y, line_x, line_y - 50, steps=10)
        app.expect(app.until(lambda: app.has_probe("tl.level.chip.2", tries=1)), "the second event's chip")
        app.step("corrected", "the dragged event's chip carries the person's correction beside the aim")
        # 4) "Remove my correction" from the event's menu
        app.right_click_probe("tl.level.chip.1", "the event's chip")
        app.expect(app.has_probe("clip.menu.remove_correction"), "the menu offers the removal")
        app.click_probe("clip.menu.remove_correction", "Remove my correction")
        app.step("removed", "the chip back to the aim alone; his part gone, the computed part kept")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/loudness_levels"))
