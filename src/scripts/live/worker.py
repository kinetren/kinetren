#!/usr/bin/env python3
"""WORKER of the live run (R.68): its own screen, its own stand, its own list of scenarios.

Previously the live check was strictly sequential: 50 scenarios, 1012 s, and each
paid 3-5 s for a cold start of kt-app. The ban on parallel runs (“live scenarios in two
threads are not run”) appeared in R.59 §468 after a second run under load of ~14 turned green
scenarios red; the owner lifted it in R.68 together with the mechanism that removes the cause:
each worker has ITS OWN virtual screen,
ITS OWN user storage, and a restricted software renderer;
a red scenario is rerun alone
(this is done by live-check.sh).

Worker:
  * brings up Xvfb and openbox on its screen number;
  * keeps ONE kt-app (the stand) and opens the scenarios’ projects in it one after another;
  * a scenario that checks the program’s own START itself is not given the stand: such a
    scenario declares `OWN_PROCESS = True` in its file and runs with the stand stopped —
    otherwise there would be two kinetren windows on the screen,
    and `probe.window()` would aim at the other one.

    usage: worker.py <screen number> <directory> <scenario> [<scenario> ...]

Verdicts are written to <directory>/verdicts/<scenario> (“ok” or “fail”), the output of the
scenario — to the common stream of the worker.
"""
import contextlib
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from _channel import channel_dir, keep_channel  # noqa: E402
import _why  # noqa: E402
RUST = os.path.abspath(os.path.join(HERE, "..", ".."))
KT_APP = os.path.join(RUST, "target", "debug", "kinetren")
KT_CLI = os.path.join(RUST, "target", "debug", "kt-cli")
# the test's guard (kt_live.TEST_DEADLINE, `kt_time::test_deadline()`): a wait for what MUST happen
# waits up to it while the program lives, never a clock limit of its own (found-defects 822)
TEST_DEADLINE = 600.0
SCREEN = os.environ.get("KT_LIVE_SCREEN", "1920x1080x24")
# how many threads of software rendering are given to ONE kt-app: without a limit one
# llvmpipe takes about seven cores, and the workers took cores from each other —
# exactly the load because of which the ban on parallelism appeared
LP_THREADS = os.environ.get("KT_LIVE_LP_THREADS", "4")

OWN = re.compile(r"^OWN_PROCESS\s*=\s*True", re.M)
# The stand-in scenario of the guard (t801/t802) does not launch the program at all —
# there is no point raising an X server for it. This is not a trifle: the guards live INSIDE
# a workshop run, and an extra Xvfb for each of their launches took time from
# the engine tests sensitive to it (t663 cost 60 s instead of 0.02).
NO_DISPLAY = re.compile(r"^NO_DISPLAY\s*=\s*True", re.M)


def _src(name):
    return open(os.path.join(HERE, f"{name}.py"), encoding="utf-8").read()


def wants_own_process(name):
    """Did the scenario declare that it needs its own process?"""
    return bool(OWN.search(_src(name)))


def needs_display(names):
    """Does at least one scenario need the screen?"""
    return any(not NO_DISPLAY.search(_src(n)) for n in names)


class Screen:
    """Its own Xvfb and its own openbox. The window manager is needed to maximize the
    window (the rule “check in the MAXIMIZED window”, R.13) and for gestures with
    the edges."""

    def __init__(self, display, out):
        self.display = display
        self.out = out
        self.procs = []

    def free_display(self):
        """Remove the LOCK of a dead X server on its screen number.

        An interrupted run leaves `/tmp/.X<n>-lock`, and the next Xvfb
        refuses to start (“Server is already active for display N”).
        The program then connects to nowhere and crashes inside winit, and
        this looks like “the scenario broke”. The lock is removed ONLY if
        there is no live server behind it.
        """
        n = self.display.lstrip(":")
        alive = subprocess.run(
            ["pgrep", "-f", f"Xvfb {self.display}"], capture_output=True, text=True
        ).stdout.split()
        if alive:
            return
        for path in (f"/tmp/.X{n}-lock", f"/tmp/.X11-unix/X{n}"):
            try:
                os.unlink(path)
            except OSError:
                pass

    def __enter__(self):
        self.free_display()
        # the log is ITS OWN for each screen: the workers overwrote one shared file for
        # each other, and the reason for the X server’s refusal disappeared
        logs = open(os.path.join(self.out, f"xvfb{self.display.lstrip(':')}.log"), "w")
        self.procs.append(
            subprocess.Popen(
                ["Xvfb", self.display, "-screen", "0", SCREEN, "-nolisten", "tcp"],
                stdout=logs,
                stderr=logs,
            )
        )
        os.environ["DISPLAY"] = self.display
        for _ in range(80):
            try:
                subprocess.run(
                    [
                        sys.executable,
                        "-c",
                        "import Xlib.display, os; Xlib.display.Display(os.environ['DISPLAY'])",
                    ],
                    check=True,
                    capture_output=True,
                )
                break
            except subprocess.CalledProcessError:
                time.sleep(0.25)
        else:
            raise SystemExit(
                f"X server on {self.display} did not come up, see "
                f"{self.out}/xvfb{self.display.lstrip(':')}.log"
            )
        if shutil.which("openbox"):
            wm = open(os.path.join(self.out, f"openbox{self.display.lstrip(':')}.log"), "w")
            self.procs.append(subprocess.Popen(["openbox"], stdout=wm, stderr=wm))
            self.wait_wm()
        return self

    def wait_wm(self):
        """The window manager takes a window (found-defects 830, 954): openbox DROPS a request to be shown
        that comes while it starts, for good. Half a second was the wait for that; on a machine at load
        300 its start lasted past the first programs' windows on three screens at once, which then
        waited ten minutes for a window nobody would ever show."""
        from Xlib import X
        from Xlib import display as xdisplay
        d = xdisplay.Display(self.display)
        root = d.screen().root
        w = root.create_window(0, 0, 50, 50, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent)
        w.set_wm_class("kt-wm-probe", "kt-wm-probe")
        end, ask = time.time() + 600.0, 0.0
        try:
            while time.time() < end:
                if time.time() >= ask:
                    w.map()
                    d.sync()
                    ask = time.time() + 0.5
                if w.query_tree().parent.id != root.id:
                    return
                time.sleep(0.02)
            raise SystemExit(f"openbox on {self.display} took no window in ten minutes")
        finally:
            w.destroy()
            d.sync()
            d.close()

    def __exit__(self, *exc):
        for p in self.procs:
            p.terminate()
        for p in self.procs:
            try:
                p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.kill()
        return False


def ui_probe():
    """The mouse and keyboard driver (`ui-probe.py`), loaded once the X server is up."""
    if not hasattr(ui_probe, "mod"):
        import importlib.util

        spec = importlib.util.spec_from_file_location("ui_probe", os.path.join(RUST, "scripts", "ui-probe.py"))
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        ui_probe.mod = mod
    return ui_probe.mod


class Bench:
    """One kt-app of the worker: in it the scenarios open their projects one after another."""

    def __init__(self, out, display):
        # the stand directory is ITS OWN FOR EACH WORKER: a shared `out` was one for the
        # run, and a shared `bench/` meant a shared command channel and a shared geometry
        # dump — the workers opened projects in each other’s places and read others’
        # frames. This is what looked like “parallelism paints everything”.
        self.display = display
        self.dir = os.path.join(out, "bench" + display.replace(":", ""))
        os.makedirs(self.dir, exist_ok=True)
        # the dump and the command file on tmpfs (test-hygiene, `kt_live.channel_dir`)
        self.chan = channel_dir(self.dir)
        self.ctl = os.path.join(self.chan, "ctl")
        self.geom = os.path.join(self.chan, "geom.json")
        self.store = os.path.join(self.dir, "store")
        self.blank = os.path.join(self.dir, "blank.ktren")
        self.proc = None

    def env(self):
        e = dict(os.environ)
        e.setdefault("WGPU_BACKEND", "gl")
        e.setdefault("LIBGL_ALWAYS_SOFTWARE", "1")
        e["LP_NUM_THREADS"] = LP_THREADS
        e["KT_GEOM_DUMP"] = self.geom
        e["KT_LIVE_CTL"] = self.ctl
        e["KT_USER_STORE_DIR"] = self.store
        # XDG_DATA_HOME — ALSO its own: the program looks up by it the unnamed
        # recovery, the journal and the project locks. Without it the run climbs into the
        # developer’s home directory and finds someone else’s unsaved work there —
        # the “unsaved” scenario got a modal window before the first
        # gesture and silently checked the wrong thing.
        e["XDG_DATA_HOME"] = os.path.join(self.dir, "xdg")
        # the periodic autosave is switched off in the stand: scenarios that need it
        # by the second (the recovery check) take a process of their own
        e["KT_AUTOSAVE_SECS"] = "600"
        return e

    def kill_stale(self):
        """Kill a FOREIGN program left in this stand directory.

        An interrupted run (Ctrl+C, a killed parent) leaves kt-app alive, and
        it keeps writing ITS OWN geometry dump to the same file: the next
        run reads frames and the project of a foreign process and turns red for no clear
        reason. The stand directory is the worker’s property, so we clean it
        before the start.
        """
        try:
            out = subprocess.run(
                ["pgrep", "-f", self.dir], capture_output=True, text=True
            ).stdout.split()
        except OSError:
            return
        me = str(os.getpid())
        for pid in out:
            if pid == me:
                continue
            try:
                os.kill(int(pid), 15)
            except (ProcessLookupError, PermissionError, ValueError):
                pass

    def ensure(self):
        """Is the stand alive? Otherwise bring it up (first time or after a crash)."""
        if self.proc is not None and self.proc.poll() is None:
            return
        self.kill_stale()
        # RIG STORAGE — CLEAN ON EACH LAUNCH: eframe remembers in it
        # the WINDOW SIZE, and the form-contract scenario (R.66), which deliberately
        # makes the window low, left this size for all following runs.
        # In a small window the zoom and view differ — gesture coordinates
        # drifted into track labels, and it looked like “the rig breaks everything”.
        shutil.rmtree(self.store, ignore_errors=True)
        shutil.rmtree(os.path.join(self.dir, "xdg"), ignore_errors=True)
        os.makedirs(self.store, exist_ok=True)
        subprocess.run([KT_CLI, "new", self.blank, "--force"], check=True, capture_output=True)
        # the dump's companions too (`.crash.json`, `.load.json`): a crash window of an
        # earlier stand is not this one's (found-defects 165)
        for p in [self.ctl, self.geom] + glob.glob(glob.escape(self.geom) + ".*"):
            if os.path.exists(p):
                os.unlink(p)
        log_path = os.path.join(self.dir, "kt-app.log")
        log = open(log_path, "a")
        offset = log.tell()
        self.proc = subprocess.Popen(
            [KT_APP, self.blank], stdout=log, stderr=log, env=self.env()
        )
        # WHO AND WHERE (found-defects 824): a stand that never shows its window names whether the
        # program died, never reached its display or is still starting — printed while it waits
        seen = []
        why = lambda: _why.state(self.display, self.proc, log_path, seen, offset)  # noqa: E731
        said = time.time()

        def waiting():
            nonlocal said
            if _why.dead(self.proc, seen):
                raise SystemExit(f"stand: {why()}")
            if time.time() - said >= 30.0:
                said = time.time()
                print(f"stand still waiting: {why()}", flush=True)
        # we wait for DRAWN frames: the program reports their number itself, up to the test's
        # guard while it lives (found-defects 822: a fixed limit is a claim about the load)
        deadline = time.time() + TEST_DEADLINE
        while time.time() < deadline:
            waiting()
            try:
                with open(self.geom) as f:
                    if int(json.load(f).get("frame", 0)) >= 2:
                        break
            except (OSError, ValueError):
                pass
            time.sleep(0.05)
        else:
            raise SystemExit(f"the stand drew not a single frame: {why()}")
        print(f"stand {_why.start_line(self.display, self.proc.pid, log_path, offset)}", flush=True)
        # WINDOW REFERENCE — X-window geometry IN PIXELS, not the canvas size from
        # the dump: the form-contract scenario (R.66) sets the window low, and the
        # next one must get it back. The egui canvas size is in POINTS, and restoring
        # from it shrank the window on every run.
        probe = ui_probe()
        # GEOMETRY IS CAPTURED WHEN IT HAS SETTLED: the window manager
        # maximizes the window NOT instantly, and a snapshot right after the first
        # frames recorded the window BEFORE it was maximized. Every next scenario
        # “restored” that small size — and at it the zoom and view differ,
        # and gesture coordinates drifted into track labels.
        last, stable = None, 0.0
        deadline = time.time() + TEST_DEADLINE
        while time.time() < deadline:
            try:
                g = probe.origin(probe.window())
            except SystemExit:
                # not mapped yet, or the walk met a window that closed under it: ask again
                waiting()
                time.sleep(0.1)
                continue
            if g == last:
                stable += 0.1
                if stable >= 0.6:
                    break
            else:
                last, stable = g, 0.0
            time.sleep(0.1)
        if last is None:
            raise SystemExit(f"the stand's window was never found: {why()}")
        x, y, w, h = last
        with open(os.path.join(self.dir, "window.json"), "w") as f:
            json.dump({"x": x, "y": y, "w": w, "h": h}, f)

    def stop(self):
        if self.proc is None:
            return
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
        self.proc = None
        # THE STAND'S WINDOW GONE TOO (test-hygiene): the editor is the supervisor's child and dies
        # after it; a scenario of its own process that starts meanwhile finds the stand's window
        # first, focuses it, and its Space goes nowhere (`cached_range`: no PLAY in its journal)
        probe = ui_probe()
        deadline = time.time() + 30.0
        while time.time() < deadline:
            try:
                probe.window()
            except SystemExit:
                return
            time.sleep(0.05)


FIRST_TRY = "first-try"


def fresh_folder(scen_out, retry):
    """The scenario's folder before a run: EMPTY, and on the lone retry the first try kept beside.

    The folder used to keep what the earlier runs left (test-hygiene, found-defects 165):
    `renderregion` read a `geom.json.crash.json` written by a build of the day before and went
    red twice on a render that had finished. Only `store`, `xdg` and `slept.txt` were removed
    (R.68, R.69); everything else a scenario writes is its own evidence of THIS run.
    The lone retry (live-check.sh, `KT_LIVE_TRY=2`) rewrote the folder of the red first try,
    and its screenshots, dumps and log survived only as lines in the run's output (row 163): the
    first try moves to `<scenario>/first-try/`, and the retry starts in an empty folder too.
    """
    kept = None
    if retry and os.path.isdir(scen_out):
        kept = scen_out + ".first-try"
        shutil.rmtree(kept, ignore_errors=True)
        shutil.rmtree(os.path.join(scen_out, FIRST_TRY), ignore_errors=True)
        os.rename(scen_out, kept)
    else:
        shutil.rmtree(scen_out, ignore_errors=True)
    os.makedirs(scen_out, exist_ok=True)
    if kept:
        os.rename(kept, os.path.join(scen_out, FIRST_TRY))


def keep_stand_evidence(bench, scen_out):
    """A red scenario that ran in the stand: the stand's journal and trace are its run's too, and
    the stand's next start wipes them (test-hygiene). Copied beside the screenshots."""
    data = os.path.join(bench.dir, "xdg", "kinetren")
    for name in ("telemetry-journal.log", "trace"):
        src = os.path.join(data, name)
        dst = os.path.join(scen_out, "stand-" + name)
        try:
            if os.path.isdir(src):
                shutil.copytree(src, dst, dirs_exist_ok=True)
            elif os.path.exists(src):
                shutil.copy2(src, dst)
        except OSError:
            pass


def run_scenario(name, scen_out, env):
    """Run one scenario: its lines go to the worker's stream AND into its folder (`said.txt`), so
    a red try keeps what it said next to its screenshots."""
    with open(os.path.join(scen_out, "said.txt"), "w", encoding="utf-8") as said:
        proc = subprocess.Popen(
            [sys.executable, "-u", os.path.join(HERE, f"{name}.py"), scen_out],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        for line in proc.stdout:
            sys.stdout.write(line)
            sys.stdout.flush()
            said.write(line)
        return proc.wait()


def main():
    display, out = sys.argv[1], os.path.abspath(sys.argv[2])
    names = sys.argv[3:]
    os.makedirs(out, exist_ok=True)
    verdicts = os.path.join(out, "verdicts")
    os.makedirs(verdicts, exist_ok=True)
    fail = 0
    screen = Screen(display, out) if needs_display(names) else contextlib.nullcontext()
    with screen:
        bench = Bench(out, display)
        try:
            for name in names:
                own = wants_own_process(name)
                scen_out = os.path.join(out, name)
                fresh_folder(scen_out, retry=os.environ.get("KT_LIVE_TRY") == "2")
                env = dict(os.environ)
                if own:
                    # two kinetren windows on one screen — that is aiming at someone else's
                    bench.stop()
                    env.pop("KT_LIVE_BENCH", None)
                    # storage — its own, and of a scenario with its own process:
                    # a neighbor's working place has no right to change the verdict
                    env["KT_USER_STORE_DIR"] = os.path.join(scen_out, "store")
                    env["XDG_DATA_HOME"] = os.path.join(scen_out, "xdg")
                else:
                    bench.ensure()
                    env["KT_LIVE_BENCH"] = bench.dir
                    env["KT_AUTOSAVE_SECS"] = "600"
                print(f"== {name} ==", flush=True)
                started = time.time()
                rc = run_scenario(name, scen_out, env)
                # SCENARIO COST — INTO THE SHARED TABLE: the next run uses it to
                # spread scenarios across workers (balance.py). Without it
                # one worker gets the longest scenario and holds the whole
                # run while the others have already finished.
                try:
                    with open(os.path.join(out, "times.txt"), "a") as f:
                        f.write(f"{name}\t{time.time() - started:.1f}\n")
                except OSError:
                    pass
                ok = rc == 0
                if not ok and not own:
                    keep_stand_evidence(bench, scen_out)
                    keep_channel(bench.chan, scen_out)
                with open(os.path.join(verdicts, name), "w") as f:
                    f.write("ok" if ok else "fail")
                if ok:
                    print("   ok", flush=True)
                else:
                    print(f"   FAILURE (screenshots: {scen_out})", flush=True)
                    fail = 1
        finally:
            bench.stop()
    return fail


if __name__ == "__main__":
    sys.exit(main())
