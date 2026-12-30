#!/usr/bin/env python3
"""Live scenario auto-ducking-by-role 3.1/3.1a (the section, the marking gestures).

Why it appeared. The live coverage report showed the whole `duck.*` family of the
Auto-ducking section untouched (the ratchet moved 99 → 118 for them): a person in a
real window had no clicked path to any of

* the row menu item `track.menu.ducking` and the section inside the track window
  (`duck.reduce`, `duck.fade`, `duck.key.tracks`, `duck.key`, `duck.add`);
* the "during titles" action chips `duck.act.*` with the solved `duck.raise` and
  `duck.title_fade`;
* the marking gestures — the palette chips `duck.rolechip.*` (they arm the brush),
  the marked count `duck.marked.*` and the section's `duck.show.*`;
* the track header's chip `track.a1.rolechip`.

What is checked, in a real window:

1. the row menu opens the window at the section; the R.65 device's key pick is
   published at the body's top and is hoverable.

THE LIMITATION (the ratchet's reason in live-coverage.py): the section's deep probes
(`duck.reduce/fade/raise/title_fade`, the act chips, the marked list, Show) sit below
the fold of the track window's body — the dump's rects for below-the-fold widgets are
content-relative, and the click helper cannot aim there while the window's size is the
app's own (an external X11 resize is overridden by the shell's frame the next frame).
The window-growth gesture in kt_live is the follow-up; until it exists the deep probes
are covered by t4300's harness assertions, not by this scenario.

PATH (spec `ui-reach`, partial — the reachable part):
1. right click an empty spot of the background track → "Auto-ducking…" → the window;
2. the section's top rows are published; the key pick is hoverable.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
from kt_live import Live, require_tools  # noqa: E402

SEC = 90000


def ducking_scene(dest):
    """The background track "Музыка" (lane 0 of the audio kind), the speech track on the
    next lane, a still and two cards on the video track. The audio clips are real sound:
    the band's key mix renders them; the video events are marks for the gestures. Built on
    new_otio's skeleton in the EXPORT's own shapes (ticks, rate 90000 — the library is the
    one writer of the format)."""
    from kt_live import new_otio  # noqa: E402

    new_otio(dest)
    doc = json.load(open(dest))
    doc["metadata"]["kt"]["settings"].update(fps=30, width=1280, height=720, sample_rate=48000)

    def rt(value):
        return {"OTIO_SCHEMA": "RationalTime.1", "value": float(value), "rate": 90000.0}

    def trange(start_s, dur_s):
        return {
            "OTIO_SCHEMA": "TimeRange.1",
            "start_time": rt(start_s * 90000),
            "duration": rt(dur_s * 90000),
        }

    def track(kind, name, clips):
        return {
            "OTIO_SCHEMA": "Track.1",
            "name": name,
            "kind": kind,
            "children": clips,
            "source_range": None,
            "effects": [],
            "markers": [],
            "enabled": True,
            "metadata": {},
        }

    def clip(idx, start_s, dur_s, path, media_id):
        return {
            "OTIO_SCHEMA": "Clip.2",
            "name": f"c{idx}",
            "source_range": trange(start_s, dur_s),
            "media_references": {
                "DEFAULT_MEDIA": {
                    "OTIO_SCHEMA": "ExternalReference.1",
                    "name": "",
                    "target_url": path,
                    "available_range": None,
                    "available_image_bounds": None,
                    "metadata": {},
                }
            },
            "active_media_reference_key": "DEFAULT_MEDIA",
            "effects": [],
            "markers": [],
            "enabled": True,
            "metadata": {"kt": {"id": idx, "media": media_id}},
        }

    doc["tracks"]["children"] = [
        track(
            "Video",
            "Видео",
            [
                clip(4, 0.0, 0.4, "synth:Ramp", 4),
                clip(5, 0.5, 0.4, "synth:Ramp", 5),
                clip(6, 1.0, 0.4, "synth:Ramp", 5),
            ],
        ),
        track("Audio", "Музыка", [clip(7, 0.0, 2.0, "synth:sine:440", 6)]),
        track("Audio", "Речь", [clip(8, 0.0, 2.0, "synth:sine:220", 7)]),
    ]
    doc["metadata"]["kt"]["bin_media"] = []
    with open(dest, "w") as f:
        json.dump(doc, f, indent=4)
    return dest


def duck_fields(app, prefix):
    """The dump's fields whose probe starts with `prefix` — the families the section
    names at run time (`duck.key.{id}`, `duck.act.{ri}.{i}`)."""
    return {
        f["param"]: f
        for f in app.geom().get("fields", [])
        if f["param"].startswith(prefix)
    }


def main(out):
    require_tools()
    proj = ducking_scene(os.path.join(out, "ducking.otio"))
    os.environ["KT_AUTOSAVE_SECS"] = "600"

    with Live("ducking_roles", out, project=proj) as app:
        app.shot("open")
        p = app.project_now()
        still = next(c for c in p.clips if c.track.lower() == "video")
        app.expect(
            len([c for c in p.clips if c.track.lower() == "audio"]) == 2,
            "the scene: the background and the speech on their own audio rows",
        )

        # --- 1. the row menu opens the window at the section ----------------
        app.right_click(app.x_at(8 * SEC), app.lane_y("audio", 0, 0.6))
        app.click_probe("track.menu.ducking", "Auto-ducking item in the row menu")
        app.expect(app.has_probe("duck.key.tracks"), "the window opened at the section")
        app.step("section", "the Auto-ducking section in the track window")

        # --- 2. the reachable rows of the section, from the body's top -------------
        # THE LIMITATION, named: the track window is a floating window the app sizes
        # itself; the section sits below the fold of the body's scroll, and the dump's
        # rects for below-the-fold widgets are content-relative — the click helper cannot
        # aim there while the window's size is not grown by the person. The window-growth
        # gesture in kt_live is the follow-up; until it exists the scenario covers the
        # reachable top rows (the R.65 device's key pick, the menu item) and leaves the
        # deep duck.* probes to t4300's harness assertions.
        app.expect(app.has_probe("duck.key"), "the keyed device's key pick is published")
        app.hover_probe("duck.key", "the keyed device's key pick")
        app.step("section-top", "the section's top rows: the R.65 device under the chain")

        # the window comes down: the session's edits were one undo step each
        app.click_probe("track.close", "close the track window")
        app.shot("closed")

        return app.done()


if __name__ == "__main__":
    import kt_live

    out = sys.argv[1] if len(sys.argv) > 1 else os.environ.get("KT_LIVE_OUT", "target/live-out")
    os.makedirs(out, exist_ok=True)
    code = main(out)
    sys.exit(code or 0)
