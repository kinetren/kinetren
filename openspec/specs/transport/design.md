# Transport — why it is this way

## Read first: passages later changes superseded (spec-health audit, 2026-11-20)

The sections below keep the reasons as they were written. These passages describe a state the code
no longer has; the spec's requirements and the code are what hold now.

- **The output device is paused at rest, not closed** (play-start-and-prefetch D5, found-defects
  516): a paused cpal/PipeWire stream wakes nothing and resumes in 20 µs; it is closed only when a pause
  fails or keeps calling back. "The stream hands out silence at rest" and "closed after 1 s" are history.
- **Pause has no clock** (one-scheduler): threads wait on the `Wake` count with no safety timeout.

## What hurt and for whom

- **Starvation of the ring stopped the clock.** When the ring was empty, the callback repeated the last
  frame and did not increase consumption, and the playhead moved exactly by what was consumed. Every
  underrun frame was a frame the timeline did not advance over: real time went on, but the programme
  played slower. The owner saw this as "M3TEOR is somehow slowed down" and "then there is no sound or
  video at all for the main event" — it was not the event that slowed down, but the whole programme.
  This contradicted the engine's own invariant ("a miss at the deadline → silence + underrun flag"):
  there was silence, and time stood still.
- **Underruns were measured in two units.** The path without FX counted frames, the path with FX
  counted burst misses; one starvation gave 24000 against 24. The counters in the UI were not labelled,
  and the owner read them as "left/right" channels ("underruns broke a long time ago, we will not do a
  bisect" — and no bisect was needed).
- **Editing a region rebuilt the whole engine.** Every move of a boundary and every press of Loop cloned
  the project into 1961 events and stopped the audio stream; the ring emptied, and after hours under
  starvation everything played slower from then on.
- **Video showed exactly 24 frames/s** regardless of quality and backend — the playhead moved in quanta
  of the callback (PipeWire up to 2048 samples = 42.7 ms), and consumers read the raw transport.
- **Judder at slow speed.** The output latency was subtracted from the timeline position in wall-clock
  frames without taking the speed into account: at 0.25× the compensation was four times too large, and
  the jitter of the latency EMA rolled the picture back.
- **Loop was out of step with the transport.** A seek to the right of the region's end: the cursor moved
  linearly, while the sound and the preview looped the region. Reverse loop silently broke across the
  wrap. Switching Loop off on the fly jumped the sound into silence far beyond the cursor.
- **Speed.** The interval (0, 0.25) on the transport strip was unrepresentable by construction; in slowed
  a small or negative value silently became 0.25 through three independent clamps; a negative speed inside
  an event did not exist as a notion at all. The owner: "I must be able to set 0.05 or −0.03".
- **At pause the system lagged** even with an empty project: the render thread spun 500 times per second,
  the prefetch cloned the project every 100 ms.

## Decisions and why

- **The clock runs on the frames handed out by the callback.** Starvation is audible silence and
  `callback_underruns`, but not a stop of time. The only exception is before the FIRST frame after
  start/flush: there is nothing to go from, and the interpolation buffers hold the material up to the seek.
  Invariant 6 of the root CLAUDE.md was reformulated exactly so.
- **The callback knows only the speed module.** The direction is applied by the render thread when the
  playhead advances; a sign change is a mini-seek without a generation bump. Reverse transport (rate < 0 on
  the transport) plays through the raw path without FX — "like Vegas" — and this is a separate branch from
  the signed speed INSIDE an event (capability `audio-render`).
- **The display clock is a separate function.** Wall-clock interpolation between the steps of the master
  clock, smoothed latency, scaling of latency by speed, ratchet of the key. All consumers of the display
  position (the preview, the timeline cursor, the toolbar timecode) go through it — invariant 12 (capability `ui-timeline`).
- **The loop's armed state — only on jumps.** The membership condition is one for all: a wrap when crossing
  the end FROM INSIDE, the edge is inclusive, reverse is mirrored. Flipping the region Some↔None during
  playback is a mini-seek. The region and the Loop flag live in the UI "convenience" and are not read from
  the project by the engine: the loop arrives through a separate call, the content — through model commands.
- **A wrap is a seam, not a seek.** The FX state is not reset, the reverb rings out across the loop; a real
  seek with pre-roll is recognised by `reset()`. Pre-roll misses are not underruns (they are not audible).
- **The transport scale is piecewise.** Linear 0.01 → 0.25 over the first 30 % of travel, then logarithmic
  0.25 → 2; the slopes at the joint, 0.0096 and 0.0089 ×/px, are not perceptible as a break. Stop — only a
  narrow zone `|t| < 0.018` (1.5 px at a half-strip of 85 px). Accepted by the owner: "smooth scale ±0.01…±2 +
  Shift + typed input", stop 1–2 px at the centre, a double click — 1×, the height of the widget does not change.
- **Two axes of the event's speed.** P = ∫rate — the signed position (the read address, irreversible); A = ∫|rate|
  — the consumption (monotonic, reversible, the resampler cursor and the trims live on it). The mirror axis of
  "Reverse" is the span (min P, max P). The owner's decision: minus — like the velocity envelope of Vegas, the
  direction may change in the middle of an event; 0 — a freeze frame; at the edge of the material we hold the
  frame; the "Reverse" flag remains a mirror on top.
- **Holding below 0.01.** The owner's decision: "drag down to 0.01, silence only at zero". The cursor stands
  still, the output is zero, the nodes keep working — the reverb tail rings out, as in a pause between events.
- **Pause = parking the threads** on a condvar with a safety timeout; the prefetch rebuilds the graphs only on
  the project version.
- **Black box** — a ring of 512 records, deduplication, a snapshot once per second when deltas are non-zero, `STALL`.
  The owner asked for compactness because of jumps over small regions.

## Rejected and why

- **Not moving time on starvation** (the earlier behaviour) — violated the engine's invariant
  and made the whole programme slower than real time.
- **A pure logarithm for the speed scale** — it has no zero (stop would still have to be pinned with a zone),
  and at the bottom the scale is infinitely sensitive.
- **Shift as division of the cursor position** (`t = (pos.x − left)/8`) — Shift pressed in the middle of a gesture
  would instantly pull the value toward the centre. The increment is divided instead.
- **The speed input field as a separate window** — the owner fixed the toolbar's form ("two parallel strips, do not
  change the height"); the field is in place of the strip.
- **"Minus in slowed = a second input to the Reverse button"** — rejected by the owner: the minus goes backward through
  the material inside the event and may change direction in its middle.
- **"Mute below 0.25"** — rejected by the owner in favour of holding below 0.01.
- **Reversing the position P** — it is non-monotonic, there is nothing to reverse; the consumption had to be reversed.
- **Deciding the hold per frame** — the resampler cursor would not survive it; the decision is per chunk.
- **`render_head` as the source of the armed state** — with an armed loop it grows linearly and folds on every burst,
  unsuitable for the membership condition.
- **An absolute hysteresis threshold of the boost 0.02** — on a base of 0.05 this is 40 % of the base: the widget showed
  a boost while the player played as if standing still.
- **`set_project` on an edit of the region** — cloning the project and stopping the render thread for an edit the plan
  does not touch.

## Non-obvious details

- The consumption in `varispeed_fill` (`src/libs/kt-engine/src/player.rs`) includes two frames of interpolation priming:
  at rate = 1 and 100 output frames `consumed == 102`; after the end of the source the last frame is output, but the
  consumption keeps growing. A non-positive or NaN step — silence without consumption (otherwise the phase went to −∞
  and the interpolation diverged — dangerously loud).
- `callback_step` (`src/libs/kt-engine/src/player.rs`) returns `None` at `|rate| < 0.001` — the only real lower limit of speed;
  `set_playback_rate` clamps to ±`ENGINE_RATE_MAX` = 8. All other "0.25"s were a slider, not the engine.
- The raw `output_latency` jitters between callbacks by ±1 frame: the `latency_smooth` is read
  (EMA `sm + (raw − sm)/8` in the render thread, `src/libs/kt-engine/src/player.rs`), and
  `Player::video_playhead` takes it together with `display_extrapolation`.
- `display_extrapolation` clamps the step to the size of the last quantum; `set_playback_rate` resets the extrapolation
  window (it was learned on the steps of the previous speed) — therefore a boost by the space bar must go with hysteresis
  (`boost_needs_update`, `src/apps/kt-app/src/app.rs`): 2 % of the base with a floor of 0.0005.
- `video_display_frame(head, latency, region, dir, rate)` (`src/libs/kt-engine/src/player.rs`) subtracts `latency · |rate|`,
  and in reverse adds it (what is audible now is LATER on the timeline); measurement t114: the old formula at 0.25× gave 186
  rollbacks out of 1600 samples, the new one — 10; at 1× both — 34.
- `preview_key_step` (`src/libs/kt-engine/src/player.rs`) is a ratchet: rollback is forbidden at any size, re-anchoring only
  on seek/pause, in reverse the norm is a decrease. The ratchet is a rare safeguard; if it fires constantly, the display clock jitters.
- `loop_arm_after_jump(head, region, dir)` (`src/libs/kt-engine/src/player.rs`): forward — up to and including the end, reverse —
  from the start inclusive; without a region and with a degenerate region — always armed. The guard of reverse-fill is
  `render_head <= re`; the former `> rs` went out when render_head (ahead of the playhead by the depth of the ring) went below the start of the region.
- `lookahead_windows(head, len, region)` (`src/libs/kt-engine/src/player.rs`) folds the lookahead window into the region and no longer than
  the loop — otherwise dozens of orders for one burst and the eviction of the region's head (prefetch-thrash).
- The seam of a wrap is `ClipProcessor::seam` (`src/libs/kt-fx/src/audio/mod.rs`): it re-sets the source without resetting the state.
  Edits of the region boundaries without a flip (Shift+A/D inside the loop) do not trigger a rebuild.
- `on_region_changed` (`src/apps/kt-app/src/app.rs`) does not call `set_project`; the loop arrives through `Player::set_loop_region`.
  A precedent of the same class — `retune_media` (capability `generators`).
- The three "0.25"s in different places — `RATE_KNEE` (`src/apps/kt-app/src/app.rs`), the former `RATE_CLAMP` (`src/libs/kt-model/src/warp.rs`),
  the `rate` spec of the effect — coincided as a number for different reasons, and only one was real. Rule: a limit without a written reason is
  a suspect, not a fact; before repeating a number next to it, ask what it follows from THERE.
- The constants of the scale (`src/apps/kt-app/src/app.rs`, `slider_to_rate`/`rate_to_slider`): `RATE_STOP = 0.018`, `RATE_FLOOR = 0.01`,
  `RATE_KNEE = 0.25` at `RATE_KNEE_T = 30 %` of travel, `RATE_MAX = 2`; 1× stands at 65–80 % of travel; `|r| > 2` sits at the edge (the boost mark
  remains visible). Weak notches at 0.1 and 0.25 without labels.
- `drag_advance` (`src/apps/kt-app/src/app.rs`) accumulates a virtual cursor `speed_drag_vx`, Shift divides the increment by `SPEED_FINE_DIV = 8`;
  the "second wind" (the mouse going beyond the edge of the strip) computes `over_px` from the same virtual cursor.
- The input field `speed_entry` (`draw_speed_entry`, `src/apps/kt-app/src/app.rs`) — the shape of the timecode mask of the toolbar (170×20, monospaced,
  underline in the accent colour); events are consumed so that digits and Enter do not leak into hotkeys; the first digit replaces the dimmed current value
  entirely; an unreadable value does NOT close the field and colours the underline; `surrender_focus` — on EVERY closing path, including the Esc cascade
  (the guard in `draw_speed_control` returns the focus on the next frame).
- `parse_rate_text` (`src/apps/kt-app/src/app.rs`) accepts a comma, a typographic minus and the suffix "×"/"x"; `normalize_rate` — an almost-zero (< 0.005)
  goes to the stop, above it — the floor 0.01 with a sign.
- The bit identity of the warp map on positive curves is by construction, not by hope (`src/libs/kt-model/src/warp.rs`): the body of `source_progress`
  is untouched, the sign appeared from the symmetric clamp; `consumed_abs` splits the segment at zero STRICTLY when `r0·r1 < 0` — on positive curves
  the branch is not executed, `fabs` of a positive f64 is identical, the order of additions is the same. The guard — a frozen copy of the old map
  IN THE TEST t603d, comparison by `to_bits()`: GOLDEN would find out later and would not say WHAT had shifted.
- `span()` vs `used()` (`ClipWarp`, `src/libs/kt-model/src/warp.rs`): on a signed curve the event can go back and return, consuming twice what was passed.
  The mirror is taken around the span; the mirrored branch did not always have the clamp `max(0)` to the start of the file — t604g found it.
- The coverage of the speed module for the resampler is computed over the SPLIT segments (`src/libs/kt-model/src/warp.rs`): from the ends alone the minimum
  would come out overstated, and the resampler would reject a change of ratio — found red as t322 (capability `audio-fx`).
- The trims of a stretched clip extrapolate the speed at zero; at rate ≤ 0 division by zero gave `i64::MIN` and an overflow in debug — now the edge answers
  "the material to the left is not consumed by this event" (`trim_min_start`/`trim_max_end`, `src/libs/kt-model/src/warp.rs`).
- `RATE_AUDIO_FLOOR = 0.01` lives in `src/libs/kt-model/src/warp.rs`; the hold is decided per chunk by the midpoint rule (`src/libs/kt-fx/src/audio/mod.rs`,
  `eff_rate(..).abs() < RATE_AUDIO_FLOOR`); the module goes into rubato (`src/libs/kt-fx/src/audio/warp.rs`). There `set_rate` previously swallowed a refusal via
  `let _ =` — a curve outside the window ±32 around the anchor silently got stuck; now a refusal is counted (`rejected`) and caught by `debug_assert`.
- The address map of audio — runs of constant direction; the run positions accumulate as INTEGERS `p_{k+1} = p_k ± (a_{k+1} − a_k)`
  (`src/libs/kt-fx/src/audio/mod.rs`): with rounding separately at a joint there would be a skip or a doubled frame — a click exactly at the turning point.
- The constant −1 stays on the FLAT path (`has_warp` looks at the modulus, there is no stretching, the resampler is not needed) — therefore the equality of t616
  with "Reverse" is exact, not "within tolerance" (`src/libs/kt-engine/tests/reverse.rs`).
- Reverse transport has ITS OWN `wanted_audio_bursts_raw` (`src/libs/kt-engine/src/audio.rs`): the raw path reads linearly, while the window by the warp
  was warming the wrong bursts — an eternal miss (capability `audio-render`).
- The gate of the sub-mix of a nested reel is by the NON-MONOTONICITY of the read, not by the reverse flag (`NestStream::new_for` with pre-roll and a block,
  `src/libs/kt-engine/src/audio.rs`; the signedness of the curve — `kt_model::rate_signed` through `src/libs/kt-fx/src/audio/mod.rs`): a mirrored instance
  and a signed speed mean the same thing — a move on every burst (capability `compositions`).
- `FlightRecorder` (`src/libs/kt-engine/src/flight.rs`) is written only by the render thread — it does not enter the callback (invariant 6); `STALL` — playing,
  while the playhead stands still for more than a second; the dump goes to `<project>.ktflight.log`, and it is exactly that which proved the freeze for the owner.

## Deferred

- The extended resampler mode (a curve below 0.25) limits the anchor to 2×: on fast sections of SUCH a curve the
  anti-aliasing cut is coarser. Left deliberately — the combination "below 0.01 and above 2× in one curve" is rare,
  and memory costs more (`src/libs/kt-fx/src/audio/warp.rs`).
- The known phase shift of a live edit when editing the region boundaries without a Some↔None flip is kept as it was.

## The audio output edge (windows-build, 2026-10-26)

WASAPI shared mode reports only the device's mix format, so 44.1 kHz and 5.1/7.1 devices are
common on Windows. Before, the varispeed kernel's linear interpolation served 44.1 kHz (audible
aliasing) and a 5.1 device got the right channel in centre, LFE and every surround. Now an
`OutputEdge` (`src/apps/kt-app/src/audio_out.rs`) is built before the stream: at 48 kHz the
kernel writes the device as before (stereo bit for bit), other rates get a fixed-ratio
band-limited resampler (rubato `FftFixedInOut`) after the kernel, L/R go to front left/right
and silence elsewhere; the playhead still counts engine frames (invariant 6), the resampler's
delay joins the latency compensation (t857). The resampler does one pass on silence while being
built: an FFT that allocates its scratch lazily must not do it in the callback. Rejected:
`AUTOCONVERTPCM` (cpal does not expose it; it hands quality to the system), exclusive mode.

## The space bar, the frame step, the stall, the frame hold (r72-timeline-transport-defects, archived 2026-11-06)

- **One press machine (`SpacePress`).** The press records its time, whether it began paused, and Ctrl.
  Before 300 ms nothing happens; past it the hold runs. 300 ms is the owner's (question 7 of R.71); the
  former 220 was an agent's. One threshold serves "is it a hold" and "start the boost": two would leave a
  window where the boost starts and the release still counts as a tap.
- **The ease-in scales dt by a smoothstep, the fall is the same exponential at four times the rate.** Both
  stay analytic: a step cannot pass the ceiling or the base at any dt. `space_boost_step` itself is
  unchanged, so R.17's "5 s" is held by the same assertions.
- **A release from a reverse goes straight to +base.** A way through zero would freeze the picture and
  mini-seek twice in the middle of the gesture.
- **A hold from pause leaves `paused_at` empty**, or the next tap would count as the second of a double
  press and stop at the region start.
- **The frame step lands on the fps grid with a tolerance of one audio frame:** the head truncates on its
  way through audio frames, and a head one frame short of a video frame IS that frame.
- **One freeze is one episode (`StallWatch`).** The check ran every pass, so one freeze flooded the
  ring. Rate 0 is a request, not a stall. The count lives in atomics, because the interface reads it each
  frame, and `clear` keeps it, because the bell compares with it.
- **`Command::FrameHold`, not two `Split`s and a patch.** The piece after the hold is the window
  `[t, end − D]` of the ORIGINAL, so on a curved or mirrored event it reads and animates exactly as the event
  would have from `t`; patching `source_in` afterwards needed a second copy of the mirror and of the curve
  shift. No ripple (rule 20): the material past the end is cut. A chain with no warp slot gets a
  `slowed_reverb` at rate 0 with its reverb off.

## The UI never waits (ui-never-waits, archived 2026-11-08)

- **The preview composes on a thread of its own** (`compose_queue`). The owner's release journal noted
  UI frames of 0.3–4.5 s during playback at a quarter of a core (kkt-26.11.08 H9): a Datamosh stream
  stage runs inside the plan and decodes the event's history, one compute job a frame, each read back
  with a blocking poll, and the composite ran in the UI frame. A composite cannot be stopped inside the
  device, so the UI must not be the thread that composes; "cancelled" means nobody reads it. A timeout
  after which the UI gives up was rejected: any wait in the frame is the defect.
- **A slow chain leaves egui's device.** On its queue the swapchain waits behind it, so a thread alone
  is not enough. Past 150 ms of EXECUTOR time a chain composes on the offline device and comes back as
  bytes; the first frame of each new project version is timed there. The plan's time (a stream stage on
  the compute host's own device) does not count: timing the whole composite sent every Datamosh frame
  through a readback for nothing. On a real card both devices share the graphics ring, interleaved by
  submission (found-defects 149).
- **A guard in an argument lives through the call.** `AudioRenderer::new(&project.lock().unwrap().clone())`
  held the project lock through a 412 ms build and the UI's next edit waited for it; the same form held
  the workers' map through a decoder's join and the thumbnail map through a file's opening. Clone in a
  statement of its own; take a worker out of the map before joining it.
- **The UI's audio probe of a new version is built off the UI thread**, the one before answering
  meanwhile; only the first is built where it is asked, because there is nothing to answer with before
  it (and engine tests that set a loop region on a fresh player rely on that).
- **A long frame's journal note names its stages by wall time.** The processor time per stage cannot
  see a wait. The first measurement with it found the live harness's own geometry dump in the frame: a
  file write on the UI thread, 10–20 s on a disk busy with fsyncs. The dump now has a thread of its own.
- The walk of every UI-thread wait, with what was kept and why, is the archived change's design D2.

## One build per project version, shared (edit-without-rebuild, archived 2026-11-09)

- Every consumer built its own engine from each edit: the UI thread a video renderer and the generator
  sources, the `audio-build` thread, prefetch a pair, the probe another. On the owner's 1977 events
  a slider step held the UI thread 88 ms (p50) and cost ~197 ms of CPU and 5 renderer builds
  (release, `kt-cli edit-cost`). Now the player's `engine-build` thread builds the NEWEST version once
  and publishes it. The UI thread hands an `Arc<Project>` (the model's `doc_arc`) and reads the last
  published build: 1.4 ms per step, 40 ms of CPU, one build.
- A composite uses the build of the state it was asked for, waited for on the compose thread
  (`Builds::wait_current`). Otherwise a frame of the old state is shown as the edit's picture, and the
  kept-moment recheck marks moments by the old plan's key.
- The probe is the shared renderer plus the UI's FX store, synced by the builder. A meter reading
  during that sync reads silence rather than waiting. A region change pins the head with the
  published renderer and builds nothing.
- Prefetch's pass state carries the build sequence: a build lands after its edit, and on a pause a
  skipped pass would never take it (t20).
- The opening still builds on the constructor's thread, the one exception.
- Rejected: a build per consumer sharing a memo (keeps the multiplicity), and a structurally shared
  `Project` (the clone is 0.14 ms on 1977 events and is now one per state).
- Left: a generator value edit still asks `gen_sources` on the UI thread (found-defects row 190).
  The record of the change: `openspec/changes/archive/2026-11-09-edit-without-rebuild/design.md`.

## A pause parks with no clock (one-scheduler, 2026-11-09)

The render thread woke every 250 ms and prefetch every 100 ms on a pause "to pick up the tail".
The tail is now two short passes after a pause; then both wait for `Wake`'s notify count to move
from what they saw before their last look at the state, so a notify between the look and the wait
is never lost. Every input either thread acts on notifies (play, pause, seek, rate, preview
quality, loop region, a published build, a retune, a replaced source, the drop); the rate and the
quality did not before (the timer covered them). t2144 had relied on prefetch's first pass coming
100 ms after the quality was set; it stands the playhead past its frame now. The audio output
stream itself still hands out silence at rest (cpal's pause does not stop it on ALSA/PipeWire):
found-defects row 274.

A clock read across the park is a stall that never was (orch stage 9, t2303). `StallWatch` measured
"the head stood still" from its last look, and the last look before a play was the one before the
park: seconds old. Every play after a second of rest pushed a STALL of the rest's length, the bell
said "playback froze" and the Diagnostics window got its red line (the live `diagnostics` read one row
more and its graphs grew less). The wait now starts at the first PLAYING look. Checked for the same
mechanism (a duration measured from a look that a park can make old): the render thread's snapshot
deltas (`push_snap`) carry counts, not a rate, so a long gap only sums them; the start grace
(`start_wait`) is reset on every start; prefetch's pass interval (`last_pass`, `stream_ahead_frames`)
is read across a pause too, but it was before the park as well (paused passes that skip leave it
unstamped) and its result is capped by the stream memo's room: noted, not changed here.

## The sound device opens on Play (kept-mix-settle, 2026-11-10)

- On a pause the open device woke cpal's ALSA worker ~24 and PipeWire's data loop ~48 times a second
  handing out silence (found-defects 274); `pause()` did not stop them on this backend. The owner
  decided to open on Play (kkt-26.11.10 J6). `cpal::Stream` is not `Send` and its open blocks, so a
  thread of its own (`audio-output`) owns it and parks on the player's wake; the UI never opens it.
- The ring's consumer lives in the callback while open and returns through the callback state's
  `Drop` when cpal drops it: no lock in the callback. While closed the thread does a seek's flush.
- A failed open is retried on the next Play by count (`AudioShared::plays`): a pause and a Play
  between two looks woke the thread once and the retry never came (t2383 hung on it).
- The rest before closing is 1 s: the device buffer has played out long before, and a Space released
  and pressed again within it does not reopen. Measured here: an open 7–20 ms, the first callback
  0.1–0.3 ms after; under a parallel live run at load ~30, 4.7 s and 23.4 s (found-defects 425).


## A version asked on a pause holds the start, whenever the render thread notices it (2026-11-14)

- **What hurt.** finish.sh of stage 11 at load ~200: t2331 "a start rendered before the project's
  version landed" (32768 samples of the empty stand-in). The render thread decided the hold from
  `is_playing()` at the moment IT noticed the new version (`dirty`), not at the moment the version was
  asked: late to its loop under load, it noticed after the Play, held nothing, and played the former
  version — for a deferred opening the empty stand-in, for an edit on a pause the version before it.
  Reproduced: the former code red 1 of 12 beside a busy `nextest -p kt-gpu -p kt-app`, the fixed 0 of 36.
- **The rule.** `Player::set_project` records "asked on a pause" (`asked_on_pause`, stored before the
  dirty flag); the render thread holds the start that has not been handed out (`starting`) when it
  sees it, playing or not by then. A version asked while playing never stops the sound. The deferred
  opening needs no flag of its own. Guards: t2331, t2339.

## one-process-tests (2026-11-24)

A panic inside a composite ended the `preview-compose` thread: no frame came for the rest of the run, with Loading standing.
The thread answers such an ask as a frame without a picture; the panic hook has already reported it.

## found-defects 946 (2026-12-09)

The playhead stands behind what the callback handed out until the render thread's next pass folds `consumed_frames`
(8 ms, later under load). A seek at a playhead read before that pass stood the play back by the unfolded quanta, and
its generation zeroed the count. The fold is now one operation under `AudioShared::fold` (the render thread's
direction and effective region): a seek where the play stands folds first, and names its generation (`in_place_gen`),
at which the render thread folds a quantum a callback in flight counted after that fold instead of zeroing it — the
same place, the old ring's sound. The callback is untouched: it stays a `fetch_add` (invariant 6). Any other seek goes
to a place of its own and drops the count. Rejected: seeking on the render thread itself (Play would start before the
flush, and the device would hear the old ring's wrap).

## loop-play-latency-hold (built 2026-10-28; archived 2026-12-21)

The preview's ratchet was released by the wrap of the transport head. Under an output latency `L` the head wraps `L · |rate|` frames before the shown frame folds, so Play from outside a looped region showed the region's last frames, refused the fold back to its start as a rollback and froze the picture until a click (kkt 2026-10-27 item 1; under wine/WASAPI, where `L` is a device buffer plus the 44.1→48 kHz edge resampler). The release now has two causes - a jump of the transport and a change of the DISPLAY position's lap, the moment the shown frame itself folds - and the lap counts forward only within one generation, so a latency that jitters around the fold releases the ratchet at most once per lap. After a jump to `p` the shown frame is `p` until the first audible frame of `p` (the jump clamp): there is no previous lap to fold into. A change of the loop region alone re-anchors without the hold - the transport does not jump, the queued sound plays on (found while writing t903). t117 ran at zero latency and saw nothing; t900–t905 and the live `loop` scenario's "Play from outside the region" hold it; the first release with it is kt26.10.28. The wine numbers were never measured: the probe on a machine with a sound device is the owner's (owner-check C17; found-defects 16 stays open until his answer). Not taken: a release kept "armed" until the next backward step (lets a jitter rollback through after the fold - what the ratchet exists for); subtracting the latency from the wrap inside the transport (the transport would learn about the output, against invariant 6); a size tolerance of the rollback (what R.14 item 14 removed); fixing the release alone without the clamp (the first `L` of every Play from outside would still flash the region's last frames).
