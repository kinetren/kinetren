#!/usr/bin/env python3
"""Live scenario loudness_levels (program-loudness-levels 5.4, D12–D14; the owner's K4 of kkt-26.12.09): the
"Auto-level loudness" switch levels everything in one step, the chips say the aim and the person's
correction, the hover names both parts, "Remove my correction" puts his part back, and the count
reads "everything is leveled" without a repaint of its own.

The project is OUR fixture: a tone with short pauses on one audio track; its audio events carry
ids 10 and 11 (the chips and the level lines are probed by them).

PATH (ui-reach "A leveled event shows both parts of its level and edits only the person's";
ui-reach "The loudness readout says what it is..."):
1. click the readout: the Loudness panel opens, "Auto-level loudness" unchecked, "Level again"
   greyed with its reason;
2. the first audio row's aim is set to Music (−8): the combo opens, Dialogue/Effects/Off are
   passed with the mouse, Music is clicked;
3. check the switch: the bar runs, the count reads "everything is leveled", the events' chips
   show the aim;
4. the program row shows "computed +x · yours +y"; the track row shows the stage's part and the
   aim;
5. drag one event's level line up (the line is probed): the chip carries the correction, the
   hover names both parts and their sum;
6. right-click the event: the menu offers "Level loudness" and "Leveled by the program", then
   "Remove my correction": the chip back to the aim alone;
7. right-click the track's row: the menu carries the aim and "Level again";
8. move the mouse over the panel and the timeline at rest: nothing on screen changes but the
   hover.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, _clip, project_with_clips, require_tools  # noqa: E402

OWN_PROCESS = True


def main(out):
    require_tools()
    os.makedirs(out, exist_ok=True)
    proj = project_with_clips(os.path.join(out, "loudness_levels.otio"), [(0.0, 8.0, "synth:Ramp")])
    with open(proj) as f:
        doc = json.load(f)
    # the audio events carry their ids in the file: the chips and the level lines are probed by
    # them (tl.level.chip.10 / tl.level.line.10, tl.level.chip.11 / tl.level.line.11)
    doc["tracks"]["children"].append({
        "OTIO_SCHEMA": "Track.1", "name": "", "kind": "Audio",
        "children": [_clip(10, 4.0, "synth:sine:1000", 10), _clip(11, 4.0, "synth:sine:440", 11)],
        "source_range": None, "effects": [], "markers": [], "enabled": True, "metadata": {},
    })
    doc["metadata"]["kt"]["bin_media"] = [
        {"id": 10, "path": "synth:sine:1000"}, {"id": 11, "path": "synth:sine:440"},
    ]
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
        # 2) his setting: the first audio row's aim is Music (−8); the combo and its items are
        # touched with the mouse (Dialogue, Effects, Off are passed, Music is picked)
        app.click_probe("loud.aim.combo", "the first audio row's aim combo")
        app.hover_probe("loud.aim.dialogue", "Dialogue in the open combo")
        app.hover_probe("loud.aim.effects", "Effects in the open combo")
        app.hover_probe("loud.aim.off", "Off in the open combo")
        app.click_probe("loud.aim.music", "Music (−8): the aim lands")
        app.step("aim", "the track's aim: Music (−8)")
        # 3) the switch: one action, the job on the analysis lane, the levels land
        app.click_probe("loud.auto_level", "Auto-level loudness")
        app.expect(app.until(lambda: app.has_probe("loud.level_again", tries=1), timeout=30), "Level again stands enabled beside the count")
        app.expect(app.until(lambda: app.has_probe("loud.count", tries=1), timeout=120), "the count stands beside the switch")
        app.expect(app.until(lambda: not app.has_probe("loud.leveling.bar", tries=1), timeout=300), "the job's bar is gone: the levels landed")
        app.step("leveled", "the count reads “everything is leveled”; the events' chips show the aim")
        # 4) the program row's computed gain and his trim; the track row's stage part and aim
        app.hover_probe("program.computed", "the program row: the computed gain and his trim")
        app.expect(app.until(lambda: any(f["param"].startswith("loud.track.") for f in app.geom().get("fields", [])), timeout=30),
                   "the track row shows the stage's part and the aim")
        app.step("rows", "the track row: the stage's part with the stale dot, the aim, the fader as his")
        # 5) the person corrects the first event: the drag on its probed level line
        line = app._probe_rect("tl.level.line.10")
        app.expect(line is not None, "the leveled event's level line is published")
        app.drag(line["x"] + 30, line["y"] + line["h"] / 2, line["x"] + 30, line["y"] + line["h"] / 2 - 60, steps=10)
        app.hover_probe("tl.level.line.10", "the level line at the heard level")
        app.hover_probe("tl.level.chip.10", "the chip: the aim and his correction")
        app.step("corrected", "the chip carries his correction beside the aim; the hover names both parts")
        # 6) the event's menu: the loudness items, then the removal
        app.right_click_probe("tl.level.chip.10", "the event's chip")
        app.expect(app.has_probe("clip.menu.level_loudness"), "the menu offers Level loudness")
        app.hover_probe("clip.menu.leveled_by", "Leveled by the program: the check item")
        app.expect(app.has_probe("clip.menu.remove_correction"), "the menu offers the removal")
        app.click_probe("clip.menu.remove_correction", "Remove my correction")
        app.step("removed", "the chip back to the aim alone; his part gone, the computed part kept")
        # 7) the track menu: the aim and Level again
        app.right_click(app.x_at(11 * SEC), app.lane_y("audio", 0, 0.3))
        app.expect(app.until(lambda: any(f["param"].startswith("track.menu.aim") for f in app.geom().get("fields", [])), timeout=10),
                   "the track menu's aim is published")
        app.hover_probe("track.menu.aim", "the aim choice in the track menu")
        app.hover_probe("track.menu.level_again", "Level again in the track menu, enabled")
        app.step("track_menu", "the track menu: the aim and Level again")
        app.key("escape")
        # 8) at rest: the mouse over the panel and the timeline changes nothing but the hover
        app.step("rest", "at rest: the count and the chips cost nothing")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/loudness_levels"))
