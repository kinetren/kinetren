#!/usr/bin/env python3
"""Live scenario idle-wands (wand-follow 3.2, the delta's "Rest costs nothing"): three magic wands on the heavy showcase
cost nothing at rest — and the pass that lays them is measured.

The project is the idle scenario's (`kt-cli showcase --heavy`) with the three wands of `--wands`: a following wand on an
event, a following wand on a composition's instance (the one case that can ask work at rest, D9.4: a composite) and a
static wand on a track (D8.2). The wand's pass lays their paths as the project opens, and its work is counted (design
D9.10: `wand_file_frames`, `wand_reel_frames`, `wand_builds`, each with its time) — so the meter waits for the pass as for
any other job, and the counters at rest carry D9.4's numbers: the time a frame for an instance's wand beside a file's,
and the second renderer's builds beside the player's. The picture is the point of the rest: once the pass has laid everything the frame
under the playhead is SHOWN, no "Loading…" over it — a frame whose path the plan cannot name is incomplete for good (found-defects 1266).
Then the program is paused with the instance's mask row open and the pointer moving over a still place: no counter moves, nothing
repaints, no thread of ours wakes, the trace does not grow.

PATH (video-fx "Rest costs nothing"; on OUR fixture):

1. the project opens: the pass lays the three wands' paths and parks — every counter stands still, and the frame under the
   playhead is SHOWN (no "Loading…" over it);
2. the instance's mask row is open in its effects window: no "Tracking its region" in it;
3. the pointer moves over a still place, then rests: nothing runs, nothing repaints.
"""
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
import kt_live  # noqa: E402
from kt_live import Live, require_tools  # noqa: E402
from readme_shots import fixture_sources  # noqa: E402
# the idle scenario's meter and its ways of judging a rest: one measure for every idle check
from idle import (  # noqa: E402
    NO_WAKE_THREADS, NOT_ON_HOVER, Meter, editor_pid, sweep, thread_wakes, trace_written, wait_quiet, wakes, woke,
)

OWN_PROCESS = True
REST_S = 5.0
# the wand's pass, counted (design D9.10): what a pointer and a rest must not move, as every counter
WANDS = ("wand_file_frames", "wand_reel_frames", "wand_builds")
# the pass's thread is ours too: at rest it parks on its wake and must not wake at all (idle.py's list was written before
# the thread existed) — a pass that looks again on a clock stands here, whatever the counters say
OURS = NO_WAKE_THREADS + ("wand-follow",)


def numbers(meter):
    """D9.4's numbers on the heavy showcase, from the pass's counters once it stands: count ÷ time."""
    s = meter.read()
    w = s["work"]
    file_n, reel_n, builds = (w.get(k, 0) for k in WANDS)
    file_ns, reel_ns, build_ns = (w.get(f"{k}_ns", 0) for k in WANDS)
    player_builds = w.get("engine_builds", 0)
    player_ticks = s["ticks"].get("engine-build", 0)
    a_frame = lambda n, ns: ns / 1e6 / n if n else 0.0  # noqa: E731
    print(f"   the pass on the heavy showcase (llvmpipe): {file_n} frames of a file's event in {file_ns / 1e6:.0f} ms — "
          f"{a_frame(file_n, file_ns):.1f} ms a frame; {reel_n} frames of an instance in {reel_ns / 1e6:.0f} ms — "
          f"{a_frame(reel_n, reel_ns):.1f} ms a frame (a composite, a readback and the step); the second renderer built "
          f"{builds} times, {build_ns / 1e3 / max(builds, 1):.0f} µs a build; the player's engine_builds {player_builds}, "
          f"its engine-build thread {player_ticks / 100:.2f} s of processor — {player_ticks * 10 / max(player_builds, 1):.0f} ms "
          f"a build; the preview's composites {w.get('composites', 0)}, device submits {w.get('device_submits', 0)}")
    return file_n, reel_n, builds


def pictured(app):
    """The preview shows a complete frame, and no Loading over it (the README shots' rule). The picture is what the rest is held over: a
    frame whose path the plan cannot name is incomplete FOR GOOD — "Loading…" over a black preview at rest, the row saying the wand laid
    (found-defects 1266) — and the first green runs of this scenario passed over it."""
    g = app.geom()
    names = {f["param"] for f in g.get("fields", [])}
    c = g.get("compose", {})
    return bool(c.get("picture") and c.get("complete_taken")) and "preview.loading" not in names


def main(out):
    require_tools()
    # the autosave clock is not this scenario's subject (as in `idle`)
    os.environ.setdefault("KT_AUTOSAVE_SECS", "600")
    sources = fixture_sources(os.path.join(out, "sources"))
    proj = os.path.join(out, "heavy-wands.ktren")
    subprocess.run(
        [kt_live.KT_CLI, "showcase", proj, "--sources", sources, "--heavy", "--wands", "--force"],
        check=True, capture_output=True,
    )
    with Live("idle_wands", out, project=proj, own_process=True) as app:
        meter = Meter(app)
        # 1) the pass lays the three wands' paths as the project opens, and parks
        wait_quiet(meter, "after opening with three wands")
        # a rest under Loading is no rest of a picture: the frame under the playhead is shown before anything is measured over it
        app.expect(
            app.until(lambda: pictured(app), timeout=20.0),
            "the preview shows no picture once the pass laid everything: the frame under the playhead is incomplete — “Loading…” over a black preview",
        )
        app.step("open", "three wands on the heavy showcase: the pass laid their paths, the frame under the playhead is shown")
        wait_quiet(meter, "after the screenshot")
        file_n, reel_n, builds = numbers(meter)
        app.expect(file_n > 0 and reel_n > 0, f"the pass followed nothing: {file_n} frames of a file's event, {reel_n} of an instance")

        # 2) the instance's mask row is open in its effects window: no percentage in it
        g = app.geom()
        x, y = app.x_at(g["playhead"]) + 12, app.lane_y("video", 0, frac=0.6)
        app.click(x, y)
        app.right_click(x, y)
        app.click_probe("tl.fx", "item “Effects…” of the instance under the playhead")
        app.step("fx-open", "the effects window of the instance is open")
        app.click_probe("fx.slot.0", "the Geometry node")
        app.scroll_probe_into_view("masks.row.0.follow", "grp.masks", "the wand's row in its Masks group", below="fx.done")
        app.expect(app.has_probe("masks.row.0.follow"), "the instance's wand has no row with its switch")
        # the percentage stands in a row only while the pass lays: a negative aim (live-coverage counts it)
        app.expect(not app.has_probe("masks.row.0.follow_pct"), "the row shows a percentage under a pass that laid everything")
        app.step("row", "the instance's mask row: the switch on, no “Tracking its region”")
        wait_quiet(meter, "with the mask row open")
        app.expect(pictured(app), "the preview lost its picture when the mask row opened")

        # 3) the pointer over a still place — the paused preview — then the rest
        cx, cy = app.preview_center()
        work, frames = {}, 0
        deadline = time.time() + kt_live.stretched(30.0)
        while not frames and time.time() < deadline:
            # on a loaded machine the program can stand a whole sweep in one frame (test-hygiene): go on moving as a person does
            work, _ = meter.over(3.0, sweep(app, (cx - 90, cy - 50), (cx + 90, cy + 50)))
            frames = work.get("ui_frames", 0)
        print(f"   the pointer over the still preview, three wands laid: {frames} frames, {work}")
        app.expect(frames > 0, "no frame saw the pointer, so this proves nothing")
        bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER or k in WANDS}
        app.expect(not bad, f"a pointer over a still place with three wands caused {bad}")
        wait_quiet(meter, "after the pointer")

        w0 = wakes(app)
        t0 = trace_written(app, meter, out)
        work, cpu = meter.over(REST_S)
        grew = trace_written(app, meter, out) - t0
        asked = woke(app, w0)
        print(f"   rest with three wands, {REST_S:.0f} s: {work}, {cpu:.0f} % of a core, {work.get('ui_frames', 0)} frames, "
              f"repaints asked by {asked}, trace +{grew} bytes, threads {meter.threads}")
        app.expect(not work, f"a rest with three wands runs something, ran {work}; frames with no input were asked by: {asked}")
        app.expect(grew == 0, f"a rest with three wands records something in the trace: +{grew} bytes")
        pid = editor_pid(app)
        tw0 = thread_wakes(pid)
        kt_live._poll(REST_S)
        tw1 = thread_wakes(pid)
        woken = {k: v - tw0.get(k, 0) for k, v in tw1.items() if v - tw0.get(k, 0) > 0}
        ours = {k: v for k, v in woken.items() if k.split("#")[0].startswith(OURS)}
        print(f"   rest with three wands, {REST_S:.0f} s more: threads that woke {woken}; ours {ours}")
        app.expect(not ours, f"a rest with three wands wakes our threads: {ours}")
        app.expect(not meter.uncounted(work), f"a rest with three wands holds a thread no counter sees: {meter.uncounted(work)}")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
