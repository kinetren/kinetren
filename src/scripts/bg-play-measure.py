#!/usr/bin/env python3
"""The measurement of background-during-play D5: does a play with background work pending yield?

On the heavy showcase (`kt-cli showcase --heavy`), its footage and project in /dev/shm, a release build
(`KT_LIVE_APP=target/release/kinetren KT_LIVE_CLI=target/release/kt-cli`), each case runs `--runs` times
in a fresh data folder (so the index, strips and thumbnails are pending on opening):
- A: the background paused for a play (`KT_BG_DURING_PLAY=0`, the measurement switch);
- B: the background on, the project just opened;
- C: the background on, the program's loudness reading started before Space.

Per run, over `--play` seconds of play: V-fps and V-skipped (the geometry dump's composites shown and
skipped), the device's callback underruns, the process CPU (load watch ticks), the scheduler's jobs
done during the play, the share of the play `PRESSED` was up, and when the pending work was over
(seconds from Space; past the play's end it finished after it). A JSON line per run and a table.

Run it through `scripts/heavy.sh python3 scripts/bg-play-measure.py <out>`: a play is a live stand.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "live"))
import kt_live  # noqa: E402
from kt_live import Live, require_tools  # noqa: E402
from idle import Meter  # noqa: E402
from readme_shots import fixture_sources  # noqa: E402
from worker import Screen  # noqa: E402

SHM = "/dev/shm/kt-bg-play"
BACKGROUND = ("background", "visible")


def sched_busy(sample):
    s = sample.get("sched", {})
    return s.get("running", 0) + s.get("waiting", 0)


def low_ticks(sample):
    """The lowered workers' processor ticks (1/100 s): what the background really ran, as the load watch groups threads."""
    return sum(v for k, v in sample["ticks"].items() if k in ("sched-low", "copy-make"))


def jobs_done(sample):
    cl = sample.get("sched", {}).get("classes", {})
    return sum(v[2] for k, v in cl.items() if k in BACKGROUND)


def one(case, run, out, proj, play_s):
    # the same cold start for every run: the project's cache folder (the disk prerender, beside the project) goes, or
    # a run after the first plays what the one before prerendered
    for name in os.listdir(SHM):
        if name not in ("sources", os.path.basename(proj)):
            path = os.path.join(SHM, name)
            shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)
    d = os.path.join(out, f"{case}{run}")
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d)
    if case == "A":
        os.environ["KT_BG_DURING_PLAY"] = "0"
    else:
        os.environ.pop("KT_BG_DURING_PLAY", None)
    with Live(f"bg_play_{case}{run}", d, project=proj, own_process=True) as app:
        meter = Meter(app)
        # "just opened": Space at the window's first answer, with the index, strips and thumbnails pending (waiting for
        # the first picture let them finish before the play)
        app._wait_ctl(app._ctl("noop"))
        if case == "C":
            app._wait_ctl(app._ctl("measure"))
        s0, g0 = meter.read(), app.geom()
        pending0 = sched_busy(s0)
        busy0 = s0.get("rest", [])
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        t0 = time.time()
        over_at, quiet_since = None, None
        while time.time() - t0 < play_s:
            kt_live._poll(0.25)
            s = meter.read()
            if sched_busy(s) == 0:
                quiet_since = quiet_since or time.time()
                if over_at is None and time.time() - quiet_since >= 1.0:
                    over_at = quiet_since - t0
            else:
                quiet_since = None
        s1, g1 = meter.read(), app.geom()
        dt = time.time() - t0
        app.key("space")
        # the pending work's end, when it did not come during the play
        while over_at is None and time.time() - t0 < play_s + 300:
            kt_live._poll(0.25)
            s = meter.read()
            if sched_busy(s) == 0:
                quiet_since = quiet_since or time.time()
                if time.time() - quiet_since >= 1.0:
                    over_at = quiet_since - t0
            else:
                quiet_since = None
        ticks = sum(s1["ticks"].values()) - sum(s0["ticks"].values())
        row = {
            "case": case,
            "run": run,
            "vfps": round((g1["compose"]["shown"] - g0["compose"]["shown"]) / dt, 2),
            "skipped": g1["compose"]["skipped"] - g0["compose"]["skipped"],
            "underruns": g1["callback_underruns"] - g0["callback_underruns"],
            "cpu": round(ticks / dt),
            "pending_at_space": pending0,
            "busy_at_space": ",".join(busy0),
            "jobs_in_play": jobs_done(s1) - jobs_done(s0),
            "low_cpu_ms": (low_ticks(s1) - low_ticks(s0)) * 10,
            # which class's jobs ran, and every thread group that worked during the play (ms): where a job's time went
            "classes_in_play": {k: [b - a for a, b in zip(s0["sched"]["classes"][k], v)]
                                for k, v in s1["sched"]["classes"].items() if v != s0["sched"]["classes"][k]},
            "threads_ms": {k: (v - s0["ticks"].get(k, 0)) * 10 for k, v in s1["ticks"].items() if v > s0["ticks"].get(k, 0)},
            "pressed_share": round((g1["pressed_ms"] - g0["pressed_ms"]) / (dt * 1000), 3),
            "work_over_s": None if over_at is None else round(over_at, 1),
        }
        app.done()
    print(json.dumps(row), flush=True)
    return row


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--cases", default="ABC")
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--play", type=float, default=20.0)
    ap.add_argument("--display", default=":237")
    ap.add_argument("--light", action="store_true", help="the plain showcase: a play that keeps up on this stand")
    a = ap.parse_args()
    require_tools()
    kt_live.KT_CLI = os.environ.get("KT_LIVE_CLI") or kt_live.KT_CLI
    os.makedirs(a.out, exist_ok=True)
    os.makedirs(SHM, exist_ok=True)
    sources = fixture_sources(os.path.join(SHM, "sources"))
    proj = os.path.join(SHM, "heavy.ktren")
    subprocess.run([kt_live.KT_CLI, "showcase", proj, "--sources", sources, "--force"] + ([] if a.light else ["--heavy"]),
                   check=True, capture_output=True)
    with Screen(a.display, a.out):
        rows = [one(c, r, a.out, proj, a.play) for r in range(1, a.runs + 1) for c in a.cases]
    keys = ["case", "run", "vfps", "skipped", "underruns", "cpu", "pending_at_space", "busy_at_space", "jobs_in_play", "low_cpu_ms",
            "pressed_share", "work_over_s"]
    print("| " + " | ".join(keys) + " |")
    print("|" + "---|" * len(keys))
    for r in sorted(rows, key=lambda r: (r["case"], r["run"])):
        print("| " + " | ".join(str(r[k]) for k in keys) + " |")
    shutil.rmtree(SHM, ignore_errors=True)


if __name__ == "__main__":
    main()
