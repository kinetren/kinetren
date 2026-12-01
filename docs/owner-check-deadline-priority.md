# Owner check: deadline-thread-priority 3.3 (D8, D9) — the measurement on a machine without a hypervisor

Why it is his: our VM gives away about half of its processor to the host (steal ~51 %), so a priority there decides
nothing. On his own machine the scheduler is the only one deciding.

## What he runs

All from ONE terminal, in the source tree's `src` folder (the load from the same terminal is the found-defects 933 case).

1. **Is the machine bare enough?** `vmstat 1 10` — the last column `st` must stay under 2. If it does not, send the
   output and stop: the numbers would mean nothing.
2. **Build and place:**
   ```bash
   cargo build --release -p kt-cli -p kt-app
   mkdir -p /dev/shm/kt && cp -r <a folder with a few of your own clips, a couple of GB at most: it is copied into memory> /dev/shm/kt/src
   target/release/kt-cli showcase /dev/shm/kt/heavy.ktren --sources /dev/shm/kt/src --heavy
   ```
3. **The load**, in the same terminal (once: `sudo apt install stress-ng`): `stress-ng --cpu $(nproc) --cpu-method matrixprod &`
   (stop it at the end with `kill %1`).
4. **Three runs of the same minute**, one per mode, under that load:
   ```bash
   for m in off nice all; do
     KT_THREAD_PRIORITY=$m target/release/kt-cli --trace /dev/shm/kt/trace-$m preview /dev/shm/kt/heavy.ktren 0 60 > /dev/shm/kt/run-$m.txt
   done
   ```
   (`all` is the default; `nice` gives no real time; `off` asks nothing.)
5. **The other session's load** (a browser's case): stop the first load, then
   `systemd-run --user --scope stress-ng --cpu $(nproc) --cpu-method matrixprod &` and run step 4's `all` once more into
   `run-all-scope.txt`.
6. **By ear, in the program:** start the step-3 load again and keep it running through BOTH runs. Open `heavy.ktren` in
   `target/release/kinetren` and play the first minute (from 0:00 to 1:00); then quit, start it again as
   `KT_THREAD_PRIORITY=off target/release/kinetren` and play the same minute from 0:00. Note whether the sound broke up in
   either.

## What he sends

- The `vmstat` output of step 1.
- The four `run-*.txt` files. The lines that decide are
  `audio: … render underruns N frames, callback underruns N` and `shown … V-fps …, underruns N`.
- The four trace folders `trace-*` (each holds what each thread asked and got: the `priority` records).
- One line per GUI run of step 6: "broke up / did not".
- `uname -a` and `nproc`.

## What we do with it

- The verdict table goes into design D8: per mode, the underruns and V-fps, inside the session and from another scope.
- The default stays `all` if `all` shows no callback underrun under the in-session load.
- If the load from another scope still empties the ring under `all`, that is written as the limit of an unprivileged
  program, with its number.
- Not in this check: the render's processor wait per pass (task 3.2, `Ev::RenderPass.c` from `schedstat`) is not built yet.
  When it is, `kt-cli preview` prints its p50/p99/max too, and the same runs give it with no new step.

