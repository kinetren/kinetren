#!/usr/bin/env bash
# Live check in a VIRTUAL screen (R.27, parallel run and stand — R.68).
#
# Previously the “live check” was manual: launch the window, move the mouse around, look at
# the screenshot. It was not reproducible, required a free screen (if the session was locked,
# there was nothing to check with) and was not fit for regression. Here it is the same thing, but
# in Xvfb: the real kt-app binary, a real X server, real XTest events
# and real wgpu (software rendering) — unlike the harness tests, which run
# egui without a window.
#
# From R.68 scenarios are handed out to WORKERS (owner’s decision: “Yes, with a load limit
# and auto-restart of the red one”). Each worker has its own Xvfb, its own
# user storage and one live kt-app — a stand in which the projects of
# scenarios are opened one after another (scripts/live/worker.py). The ban of R.59 §468
# (“live scenarios are not run in two streams”) is lifted together with its reason:
# a red scenario is automatically re-run ALONE, and only
# a second failure counts as red.
#
#     ./scripts/live-check.sh                # all scenarios
#     ./scripts/live-check.sh fade forms     # only the named ones
#     KT_LIVE_WORKERS=1 ./scripts/live-check.sh   # strictly one by one, no re-runs
#
# Screenshots and logs — target/live-out/<scenario>/, emptied before each run; a lone retry keeps
# the red first try in target/live-out/<scenario>/first-try/ (test-hygiene).
# inside the machine's memory bound (found-defects 849): the script runs itself again through heavy.sh, in the user
# slice whose ceiling the OOM killer keeps to, so a run beside other sessions cannot take the desktop down
[ -n "${KT_HEAVY_INSIDE:-}" ] || exec "$(dirname "$0")/heavy.sh" "$0" "$@"
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# RUN DIRECTORY — overridable (R.68): the guards t801/t802 run
# live-check during a workshop run, and it cleans the verdict directory —
# so a foreign RUNNING run lost its verdicts, declaring everything red.
out="${KT_LIVE_OUT:-$root/target/live-out}"
scenarios_dir="$root/scripts/live"
# A FREE DISPLAY, not a fixed one (test-stability). Two sessions' runs on one number clicked into
# each other's windows, and 13 scenarios went "red twice" with a foreign title in the screenshots.
# Without KT_LIVE_DISPLAY the run takes the first block of eight numbers from :99 up with no live
# X server, and holds it by a lock for its whole life.
display_free() { # display_free <number>
    local lock="/tmp/.X$1-lock" pid
    [ -e "$lock" ] || return 0
    pid=$(tr -d ' ' < "$lock" 2> /dev/null)
    ! { [ -n "$pid" ] && kill -0 "$pid" 2> /dev/null; }
}
if [ -n "${KT_LIVE_DISPLAY:-}" ]; then
    display_base="${KT_LIVE_DISPLAY#:}"
else
    display_base=99
    while :; do
        free=1
        for ((n = 0; n < 8; n++)); do display_free $((display_base + n)) || free=0; done
        if [ "$free" = 1 ]; then
            command -v flock > /dev/null || break
            exec 9> "${TMPDIR:-/tmp}/kinetren-live-display-$display_base.lock"
            flock -n 9 && break
            exec 9>&-
        fi
        display_base=$((display_base + 8))
    done
fi

if ! command -v Xvfb > /dev/null; then
    echo "no Xvfb: sudo apt install xvfb openbox" >&2
    exit 2
fi
# The program the scenarios drive is built from THIS tree: `cargo test` builds only test binaries, and a run on
# an older target/debug/kinetren judged code that was not there (stage26-reds-b: three reds and a green on a
# binary a day old). finish.sh has built it already, so here it is a no-op. Not when a test drives this script
# (the guards t801/t802 under cargo test, which holds the build lock) or KT_LIVE_APP names another program.
if [ -z "${KT_LIVE_APP:-}" ] && [ -z "${CARGO_MANIFEST_DIR:-}" ] && command -v cargo > /dev/null; then
    (cd "$root" && cargo build -q -p kt-app -p kt-cli) || { echo "live-check: the build failed" >&2; exit 2; }
fi
if [ ! -x "${KT_LIVE_APP:-$root/target/debug/kinetren}" ]; then
    echo "no ${KT_LIVE_APP:-target/debug/kinetren}: cargo build -p kt-app" >&2
    exit 2
fi

mkdir -p "$out"
rm -rf "$out/verdicts"
# THE SECOND-TRY JOURNAL (the orchestrator's step 2 of stage 28): every scenario green only on its lone retry is written
# here, and finish.sh fails while one of them has no found-defects row naming it. The retry stays; an unrecorded
# first-try red no longer passes in silence. Also appended to target/second-tries.log, the history across runs
: > "$out/second-tries.txt"
# THE DISK BEFORE THE RUN (found-defects 1161): a cache folder keeps the larger of 2 GB and a fiftieth of its disk free
# (kt-media `cache_folder.rs`, RESERVE), and under it every write is skipped. Ten runs went red on "nothing kept" while
# other sessions filled the disk; the scenarios' verdicts now name the skipped writes, and the run says it up front
if read -r avail size < <(df -B1 --output=avail,size "$out" 2> /dev/null | tail -1); then
    reserve=$((size / 50))
    [ "$reserve" -lt 2000000000 ] && reserve=2000000000
    if [ "$avail" -lt "$reserve" ]; then
        echo "DISK UNDER THE CACHE RESERVE: $((avail / 1000000000)) GB free, the cache folders keep $((reserve / 1000000000)) GB: scenarios that write the cache will find no room" >&2
    fi
fi

want=("$@")
# ALONE AFTER THE SET (spec-engine C1): scenarios that meet the user's sound server. The parallel stands run on the
# wall-clock device (found-defects 1176: four stands opening the one server waited up to 49 s for an open), so the
# real device's measure is one scenario run by itself once the set is done. Named on the command line, it runs as asked.
alone=()
if [ ${#want[@]} -eq 0 ]; then
    # kt_live.py — the frame, worker.py — the worker, balance.py — the distribution by
    # cost, `_*.py` — stand-in scenarios of the guards (t801/t802): none of these are
    # scenarios, and they are not part of the common run
    mapfile -t want < <(cd "$scenarios_dir" && ls *.py \
        | grep -v -E '^(kt_live|worker|balance|idle_real|_.*)\.py$' | sed 's/\.py$//')
    [ -f "$scenarios_dir/idle_real.py" ] && alone=(idle_real)
fi

# How many workers. One kt-app in software rendering holds a load of about seven
# (measurement R.68), so we divide the cores by eight: exactly a load of ~14 on two
# copies is what painted the green scenarios red in §468. The ceiling is six: beyond that we hit
# the disk and the X servers, and the gain turns into noise.
cores=$(nproc 2> /dev/null || echo 4)
auto=$((cores / 8))
[ "$auto" -lt 1 ] && auto=1
[ "$auto" -gt 6 ] && auto=6
workers="${KT_LIVE_WORKERS:-$auto}"
[ "${#want[@]}" -lt "$workers" ] && workers="${#want[@]}"
[ "$workers" -lt 1 ] && workers=1

run_worker() { # run_worker <number> <scenarios...>
    local n="$1"; shift
    [ $# -eq 0 ] && return 0
    local disp=":$((display_base + n))"
    python3 "$scenarios_dir/worker.py" "$disp" "$out" "$@" 2>&1 \
        | sed -u "s/^/[$n] /"
}

echo "live scenarios: ${#want[@]} pcs., workers $workers (cores $cores)"

# DISTRIBUTION BY COST, not by order (R.68): workers write the time of each
# scenario into `times.txt`, and the next run hands them out as “the longest one —
# to the least busy” (greedy LPT). Otherwise one worker gets `nestparam`
# (136 s) and holds the whole run while the other three have already finished.
mapfile -t order < <(python3 "$scenarios_dir/balance.py" "$out/times.txt" "$workers" "${want[@]}")

pids=()
for ((w = 0; w < workers; w++)); do
    read -r -a bucket <<< "${order[w]:-}"
    run_worker "$w" "${bucket[@]}" &
    pids+=($!)
done

for p in "${pids[@]}"; do wait "$p" || true; done
for name in "${alone[@]}"; do
    echo "alone after the set: $name"
    run_worker 0 "$name" || true
    want+=("$name")
done

verdicts="$out/verdicts"
reds=()
lone_reds=()
for name in "${want[@]}"; do
    if [ "$(cat "$verdicts/$name" 2> /dev/null || echo fail)" != ok ]; then
        case " ${alone[*]} " in
            # it already ran alone: a second lone try would be a plain retry
            *" $name "*) lone_reds+=("$name") ;;
            *) reds+=("$name") ;;
        esac
    fi
done

# COST OF THE RUN’S SLEEP (R.69): the sum of the actual fixed sleep of all
# scenarios against their total time. A number for the report and the next
# measurement, NOT a verdict: under workers it is not sleep that grows but waiting, and a threshold
# on it would catch load instead of regression. The verdict is held by the static
# limit of declared seconds (scripts/live-sleeps.py).
slept_files=()
for name in "${want[@]}"; do
    [ -f "$out/$name/slept.txt" ] && slept_files+=("$out/$name/slept.txt")
done
if [ ${#slept_files[@]} -gt 0 ]; then
    awk -F'\t' '{s+=$1; t+=$2} END {if (t>0) printf "run sleep: %.0f s of %.0f s sequential time (%.0f %%)\n", s, t, 100*s/t}' \
        "${slept_files[@]}"
fi

if [ ${#lone_reds[@]} -gt 0 ]; then
    echo "RED (run alone after the set): ${lone_reds[*]}" >&2
fi
if [ ${#reds[@]} -eq 0 ]; then
    [ ${#lone_reds[@]} -gt 0 ] && exit 1
    echo "live scenarios: ${#want[@]} of ${#want[@]} green"
    exit 0
fi

# RE-RUN OF RED ALONE (R.68). Going red under load is not
# a verdict: §468 showed that a second run next to it paints green scenarios red, and
# exactly this rule is already written for “fell during a pause or in the order of a background
# stream”. Now the machine enforces it, not the agent’s memory. A silent
# re-run has no right to exist — otherwise flakiness becomes invisible.
if [ "$workers" = 1 ]; then
    # the red's evidence beside its folder (found-defects 944): the next run of the scenario empties `<scenario>/`, and
    # a red with no FAILURE line was lost so; `<scenario>.red-<time>/` is never emptied by a run
    stamp=$(date +%Y%m%d-%H%M%S)
    for name in "${reds[@]}"; do
        [ -d "$out/$name" ] && cp -r "$out/$name" "$out/$name.red-$stamp" && echo "the red's folder kept: $out/$name.red-$stamp" >&2
    done
    echo "RED (the run is already single-process): ${reds[*]}" >&2
    exit 1
fi
echo "rerun alone: ${reds[*]}"
again=()
for name in "${reds[@]}"; do
    # `|| true`: the worker returns the scenario’s exit code, and `set -e` on it silently
    # aborted the WHOLE re-run — the report lost both “passed the second time” and
    # “red twice” (caught by test t801)
    # KT_LIVE_TRY=2: the worker keeps the first try's folder as `<scenario>/first-try/`
    # (test-hygiene, found-defects 163): the red evidence is what the retry used to overwrite
    KT_LIVE_TRY=2 run_worker 0 "$name" || true
    if [ "$(cat "$verdicts/$name" 2> /dev/null || echo fail)" != ok ]; then
        again+=("$name")
    fi
done

for name in "${reds[@]}"; do
    case " ${again[*]} " in
        *" $name "*) ;;
        *)
            echo "PASSED ON THE SECOND TRY (alone): $name — analyze the scenario (first try: $out/$name/first-try)"
            line="$name	$(date -u +%Y-%m-%dT%H:%M:%SZ)	$(git -C "$root" rev-parse --short HEAD 2> /dev/null || echo ?)	$out/$name/first-try"
            echo "$line" >> "$out/second-tries.txt"
            echo "$line" >> "$root/target/second-tries.log"
            ;;
    esac
done

if [ ${#again[@]} -eq 0 ]; then
    [ ${#lone_reds[@]} -gt 0 ] && exit 1
    echo "live scenarios: green (some on the second try)"
    exit 0
fi
echo "RED TWICE: ${again[*]} (screenshots: $out/<scenario>, the first try in <scenario>/first-try)" >&2
exit 1
