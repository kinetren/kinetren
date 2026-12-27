#!/usr/bin/env python3
"""Live scenario idle-cpu: the program at rest costs nothing, and this is measured.

The owner's words are in `docs/ktprompts/kkt-26.11.07.txt`, items E1-E4. The project is ours (`kt-cli showcase --heavy`): ten releases of
a composition with Slowed, VHS Tape and Camera ISP over each, and a dense edit under them. The
verdict is the WORK the program counts, not percent: this machine rasterizes in software, so a
frame looks expensive here and nowhere else. `<dump>.load.json` carries the counters, because at
rest no frame writes the geometry dump.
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

# The limit IS the check here: a project that has not gone quiet by then never will.
QUIET_LIMIT_S = 300.0
QUIET_S = 3.0
# what a pointer passing over static things must not cause at all
NOT_ON_HOVER = (
    "composites", "device_submits", "decode_requests", "decoded", "thumb_orders", "fx_thumbs",
    "reel_jobs", "prefetch_passes", "model_edits", "project_swaps", "engine_builds", "sched_jobs",
)
# a live instrument's own sampling frames (t4602: it moves only with what it shows): the watch
# samples twice a second and its shown values' jitter asks those frames — they are the
# instrument's design, not the program's rest cost. The WORK rows (decode, compose, edit,
# orders) stay judged; only these stand aside while the instrument's window is open.
INSTRUMENT_FRAMES = (
    "ui_frames", "event_passes", "frames_compared", "compare_ns", "painted_late", "painted_partial",
    "painted_quad", "painted_differs", "painted_other", "painted_delta", "painted_touched",
    "damage_px", "damage_rects",
)
# input-without-work: a thread holding this share of a core while no counter moves is work nobody
# counts (the owner's report: "at rest" at 196 %, prefetch and the audio render rebuilding the
# engine on every mouse move). Processor ticks, not counters, are the measure here.
ENGINE_THREADS = ("prefetch", "audio-render")
ENGINE_LIMIT_PERCENT = 5.0
UNCOUNTED_PERCENT = 10.0


def trace_written(app, meter, out):
    """The trace's size once every record taken so far is in the file (found-defects 1172): its writer is a lowered
    thread, and on a loaded machine it wrote records of before a window inside it, which read as recording at rest."""
    caught_up = lambda: meter.read().get("trace_unwritten", 0) == 0  # noqa: E731
    app.until(caught_up, timeout=QUIET_LIMIT_S)
    if not caught_up():
        raise Failure(f"the trace's writer did not catch up in {QUIET_LIMIT_S:.0f} s")
    return trace_bytes(out)


def trace_bytes(out):
    """What the structured trace holds on disk (structured-telemetry): at rest it must not grow."""
    d = os.path.join(out, "xdg", "kinetren", "trace")
    try:
        return sum(os.path.getsize(os.path.join(d, f)) for f in os.listdir(d))
    except OSError:
        return 0


# one-scheduler: the threads that must not wake at all on a settled pause (the load watch keeps its
# bench sampling under KT_GEOM_DUMP, so it is not among them)
NO_WAKE_THREADS = (
    "prefetch", "audio-render", "engine-build", "sched-", "index-service", "media-watchdog", "thumbs",
    "fxthumbs", "kt-posters", "preview-compose", "trace-writer",
)
# the sound output (kept-mix-settle D5, found-defects 274): its thread opens the device on Play and
# pauses it a second after the play stopped (play-start-and-prefetch D6: the next Play resumes it
# instead of opening), so on a pause after a play neither it nor what the device brings into the
# process (cpal's ALSA worker, PipeWire's data loop) wakes; before, the open device woke ~24 and ~48
# times a second handing out silence
AUDIO_THREADS = ("audio-output", "audio-wall", "cpal_alsa_out", "pw-data-loop", "alsa-pipewire")
# the play's cadence is 16 ms (`repaint_delay`): ~62 frames a second, and a frame the input asks between two
PLAY_FPS_MAX = 75
# the sound server client's protocol loop: it answers the server's broadcasts to every client
SERVER_CLIENT = "alsa-pipewire"


def sound_stands(pid, window=0.5):
    """No thread of the sound output woke over `window` seconds (a paused or closed device)."""
    def sound(tw):
        return {k: v for k, v in tw.items() if k.split("#")[0].startswith(AUDIO_THREADS) and not k.startswith(SERVER_CLIENT)}
    a = sound(thread_wakes(pid))
    kt_live._poll(window)
    b = sound(thread_wakes(pid))
    return all(b[k] == a.get(k, b[k]) for k in b)


def device_measured(pid):
    """Which sound device the program opened, by the threads it brought (spec-engine C1): the stand's wall-clock
    one (`audio-wall`, found-defects 1176) or the system's (cpal's ALSA worker, PipeWire's loop). A report of the
    pause after a play names it, so a run on the wall device is not read as the real device's measure."""
    names = {k.split("#")[0] for k in thread_wakes(pid)}
    if any(n.startswith("audio-wall") for n in names):
        return "wall"
    if any(n.startswith(("cpal_alsa_out", "pw-data-loop", "alsa-pipewire")) for n in names):
        return "system"
    return "none"


def editor_pid(app):
    """The editor process: the child of the supervisor this scenario started."""
    p = app.proc.pid
    try:
        kids = open(f"/proc/{p}/task/{p}/children").read().split()
    except OSError:
        return p
    return int(kids[0]) if kids else p


def thread_wakes(pid):
    """Context switches per thread name: a timer at rest shows here whatever the counters say."""
    out = {}
    for t in os.listdir(f"/proc/{pid}/task"):
        try:
            name = open(f"/proc/{pid}/task/{t}/comm").read().strip()
            st = open(f"/proc/{pid}/task/{t}/status").read()
        except OSError:
            continue
        n = sum(int(l.split(":")[1]) for l in st.splitlines() if "ctxt_switches" in l)
        out[f"{name}#{t}"] = n
    return out


class Meter:
    def __init__(self, app):
        self.app = app
        self.path = app.geom_path + ".load.json"

    def read(self):
        deadline = time.time() + 10.0
        while time.time() < deadline:
            try:
                with open(self.path) as f:
                    return json.load(f)
            except (OSError, ValueError):
                kt_live._poll(0.05)
        raise Failure("the load watch wrote no counters")

    def over(self, seconds, act=None):
        """Work and processor over `seconds`, with `act` running."""
        a, t0 = self.read(), time.time()
        while time.time() - t0 < seconds:
            if act:
                act()
            else:
                kt_live._poll(0.05)
        # the watch writes four times a second: the last counts must be in
        kt_live._poll(0.3)
        b = self.read()
        dt = time.time() - t0
        work = {k: b["work"][k] - a["work"].get(k, 0) for k in b["work"]}
        ticks = sum(b["ticks"].values()) - sum(a["ticks"].values())
        # per thread group, percent of one core (100 ticks a second)
        self.threads = {
            k: (v - a["ticks"].get(k, 0)) / dt for k, v in b["ticks"].items() if v > a["ticks"].get(k, 0)
        }
        # the UI frames' cost by stage over the window (ui-frame-cost), ms a frame: where a hover's pass goes
        fa, fb = a.get("frame", {}), b.get("frame", {})
        n = fb.get("frames", 0) - fa.get("frames", 0)
        self.stages = {
            k: round((v - fa.get("ns", {}).get(k, 0)) / 1e6 / n, 2) for k, v in fb.get("ns", {}).items()
        } if n > 0 else {}
        return {k: v for k, v in work.items() if v}, ticks / dt

    def engine_busy(self):
        """The engine threads' share of a core over the last `over`, those above the limit."""
        return {k: round(v) for k, v in self.threads.items() if k in ENGINE_THREADS and v > ENGINE_LIMIT_PERCENT}

    def uncounted(self, work):
        """A busy thread with every counter still: never rest."""
        if work:
            return {}
        return {k: round(v) for k, v in self.threads.items() if k != "load-watch" and v >= UNCOUNTED_PERCENT}


# the live bench's own threads: they answer the scenario, not the program's work
BENCH_THREADS = ("load-watch", "live-ctl", "geom-dump")
# what a thread at rest may take while the quiet is judged: below the "pause at 2 % of a core"
QUIET_PERCENT = 5.0


def wakes(app):
    """What asked for the frames that read no input so far: {"file:line": count} (the dump's
    `rest_wakes`, the bench only)."""
    out = {}
    for part in (app.geom().get("rest_wakes") or "").split(", "):
        if "×" in part:
            k, n = part.rsplit("×", 1)
            out[k] = int(n)
    return out


def woke(app, before):
    """The repaint causes of the frames with no input since `before` (a `wakes` reading)."""
    now = wakes(app)
    return {k: n - before.get(k, 0) for k, n in now.items() if n > before.get(k, 0)}


def program_ticks(sample):
    """The program's processor ticks so far, the bench's own threads left out."""
    return sum(v for k, v in sample["ticks"].items() if k not in BENCH_THREADS)


def wait_quiet(meter, step):
    """Everything the opening started is over, and nothing runs: no counter moved AND no thread of
    the program worked for QUIET_S (test-hygiene, found-defects 133/170). A job in flight moves its
    counter only when it ends: on a loaded machine a reel preview or a recheck ran past three still
    seconds, landed in the next window, and that window's "rest" saw its frames."""
    first = meter.read()
    t0, last, since, ticks0 = time.time(), first["work"], time.time(), program_ticks(first)
    while time.time() - t0 < QUIET_LIMIT_S:
        kt_live._poll(0.25)
        sample = meter.read()
        now = sample["work"]
        busy = (program_ticks(sample) - ticks0) / max(time.time() - since, 0.25)
        # the program's own word first (rest-is-said D1): an actor working or with a wake due is no rest; the
        # counters and the processor share stay the check that nothing unregistered runs
        if sample.get("rest") or now != last or busy > QUIET_PERCENT:
            last, since, ticks0 = now, time.time(), program_ticks(sample)
        elif time.time() - since >= QUIET_S:
            print(f"   {step}: quiet after {time.time() - t0:.0f} s")
            return
    raise Failure(f"{step}: still working after {QUIET_LIMIT_S:.0f} s of a pause: {last}, not at rest: {sample.get('rest')}")



def sweep(app, a, b):
    """A pointer going to and fro between two points."""
    state = {"i": 0}

    def act():
        state["i"] += 1
        k = abs((state["i"] % 40) / 20.0 - 1.0)
        app._move(int(a[0] + (b[0] - a[0]) * k), int(a[1] + (b[1] - a[1]) * k))
        kt_live._poll(0.03)

    return act


def main(out):
    require_tools()
    # the autosave clock is not this scenario's subject (found-defects 765): an edit's autosave thirty
    # seconds later fell into the deck panel's hover and was counted as the hover's job — the shared
    # stand runs with the same 600 s
    os.environ.setdefault("KT_AUTOSAVE_SECS", "600")
    sources = fixture_sources(os.path.join(out, "sources"))
    proj = os.path.join(out, "heavy.ktren")
    # KT_LIVE_SHOWCASE: more showcase flags (`--mosh-behind`: an effect in front of a Datamosh on every
    # styled cut, stream-front-on-device), the same verdicts on that project
    more = os.environ.get("KT_LIVE_SHOWCASE", "").split()
    subprocess.run(
        [kt_live.KT_CLI, "showcase", proj, "--sources", sources, "--heavy", "--force", *more],
        check=True, capture_output=True,
    )
    with Live("idle", out, project=proj, own_process=True) as app:
        meter = Meter(app)
        wait_quiet(meter, "after opening")
        app.step("open", "the project is open, nothing touched")
        # a screenshot's wait pokes the stand for a frame: that is the scenario's own work
        wait_quiet(meter, "after the screenshot")

        t0, w0 = trace_written(app, meter, out), wakes(app)
        work, cpu = meter.over(5.0)
        grew = trace_written(app, meter, out) - t0
        print(f"   pause: {work}, {cpu:.0f} % of a core, threads {meter.threads}, trace +{grew} bytes")
        app.expect(not work, f"a pause runs nothing, ran {work}; frames with no input were asked by: {woke(app, w0)}")
        app.expect(grew == 0, f"a pause records nothing in the trace: +{grew} bytes")
        pid = editor_pid(app)
        tw0 = thread_wakes(pid)
        kt_live._poll(5.0)
        tw1 = thread_wakes(pid)
        woken = {k: v - tw0.get(k, 0) for k, v in tw1.items() if v - tw0.get(k, 0) > 0}
        print(f"   pause, 5 s: threads that woke {woken}")
        ours = {k: v for k, v in woken.items() if k.split("#")[0].startswith(NO_WAKE_THREADS)}
        app.expect(not ours, f"a pause wakes our threads on a clock: {ours}")
        app.expect(not meter.uncounted(work), f"a pause holds a thread no counter sees: {meter.uncounted(work)}")

        # auto-ripple armed (ripple-and-trim-modes D7): its red is a static colour and its line stands when its note
        # expires; after that one frame the pause runs nothing. Off again before the rest, which edits nothing it changes
        app.click_probe("tb.auto_ripple", "the auto-ripple button")
        wait_quiet(meter, "after arming auto-ripple")
        app.step("ripple-armed", "auto-ripple armed: the selection outline and the playhead red, the status line says it")
        wait_quiet(meter, "after the armed screenshot")
        work, cpu = meter.over(5.0)
        print(f"   pause, auto-ripple armed: {work}, {cpu:.0f} % of a core")
        app.expect(not work, f"armed, a pause runs nothing, ran {work}")
        for _ in range(3):
            app.click_probe("tb.auto_ripple", "the auto-ripple button")
        wait_quiet(meter, "after turning auto-ripple off")


        # a play, then a pause: the device closes after its rest and nothing of the sound wakes
        h0 = app.playhead()
        app.key("space")
        app.until(lambda: app.playing(), timeout=10.0)
        # while playing the UI draws at the play's cadence and no faster (found-defects 1177): a wake per composed
        # picture, an ease or a texture upload lands on the next frame of the 16 ms cadence instead of one of its own.
        # Within the second the play lasts anyway: a longer play moved the playhead off the composition the steps below aim at.
        # On a screen with no vsync this was ~110 frames a second at a normal load and ~460 under a full live run
        # two dumps of the load watch (written four times a second) 0.75 s apart, read raw: `Meter.over` settles 0.3 s
        a, t0 = meter.read(), time.time()
        kt_live._poll(0.75)
        b, dt = meter.read(), time.time() - t0
        c0, c1 = a.get("ui_causes", {}), b.get("ui_causes", {})
        causes = sorted(((k, v - c0.get(k, 0)) for k, v in c1.items() if v > c0.get(k, 0)), key=lambda kv: -kv[1])
        fps = (b["work"].get("ui_frames", 0) - a["work"].get("ui_frames", 0)) / dt
        wps = (b["work"].get("ui_wakes", 0) - a["work"].get("ui_wakes", 0)) / dt
        # the preview's own rate beside it, not judged: a UI at the cadence over a preview that lags is visible here
        print(f"   playing: {fps:.0f} UI frames a second, preview {app.geom().get('vfps', 0):.0f} vfps, {wps:.0f} wakes a second; asked by {causes[:6]}")
        app.expect(app.playing(), "the play stopped while its frames were counted")
        app.expect(fps <= PLAY_FPS_MAX, f"while playing the UI drew {fps:.0f} frames a second, above the cadence's {PLAY_FPS_MAX}")
        app.wait_playhead(lambda t: abs(t - h0) > 90_000, "the play sounds a second", timeout=30.0)
        app.key("space")
        app.until(lambda: not app.playing(), timeout=10.0)
        app.step("played", "played a moment and paused: the sound device pauses after a second")
        device = device_measured(pid)
        asked = "system" if os.environ.get("KT_LIVE_REAL_AUDIO") else "wall"
        print(f"   sound device measured: {device} (asked: {asked})")
        app.expect(device == asked, f"the play opened the {device} sound device, the run asked for the {asked} one")
        # the device pauses a second after the pause: the program says when it did (its callbacks seen
        # to stand), and only then is the sound judged — a quiet half second under load came before the
        # pause, and the pause's own wakes landed in the measure (found-defects 764)
        app.expect(app.until(lambda: app.geom().get("sound_paused") is True, timeout=30.0), "the sound device paused at rest")
        app.until(lambda: sound_stands(pid), timeout=10.0)
        wait_quiet(meter, "after the play")
        tw0 = thread_wakes(pid)
        cb0 = app.geom().get("sound_callbacks", 0)
        kt_live._poll(5.0)
        tw1 = thread_wakes(pid)
        cb1 = app.geom().get("sound_callbacks", 0)
        woken = {k: v - tw0.get(k, 0) for k, v in tw1.items() if v - tw0.get(k, 0) > 0}
        print(f"   pause after a play, 5 s: threads that woke {woken}, device callbacks {cb1 - cb0}")
        # the sound's threads only: the engine's are judged on the pause above, and right after a
        # play under load a late composite or a trace flush may still land once. The sound server's
        # client loop (`alsa-pipewire`) is not ours: it wakes for what the server tells every client —
        # another program's stream opening on the same server (found-defects 963: a parallel scenario's
        # Play woke it four times) — so the paused stream is judged by its callbacks into the program
        sound = {k: v for k, v in woken.items() if k.split("#")[0].startswith(AUDIO_THREADS) and not k.startswith(SERVER_CLIENT)}
        app.expect(not sound and cb1 == cb0, f"a pause after a play wakes the sound: {sound}, callbacks {cb1 - cb0}")

        g = app.geom()
        win = kt_live.geometry()
        cx, cy = app.preview_center()
        phases = [
            ("preview", (cx - 90, cy - 50), (cx + 90, cy + 50)),
            ("status bar", (win["x"] + 900, win["y"] + win["h"] - 6), (win["x"] + 1300, win["y"] + win["h"] - 6)),
        ]
        # the release of the composition under the playhead, as the project sets it
        x_reel = app.x_at(g["playhead"])
        y_reel = app.lane_y("video", 0, frac=0.6)
        # within one tiny event of this dense edit: crossing an edge is a change, and is paid
        phases.append(("composition", (x_reel - 2, y_reel), (x_reel + 2, y_reel)))
        for name, a, b in phases:
            app.step(f"hover-{name.replace(' ', '-')}", f"the pointer goes over the {name}")
            t0 = trace_bytes(out)
            work, cpu = meter.over(3.0, sweep(app, a, b))
            # on a loaded machine the program can stand a whole sweep in one frame (test-hygiene):
            # sweep on until frames have seen the pointer, as a person goes on moving it
            deadline = time.time() + kt_live.stretched(30.0)
            while not work.get("ui_frames", 0) and time.time() < deadline:
                work, cpu = meter.over(3.0, sweep(app, a, b))
            frames = work.get("ui_frames", 0)
            # printed: the load watch's busy seconds (the UI frames counted) go into the journal and
            # the trace once a second; no frame of the pointer is recorded
            print(f"   over the {name}: {work}, {cpu:.0f} % of a core, trace +{trace_bytes(out) - t0} bytes, threads {meter.threads}, ms a frame {meter.stages}")
            app.expect(frames > 0, f"over the {name}: no frame saw the pointer, so this proves nothing")
            bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
            app.expect(not bad, f"over the {name}: a static hover caused {bad}")
            # printed, not judged: a frame with no input after each hover frame still lays the
            # events out, about every second frame. The limit is hover-static-load's to set.
            print(f"   over the {name}: {work.get('event_passes', 0)} event passes in {frames} frames")
            # the moves still queued are read by the next frames: a frame drawn after the sweep has
            # read them all, or the "rest" below sees the backlog's frames (test-hygiene: 14 of 17)
            app.wait_frame(2, what=f"a frame after the sweep over the {name}", soft=True)
            wait_quiet(meter, f"after the {name}")
            w0 = wakes(app)
            work, cpu = meter.over(2.0)
            app.expect(not work, f"after the {name}: rest again, ran {work}; frames with no input were asked by: {woke(app, w0)}")

        # its effects: the chain of Slowed, VHS Tape and Camera ISP in the window
        app.click(x_reel, y_reel)
        app.right_click(x_reel, y_reel)
        app.click_probe("tl.fx", "item “Effects…” of the event")
        app.step("fx-open", "the effects window of the composition is open")
        wait_quiet(meter, "with the effects window open")
        t0 = trace_written(app, meter, out)
        work, cpu = meter.over(5.0)
        grew = trace_written(app, meter, out) - t0
        print(f"   effects window, pause: {work}, {cpu:.0f} % of a core, trace +{grew} bytes")
        app.expect(not work, f"an open effects window runs nothing, ran {work}")
        app.expect(grew == 0, f"an open effects window records nothing in the trace: +{grew} bytes")
        r = app._probe_rect("win.fx")
        app.expect(r is not None, "the effects window published its rectangle")
        x0, y0 = win["x"] + int(r["x"]) + 40, win["y"] + int(r["y"]) + 60
        work, cpu = meter.over(3.0, sweep(app, (x0, y0), (x0 + 160, y0 + 100)))
        print(f"   over the effects window: {work}, {cpu:.0f} % of a core, threads {meter.threads}, ms a frame {meter.stages}")
        bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
        app.expect(not bad, f"over the effects window: a static hover caused {bad}")
        app.step("fx-hover", "the pointer went over the window, the program is at rest again")

        # input-without-work (kkt-26.11.07b G5, G7): the VHS Tape device panel selected, a number
        # at the floor its f32 row cannot hold (-80 % is -0.800000012), the pointer moving. Each
        # move was an edit and a rebuild of the whole engine on the owner's project.
        deck = None
        for i in range(6):
            if not app.has_probe(f"fx.slot.{i}", tries=2):
                break
            app.click_probe(f"fx.slot.{i}", f"slot {i} of the chain")
            if app.has_probe("deck.standard.0", tries=3):
                deck = i
                break
        app.expect(deck is not None, "the chain has a VHS Tape slot whose deck face draws")
        if deck is not None:
            app.step("fx-deck", "VHS Tape is selected: the deck face and its grid")
            # the field lies under the fold of the window's scrolling body: a rectangle published
            # there is not on screen, and a drag at it lands on the timeline
            r = None
            for _ in range(15):
                r, done, w = app._probe_rect("dark_clip"), app._probe_rect("fx.done"), app._probe_rect("win.fx")
                if r is None or done is None or w is None:
                    break
                if r["y"] > w["y"] + 30 and r["y"] + r["h"] < done["y"] - 4:
                    break
                ticks = 2 if r["y"] + r["h"] >= done["y"] - 4 else -2
                app.wheel(win["x"] + int(w["x"] + w["w"] / 2), win["y"] + int(w["y"] + w["h"] / 2), ticks)
                r = None
            app.expect(r is not None, "the dark clip field scrolls into view, above the window's action row")
            if r is not None:
                fx = win["x"] + int(r["x"] + r["w"] / 2)
                fy = win["y"] + int(r["y"] + r["h"] / 2)
                edits = meter.read()["work"].get("model_edits", 0)
                # a real drag far to the left: the field stops at its floor
                app.drag(fx, fy, max(win["x"] + 5, fx - 420), fy, steps=8)
                app.until(lambda: meter.read()["work"].get("model_edits", 0) > edits, timeout=10.0)
                app.expect(meter.read()["work"].get("model_edits", 0) > edits, "the drag on the dark clip field was an edit")
                app.step("fx-floor", "the dark clip is dragged to its floor, -80 %")
                wait_quiet(meter, "after the drag")
                gx, gy = win["x"] + int(r["x"]) - 150, win["y"] + int(r["y"]) - 120
                work, cpu = meter.over(4.0, sweep(app, (gx, gy), (gx + 220, gy + 160)))
                print(f"   over the deck panel at the floor: {work}, {cpu:.0f} % of a core, threads {meter.threads}, ms a frame {meter.stages}")
                bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
                app.expect(work.get("ui_frames", 0) > 0, "over the deck panel: no frame saw the pointer")
                app.expect(not bad, f"over the deck panel: a static hover caused {bad}")
                app.expect(not meter.engine_busy(), f"over the deck panel: the engine threads worked {meter.engine_busy()} % of a core")
                app.step("fx-deck-hover", "the pointer went over the deck panel, the engine stayed asleep")
        # chroma-key-upgrade: a key at the end of this chain with its Status in the Viewer. The view is
        # one more pass of a frame that stands: at rest nothing runs, over the window and the preview
        # nothing a hover must not
        slots = [f["param"] for f in app.geom()["fields"] if f["param"].startswith("fx.slot.")]
        # the deck phase left the body scrolled down: its head is brought back
        for _ in range(15):
            add, w = app._probe_rect("fxreg.add"), app._probe_rect("win.fx")
            if add is None or w is None or add["y"] > w["y"] + 20:
                break
            app.wheel(win["x"] + int(w["x"] + w["w"] / 2), win["y"] + int(w["y"] + w["h"] / 2), -3)
        if app.click_probe("fxreg.add", "the picker button"):
            for ch in "green":
                app.key(ch)
            app.until(lambda: app.has_probe("fxreg.tpl.greenscreen", tries=1))
            app.click_probe("fxreg.tpl.greenscreen", "the Greenscreen cell")
            app.expect(app.has_probe("fx.key.analyze"), "the key's form is drawn")
            key = None
            for f in app.geom()["fields"]:
                if f["param"].startswith("fx.slot.") and f["param"] not in slots:
                    key = f
            app.expect(key is not None, "the key's node is drawn")
            if key is not None:
                app.click(win["x"] + int(key["x"] + key["w"] / 2), win["y"] + int(key["y"] + key["h"] / 2), mods=("ctrl", "shift"))
            app.click_probe("preview.viewer.view.status", "Status")
            # the composite of the view comes first: the screenshot is of the matte, not of the frame before
            wait_quiet(meter, "with the key's Status shown")
            app.step("key-status", "a key on the heavy composition, its Status in the Viewer")
            wait_quiet(meter, "after the screenshot of the Status")
            work, cpu = meter.over(5.0)
            print(f"   the key's Status, pause: {work}, {cpu:.0f} % of a core")
            app.expect(not work, f"the key's Status on a pause runs nothing, ran {work}")
            for name, a, b in [
                ("effects window", (x0, y0), (x0 + 160, y0 + 100)),
                ("preview", (cx - 90, cy - 50), (cx + 90, cy + 50)),
            ]:
                work, cpu = meter.over(3.0, sweep(app, a, b))
                print(f"   over the {name} with the key's Status: {work}, {cpu:.0f} % of a core")
                app.expect(work.get("ui_frames", 0) > 0, f"over the {name} with the key's Status: no frame saw the pointer")
                bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
                app.expect(not bad, f"over the {name} with the key's Status: a static hover caused {bad}")
                app.wait_frame(2, what=f"a frame after the sweep over the {name}", soft=True)
                wait_quiet(meter, f"after the {name} with the key's Status")
            app.step("key-hover", "the pointer went over the window and the preview, the program is at rest again")
            app.key("Escape")
            app.expect(app.wait_gone("preview.viewer"), "Esc ended the Viewer")
        # preview-canvas-and-gizmos 3.2: the preview zoomed out to 33 % with a Twirl's handles over it, on a pause:
        # the zoom draws the presented picture scaled and composes nothing, a hover over it neither
        if app.click_probe("fxreg.add", "the picker button"):
            for ch in "twirl":
                app.key(ch)
            if app.until(lambda: app.has_probe("fxreg.tpl.twirl", tries=1), timeout=10.0):
                app.click_probe("fxreg.tpl.twirl", "the Twirl cell")
            app.expect(app.has_probe("fx.handle.angle.angle"), "the Twirl's dial stands on the preview")
            # the effects window covers the whole body above the timeline — the preview is not
            # visible behind it, and the zoom's button draws only where the pointer is over the
            # PREVIEW (viewer_corner's gate is occlusion-aware): the walk of found-defects 1488
            # read three reds here on a quiet machine because the preview's phases ran behind
            # the window. Done closes it; the Twirl stays on the event, its dial draws on the
            # preview that now shows.
            app.click_probe("fx.done", "Done")
            app.settle()
            # the button stands while the pointer is over the preview
            app.hover(cx, cy)
            app.expect(app.has_probe("preview.zoom"), "the zoom's button stands at the preview's corner")
            # the same place at Fit first: what the pointer resting there costs without the zoom
            wait_quiet(meter, "with a Twirl at Fit")
            w0 = wakes(app)
            work, cpu = meter.over(5.0)
            print(f"   preview at Fit with a Twirl selected, pause: {work}, {cpu:.0f} % of a core; asked by {woke(app, w0)}")
            if app.click_probe("preview.zoom", "the preview's zoom button") and app.has_probe("preview.zoom.33"):
                app.click_probe("preview.zoom.33", "the 33 % item")
            # asked before the quiet: a probe pokes the program, and its frames would land in the measure
            app.expect(app.has_probe("preview.zoom"), "at 33 % the zoom's button stays")
            wait_quiet(meter, "with the preview at 33 %")
            app.step("zoom-33", "the heavy composition at 33 %, grey around it, the Twirl's ring and dial over it")
            wait_quiet(meter, "after the screenshot at 33 %")
            w0 = wakes(app)
            work, cpu = meter.over(5.0)
            print(f"   preview at 33 % with a Twirl selected, pause: {work}, {cpu:.0f} % of a core")
            app.expect(not work, f"a zoomed preview on a pause runs nothing, ran {work}; frames with no input were asked by: {woke(app, w0)}")
            work, cpu = meter.over(3.0, sweep(app, (cx - 200, cy - 60), (cx + 200, cy + 60)))
            print(f"   over the preview at 33 %: {work}, {cpu:.0f} % of a core")
            app.expect(work.get("ui_frames", 0) > 0, "over the preview at 33 %: no frame saw the pointer")
            bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
            app.expect(not bad, f"over the preview at 33 %: a static hover caused {bad}")
            app.wait_frame(2, what="a frame after the sweep over the zoomed preview", soft=True)
            wait_quiet(meter, "after the zoomed preview")
            app.key("shift+0")
            app.settle()
        app.key("Escape")
        app.settle()
        # the TRACK window of the first video track (track-device-sound: a video track and its sound
        # track in one graph) stands open on the heavy project: at rest it runs nothing, a hover
        # over its graph causes nothing a hover must not
        if app.click_probe("track.v1.fx", "the FX badge of Video 1"):
            app.expect(app.has_probe("track.name"), "the track window opened")
            app.step("track-open", "the track window of Video 1 is open on the heavy project")
            wait_quiet(meter, "with the track window open")
            work, cpu = meter.over(5.0)
            print(f"   track window, pause: {work}, {cpu:.0f} % of a core")
            app.expect(not work, f"an open track window runs nothing, ran {work}")
            g = app._probe_rect("fx.graph")
            if g is not None:
                x0, y0 = win["x"] + int(g["x"]) + 20, win["y"] + int(g["y"]) + 20
                work, cpu = meter.over(3.0, sweep(app, (x0, y0), (x0 + 160, y0 + 40)))
                print(f"   over the track window's graph: {work}, {cpu:.0f} % of a core")
                bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
                app.expect(not bad, f"over the track window: a static hover caused {bad}")
            app.step("track-hover", "the pointer went over the track graph, the program is at rest again")
            app.click_probe("track.close", "close the track window")
            app.settle()
        # the class walk of found-defects 847 (hover-rest-2): the other places that stand open at rest — the media
        # the parked pointer's pending looks converge (found-defects 1488b's instrument): the
        # floating bar's hover fade runs on the FIRST frame after the pointer arrives — a
        # teleport parks it in a frameless gap and the watch's next sample starts the ease
        # late, in whatever window comes next. Two pixels of motion start it now; the waits
        # below hold until a second passes with no asker, and the zero measure reads true rest.
        def wait_train_done(label):
            for _ in range(30):
                a = meter.read()
                kt_live._poll(1.0)
                b = meter.read()
                c0, c1 = a.get("ui_causes", {}), b.get("ui_causes", {})
                causes = sorted(((k, v - c0.get(k, 0)) for k, v in c1.items() if v > c0.get(k, 0)), key=lambda kv: -kv[1])
                if not causes:
                    return
                print(f"   {label}: the park's looks still converge, asked by {causes[:6]}")

        # bin, the render dialog, Diagnostics — on the same heavy project, at rest and under a slow hover
        def rest_and_hover(name, r, allowed=()):
            park_causes = meter.read().get("ui_causes", {})
            sweep(app, (win["x"] + 300, win["y"] + 300), (win["x"] + 302, win["y"] + 300))
            wait_train_done(f"with {name}")
            wait_quiet(meter, f"with {name}")
            work, cpu = meter.over(3.0)
            print(f"   {name}, pause: {work}, {cpu:.0f} % of a core, threads {meter.threads}")
            # the open instrument's own sampling frames stand aside (t4602); the work rows are judged
            judged = {k: v for k, v in work.items() if k not in INSTRUMENT_FRAMES} if name == "Diagnostics" else work
            app.expect(not judged, f"{name} at rest runs nothing, ran {work}")
            # the park train's askers, named (found-defects 1488b's instrument): two load-watch
            # dumps from the park's start to the measure's end, their ui_causes diffed — the call
            # sites that asked the frames of a window the zero budget called empty
            now_causes = meter.read().get("ui_causes", {})
            causes = sorted(((k, v - park_causes.get(k, 0)) for k, v in now_causes.items() if v > park_causes.get(k, 0)),
                            key=lambda kv: -kv[1])
            print(f"   the park train's askers so far: {causes[:8]}")
            x0, y0 = win["x"] + int(r["x"] + 20), win["y"] + int(r["y"] + 30)
            x1, y1 = win["x"] + int(r["x"] + r["w"] - 20), win["y"] + int(r["y"] + r["h"] - 20)
            work, cpu = meter.over(4.0, sweep(app, (x0, y0), (x1, y1)))
            print(f"   over {name}: {work}, {cpu:.0f} % of a core, threads {meter.threads}, ms a frame {meter.stages}")
            bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER and k not in allowed}
            app.expect(not bad, f"over {name}: a static hover caused {bad}")
            app.wait_frame(2, what=f"a frame after the sweep over {name}", soft=True)

        # the cards only (the column's rectangle reaches the timeline): a card under the pointer SCRUBS its file — its
        # picture and timecode follow the pointer and a thumbnail is ordered (bin_panel, F-MED-008), so that hover is
        # not of a static place and its orders are the feature's
        b_ = app.geom()["bin"]
        rest_and_hover("the media bin's cards", {"x": b_["left"], "y": b_["top"], "w": b_["right"] - b_["left"], "h": min(260, b_["bottom"] - b_["top"])},
                       allowed=("thumb_orders", "sched_jobs"))
        app.step("bin-hover", "the pointer went over the media bin, the program is at rest again")
        if app.click_probe("menu.file", "the File menu") and app.click_probe("file.render", "File → Render…"):
            app.expect(app.has_probe("win.render"), "the render dialog opened")
            rest_and_hover("the render dialog", app._probe_rect("win.render"))
            app.step("render-hover", "the pointer went over the render dialog, the program is at rest again")
            app.key("Escape")
            app.settle()
        # the one click that hands the proof over: the trace folder (load-report-into-trace), whose
        # run already names the machine; no load-report.txt is written any more
        # a 1440-point window keeps the gauge under the toolbar's "more" button
        if not app.has_probe("tb.diag", tries=2):
            app.click_probe("tb.more", "the toolbar's more button")
        app.click_probe("tb.diag", "the Diagnostics button")
        app.expect(app.has_probe("diag.trace_folder"), "Diagnostics opened with the load section")
        if app.has_probe("win.diag"):
            # a live instrument moves only with what it shows (hover-rest-2): open on a still program it stands still
            rest_and_hover("Diagnostics", app._probe_rect("win.diag"))
            app.step("diag-hover", "the pointer went over Diagnostics, the program is at rest again")
        app.click_probe("diag.trace_folder", "the trace folder button")
        data = os.path.join(out, "xdg", "kinetren")
        trace = os.path.join(data, "trace")

        def machine():
            if not os.path.isdir(trace):
                return ""
            r = subprocess.run([kt_live.KT_CLI, "trace", trace, "machine"], capture_output=True, text=True, timeout=60)
            return r.stdout

        app.until(lambda: "power:" in machine(), timeout=20.0)
        facts = machine()
        print("   trace machine:\n" + "\n".join("     " + l for l in facts.splitlines()))
        app.expect("adapter.0:" in facts and "monitors:" in facts and "power:" in facts and "clock:" in facts,
                   "the trace names every adapter, the monitors' cards, the power choice and the clock")
        app.expect(not os.path.exists(os.path.join(data, "load-report.txt")), "no load-report.txt is written")
        opened = os.path.join(out, "opened.txt")

        def asked():
            return open(opened).read().split("\n") if os.path.exists(opened) else []
        # the folder is opened off the UI thread: its answer is read once it came (found-defects 1172, a loaded machine)
        app.until(lambda: os.path.join(data, "trace") in asked(), timeout=30.0)
        app.expect(os.path.join(data, "trace") in asked(), f"the button asked to open the trace folder: {asked()}")
        app.step("trace-folder", "Diagnostics shows the load; its button opens the trace folder, whose run names the machine")
        # Diagnostics closes before the selection's rest measures: it is a LIVE instrument (t4602,
        # its 2 Hz samples ask a frame when a shown value moves) and its open window would drip
        # into every zero budget that follows — the selection's rest is judged without it (the
        # walk of found-defects 1488b: 9 frames of the drip inside a 5 s measure)
        app.key("Escape")
        app.expect(app.wait_gone("win.diag"), "Esc ended Diagnostics")
        app.settle()
        # a large selection (mass-edge-edits 5.5): a click on the first video row and a Shift+click far along it select
        # a run of the dense edit; a pause runs nothing, and a hover over the selection causes nothing a hover must not
        g = app.geom()
        tl, v0, tpp = g["timeline"], int(g["view_start"]), g["ticks_per_px"]
        vy = app.lane_y("video", 0, frac=0.6)
        t_a, t_b = v0 + int(60 * tpp), v0 + int((tl["right"] - tl["left"] - 60) * tpp)
        park_causes = meter.read().get("ui_causes", {})
        app.click(app.x_at(t_a), vy)
        app.click(app.x_at(t_b), vy, mods=("shift",))
        app.until(lambda: app.geom().get("selected", 0) >= 5, timeout=20.0)
        n = app.geom().get("selected", 0)
        app.expect(n >= 5, f"the Shift+click selected a run of the first row in view: {n}")
        # the parked pointer's pending looks get their frame now (the floating bar's fade runs on
        # the first frame after a teleport — found-defects 1488b), and the quiet absorbs it
        sweep(app, (app.x_at(t_b) - 4, vy), (app.x_at(t_b) - 2, vy))
        wait_quiet(meter, "after the selection")
        app.step("selected", f"a run of {n} events selected by a click and a Shift+click")
        wait_quiet(meter, "after the selection's screenshot")
        work, cpu = meter.over(5.0)
        print(f"   pause, {n} events selected: {work}, {cpu:.0f} % of a core")
        # the park train's askers, named (found-defects 1488b's instrument): the ui_causes from
        # the park's start to the measure's end, diffed — the call sites that asked the frames
        now_causes = meter.read().get("ui_causes", {})
        causes = sorted(((k, v - park_causes.get(k, 0)) for k, v in now_causes.items() if v > park_causes.get(k, 0)),
                        key=lambda kv: -kv[1])
        print(f"   the park train's askers: {causes[:8]}")
        app.expect(not work, f"a pause with a large selection runs nothing, ran {work}")
        a, b = (app.x_at(t_a + int(150 * tpp)), vy), (app.x_at(t_a + int(350 * tpp)), vy)
        work, cpu = meter.over(3.0, sweep(app, a, b))
        bad = {k: v for k, v in work.items() if k in NOT_ON_HOVER}
        print(f"   over the selection: {work}, {cpu:.0f} % of a core, {work.get('event_passes', 0)} event passes")
        app.expect(not bad, f"over a large selection: a static hover caused {bad}")
        return app.done()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
