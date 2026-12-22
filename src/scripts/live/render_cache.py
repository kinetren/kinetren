#!/usr/bin/env python3
"""Live scenario t2988 (render-cache-disk, rewritten by disk-cache-during-play; the owner's kkt-26.12.06 I2: the cache
is built even when NOT at rest, else a region loop never builds it until the person stops): a slow loop fills the disk cache WHILE it plays, and plays from disk after a restart.

The project is ours (`kt-cli showcase --heavy`): a one-second loop over the composition under Slowed,
VHS Tape and Camera ISP, which the software rasterizer cannot compose in real time. The verdict:
- Play is pressed as soon as the project is open, before any rest: while the loop plays, segments appear in the
  cache folder, and the program is closed while it still plays;
- the first run's trace counts moments written while playing, with the processor's encoder (the virtual screen has
  no hardware one);
- after a restart the loop plays from the disk: its run's trace counts moments restored from disk in the
  first lap, and over eight laps no more restores than moments (t3358: each is restored once).
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import kt_live  # noqa: E402
from kt_live import Live, require_tools  # noqa: E402
from idle import Meter, wait_quiet  # noqa: E402
from heavy_loop import trace_answer  # noqa: E402
from readme_shots import fixture_sources  # noqa: E402
from render_ahead import one_second_loop  # noqa: E402

OWN_PROCESS = True


def cache_files(out):
    """The moments the render cache holds: the keys of its segments' manifests."""
    root = os.path.join(out, "heavy.kinetren-cache", "results")
    n = 0
    for top, _, files in os.walk(root):
        for f in files:
            if f.endswith(".idx"):
                with open(os.path.join(top, f)) as m:
                    n += sum(1 for line in m if line.startswith("key "))
    return n


def counted(answer, prefix):
    """The number after `prefix` in a `trace cache` line ("written 12 (…)" → 12)."""
    for line in answer.splitlines():
        if line.startswith(prefix):
            return int(line[len(prefix):].split()[0])
    return 0


def main(out):
    require_tools()
    sources = fixture_sources(os.path.join(out, "sources"))
    proj = os.path.join(out, "heavy.ktren")
    subprocess.run([kt_live.KT_CLI, "showcase", proj, "--sources", sources, "--heavy", "--force"],
                   check=True, capture_output=True)
    one_second_loop(proj)
    with open(proj) as f:
        fps = json.load(f)["project"]["settings"]["fps"]
    with Live("render_cache", out, project=proj, own_process=True) as app:
        app.step("open", "the heavy project is open, nothing on disk yet")
        # Play at once: what the play keeps is written while it plays, not after the person stops
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        app.expect(app.playing(), "playback started (no audio device?)")
        # Diagnostics say the cache is being written while the loop plays (disk-cache-during-play D5)
        if not app.has_probe("tb.diag", tries=2):
            app.click_probe("tb.more", "the toolbar's more button")
        app.click_probe("tb.diag", "the gauge button of the toolbar")
        app.until(lambda: app.has_probe("diag.pcache.writing", tries=1), timeout=120)
        app.expect(app.has_probe("diag.pcache.writing"), "Diagnostics say the cache is being written while it plays")
        # the shot first: the row's ending leaves once the writer has caught up
        app.step("writing", "Diagnostics: the frames row ends with “· writing (libx264)” while the loop plays")
        # the row itself: its "writing" ending (and its probe) leaves once the writer catches up, and the screenshot above
        # already shows it
        app.hover_probe("diag.pcache.frames", "the frames row")
        app.key("Escape")
        # the switch beside the preview quality says it too, and its hover names the folder and the encoder (cache-graphs D3)
        app.expect(app.has_probe("pcache.state"), "the Persistent cache switch says the tier's state")
        # the EXPECTED words, not the first change of the line: under load the hint of the control beside the
        # switch comes a frame earlier (found-defects 1349), and a wait for any change reads the neighbour's
        app.hover_probe("pcache.state", "the switch's state while it writes")
        named = app.until(lambda: "264" in app.geom().get("status", ""), timeout=10)
        said = app.geom().get("status", "")
        app.expect(named, f"the hover of the switch did not name the encoder in 10 s — the status line says: {said!r}")
        app.step("switch-state", "beside the quality the switch reads what the disk keeps (“writing — processor encoder” while a segment is open); its hover names the folder and the encoder")
        # most of the loop's moments: the display keeps what it shows, a slow lap skips some, the next laps keep them
        want = fps * 3 // 4
        app.until(lambda: cache_files(out) >= want, timeout=600)
        written = cache_files(out)
        app.expect_on_disk(written >= want, f"the loop's moments reached the disk while it played: {written} of {fps}")
        app.expect(app.playing(), "the play still runs: nothing waited for a rest")
        app.step("playing", f"the loop plays; {written} of its moments are on disk already")
        # closed while playing
        verdict = app.done()
    if verdict:
        return verdict
    first = trace_answer(out, "cache")
    print(first)
    if counted(first, "written while playing: ") == 0:
        raise SystemExit("the first run's trace records no moment written while playing")
    if "encoder libx264" not in first:
        raise SystemExit("the first run's segments do not name the processor's encoder")
    written = cache_files(out)

    with Live("render_cache_restart", out, project=proj, own_process=True) as app:
        meter = Meter(app)
        wait_quiet(meter, "after opening again")
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        app.expect(app.playing(), "playback started again")
        # several laps of the one-second loop (t3358, found-defects 774): each moment is restored ONCE,
        # into the executor's kept memo, and later laps read it from there — the stand's preview is GL,
        # the bytes path, which read and decoded the store on every lap
        meter.over(8.0)
        app.step("restart_playing", "after a restart the loop plays from the disk")
        app.key("space")
        app.until(lambda: not app.playing(), timeout=10.0)
        wait_quiet(meter, "after pausing the restart")
        verdict = app.done()
    if verdict:
        return verdict
    second = trace_answer(out, "cache")
    print(second)
    restored = counted(second, "restored ")
    if restored == 0:
        raise SystemExit("after the restart nothing was restored from disk")
    lap0 = [line for line in second.splitlines() if line.strip().startswith("lap 0 ")]
    if lap0 and " 0 restored" in lap0[0]:
        raise SystemExit(f"the first lap after the restart restored nothing: {lap0[0]}")
    # the restart's own rest wrote more (its opening's prerender): the store's moments now
    held = cache_files(out)
    if restored > held:
        raise SystemExit(f"{restored} restores of {held} moments over the laps: a moment is read from disk "
                         f"on every lap (found-defects 774)")
    print(f"render cache: {written} moments written while playing, {restored} restored after the restart")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
