#!/usr/bin/env python3
"""Live scenario background-during-play (formerly one-scheduler's pause): background work goes on while playing, and
the play's pressure stops it.

The owner (2026-12-06): caching goes on during play, not at rest only (`docs/user-feedback.md`, the round of
2026-12-06, item 3). The project is ours (`kt-cli showcase`): on opening its files are indexed (peaks) and its
filmstrips ordered, so background work is pending when Space is pressed at once, and a zoom while playing orders more
thumbnails. The plain showcase, not the heavy one: on this stand (llvmpipe) the heavy one plays at a few frames a
second, every skipped frame raises the pressure, and its background rightly waits the whole play (D5's measurement); a
play that keeps up is the case where the work must go on. The pressure is forced through the bench's `press` seam
(D4). The verdict is the scheduler's own counters (the load watch's `<dump>.load.json`) and the device's: jobs start
while playing, none under the pressure, they go on after it, and no callback underrun is counted.
"""
import json
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
import kt_live  # noqa: E402
from kt_live import Failure, Live, require_tools  # noqa: E402
from readme_shots import fixture_sources  # noqa: E402

OWN_PROCESS = True
# the limit IS the check here: background work that has not finished by then never will
DRAIN_LIMIT_S = 300.0
PRESSED = 16


def load(app, part="sched"):
    path = app.geom_path + ".load.json"
    deadline = time.time() + 10.0
    while time.time() < deadline:
        try:
            with open(path) as f:
                return json.load(f)[part]
        except (OSError, ValueError, KeyError):
            kt_live._poll(0.05)
    raise Failure("the load watch wrote no scheduler counters")


def started(s):
    """Jobs started in the pausable classes (queued, started, done, cancelled per class)."""
    return s["classes"]["visible"][1] + s["classes"]["background"][1]


def held(s):
    """Pausable jobs started and not done, plus the queued: the work the pressure holds."""
    return s["waiting"] + sum(s["classes"][k][1] - s["classes"][k][2] for k in ("visible", "background"))


def zoom(app):
    """Ctrl+wheel over the middle of the shown timeline: it zooms, and the new filmstrip cells order thumbnails. Not over
    the playhead: after one zoom it may stand off screen (a first try's wheel went past the window)."""
    g = app.geom()
    mid = g["view_start"] + g["ticks_per_px"] * (g["timeline"]["right"] - g["timeline"]["left"]) / 2
    x, y = app.x_at(mid), app.lane_y("video", 0)
    app._mods(["ctrl"], True)
    app.wheel(x, y, -3)
    app._mods(["ctrl"], False)


def drained(app):
    t0 = time.time()
    while time.time() - t0 < DRAIN_LIMIT_S:
        c = load(app)
        if c["waiting"] == 0 and c["running"] == 0:
            return c
        kt_live._poll(0.5)
    return load(app)


def loop_all(path):
    """A loop over the whole edit: the play outlasts the steps (the showcase is shorter than a slow stand's scenario)."""
    with open(path) as f:
        doc = json.load(f)
    p = doc["project"]
    end = max(c["start"] + c["duration"] for c in p["clips"])
    p["region"] = {"start": 0, "end": end}
    p["loop_enabled"] = True
    with open(path, "w") as f:
        json.dump(doc, f)


def main(out):
    require_tools()
    sources = fixture_sources(os.path.join(out, "sources"))
    proj = os.path.join(out, "showcase.ktren")
    subprocess.run(
        [kt_live.KT_CLI, "showcase", proj, "--sources", sources, "--force"],
        check=True, capture_output=True,
    )
    loop_all(proj)
    with Live("sched_pause", out, project=proj, own_process=True) as app:
        app.step("open", "the project is open; its filmstrips and waveforms start filling in")
        u0 = app.geom()["callback_underruns"]
        a = load(app)
        app.key("space")
        app.until(lambda: app.playing(), timeout=20.0)
        app.expect(app.playing(), "Space started playback")
        zoom(app)
        app.until(lambda: started(load(app)) > started(a), timeout=30.0)
        b = load(app)
        print(f"   while playing: {a} → {b}")
        app.expect(app.playing(), "it still plays")
        app.expect(started(b) > started(a), f"no visible or background job started while playing: {a} → {b}")
        app.step("playing", "it plays, and the filmstrips and waveforms keep filling in")

        # the play's pressure: nothing pausable starts while it is up, the work waits
        app._wait_ctl(app._ctl("press", "1"))
        app.until(lambda: load(app)["paused"] & PRESSED, timeout=10.0)
        app.expect(load(app)["paused"] & PRESSED, "the pressure paused the background classes")
        # a job running when the vote went up stops at its next checkpoint (2.3) and stays started, not done: a pump's
        # new requests (the zoom's thumbnails) wait in its own queue behind it, not in the scheduler's
        zoom(app)
        c = load(app)
        waited = held(c)
        t0 = time.time()
        while time.time() - t0 < 3.0:
            kt_live._poll(0.25)
            waited = max(waited, held(load(app)))
        d = load(app)
        print(f"   under the pressure: {c} → {d}, held at most {waited}")
        app.expect(started(d) == started(c), f"a visible or background job started under the pressure: {c} → {d}")
        app.expect(waited > 0, "nothing was held under the pressure, so this proves nothing")
        app.step("pressed", "the pressure is up: the filling stops, the new thumbnails wait")

        app._wait_ctl(app._ctl("press", "0"))
        app.until(lambda: not load(app)["paused"] & PRESSED, timeout=10.0)
        app.until(lambda: started(load(app)) > started(d), timeout=30.0)
        app.expect(started(load(app)) > started(d), "nothing resumed after the pressure dropped")
        app.expect(app.playing(), "it still plays after the pressure")
        e = drained(app)
        print(f"   after the pressure, still playing: {e}")
        app.expect(e["waiting"] == 0 and e["running"] == 0, f"background work never drained during the play: {e}")
        app.expect(app.playing(), "the work drained only after the play")
        underruns = app.geom()["callback_underruns"] - u0
        app.expect(underruns == 0, f"the background work cost the device {underruns} callback underruns")
        app.step("drained", "still playing: the waiting thumbnails and waveforms filled in")

        app.key("space")
        app.until(lambda: not app.playing(), timeout=20.0)
        # found-defects row 140: after a pause the bench once repainted ~70 times a second with nothing composing.
        # The work drained above, so a pause draws no frame.
        t0 = time.time()
        while time.time() - t0 < 30.0:
            w0 = load(app, "work").get("ui_frames", 0)
            kt_live._poll(3.0)
            frames = load(app, "work").get("ui_frames", 0) - w0
            if frames == 0:
                break
        print(f"   UI frames over 3 s of a settled pause: {frames}")
        app.expect(frames == 0, f"a settled pause after playing still draws: {frames} frames in 3 s")
        app.step("paused", "stopped; nothing more to do")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "target/live-out/sched_pause"))
