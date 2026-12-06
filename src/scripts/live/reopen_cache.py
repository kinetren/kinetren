#!/usr/bin/env python3
"""Live scenario t3649 reopen-cache (the owner's kkt-26.12.05 H11: "I went over a region of a saved project, reopen the
program, and there is no cache — what does it save then, besides thumbnails and peaks?").

The project is ours and ordinary: one file of colour bars with a tone, saved, a two-second loop. It is played
for several laps, paused and left at rest; the bars it then draws as playing without work are read from the
program's own dump (`final_ticks`, picture and sound), and the cache folder's files are listed. The program is
closed and opened again: what it draws then, before anything plays, is what survived the restart — the whole sound,
and the picture of the moments that paid their place on disk (disk-cache-during-play D1).
"""
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import kt_live  # noqa: E402
from kt_live import Live, pattern_media, project_with_clips, require_tools  # noqa: E402
from idle import Meter, wait_quiet  # noqa: E402
from heavy_loop import trace_answer  # noqa: E402
from loop import set_region  # noqa: E402

OWN_PROCESS = True
SEC = 90000


def folder_files(out):
    """The cache folder's files by their top folder: {"results": n, "mix": n, …}."""
    root = os.path.join(out, "film.kinetren-cache")
    kinds = {}
    for top, _, files in os.walk(root):
        rel = os.path.relpath(top, root).split(os.sep)[0]
        kinds[rel] = kinds.get(rel, 0) + len(files)
    return kinds


def final(app):
    v, a = app.geom().get("final_ticks", [0, 0])
    return v / SEC, a / SEC


def main(out):
    require_tools()
    os.environ.setdefault("KT_RENDER_CACHE_ENCODER", "libx264")
    media = pattern_media(out, "bars", 6)
    src = project_with_clips(os.path.join(out, "film.otio"), [(0, 6, media)])
    set_region(src, 1.0, 3.0)
    with Live("reopen_cache", out, project=src, own_process=True) as app:
        proj = app.project
        meter = Meter(app)
        wait_quiet(meter, "after opening")
        app.step("open", "a saved project of one file, a two-second loop")
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        app.expect(app.playing(), "playback started (no audio device?)")
        meter.over(8.0)
        app.step("played", "four laps of the loop played")
        app.key("space")
        app.until(lambda: not app.playing(), timeout=10.0)
        wait_quiet(meter, "after the play")
        app.until(lambda: app.geom().get("rc_settled"), timeout=120)
        before = final(app)
        files_before = folder_files(out)
        app.step("rest", f"at rest the bars draw {before[0]:.2f} s of picture and {before[1]:.2f} s of sound "
                         f"as playing without work; the cache folder holds {files_before}")
        verdict = app.done()
    if verdict:
        return verdict
    first = trace_answer(out, "cache")
    print(first)
    # what the first run put on disk: the moments that pay (disk-cache-during-play D1) — a light moment of a light
    # file costs less to compose again than to read back, and is not written
    m = re.search(r"written (\d+) moments", first)
    written = int(m.group(1)) if m else 0

    with Live("reopen_cache_again", out, project=proj, own_process=True) as app:
        meter = Meter(app)
        wait_quiet(meter, "after opening again")
        app.until(lambda: app.geom().get("rc_settled"), timeout=120)
        # the restore is asynchronous: the sound comes back as the reader puts it in, read as a consequence
        app.until(lambda: final(app)[1] >= before[1] * 0.95, timeout=60)
        after = final(app)
        files_after = folder_files(out)
        app.step("reopened", f"after a restart the bars draw {after[0]:.2f} s of picture and {after[1]:.2f} s of "
                             f"sound; the cache folder holds {files_after}")
        verdict = app.done()
    if verdict:
        return verdict
    print(trace_answer(out, "cache"))
    print(f"reopen cache: before {before}, after {after}; files {files_before} -> {files_after}")
    if before[0] < 1.9 or before[1] < 1.9:
        raise SystemExit(f"scene guard: the played two-second loop is not drawn as kept before the close: {before}")
    if after[1] < before[1] * 0.95:
        raise SystemExit(f"after the restart the bars draw {after[1]} s of sound, before the close {before[1]}: the kept "
                         f"mix did not survive the restart")
    if written > 0 and after[0] <= 0:
        raise SystemExit(f"{written} moments were written, and after the restart the bars draw no picture: {after}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else "."))
