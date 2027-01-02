# kt-app (eframe/egui GUI)

> Crate contracts and mandatory tests — `openspec/specs/{ui-timeline,ui-reach,ui-controls,durability,telemetry,distribution}/spec.md`, the reasons for decisions — `design.md` next to them.

UI invariants earned through the rounds 4–5 (details and test numbers — items 38–94). Violating any of them is a performance or UX regression.

## Read first

The sections of this file in two lists; a title here is the start of its heading below. The list is held by a guard (t4801): a new section is named here in the same change.

**Before any change in this crate:** "UI/UX is made FOR THE USER", "Layout testing rule", "Localization", "UI texts", "Redraw and frame cost", "Background work is a job on the scheduler", "Tests and the person's data directory", "egui traps that cost rounds", "Panels must not swell from content".

- **The picture and the sound:** "The sound device", "Preview key on pause", "The clock of video display", "GPU/platform", "The preview of an event computes with the SAME map as the render", "Coverage strips and the decode scale step", "Thumbnails and the sidecar DB", "Reel preview — frames and peaks by offline render", "The effects picker — the gallery of thumbnails", "Masks on the picture", "The effect chain is a node editor".
- **The timeline and its gestures:** "Timeline geometry", "Transitions and range markers", "The jump zones and the header", "Gestures on the event's top strip", "Track rows: number = rank", "Event selection", "Clipboard states do NOT exist in the program", "Transport speed: scale, Shift, numeric input", "Time units: the playhead lives in AUDIO FRAMES", "Impossibility of an action", "Panel order decides".
- **Windows, fields and text:** "Effect windows and input fields", "Transition window", "Automation in the UI", "Generator — the FIRST CRUMB of the event window", "Missing sources", "User library and paired widgets", "Render settings", "Layout & Controls styles", "Icon and taskbar", "Numerical stability of UI animations", "Non-printing characters must be in the fonts", "X11 StartDrag/BeginResize", "Multi-viewport", "File DnD", "R.63 — four rules of the owner".
- **Compositions and reels:** "Expanding a composition IN PLACE", "A band inside a reel, bands across contexts, the zone down to zero", "The reel in the bin and an abandoned project", "Public parameters of a composition", "Three kinds of project and one sender to the player".
- **Files, the process and the machine:** "Writing the project to disk", "The persistent cache", "Closing the program", "Synchronization with the player", "Two processes: the supervisor and the crash window", "The telemetry journal", "The start, the Guide and the tour", "Debug env".

## The sound device (kept-mix-settle, transport)

- **The device opens on the first Play and is paused a second after the play stopped** (`audio_out`, found-defects 274, 516): the `audio-output` thread owns the `cpal::Stream` (not `Send`, a blocking open), parks on `Player::wake()` with no clock, and after `CLOSE_AFTER_REST` pauses the stream (`Stream::pause`) so the next Play resumes it in microseconds instead of an open (play-start-and-prefetch D5). A paused cpal/PipeWire stream wakes nothing; a backend whose pause fails or keeps calling back over `PAUSE_CHECK` is closed as before (t2643). A paused stream holds the ring: a seek while paused is drained by a short resume (t2644). The output thread sets `AudioShared::drains_flush`: a start then holds until the flush is drained, and it notifies the wake after a drain while closed. The UI thread never opens a device. The ring's consumer lives in the callback's `Sink` and comes back to the thread when cpal drops it (`Sink`'s `Drop` sends it): nothing in the callback locks or allocates (invariant 6, t2384 counts). While closed the thread does a seek's flush itself (t2382). An open error goes to the bell through `post_audio_errors` once a frame (an atomic until there is one). A new `Device` (a backend, a test double) implements `open`, its `Stream` `pause`/`resume`: the callback body is `Sink::fill`, one for all. **On Windows the output thread joins COM's multithreaded apartment before its first call to cpal** (found-defects 1216; `kt_time::apartment`, t4679): cpal's device enumerator is a static of the process, made in the first thread's apartment, which cpal tears down at that thread's end — a test died twice on the CI runner on that seam (row 860); the thread keeps its apartment instead, and each output thread has one; one thread of the process, `com-anchor`, holds the apartment from before the first join to the end (kt-time's rule book). One trace record, `play::DEVICE_APARTMENT`, with the HRESULT and the anchor's answer — the person is told nothing: the HRESULT rides the trace, and the device opens as it would have. The proof is the CI's alone: green t4455 on the runner; if it is red again, the catcher's record names the place and the thread — the output thread gives itself its name for the record at its start (`Actor::name_here`, the first statement of its closure), for its first life can be shorter than a park (27 ms under wine; found-defects 860).

## Redraw and frame cost (items 38–40, 53, 57)

- **At rest no frame is asked for at all** (idle-cpu; the tick of 4 Hz is gone). A background thread that has something to show calls `wake::now()` or, for a stream of small results, `wake::soon()`; a state on a clock adds its moment to `KtApp::rest_wake`. New code that polls a result inside the frame with neither of these shows it only when the mouse moves. The Diagnostics window alone samples on a clock, twice a second.
- **While something moves, the cadence is a ceiling** (found-defects 1177). A frame's own "draw again" (an ease, a texture just filled) is `wake::repaint(ctx)` and a detached window's ask for the main one `wake::repaint_root(ctx)`, not `ctx.request_repaint()`: both land on the next frame of the play's 16 ms cadence instead of starting one. On a screen with no vsync an immediate ask is a whole frame more; one per composed picture drew ~460 frames a second. The live dump's `ui_causes` names who asked each frame. **A short delayed repaint goes through `wake::after`**: egui takes its predicted frame time (1/60 s) off every `request_repaint_after`, so a 16 ms ask is a frame at once and a cadence built on it runs back to back (~460 frames a second, found-defects 1177). **egui's own asks are held to the same cadence** by the vendored eframe's `pace` floor, which `wake::pace` and `wake::frame_began` set every frame (found-defects 1028: a floating scroll bar's fade asked ~40 frames back to back while playing); a cadence red in a live scenario names the worst second's askers (`ui_play_worst`). The floor is the ceiling for every frame while playing, `wake::paced` places our own asks on the same moment: a change of the period or of the frame's start goes into both (`wake::paced_at` and `eframe::pace::due`; t4632, t3670, t3684).
- **The work counters are the verdict, not percent** (`kt_time::work`, read by the load watch and the live scenario `idle`). This machine rasterizes in software: most of the UI thread's frame goes to the driver's queue submit, which a card does not have. A new kind of work gets a `Work` row. The wand's pass counts its own — `WandFile`, `WandReel`, `WandBuild`, each with its
  time (`work::timed`; wand-follow D9.10): the live scenario `idle_wands` waits for them as for any job and its rest check
  covers them; in the Diagnostics window they stand in three words of the catalogues (W1, 2026-12-23). `wake::news()` answers 0 under `cfg!(test)`: the harness's apps share a process.
- **A hover frame does not lay the events out** (`EventPaint`). Frames with only pointer motion replay the events as meshes until the set of rectangles under the pointer changes; any other frame drops them, so its stamp has to name only what changes between two hover frames: a wake, the cache's epoch, the revision, the view.
- **A frame costs what is visible, not the project** (ui-frame-cost, t1912–t1914, live `ui_frame`). A drawing path never calls `model.document()` (a copy of the whole project): it reads `model.doc()`, or `model.doc_arc()` when it keeps it across its own `&mut` drawing. A per-event question goes to the per-state index (`KtApp::tl_facts()` → `EventIndex`: `hits(t0, t1)`, `in_draw_order`, `by_id`, `tails`), never to a walk of `clips`; a per-media one to `media_uses()`/`bin_list`. The bin draws only the cards its scroll shows. A walk a WINDOW may show per frame (the effects window's Bindings section) is CACHED by the model's `(instance(), revision())` and built only while its header stands open — the picker's once-per-press class, never per frame at rest (t1914: ten frames 344.4 ms against 5.7 ms before the cure). `frame_cost` measures each stage on the UI thread's own clock (Diagnostics "UI frame", the journal's LOAD record, `<dump>.load.json` `frame`): read it before and after a change to a draw path.
- **An unchanged frame a pointer move started is not painted** (found-defects 847, the vendored eframe,
  `src/vendor/eframe/KINETREN.md`): llvmpipe painted the whole window on every pointer move and on the empty frames
  after it, ~400 % of a core for a hover over a static place; now ~30 %. An empty frame within
  `eframe::still_frame::AFTER_MOVE` of a move belongs to it — the timeline's `EventPaint` uses the same window. A look that follows the pointer (a hover tint, a jump
  zone's gradient, a hint) still paints, since its frame differs. **A painted frame costs its damage** (partial-repaint):
  the vendored eframe draws only the shapes that differ from the last painted frame into a kept texture of the window's
  size (one per painted viewport) and presents it whole. **A texture this program draws into itself**
  (`register_native_texture`: the preview's display and glow) calls `eframe::still_frame::touch_texture(id)` with its
  id whenever its pixels change or it is registered again (`PreviewDisplay::sync`, a composite taken), or the kept
  window keeps the old picture there; a new such texture does the same. Plain `touch()` repaints every viewport in
  full. The clear colour stays opaque (`App::clear_color`): the partial path needs it. t4391 walks the timeline, the status bar, the preview, the bin and the
  effect graph on the frames' own clock. What still paints under a hover is legitimate change, each frame a whole window
  on llvmpipe (found-defects 847, open: painting only the changed part).
- **A look (or a key) that answers the pointer asks by LAYER** (`ui.rect_contains_pointer`, `ctx.layer_id_at`), never by
  `latest_pos()`/`hover_pos()` in a rectangle (hover-rest-2): a window standing over the place hides it, and the
  timeline's scrollbar faded in and out under the render dialog with every pass of the pointer, a full paint a frame
  (t4600). **One picture, one list**: a drawing kept across frames (`EventPaint`'s meshes) is shown in the same form on
  the frame that makes it as on the frames that replay it — two lists of one picture both paint (t4601).
- **A live instrument moves only with what it shows** (hover-rest-2, t4602): Diagnostics asks no frame of its own; the
  load watch asks one when counted work moved or a shown value changed (`load_watch::diag_signature`, `diag_step`).
  **The watch counts no work a UI frame does itself** (`UiFrame`, `EventPass` are left out): a kind of work a frame with
  no input does on its own, counted there, would make every frame Diagnostics asks ask the next. A new `Work` row that
  a plain frame bumps joins that exclusion (the compose retry of a paused frame is the kind to watch for); a new row
  Diagnostics shows without a counter joins the signature.
- **A focused text field's caret stands still** (`theme.rs`, found-defects 821): egui blinks it with a repaint every half second while the window has the focus, and a window that focuses a field on opening (the track window's name) kept the program out of rest for ever. Do not turn the blink back on; the harness paints no caret, live `idle` measures it.
- **`animating` = "something is MOVING", not "something is lit".** Any new animated state must decay/converge and release the repaint. Lesson: `MeterState::is_active()` based on the condition "the bar is above the minimum" got stuck forever after the first sound → endless 60 fps while idle, the WHOLE system was heating up (t38, t20-repaint).
- **The key of the preview frame is the tick, ALIGNED to the fps grid** (`preview_key_tick`), never a raw one. A raw tick changed every UI frame → a full recomposite + re-upload of the texture to the GPU 60 times per second (up to ~500 MB/s at 1080p) — "visually no 30 fps" with "FPS=60" (t39).
- **No allocations/clones of structures in draw paths per frame.** Snapshots for a frame are `Arc` clones of the caches by revision (coverage/names/paths, model_rev / cache.epoch). The preview composition buffer is reused (`compose_preview_into`); the glow mip is rebuilt every 4th new frame.
- **Thousands of painter primitives = a mesh.** The waveform was 2 `line_segment` per PIXEL; the glow of the meters — ~310 tessellated ellipses per frame. Both are a single `Mesh` (t40).
- **`cache.epoch()` changes on EVERY insertion** — during playback this is a storm. Any UI cache invalidated by epoch must be throttled during playback (coverage bars — no more often than 4 Hz; otherwise 60 polls/s under the cache mutex, contention with the decoders).
- **Honest metrics before the fix**: V-fps (the NEW frames shown) and "V-skipped cells" in the performance panel. Only a COMPLETE composite of a new moment is a new picture (`PerfState::take_composite`, t2358). A frame short of its stream history is incomplete (no held picture since catch-up-shows-loading), and the Loading scrim writes "Loading — catching up: N" in Loading's own place (`preview_catching_up`, t2415). It is they that diagnosed the 24 fps quantum ceiling from the user's machine. "FPS" is the UI frames — it says NOTHING about the video.
- **The performance panel is the "Performance" section of the Diagnostics window** (diagnostics-three-graphs, kkt-26.11.01 item 14), not a box of the left column; the column is the bin's. Its three graphs (`graphs::RollingGraph`) are BUILT once per sample (one mesh for the lines, cached galleys) and only re-painted on other frames: anything that changes the picture goes through `push`/`clear` (they bump the generation), never through `draw` — the auto-scale once stepped per draw and ran at the UI frame rate (t1149).

## Preview key on pause (R.53 item 415, R.62 t722b)

- The preview composite is recomputed when ANY of the following changes: the key tick, the quality, the player's `content_version` (generator values, source substitution) and the player's `project_version` (any edit of the model). Without the last one, a change of the conform rule in the settings window on pause was written to the file, while the old frame hung on the screen — the live scenario `conform` found it, the harness was silent. A new input that changes the picture outside these four must bump one of the versions, rather than create a fifth flag.

## The clock of video display (items 55–56 — the main lesson of round 5)

- **The playhead moves in QUANTA of the audio callback** (PipeWire often has 2048 samples = 42.7 ms). Any consumer of the position for DISPLAY must go through `Player::video_playhead()` (the interpolation `display_extrapolation` + the smoothed latency), rather than read `transport.playhead()` during playback. Without this the video physically cannot show more than 1000/quantum frames per second — exactly 24 were observed, regardless of quality/backend/economy mode (t56).
- **The raw `output_latency` jitters between callbacks by ±a frame** — read `latency_smooth` (an EMA in the render thread), plus a monotonic clamp of the key during playback: ANY rollback is refused (no size tolerance since R.14 item 14), only a seek (generation) or the DISPLAY LAP passes.
- **The ratchet is released by the display lap, not by `Transport::wraps`** (loop-play-latency-hold, kkt 2026-10-27 item 1). Under an output latency the head wraps `latency` BEFORE the shown frame folds; released on the head's wrap, the ratchet then refused the real fold and the picture froze until a click (wine/WASAPI: a latency of a whole device buffer). `Player::video_playhead_lap` returns the frame and the lap of THE SAME reading (`DisplayLap`); `draw_preview` puts `(generation, lap)` into `preview_gen`. After a jump the shown frame holds the target for the latency (the pre-roll is silent). The perf panel's "Latency … ms" / "Callback …" rows are the diagnostic to ask for on such a complaint.

## GPU/platform (items 39, 53; video FX — items 181-187)

- The wgpu default `PowerPreference::HighPerformance` picks the discrete card → on hybrid graphics the PRIME copy of every frame slows down the WHOLE system. So the default is LowPower, unless a discrete card alone drives the monitors: `kt_gpu::display_power_preference` (idle-cpu; sysfs says who drives them, so on Windows it stays LowPower). The owner's panel read an integrated Raphael GPU. `WGPU_POWER_PREF` overrides it; `WGPU_BACKEND=gl` — a bypass of Vulkan. The active adapter is shown in the performance panel ("GPU: …").
- The software renderer is detected by adapter info; heavy glow is disabled with it.
- **Video FX and composite — on the GPU, the one executor (R.29, compute-kernels-render)**: the kt-gpu engine is created on the first frame of `ui()` from the eframe device (and again when a project is opened — KtApp is recreated, sw_render is reset) and is injected via `player.set_video_gpu`. If it was not created → no picture, and the panel says so; DeviceLost → "poisoning" until the end of the session: no picture, a notice once (t185). A plan the executor refuses (`TooLarge`) has no picture either.
  The performance panel line "FX: GPU (…)" / "FX: GPU lost: …" / "FX: no device" must be honest. The render window shows `BackendLine::None` with the reason, and the export fails.
  Export (render_dialog) builds ITS OWN headless engine via `app::export_video_gpu()` — the UI queue does not share time with the 4K export.
  llvmpipe = "a GPU is present". The live scenario `gpufx` runs this path.
- **No interface action waits for a picture** (ui-never-waits). `draw_preview` never composes: it asks `Player::ask_preview` and takes an answer with `take_composed` within `COMPOSE_GRACE` (3 ms; 5 s under `cfg(test)`, so the harness composes in its frame), else the last picture stays. The UI thread takes no lock another thread holds through long work (the engine's `inner`, a build, a join, a file open): a new call into kt-gpu or the player from a draw path checks that first. A frame of 100 ms or more is noted in the journal with its stages' wall time; read it on any stall complaint.
- **The GPU preview's picture stays on the device** (preview-throughput D2). The preview's thread presents through `Player`'s compose path; the frame goes from the composite into `GpuFxEngine`'s display texture, which `preview_display.rs` registers with egui's renderer once per texture. The bytes path (`compose_preview_into`, `ColorImage`, `tex.set`) stays for an executor with no display target (the harness): reading the frame back, premultiplying it and uploading it again cost the UI thread its whole frame. `preview_texture_id()`/`preview_glow_id()` are the only way to the picture's texture. The display pass reproduces `Color32::from_rgba_unmultiplied` byte for byte (t1525). The geometry dump's `compose.on_display` says which path drew; `gpufx` asserts it, or a silent fallback would look green.

## File DnD (items 47, 52)

- **winit 0.30/X11 does NOT deliver the mouse position during file dragging** (the XdndPosition coordinates are discarded, the movement is not sent) — the position is read directly from the X server (x11rb `QueryPointer`, physical px → points via pixels_per_point). Wayland file-DnD is absent in winit → an honest fallback to the playhead.
- Per-frame states (`dnd_hover`) must not be erased by an unconditional `take()`: the position lives while the hover goes on, and is taken ONLY on drop (`dnd_keep_hover`, a regression in t47).

## Multi-viewport (item 51)

- The detached preview — `show_viewport_immediate` (deferred requires `Send+Sync`, which is incompatible with `&mut self`). One `egui::Context` for all viewports — `TextureHandle` works in another window.
- `ctx.input()` inside a viewport is the input of THAT viewport: the shortcuts are duplicated by calling handle_keys from the window; Esc of the preview window is scoped locally (it does not trigger the global Esc cascade).
- Do not draw foreground overlays with rects of another viewport in the main window.

## Transitions and range markers (R.24, items 139–142)

- A Move drag onto a neighbor is classified by the pure `plan_move` (timeline.rs): one partial neighbor → a crossfade batch on release; everything else — a clamp STILL IN THE PREVIEW + a hover hint. New obstacles must get into plan_move (foreign is already there).
- A fade at the edge (R.25) — the same transition with an empty side: it is drawn as ONE diagonal (a crossfade — X), the window edge is pulled as usual (the empty side is not clamped by the body), and the items "Fade in"/"Fade out" appear in the clip menu only at a FREE edge (there is no neighbor and no fade yet).
- BREAKING gestures (moving a clip, deletion, punch-out) go through `KtApp::apply_batch_restoring` — it appends the return of the handles of the dead crossfades in the same undo step (R.26). A new delete/move path added bypassing it will again start losing material.
- The handles are drawn ALWAYS: in the transition window, to the left of the joint — the continuation of the incoming clip, to the right — the outgoing one (`transition_handle_rects`).
- The edges of a transition — apply_coalesced(SetTransition); a roll of the joint — a batch of trims (the window moves with the joint by itself, do not touch the offsets). The reconcile of transitions in the model is executed ONCE per batch — do not call it from individual mutations.
- The M gesture: region + cursor inside → marked_range by the region / toggle; outside — a point (the user's wording, item 142). The range strip lives on the time caption row; the end is grabbed on the flag strip; snap/stop — both edges.

## Background work is a job on the scheduler (one-scheduler)

- **A new background thing is a lane, not a thread** (`kt_time::sched`): a service with its own
  queue is a pump (`Lane::service` + `kick` on every request), a one-off is `post`, a finite task
  with progress is `BgJob::on_lane`. Pick the class: `Answer` for what a person waits for (a save,
  a media open), `Visible` for what is on screen (thumbnails, effect cells, reel strips),
  `Background` for the rest (posters, analysis, the index, the media watch, autosave). Visible and
  background pause while a player plays or an export runs; a job's loop asks `ctx.paused()` (a
  pump returns `More`) or `checkpoint()`/`BgCtl::should_stop` (waits on the gate). No `sleep`, no
  `wait_timeout`, no `recv_timeout` in a service: at rest nothing wakes.
  `BgJob::spawn` (a thread of its own) is kept for work that may hold a thread for as long as the
  outside world likes: an export, a download, the X clipboard.
- **The UI thread posts and reads** (`kt_time::block`, t2236): `draw_all` marks it; a file open
  (`open_source_indexed`), an fsync (`write_project_guarded`), a decoder join, a renderer build
  count there. A gesture that needs a file opens it on the `media` lane and lands in `take_media`;
  the answer is taken within `ANSWER_GRACE` (3 ms; the test's bound under `cfg(test)`, so a harness
  test sees the gesture land in its frame).
- **A pointer move starts no job**: the media watch is poked on the opening, a focus change and
  play/stop only (live `idle` counts `sched_jobs` among what a hover must not cause).
- **Opening a project stands nothing** (scheduler-followups, row 270, t2330, t2332, live `open_heavy`).
  Every UI open path posts `ask_open(path, OpenThen::…)`: the file is read (and a lesson's copy
  written) on the `media` lane, `take_opening` parses it in a frame and swaps the app; the lock is
  claimed after the swap (`claim_project_later`). `build_player` makes `Player::new_deferred` (its
  first version is built on its own thread) with NO source: `begin_load` sets the sync snapshot to
  the project's media and posts `load_sources` (the opens, the lengths and the missing-file notices
  land as `MediaThen::Load`). The lane is FIFO, so an edit's sync during the load runs after it.
  `replace_with` releases the closed app on an `app-drop` thread (its player joins threads and
  decoders) after dropping its lock in place. `KtApp::open` stays synchronous for the start and tests.
  `set_media_grace`/`hold_loads_for_tests` are the tests' seams for a load in flight.

## The persistent cache (persistent-cache)

- **One place sets it: `KtApp::set_persistent_cache`** (`copies_ui.rs`): the disk tier of frames and the source copies,
  by the mode in the start record (`cache_mode`; it outlives File → New, so `replace_with` and `run` set it again after
  the store comes). "Off" drops the frames' store and gives a playing copy's place back to the original; the files stay.
- A card's mark is laid out once per `Copies::stamp`, never per frame; its state reaches the interface by
  `Copies::set_notify` (`wake::soon`), the bars by `RenderCache::set_notify`. No text says "proxy" (t3450).

## Closing the program (close-while-busy, kkt-26.11.18 T1)

- **A disk call of the close runs through `close_write`** (found-defects 831, 971, t3609): on a thread, bounded, named
  in the trace. On a saturated disk an fsync or a rename over a file stands for tens of seconds in the kernel: on the
  UI thread it holds the close, on any thread it holds the end of the PROCESS (`_exit` waits for it too). So a record
  of conveniences has no fsync and is written at rest rather than at the close.
- **The close is bounded after its durability.** `on_exit`: pause, the autosave in flight (5 s), a
  Ctrl+S being written (30 s), the recovery file — then `Shutdown DURABLE` and `exit_watch::arm`: the rest
  (poster, offline park, telemetry, the drops, eframe's teardown, the C exit hooks) gets `EXIT_BOUND`
  (8 s), past it the watcher names what was waited for, flushes the trace and `_exit(0)`s. Never move a
  durability step after the arm, and never wait on the close path without `kt_time::shutdown`
  (t2950, t2951, live `close_busy`).
- **The close is named**: `note_close_asked` (journal + trace) when a close goes on; the trace is flushed
  at the end of `on_exit` and after eframe returns. `kt-cli trace <dir> shutdown` reads it.
- **A background thread wakes the UI AFTER its locks** (found-defects 750): `wake::` takes egui's context
  lock, and a UI frame holds it while it reads the shared state; a wake under a lock the UI reads is an
  ABBA deadlock (epaint's 10 s panic at the start).

## Writing the project to disk (R.31–R.32)

- **One gesture is one undo step, in a window too** (kkt-26.11.29 F6: "I press ctrl+z in curve automations - and it
  fucking undoes all my steps there"). A window coalesces its edits under its session's token; `KtApp::end_gestures`
  ends the step at the frame's end when a button was released, Enter or Tab pressed, or the focus moved
  (`TimelineModel::end_gesture`). Cancel restores the snapshot as a step of its own. t3278, live `undo_gesture`.
- **Ctrl+S writes on the `save` lane** (one-scheduler, row 98): the text, the write and both fsyncs; `take_saved` applies the outcome, and the asterisk clears only if no edit came while the file was written. A new save path posts there too, never writes on the UI thread.
- Periodic autosave runs IN THE BACKGROUND (serialization + writing on the `autosave` lane, which waits out playback): a synchronous write from `eframe::App::save` every 30 s dropped the FPS to zero (item 197). `App::save` is left cheap, the final write is in `on_exit`.
- **Under test the periodic autosave fires only when a test sets `last_autosave` back** (found-defects 1040): in a test build `autosave_from` answers a day ahead, so no harness test outlives the interval, and a test that needs the autosave sets the instant to now itself (layout_tests 40 s, ui_wait_tests, idle_tests t1833). The assertion of `layout_tests.rs` "autosave right after start — too often" is true by construction there. The product's branch of `autosave_from` is the live scenarios' (`KT_AUTOSAVE_SECS`).
- **Under test `LOCK_WAIT` is the test's bound** (`kt_time::TEST_WAIT`, as `ANSWER_GRACE` and `CLOSE_WAIT` are; found-defects 1039): no frame of a loaded run takes past it. A test that stages a lock that does not answer sets `lock_ask.past_bound` (disk_tests t3731, t3738) — never an instant a whole bound back, which a machine up for less than it has not.
- **A download of FFmpeg removes no version folder** (found-defects 1047; change `ffmpeg-download-keep-first`): a folder of the pin's name that is there when the unpacking ends stays whole, the answer is `KEPT`, and the window says what is kept and what to do, with no rescan of its own. An attempt holds `.download-<pid>.lock` from its first byte to its end, and `remove_stale` takes another attempt's leftovers only when its lock is free (found-defects 1250). t4802, t4803.
- **All edits of the model from the UI go through the wrappers of `KtApp`** — `apply`, `apply_batch`, `apply_batch_restoring`, `apply_coalesced` (item 200). A direct call `self.model.apply*` bypassing them does not move `model_rev`, and on it hang both the gate of the background autosave ("the revision is the same — the asterisk is cleared") and the frame caches (coverage, names, paths). The symptom of the defect: FX edits after taking a snapshot looked saved and were lost on exit. Live paths (drag, the window session) send a command ONLY when the value has really changed — otherwise the revision grows every frame of a gesture and needlessly resets the caches. Since input-without-work the model enforces it too: a command whose result equals the canon is no edit (`TimelineModel::revision` stays, no undo step), and the doors then bump nothing and hand the player nothing (t1873, t1874). A live drag that hands the player a project itself (the level line) does so only on a frame where the value moved (t1876).
- **`on_region_changed` does NOT call `Player::set_project`** (R.43 item 296). The region and `loop_enabled` are a "convenience", the engine does not read them from the project at all: the loop arrives separately via `set_loop_region`. `set_project` was a clone of the whole project plus a rebuild of both renderers, that is, a stop of the audio render thread: on an edit with 1961 events every shift of the region boundary emptied the ring and gave callback underruns. Since edit-without-rebuild it is one shared build off the UI thread, still a whole version: a convenience must not ask it. The edits of the CONTENT are conveyed to the player (`apply`/`apply_batch`). The guard — t286.
- **All writes of the project go through `write_project_guarded`** (item 199): the background write compares the model revision with the last written one and cancels itself if a newer one is already on disk. Without this the asynchronous autosave overwrote a fresh Ctrl+S with its stale snapshot — edits were lost. A new write path must go through the same function.

## Synchronization with the player

- **The player builds; the app hands a pointer** (edit-without-rebuild). `push_project_to_player`
  gives `model.doc_arc()` at the root (the snapshot the windows keep: one copy per state), and the
  player's `engine-build` thread builds the version off the UI thread. Nothing on the UI thread may
  call `AudioRenderer::new`/`VideoRenderer::new` or wait for a build (t2008). A UI cache of what the
  player's renderer answers (decode qualities, reel coverage) keys by `player.built_seq()` next to
  the revision: the build lands after the edit.

- **Everything that is synchronized with the player "on change" must also be synchronized when a project is OPENED.** Lesson (item 54): the loop region was passed only from `on_region_changed` — a loaded file with a loop played linearly past the region.

## Timeline geometry

- **A bar the program scrolls itself is painted by `widgets::paint_scrollbar`** (kkt-26.11.29 F12): from egui's scroll
  style, as a `ScrollArea`'s is. A new self-scrolled area does not paint a bar of its own.
- Mapping of positions outside draw_timeline — only through `TlGeom` (the frame cache, display rows from `Project::rows()`); do not create formulas "offset(kind)+lane" outside TlGeom (t47/t50).
- **Rows of DIFFERENT height (R.35 item 1)**: the service rows (morph/camera) are three times lower than the clip lanes, the floor — `THIN_ROW_MIN` (a row of 5 px cannot be hit with the mouse). The rule is one — `row_height`; the tops of rows are prefix sums `row_offsets`, and they lie INSIDE `TlGeom` (a private field, filled by `new`) — they cannot diverge from `rows`.
- **Not a single division by the row height.** "How many rows were passed" — `row_at_y_unbounded`, "where is the row" — `row_top`/`row_center_y`, "the fraction within the clip lanes" — `lane_y(kind, lane, frac)`, the zoom anchor — `anchor_at`. The formula `(rel / lane_h).floor()` is wrong for any mixed heights, and this is exactly how the clip drag computed the row.
- `vertical_layout` takes TWO counters (clip rows and service rows): the weight of a service row is 1/3, therefore three morph tracks cost as much as one clip lane. The limits 30/84/16/120 are not to be touched — they were set at the user's request (R.6).
- `KT_GEOM_DUMP` gives each row its own `"h"`; `lane_h` at the root of the dump is the BASE height. Live scenarios read `row.get("h", g["lane_h"])`.

## Two processes: the supervisor and the crash window (render-crash-and-recovery)

- **`kinetren` runs itself twice.** `main` asks `supervisor::run()` first: without `KT_SUPERVISED`
  the process is the SUPERVISOR — it starts `current_exe()` with the same arguments as its child and
  waits, initialising nothing (no eframe, GPU, FFmpeg, telemetry). The child is the editor. A crash of
  the child (panic = code 101, abort, a fatal signal, a non-zero code, a Windows exception) opens the
  crash window IN THE SUPERVISOR; code 0 and SIGTERM/SIGINT/SIGHUP open nothing. The owner: "the crash
  window right after the crash, not who knows when" — a dying process cannot draw it.
- **The child dies with the supervisor** (Linux, `PR_SET_PDEATHSIG`): live scenarios and the session
  manager kill the process they started. On Windows a killed supervisor leaves the editor unwatched.
- **The crash window is not a `KtApp` window**: no shell, no `WINDOWS` row; it never touches eframe's
  storage (it would overwrite the editor's window geometry) and reads the language from `app.ron` as
  text. Under `KT_GEOM_DUMP` it writes `<dump>.crash.json` (button rects, texts).
- **A report the window showed carries `shown:`**: the next start takes it (telemetry) but does not
  ring the bell again. "Restore the project" restarts the child with `KT_AFTER_CRASH=1`, and the
  recovery offer is then not quiet.
- **The dialog without GPU (`gpu_say`) never waits for a hand in a test build** (`cfg!(test)` →
  stderr on every platform, bad-gpu-is-said D5): a box with no person holds the process for ever —
  t4933's caught death on the real Windows runner held the `windows-test` job to its timeout
  (winit 0.30.13 refuses an EventLoop on any thread but the process's first one, and a test runs
  on the harness's worker thread; the person's crash path keeps the window on `main`, where it
  already lives). The same class: WER's `DontShowUI` on the runner (ci.yml), the file picker under
  `KT_FILE_PICK` (R.67).
- `KT_NO_SUPERVISOR=1` — the editor in the first process (debuggers attach to it). The live bench's
  `crash` command panics on the UI thread; nothing else crashes a run on purpose.
- **A native crash is reported at the signal** (segv-crashes, `kt-crash`): the editor's process
  installs the handler first thing (`journal::install_crash_handler`), which writes
  `kt-app-crash.raw`; the supervisor symbolizes it in `gather` (the child's pid finds the run's
  telemetry-journal lines), the next start absorbs one no supervisor took
  (`journal::absorb_native_report`). Nothing in the handler may call into the program. A test that
  crashes on purpose does it in a child (`t1072_child_body` modes).
- **A GPU error is a journal line, never a crash** (gpu-errors-survive): `run` sets
  `kt_gpu::errors::set_sink` to `journal::log("GPU", …)` and watches eframe's device in the creation
  closure; `ui()` calls `kt_gpu::errors::display_frame()` first (it spends a refused reconfigure's
  hold). The owner's kt26.11.10 died on a maximize while a loop played: egui's `Surface::configure`
  found the queue busy with the preview's present. Live `resize_loop` meets that race through the
  bench's `gpu_busy` and is red on the old code.
- **On GL nothing but the UI thread calls into eframe's device** (gl-context-holder): `init_video_gpu`
  builds the preview's engine off it (`kt_gpu::preview_engine_off_display`) and `take_video_gpu` takes
  the bytes path (`display_ui_only`, the dump's `compose.ui_only`). Three live scenarios died at one
  second of the stage-15 finish.sh in egui's paint on "Could not lock adapter context": a thread of ours
  held the window's GL context, stalled by the system. A new background call into
  `frame.wgpu_render_state()`'s device must not exist on GL; the bench's `gpu_busy` skips GL, its
  `gl_stall` holds the preview device (live `gl_stall`, red on the old route).
- **Every wgpu device opens through kt-gpu's one instance** (`kt_gpu::GpuContext`, `compute::open`,
  `adapter_facts`): a new `wgpu::Instance::new` in kt-app is the race that killed t985, t986, t1312
  and t958 under load (segv-crashes D4).
- **The journal is per run** (`journal::start_run`, a fan of four previous runs, a header with the
  version, OS, FFmpeg major, pid and local time with offset); `last_run_tail` is what the window shows.

## The telemetry journal (telemetry-journal)

- **One local file of what happened and what the person did** (`tele_journal.rs`,
  `<data_dir>/telemetry-journal.log`, never sent, never read by `telemetry.rs`). `record(kind, text)`
  stamps at the CALL: never record a past event later with `record` — hand its moment in with
  `record_at` (a run of repeats, a long frame stamped at its start). A writer thread blocked in
  `recv` appends without a buffer; it must never get a timer (t1964).
- **A new place where the person acts gets a record**, or a complaint about it cannot be placed: edits
  come by themselves through `telemetry::signal` (`on_signal`), windows through the shell, the effect
  selection through `chain_strip`; anything else calls `tele_journal::record(Kind::Act, …)` in
  English, with no path (`project_act` names a file by its file name; `file_names_only` strips the
  rest).
- **The Diagnostics notes are the load watch's** (`load_watch::probe_notes`, at the second they
  happen): `sample_perf` runs inside a frame, which on a pause is the next mouse move. Underruns come
  from the flight ring's SNAP through `flight_sink`. A new problem note goes there, not into a frame.
- **Tests bind their own journal** (`tele_journal::testing::bind`) BEFORE building the app: the flight
  sink takes the journal current where the player is built. Without a binding `record` is a no-op.

## Tests and the person's data directory (render-finish-crash)

- **Every path of the program's data hangs off `journal::data_dir()`**, and in a test build it answers
  `<temp>/kt-test-data-<pid>` (or the test's own `KINETREN_DATA_DIR`). Never ask `kt_dirs::data_dir()`,
  `local_dir()`, the FFmpeg download roots, `eframe::storage_dir`, `HOME`/`APPDATA`/`XDG_DATA_HOME`
  directly: t1311 counts those calls, and a site that resolves on its own writes into the owner's
  home from the tests again (his journal was rotated away by test lines until 2026-11-01).

## Debug env

- `KT_AUTOPLAY=1` — play right after opening (performance measurements without input).
  `KT_REQUIRE_GPU=1` — require the GPU (a failure to create it is visible as a notice).
- `KT_PREVIEW_SIZE=WxH` — the preview's size at the start, without the menu (measuring full quality).
- `KT_PREVIEW_READBACK=1` — the preview's bytes path on the GPU (compare a picture or its cost with the display path, preview-throughput D2).
- `KT_SIMD=0` — a forced scalar in the audio kernels (R.32): the AVX2 path is byte-for-byte equal to the scalar one, so the switch is visible only by speed.
- `KT_DETACH_PREVIEW=1` — start with a detached preview.
- `<KT_GEOM_DUMP>.load.json` — the load watch's counters and thread ticks, four times a second under the dump: at rest no frame writes the dump itself. `live-ctl` wakes the UI when the bench's file changes; a throttled dump asks for one more frame so the last state lands. Its `work` also carries `wand_file_frames_ns`,
  `wand_reel_frames_ns` and `wand_builds_ns` — the time of the wand's pass's three counters (a frame's cost is count ÷ time).
- `KT_GEOM_DUMP=<file>` — write the timeline geometry for live scenarios (R.27): the zone of tracks, zoom, row centers in window coordinates.
- `KT_FILE_PICK=<path>` — the answer of the system file-picker dialog (R.67): on Linux rfd goes through xdg-portal, which is absent in Xvfb, and silently returns "nothing"; the menu item in a live scenario is pressed for real, only the choice itself is substituted.
- `KT_METER_DEMO=1` — feed fictitious levels into the meters: the look of the meter (glow, zones, peak strip) cannot be checked without audio hardware, and "by eye from the code" it has already broken twice.
- `KT_DECORATIONS=1` — restore the window's WM decorations (a fallback for capricious WMs; by default the window is borderless, the toolbar = the titlebar, resizing — the `resize_zone` zones along the perimeter). Under wine the system frame is the default (the WM decorates a borderless window anyway and covered our row); `KT_DECORATIONS=0` forces borderless there. ONE decision — `window_frame::current()` → `KtApp::window_frame`; nothing else reads the variable.
- `KT_VIDEO_DEVICE=none` — the program as a machine with no video device shows it (lost-device-words, found-defects 1188): the preview's engine is not built and the bell says why, so the preview's place shows its words for a missing device — the live scenario `no_device_words` cannot make that state otherwise, the UI and the preview sharing the display's device. ONE read — `init_video_gpu`; nothing else reads the variable.
- **The video device's recovery machine** (video-device-recovery D2/D3/D5/D6, `video_recovery.rs`, tasks 4.1-4.4): a loss the device's callback says lands in kt-gpu's numbered queue and a wake hook; once per UI frame `draw_all` reads the queue (`note_video_losses`) — a loss of the display's or the preview's device poisons the player, a loss of the headless device takes the slow/ahead executors off it and the bases (`kt_gpu::base::Slot`s) open again on the new device, the setters taking the new ones. The machine (`VideoRecovery`) steps on the frame's facts: five attempts, the pauses 1/2/4/8 s re-armed on every frame the machine runs (egui's asks are per frame), given up into the words and the button, up when an executor stands and a frame lands. ONE body `restart_video_device` — the button under the preview's words (docked and detached) and the notice's button. The loss's block (D5) is built from facts that need no lock of the player or of the model (`gather_block_facts` → `loss_block`): the journal's `GPU-LOSS` record, a `GPU-RESTART` line per attempt, the crash report's `--- the video device ---` after the flight recorder with the session's count, the trace's `video_lost`/`video_restart` events. The builders: the program's is the start's body on the device the first frame kept (`video_rs`); the tests' is `set_video_builder_for_tests`; no builder — no attempts (the lost-device-words tests keep their rest).
- `KT_VIDEO_DEVICE=lost-after=N` / `lost-for=K` (D12, task 4.6) — the stand-ins of a live loss, ONE read in `take_video_gpu` where the executor is handed out; the wrapper is `kt_engine::testkit::LostGpu` (lost-after=N: whole N composes then DeviceLost on every ask — the picture returns by the first attempt; lost-for=K: the K rebuilds after the start all die — the machine gives up, and the button's rebuilds come plain; the start's executor is the loss itself, not counted). `none` is `init_video_gpu`'s door; a wrong value says why in the bell once. The live scenario `device_recovery` runs both; nothing of the stand-ins stands without the variable.
- **Shift+wheel in egui arrives as scroll.x** (smooth_scroll_delta) — the vertical gestures of the timeline read the raw `Event::MouseWheel` with modifiers (item 12 of R.6); the pan branch is gated by "without Shift".

## egui traps that cost rounds (R.16)

- **`ui.max_rect()` inside a `ScrollArea` is the VIEWPORT in the content's coordinates**, not the panel: when scrolling it moves together with the content. Decisions like "the cursor left the widget" must be made by `ui.clip_rect()`. Because of this the media bin counted a move to the bottom edge of the screen as "dragging out onto the timeline" and rolled back the positions — and the content physically could not become longer than the screen, so it "does not scroll even with the wheel" (item 118).
- **The wheel over a `ScrollArea` is muted during ANY drag** (`dragged_id().is_none()` in `scroll_area.rs`). Make a programmatic scroll via `ui.scroll_with_delta_animation(..., ScrollAnimation::none())` — it goes through `pass_state` and is not suppressed by this gate; with a motionless cursor in the auto-scroll zone a `request_repaint` is mandatory, otherwise the frames stop coming.
- **`key_pressed` turns ON the keyboard AUTOREPEAT.** For "holding" read the events: the first press — `Event::Key{repeat:false}`, the end — `key_released`. A held space previously sent a series of play/pause (item 120).
- **`lane_order_insert` puts the row before the next track of ITS kind**, and if there is none — at the end of the list. "Insert below the clicked row" after it requires an explicit permutation of the display row (item 122); with R.56 the number of a new track is the RANK of the row, and the order and the insertion go in ONE batch (one undo step).
- **Everything that shows a state must also show a TEMPORARY state.** A speed-up by space changed the real speed, while the speed widget showed "1×" — this was found only by a live check (item 120).
- **`#[cfg(test)]` in the middle of a UI file TRUNCATES the catalog scanners** (R.49). `font_tests::sources()` returns the file UP TO the first line `\n#[cfg(test)]` — so the test literals are thrown out of the scan. A side effect: an attribute placed in the middle of `app.rs` makes the whole second half of the file "invisible", and t125 declares two dozen live keys unused. Keep the test wrappers at the very end of the file or do not create them at all.

## Localization (R.19) — read BEFORE ANY edit of text

- **The source language of the codebase is English.** Any new string literal (UI, log, `#[error]`, `eprintln!`, panic) is written in English. The Russian interface text lives ONLY in `i18n/ru.toml`; comments and `docs/*.md` are in English too. The literal rule is fixed by test 131.
- **Not a single label outside the catalog.** `tr(k::section::CONSTANT)` for strings without arguments, `tf!(key, a, b)` — with arguments (placeholders are positional, `{0}`/`{1}`: Chinese and Arabic regularly need a different order). The constant's path is written IN FULL: test 125 searches for usage by it, and an abbreviated `use` would hide the key.
- **There is no plural form.** We write "noun: N", not "copied N clips": this is the user's rule from the wording "the Russian sample is shown as data: "clips copied: {}"", and it also removes the tables of plural forms for five languages.
- **The order of fonts in `install_fonts` must not change.** The Noto subsets go AFTER Ubuntu-Light and Phosphor: Latin and Cyrillic must stay behind Ubuntu-Light (Noto CJK contains them too), the PUA icons — behind Phosphor. The precision of the predicate "an atom of an Arabic letterform" in `i18n::bidi` holds on this order, and on it the whole order of Arabic text rests.
- **Arabic: egui 0.36 shapes the cursive script, but does NOT reorder.** The runs are cut by the font letterform (a space breaks the phrase), harfrust reverses the glyphs inside a run itself, and the runs are laid out in logical order. Therefore the WORDS are rearranged, and the characters inside a word remain logical; a per-character `reorder_line` makes it worse. The analysis — `src/i18n/bidi.rs` and item 126.
- **The contents of a `TextEdit` are never reordered** — only the catalog strings. Otherwise the cursor and the selection would diverge from what is shown.
- **The window title ≠ its id.** `Window::new(title)` derives the `Id` from the title, and the window position lives under it: every window must have an explicit `.id()`, otherwise changing the language will reset the position of the dialog (test 129).
- **A window is made only by the shell; its kind decides Esc, cross, scroll and width** (shared-window-shell). `window_shell::Shell::new(id, title, Kind)` (and `window_shell::modal`) is the only way to a window; the site gives its kind (`Tool` — close and keep edits, `Dialog` — cancel, `Progress { why }` — no cross, Esc does not touch it) and, where the kind allows, its size and place. The cross and Esc come back as one `Closed`, so the site runs one action for both. Esc closes the window ON TOP: `begin_frame` lists the previous frame's windows in layer order, `escape_action` picks the last, `arm_esc` hands it back — one window PER PRESS: a slow frame reads several (found-defects 905, t3291). There is no window-level scroll — the body scrolls in `widgets::window_body` (the morpher window's `.vscroll(true)` widened it one physical pixel per frame at the owner's zoom 1.1). The guard is t921; the width — t918/t923; Esc — t919/t920/t922.
- **Every window is resizable and its body FILLS it** (windows-fill-their-area, kkt-26.11.01 item 12 —
  "a needle's eye … I am tired of reminding"). egui sizes a `Window` by its CONTENT, so only a body
  that fills makes a window taller: every window draws its content through `widgets::window_body`
  (with an action row) or `window_fill`/`window_log` (without). A site gives `.size(default, min)`
  or `.width(w, min)`; with `.width` the window FITS its content for two frames, then fills — and
  its minimum height must stay UNDER its content, or it opens fitted and jumps to the minimum (t918).
  A window opened per object adds `.remember("<family>")`. A fixed size in window code (a screen
  fraction, `max_height(<n>)`, `set_width(<n>)`, `desired_width(<n>)`) needs a row with its reason in
  `ALLOWED_FIXED` (t1127); t1125 drags the corner of every registry window and checks the body
  took the room. `ScrollArea` is bounded by its parent's CURRENT room: a scroll that must reach a
  height (a popup gallery, a fresh window's fit) says so with `min_scrolled_height`.
- **A frameless button in a row that sets a window's width grows on hover.** egui adds the frame's stroke (1 point per side) to a `selectable_label`/frameless button only while it is hovered; the window keeps the widest content it ever had (`Resize` only grows), so one hover widened the project settings window by two points for good. In such a row draw `Button::selectable(..).frame_when_inactive(true)` (t918).
- **Strings assembled in a background thread must not be translated** — the language lives in the TLS of the UI thread. DATA travels over the channel, and the string is concatenated at display time (this is how the render result summary is done).
- New text → `i18n/en.toml` + `ru.toml` + three translations; the rules for the translator are in `i18n/README.md`. New hieroglyphs → rebuild the subsets with `python3 scripts/subset-fonts.py` (otherwise t100 turns red, and correctly so).

## UI texts (item 17/21/25 of R.7 — the user's requirement)

- Do NOT make obvious labels. A value with a unit explains itself: "100 px/s", "1280×720", "30" in the FPS combo — without the prefixes "zoom:", "Resolution:", "FPS:". A state visible through the button highlight (Loop) or through the value itself must not be duplicated in text ("(loop)", "(stop)", "≠1×").
- All hints go through `KtApp::hint()` (the bottom right of the status bar only: no popup — item 14 of round 8 and checklist 10; `theme.rs` mutes egui's own tooltips, so a bare `on_hover_text` says nothing), not a bare `on_hover_text`. t4613 holds the count of the bare ones.
- **A hint with words of its own goes through `app::hint_when`** (found-defects 947, t4613): `hint_into` takes its text ready, so a `tf!`, a `format!` or a `String` made for its argument is an allocation on every frame, hovered or not; `hint_when` runs its closure on the frame that shows the hint. A plain `tr(..)` (a `&'static str`) or a `&str` that exists already stays with `hint_into`.
- The hint text itself is taken from the catalog (see the section "Localization").
- **`docs/guide/shortcuts.md` is THE key reference** (the site shows it as `/docs/shortcuts/`, change `guide-shortcuts-reference`). A new or changed binding or gesture updates its row in the same commit, and the row says only what the handler does (checked against the code, not against a hint or the old landing). Keys are `<kbd>` caps in `| Keys | Action |` tables; `readme-check.py` (class `markup`, t869) refuses anything the site cannot render.

## X11 StartDrag/BeginResize (item 28 of R.7)

- `_NET_WM_MOVERESIZE` takes the pointer away from the application: ButtonReleased does NOT arrive, egui holds `dragged` forever, and ALL the rest of the UI loses hovered (scroll/hovers are dead until the next click). After every `send_viewport_cmd(StartDrag|BeginResize)` `KtApp::release_pointer_after_wm_grab` is mandatory (ctx.stop_dragging + a reset of the pointer).
- The "mouse over the widget" gates for the wheel are `contains_pointer()` + `i.pointer.hover_pos()`, NOT `response.hover_pos()` (the latter is suppressed by someone else's active drag).

## The preview of an event computes with the SAME map as the render (R.37 item 3)

- The waveform and the filmstrip mapped a pixel to material LINEARLY and ignored even `reversed` — a slowed clip drew something other than what it plays. Now both go through `kt_engine::ClipWarp::material_off`: the formula lives in the engine, do not create your own in the UI (the same rule as for the timeline geometry).
- The filmstrip's step is chosen by the CONSUMED span of the source (`ClipWarp::used`), not by the length of the event: otherwise a slowed clip takes a step twice as coarse and degenerates into repeated buckets.
- The quantization of the thumbnail key to the ladder FROM ZERO OF THE FILE is untouched — the shared cache with the bin is intact (t62). Stretching does not generate a new decode (invariant No. 8): only the mapping "pixel → key" changes.
- **The warp map is in the cache by `model_rev`** (`warp_maps()`), next to `coverage_cache`/`names_cache`. Building the profile for every pixel column is an allocation in the draw path (invariant No. 12). The cache key is a PAIR (revision, number of clips): the model is replaced wholesale without a revision bump when a project is opened and in harness tests.

## The effects picker — the gallery of thumbnails (R.54, items 430-432)

- **`MenuConfig::close_behavior(CloseOnClickOutside)` on the picker is mandatory.** The egui menu default is `CloseOnClick`: the popup closes on ANY click inside, including a click on a thumbnail — with it the gallery is stillborn. A choice closes the popup with an explicit `ui.close()`. The guard — t547 (input inside the popup does not close it).
- The thumbnails are computed ONLY by `FxThumbService`, and the base frame is given to it by the caller as a ready image. Invariant No. 8 holds: drawing may only ENQUEUE, the dedicated thumbnail worker decodes. This service has no decoder of its own, no sidecar DB and no persistence (the expensive half of the preview is already stored as a JPEG in `thumbnails`; persistence exists in the neighboring service of reel previews — there nobody has frames in the DB, R.58 item 463).
- **A cell BELOW THE SCROLL FOLD is neither drawn nor computed** (`ui.is_rect_visible`). The list is laid out in full — the scrolling needs the full size — and without the guard a single opening of the gallery ordered 160 thumbnails with a dozen and a half visible. Worse: an invisible cell honestly published its rectangle below the popup, and the live scenario clicked on it PAST the popup, into the timeline.
- **The accessible name of a cell is compound** ("Blur Heavy", while the visible caption is short). The dictionary of variants is shared across the registry: "Soft" exists for six kinds — without the effect's name neither a screen reader nor the harness can tell them apart. The concatenation is INSIDE `widget_info` (the closure is called only when accessibility is enabled; in a normal launch this is zero allocations).
- **The base frame: the exact thumbnail → the media poster → the built-in sample.** There are no empty cells. A NESTED clip has no frame and cannot have one (the reel has no file of its own, item 395) — so the sample at once. For effects visible only through transparency (`DropShadow`), the sample is given with transparent margins — on an opaque frame the shadow is identical by construction; on a REAL frame of the event we do not substitute, there passthrough is honest.
- **The moment is frozen only during PLAYBACK.** On pause the strip follows the cursor (it is motionless — the picture is stable), during playback it stays at the last value: recomputing dozens of cells at every clock quantum is pointless, and a flickering strip is worse than a slightly stale one.
- **The mis-click guard of 800 ms watches the DECODE ORDERS, not the render** (the owner's request "try to do it a second later (in case it was a mis-click)"): the render from ready frames and the sample goes at once, it is cheap. The countdown starts from the opening of the FX window.
- **Busyness and redraw.** The service is a lane of the scheduler (class `Visible`, one-scheduler): a player playing or an export running pauses it by their votes, nothing in the frame sets it (it slept 25 ms between renders by a per-frame `set_busy` before). The gate `request_repaint_after` hangs on "the work is ALIVE" (`pending()`), not on "the picker is open": an open menu has no right to keep 60 fps while idle (defect t38).
- **Editing the generator's parameters invalidates the cells too** — `FxThumbService::invalidate_media` stands next to `ThumbService::retune_media`: the cell key remembers `ThumbKey`, and that does not depend on the parameters (the twin defect of item 412).
- **The cache of egui textures lives IN THE SERVICE, not in `KtApp`** — and this is not a matter of taste: the FX and morpher windows hold `&self.model` inside the ui closures (the morpher also calls its methods via `&self`), and a `&mut` to an application field does not fit there. `RefCell`, not `Mutex`: only the UI thread touches the textures.
- **The strength axis (item 433): a drag over a cell leads a blend of the neighboring points of the row** `[template, variant₀, …]`, the release adds what is shown, and a click WITHOUT movement is still exactly the named variant (t254). The count is from the CENTER of the cell by the absolute pointer position, not by accumulating `drag_delta`; on the release frame `dragged()` is already false, so `drag_stopped()` is read too. The axis is QUANTIZED (8 steps per interval): each position is its own recipe and its own render. "The main parameter" for a kind is deliberately NOT declared — two curated points are blended, and the useful range need not be invented (the analysis — item 433).
- **Categories are grouped AT DRAW TIME** (a stable sort by first appearance): the registry is sorted by meaning, and the heading "Stylization" would otherwise be printed five times. The order of the registry inside a category stays intact.

## Reel preview — frames and peaks by offline render (R.56, item 452)

"A reel has no filmstrip and cannot have one" was an incorrect record of a correct observation: a THUMBNAIL BY FILE is impossible (the reel has no file, and it must not be given a path — the watchdog would paint it offline, the index service would go at it with ffmpeg). The content, however, is rendered offline by the same composition code as everything else.

* **The `reel_preview` service** — the shape of a SERVICE (a queue, dedup, a negative cache, one job at a time), the key — `(reel, content_hash)`. **With R.58 (item 463) it has a DISK TIER** in the same sidecar — the `reel_*` tables keyed by (reel, revision, media file fingerprint). The earlier note "it is not put into the sidecar: its schema is keyed by the identity of the FILE" is WITHDRAWN: the identity of the file is what `ensure_media` is keyed by, not the schema — there are no foreign keys in it, and the media fingerprint we carry ourselves, because `content_hash` sees the edit but not a substitution of the file under it. DB reads and writes happen in the thread of the TASK; drawing does not touch sqlite at all.
* **The request is placed BEFORE the draw loop and by key** — therefore scrolling and zooming do not generate orders (invariant 8), and a repeated request is removed by dedup.
* **A release an event shows is never evicted** (idle-cpu, t1830). `set_live` tells the service what the view shows; `MAX_REELS_READY` bounds only the rest. A seventh release once went round: the cap evicted one, the frame asked for it, its job evicted the next, one job per UI frame, on a pause, driven by the mouse. `wants` answers before a request clones the document.
* **One sidecar row per release, not per reel** (`reel_row`, t1831): an instance without overrides keeps the reel's id, a set of overrides has a negative row of its own. One row let the releases overwrite each other, and all but the last rendered on every opening.
* **Pausing is mandatory:** the offline render decodes files, and during playback it would take the CPU away from real time (invariant 6). Its jobs run on the `reel-preview` lane (class `Visible`), which the scheduler pauses by the player's and the export's votes (one-scheduler); nothing in the frame sets a pause.
* **An offline frame is kept only COMPLETE** (catch-up-shows-loading D6, t2419): `compose_offline_frame`
  drops an incomplete composite (a layer absent, the stages after it run over the rest), and the strip and
  the poster open a missing file as its placeholder, as the editor does, so they show what the preview shows.
* **The frames go out BEFORE the peaks:** the audio of the reel is computed for longer, and until then the waveform is honestly empty. The mini-map remained a placeholder.
* **The moment of the frame — the same map "event tick → material"** as for a file (t549): a slowed or mirrored instance is paged through correctly, and a second formula for this was not created.
* **`VideoRenderer`/`AudioRenderer` in kt-app are created only by the render dialog and this service** — the guard t602.

## Thumbnails and the sidecar DB (item 1/14 of R.7)

- **The thumbnail — in the proportions of the KIND of the source (R.62, t719).** The order is `thumbs::thumb_quality(info.view_size())`, not the constant 320×180: the decoder returns a frame of exactly the requested quality, and the constant gave a squashed vertical clip. The filmstrip cell centers a narrow thumbnail (`thumb_cell_fit`), the margins are the body of the event. Sidecar: a row `thumb_meta` (media → size) — without it the thumbnails of the media are considered old and are rebuilt; do NOT bump `SCHEMA_VERSION` for this (it would wipe the index and the peaks of all media).

- The keys of `thumbnails` are an exact PK (media, t): a "nearest" frame only through `MediaIndexDb::thumbnail_near` (the bin scrub reuses the filmstrip thumbnails). Do NOT extend `ThumbKey` (the shared cache bin↔timeline, test 62) — the near tolerance is passed as a queue parameter.
- **The translation "event tick → source frame" is ONE function** (`thumbs::material_at` / `material_key_t`, R.54): it is asked by the filmstrip, the waveform and the picker's thumbnails, therefore the keys are shared and new decodes are not generated by display. R.37 item 3 moved the stretch into `ClipWarp::material_off`, but left a hole: a REVERSED event without a warp has no map at all (`clip_warp` returns `None` — a reverse is not a warp), and the earlier `map_or(tl, …)` took the material directly. The first column of a reversed event showed the first frame of the piece instead of the last (t549, red on the old formula).
- Everything that may "fail" in the worker (the duration, the decode of a key) must publish a FAILURE (durations=None / the failed set) — otherwise the UI re-orders on every frame, and the FFmpeg-open counter grows in proportion to the interface's FPS.

## Panels must not swell from content (regression of R.7.1 item 3)

- `Panel::left/right` in this fork gives the panels a width ACCORDING TO THE CONTENT if the content requires more: `ScrollArea::auto_shrink([false, ..])`, `ui.set_min_width(available)`, a `Grid` with `TextWrapMode::Extend` and fixed `set_width` inside — all of them press on the panel. Symptom: the left column spreads out and the central area (the preview) collapses to nothing — "the preview vanished somewhere".
- Rules: by width — `auto_shrink([true, _])`; multi-column metrics — `ui.columns` (divides the available width) + `Truncate`, NOT a `Grid` with Extend; the bin's cards — width `available.clamp(min, PREVIEW_W)`; the safety net — `Panel::max_size`.

## UI/UX is made FOR THE USER (the requirement of item 17 of R.8, tightened by item 11 of R.11 — read first)

The rule appeared after three rounds in which the interface "compiled and drew", but could not be used, and it was rewritten as a checklist after the user sent comments about the same approaches for the FIFTH time. If you write UI code and have not run through this list — the item is not closed, whatever a green `cargo test` says.

### Checklist before closing ANY UI item

**Part of this list now BREAKS THE BUILD instead of asking.** R.38 showed that prose does not work: three complaints of that round violated rules 1, 7 and 17 VERBATIM, and right next to them stood the note "a repeated comment = the rule was not written down". The rules were written down. Therefore `apps/kt-app/src/reach_tests.rs` appeared:

- **t252** — there are no orphaned commands. An implemented command that no line of the application creates is a feature unavailable to the user (this is how the named areas of R.35 were lost: four commands, unit tests green, nothing to delete the area with).
- **t253** — every entity of the timeline has a full set of verbs. The table is exhaustive over `TlEntity`, and `TlEntity::ALL` has a fixed length: **a new entity will not build** until it is stated how it is renamed and deleted. "There is no verb" is accepted only with a reason, "it is elsewhere" — only with a reference to a test.
- **t254** — a click reaches its target: pressing and releasing in the center WITHOUT movement must give an action. `dnd_drag_source` is forbidden throughout the application.
- **t255** — a long name is truncated, and does not blow up the strip.

An item of the checklist without the mark "closed by test N" is a request for a new test, not permission to check by eye.

1. **Did you hit with the mouse the first time?** *(partially closed by t254: the click reaches the target; the width of the grab zone and "is it convenient" — in prose.)* Perform the action as a person: hover, press, drag, release, press again. If one has to aim — a defect, even when "the function works". The grab zone can and should be wider than the drawing: the window edges 8 px, the corners 16 px, the separators `resize_grab_radius_side = 8`, the fader wider than the widget. The visuals do not change in the process.
2. **Does it work DURING PLAYBACK?** The gate "only when paused" is set only if without it an invariant of the engine breaks, and not "to avoid thinking". The player can seek on the fly; the input window, search, markers, navigation must work during playback.
3. **Does nothing jump?** *(partially closed by t255: a long name does not grow the strip.)* The width/height/layout does not change when switching a mode, opening an input field, changing the text or the number. Fix the width by the gallery of the longest variant, not by an "approximate" number.
4. **The default is the useful one.** The useful mode is on by default, and a modifier TURNS IT OFF (a magnet, not "hold to snap"). The user must not have to configure the program in order for it to behave normally.
5. **An action does not extinguish a neighboring state.** Removing a region does not turn off the loop, the autosave does not clear the asterisk, a change of mode does not lose the layout. Side effects "for company" are a defect.
6. **There is a limit.** Everything stretched by the mouse has a min AND a max (the meter panel, the column width, the zoom). "Stretched it to half the screen" is about a missing `max_size`.
7. **The text fits.** *(closed by t255; the truncation helper is one for all places — `widgets::elided_name`.)* A long name does not stick out of its zone and does not overlap someone else's: measure `layout_no_wrap` + `galley.size()` and decide (truncate with an ellipsis / a label with a backing / wrap), rather than hope for "usually short".
8. **The widget is fitted into the program, not "put in".** A standard `TextEdit`/`Slider`/`ComboBox` in the middle of a branded toolbar is sloppy work — the input is drawn in the same rectangle and with the same font as the value it replaces. The user's wording: "you must not just slap an input field in there".
9. **Nothing superfluous appeared.** No checkboxes "out of place" (modes — as icons, as in file managers), no obvious labels ("zoom:", "FPS:"), no textual duplication of what is visible through the highlight of a button.
10. **The hint is exactly one and in one place** (item 14 of R.8): the bottom right of the status bar through `KtApp::hint()`, the priority hover → mode → message → the standby line. There are no pop-up popups or instruction overlays in the program. A greyed control's hint is the one that says why it is greyed: egui never reports a disabled widget `hovered()`, so `app::hint_into` asks `contains_pointer()` for one (found-defects 1034, t4625); a new hint path for a control that can be disabled goes through it. Words of the hint's own are made on the frame that shows it, through `app::hint_when` (found-defects 947: t4613 reads every `hint_into` call of the sources and holds the count of the bare `on_hover_text`).
11. **Non-printable characters are checked against the font** — see the separate section below. A square placeholder for the user = you did not check.
12. **Background work does not get in the way.** Autosave / re-ordering of thumbnails / invalidation of caches are not done during a gesture or playback and do not jerk the interface more often than a human needs.
13. **DO NOT WASTE SPACE (the requirement of item 4 of R.12).** Before creating a new strip, row or column, you must check whether this can be placed in an ALREADY occupied spot: on the same row in a different color, in a gap of a line, over the background, to the right of existing text, in a field that is already empty. A strip across the whole width of the screen for the sake of a caption that appears rarely is a defect, even if "it is neater that way". The references: the name of a marker is written on the time caption row (not in its own strip — item 3 of R.12), the name of a bin group — in a gap of the top frame line, the long name of a track — as a label over the start of the track. The user's screen is more valuable than your convenience in layout.
14. **A feature must work AGAIN, not just once.** A classic: Ctrl+L opened the timecode mask, but after Enter the widget stayed focused in egui, `egui_wants_keyboard_input()` stayed true — and ALL the hotkeys died until the user clicked the mouse elsewhere (item 8 of R.12). Everything that takes focus must GIVE IT BACK when closed (`surrender_focus`), and the test presses twice in a row.
15. **The window edges do not steal clicks.** Everything that lives within 16 px of the window edge (the window buttons, the menu, the bell) must get into the list of "zones without resizing", otherwise the press goes to the window manager and the button is dead (item 9 of R.12).

### A test asserts the CONSEQUENCE and probes FROM WHERE THE PERSON ACTS (R.40)

The rules above were written down — and did not work: the R.38 mechanism turned out green on a program where three of its own items did not work. The analysis — item 280 of the owner's claims; his rounds of that time are not kept.

- **"The field got set" and "the item is in the menu" are not consequences.** t262 asserted "`lane_heights` got a value, `row_h` changed" — true, but the event was drawn at the base height just as before, and was drawn that way. What must be asserted is what the person sees and does: the rectangle grew, a click hit it, the block moved, the frame caught it.
- **The point from which the test acts is part of the assertion.** t253 pressed RMB at `rect.left() − 30`, that is, in the HEADER of a row 34 px wide, where I had put the menu item myself. A person presses on the track and got the menu of empty space. Therefore `scene()` in `reach_tests.rs` returns a LIST of places, and every entity is probed from EVERY place: a new place of action is added to this list, and not "checked separately later".
- **A check "green in the harness" means nothing without a live scenario.** Everything the user complained about in R.40 was green in `cargo test` and broken in the window. A live scenario per item is a condition for closing the item, not a wish.

### Rules won by the R.28 round (the user demanded that they be written down separately)

16. **An impossibility of an action is shown as an ERROR, not as a faded hint.** A gesture did not pass (a push against a neighbor, an occupied spot, a forbidden layout) — the user must see: WHAT exactly is in the way (the obstacle is highlighted), a hint in the error style (not grey hover text on a par with ordinary ones), and WHERE to look if the cause is outside the view. The wording: "I had not yet scrolled there myself — I did not understand what was there, that there is still an event at the end that gets in the way, and there is also a whitish, faded hint; everywhere in the hints such situations are made as errors". A grey hover means "this is what can be here", not "cannot be done".
17. **Paired ways of the same action behave the same.** *(partially closed by t253: the set of verbs of paired entities is checked by a machine.)* If an action is available both by a gesture and by a menu item (and a button) — all paths must take the context into account equally. The reference failure: the M gesture with a selected region makes a range marker, while the menu item "Marker here" makes a point one. Before closing the item, find ALL the ways to invoke this action and check each.
18. **The name of a menu item says WHAT and WHERE it will happen.** "Fade out" is not suitable: a fade can happen both at the start and at the end of an event. "Remove crossfade", which in fact removes the fade from the end, lies to the user.
19. **A dialog must say where the decision can be changed later.** Any prompt with a choice ends with a phrase saying in which menu/setting it is switched — otherwise the user answered once and got stuck.
20. **Nothing grows back or switches off by itself.** Editing changes exactly what the user was pulling: "as many as there were must remain, as many as were pulled out of the fade — that is how much the fade shrinks, where the paired event was — there it remains". Clever logic that "corrects" the neighbors on the user's behalf is a defect, not a convenience.
21. **A function with an INDUSTRY name keeps that name in the interface.** "Duck under a track" is a description of a place, not the name of a function: "what is under the track that needs to be attenuated?? is this Audio-Ducking? why didn't you name it normally?" (the owner, R.63). A person comes to us from Vegas/Premiere/Resolve and looks for a FAMILIAR word; the explanation goes in parentheses after it, not instead of it. The guard — t756c.
22. **A new window — only from the registry.** "I am putting a ban on any agents producing any additional windows without an obvious purpose (like a window on closing the program). I am tired of agents spewing these windows and not thinking" (the owner, R.63). Every window is recorded in `WINDOWS` (`reach_tests.rs`) together with the reason why it cannot be part of an existing place; the guard — t757. The place for a form is looked for in this order: the head of the chain strip → a section of an existing window → a panel → and only then a window.
23. **A tool remembers what was entered into it.** "Why on earth am I forced to remember each time which parameters I entered last time?" (the owner, R.63). The settings of a tool (not of the project) live in `user_store` and arrive at the next opening; the guard — t756/t756b. The same rule applies there: "and it gives curves": if a quantity has time, it must have automation through the same shared widget, not its own form.
24. **One widget — not a copy.** Before writing a new form, look for the same quantity in the program: ducking is two compressors (background and speech), not four new fields next to the existing compressor. "Meaningless copies of the same code pile up everywhere, when one could even visually show the user that ducking works in the program, for example, through two compressors" (the owner, R.63).

25. **An automation key is set ONLY by a human gesture.** A `DragValue`/`Slider` with limits CLAMPS the incoming value and marks the response `changed()` — a field with a live curve showing the value under the cursor wrote a key on every frame of the game when the zigzag went beyond the passport (R.67, key-recorders on the owner's project). The rule: show the value already clamped by the passport, write only on `dragged()` / focus+`changed()` / reset; the guard — t786.
    The same holds for a BASE without a curve (input-without-work, kkt-26.11.07b G5/G7): every number field goes through `param_edit` with `clamp_existing_to_range(false)` / `SliderClamping::Edits`, and `write_base` sends nothing for a value the carrier already holds after its own clamp and cast. A plugin row stored as f32 holds -0.8 as -0.800000012, under the floor: clamped on display it was an edit on every mouse move, and each edit rebuilt the whole engine. A colour button rounds and compares (`fx_editor::write_rgb8`). Guards t1870-t1872, t1877.
26. **A new UI scenario has a `PATH` line, a live scenario has a screenshot per step.** What the person sees is part of the contract (`- **PATH**` in the spec, the guard t799), and part of the report (`kt_live.step(name)` → `target/live-out/<scenario>/NN-name.png`, which `finish.sh` lists). "HOW MANY TIMES MUST I REPEAT SO THAT ALL THE AGENTS THINK ABOUT THE USER" (the owner, R.67) — seven rounds of prose did not work. The run is on OUR fixtures, not on his projects.
27. **A useful control is on by default and is remembered.** The geometry frame in the preview started `Off` and was not remembered — for a person it did not exist (R.67). The default is in `user_store` with the useful value; switching it off is remembered.

### Classes the owner repeated, numbered (kkt-26.12.05 H34)

"I keep reminding that the agents write down the problems we run into and do not let them happen again" (the owner, `docs/ktprompts/kkt-26.12.05.txt` line 43). The walk of every round of `docs/user-feedback.md` and every claims file (2026-12-05) found these classes repeated with no numbered rule. Each names its rounds, its guard, or the test it still needs. A missing guard is a request for a test, as above. **Every UI review is against the WHOLE list, 1–43**: the reviewer names the items the change touches and how each holds (the root `AGENTS.md`, "The orchestrating session").

28. **Nothing created is a dead end.** What a person or the program can make, the person can select, change, clear all of and, for a finding, resolve or ignore so it stops showing. R.33–R.40, kkt-26.11.07 E6 (a preset could not be changed without deleting the effect), kkt-26.12.05 line 21: compliance markers "you can mark them all.. but they cannot all be cleared.. they cannot be resolved or put in ignore". Guards: t252, t253, t3757 (compliance findings: Ignore, Clear markers, Resolve). Needed: every marker kind has Clear all and, for a program's kind, Resolve and Ignore.
29. **A window's body fills it, the window resizes, and its buttons are reachable at every size.** R.66, kkt-26.10.27 item 2 (the morpher window grew by itself), kkt-26.11.01 items 1 and 12 "through the eye of a needle again", kkt-26.11.07b G7 (buttons only in a taller window), kkt-26.11.29 F11. Guards: t779, t1125, t1127, live `forms`.
30. **Every window can be moved by its title; past the main window it stands outside with no button to press.** A detached window keeps every behaviour of the inner one: its hovers reach the status line (rule 10), its buttons do not flicker, two of them can be separated. Preferences can bring every window back. R.9, R.13 item 11, v26.10 lines 37/47/65, Q67, kkt-26.12.05 line 9 (the detached window snaps back, no hints, buttons flicker, no reset) and line 19 ("the rendersettings window cannot be moved"). Guards: t99 (the main window only), detached-windows' t3901–t3903, t3754 (every registry window moves by its title; an anchor is a first place, never a pin).
31. **A canvas is one canvas everywhere: the timeline, the preview, the effect graph and every view that zooms and pans.** Ctrl+wheel zooms smoothly about the pointer anywhere over it; a middle drag and a wheel drag pan; Frame all and Shift+Numpad0 frame the content; the zoom eases, it never jumps. v26.10 line 52, R.63 item 6, R.67 item 9, kkt-26.11.01b line 10, kkt-26.12.05 lines 23–24: "Frame all does not work in the graph, the wheel for dragging either… no smooth (un-)zoom", and the preview has "the same problem". Guards: t760, t760b, t3001, t3002, t3597, t4229, t3599 (the preview on the shared reading and glide, `canvas_view.rs`: by the POINTER's rectangle, never a response's `hovered()` — a node over the canvas made Ctrl+wheel work "only aimed into emptiness"; a glide asks frames only while it moves, a layout change is shown at once), t4412, t4413, t4438–t4446 (the graph's levels of detail, the curves, a mask over the eased preview, the timeline).
    Every view that zooms and pans holds a `canvas_view::CanvasView` and stands in `CANVASES`; t4447 runs every gesture
    on every entry by the content's screen rect and holds them all at rest. **The middle button is a canvas's pan
    everywhere**: no primary gesture starts from it (the curves swept segments under a middle drag and their row grew
    the window; the timeline moved events) — t4445, t4446.
32. **A control's width is bounded by its column, and a choice list is complete.** A combo is as wide as its longest choice fits the column, never wider (truncate with the shared helper); a stepped list has no gap a person would look for (the 1/16 of persistence). R.11, R.12 item 2, R.38 items 7–8, kkt-26.11.29 F11, kkt-26.12.05 line 18: "As in the preview - WAY TOO long … why are there so few entries?". Guards: t102, t255, t3593, t3755 (the cache switch at every choice in five languages, its list complete). Needed: every ComboBox at its longest choice fits its column.
33. **A text says what the person cannot see, never what he can; a button says what it does before it is pressed.** "The guide pages are in English" goes; "empty — drop media files on the window" stays and is laid out as part of the place. A button whose meaning appears only after the press ("Program" under the meters) gets a name or icon that says it. R.7 items 17/21/25, v26.10 line 46, R.67 item 8, kkt-26.12.05 line 38. Guard: t3759 (a deny-list of self-evident and plan phrases over the catalog, the empty bin's words inside their place, the program stage's button names LUFS). Needed: a catalog check that every always-shown label (not a hint) carries a recorded reason.
34. **A person is warned BEFORE the action and is never left waiting in silence.** What will fail, cost or wait is said before the press, and what stands still says why. R.28 item 5, R.67 item 13 (the eternal Loading), R.72, the owner's 2026-11-07 answer ("say it BEFORE the render"), kkt-26.12.05 line 36. Guards: t172, t210 (the error style, rule 16).
35. **A long job shows its progress, and what holds it, while it runs.** Every background job a person waits for (analysis, render, download, follow) shows its fraction and, when blocked, names the cause ("paused while playing"). kkt-26.10.27 item 3, v26.10 line 54, kkt-26.12.05 lines 36–37: "in the material analysis window - no progress bar", "the analysis will not finish until I stop the playback... and I am not even told about it". Guards: t948, t1071, t3756 (the analysis bar: its percentage and, held by the play, why — `app::analysis_bar`). Needed: a registry of person-awaited jobs; each shows its fraction within a few frames and names a block.
36. **Esc undoes the newest state first.** An open window, a region, a selection, an armed tool: the first Esc clears the most recent of them, the next Esc the one before. R.11 (Esc dropped the loop), v26.10.18 item 6, kkt-26.12.05 line 41: "esc does not close the window but rather clears the region". Guards: t919, t920 (windows), t3758 (a region set after a window opened goes first: `marks_since` against `window_shell::first_frame`).
37. **Enter applies a field; Ctrl+Enter makes a new line.** A one-purpose text field (a name, a marker's note, a value) commits on Enter, everywhere. R.13 (a group name not saved on Enter), kkt-26.12.05 line 42: "pressing enter applied the note. well yes, and ctrl+enter a new line". t3113 asserted the opposite for a marker note; the owner's line 42 inverted it (`ui-timeline`): build such a field with `widgets::one_purpose` and ask `widgets::enter_applies`. Guard: t3113.
38. **A pick that arms has a cursor, a strong highlight and a cancel.** A pick (a source dot, a key track, an eyedropper) arms by a click AND by a drag. The cursor changes while armed, and the target under the pointer is outlined in the selection colour at full strength. Esc, a right click or a click on nothing disarms, with the model untouched. kkt-26.11.29 F9, kkt-26.12.05 line 25: "just clicking the little circle is enough.. and there is no way at all to cancel the pick". Precedent t3121 (Esc puts the eyedropper down). Needed: one test over every armable pick.
39. **A result list belongs to its scope.** Findings, measures and lists answer for the range or the object they were asked for, and say so: the render window's compliance lists the render's range, and nothing measured by an export shows before an export ran. kkt-26.12.05 line 20: "I had not rendered the project and compliance already shows… those frames are outside the render region". Guards: t3909, t3910 (the whole edit), t3757 (with a region set, the render window lists only what lies inside it, and says it is the edit before a render).
40. **A form uses its width; a pair of numbers stands on one row.** X/Y, W/H and the like share a row; a form's columns follow the window's width (R.64, R.66, kkt-26.11.07 ISP "I HAVE ASKED SO MANY TIMES, FOREVER"). Guards: t3591, t3593, t3593b, t3594.
41. **A simple action is a gesture with a modifier, not a menu item; "cursor" in the owner's words is the PLAYHEAD.** Placing a clip, aligning, snapping to the playhead: a key held during the drag does it, with the ghost showing the landing before the release; a menu item may stay as a second way, never as the only one. kkt-26.11.18b U9 "and if you pressed alt then the event's start goes under the cursor" was built as "under the mouse"; kkt-26.12.06 I1: "all these menu items do not fit such simple things … you can hold some button and place it by its start at the cursor … A BUTTON FOR THE START AND A BUTTON FOR THE END!!!!". Guards: t3118 (Alt — the start at the playhead, Alt+Shift — the end, on the track under the mouse), live `bin_drag_moment`.
42. **A key is the key pressed, not what the system turned it into.** Shift with NumLock on turns a numpad digit into a navigation key (Shift+KP0 arrives as KP_Insert): the table reads the physical digit then (`controls::numpad_digit`), so Shift+Numpad0 is Frame all wherever Shift+0 is (kkt-26.12.05 line 26: "shift+0 on the numpad does not work"). A new key reader goes through `Controls::pressed`. Guard t4414.
43. **An option copied from an incidental detail of the owner's example is a defect.** His example shows a CLASS; how he
    did it in the example (which keys he pressed, how he selected, the numbers, the words, the file) is incidental and is
    never turned into a command, an option or a mode. kkt-26.11.22 ("the example is not the request"), repeated on the
    `mass-edge-edits` design, kkt-26.12.07 J8: the example "you select even events with ctrl" became an "Every other"
    selection item - "that was just an example … you would have added every third and fifteenth too had I written that".
    **How a reviewer spots it:** for every new command, menu item, option, gesture or default, ask where its use is
    stated. If its only justification quotes the example's particulars, or it would change if his example had used
    other numbers or another way to select, it is a copy. A design lists each item with a use of its own, outside the
    example (`mass-edge-edits` D9 is the form), and a test fixture may reproduce the example without making its
    particulars a rule. Guard: the review (no machine check).

### How to read user remarks

- **His requirements — this checklist and the specs.** His words are in `docs/ktprompts/` (the claims files and their registries); a round of his remarks is registered there before work starts, and the rule it wins becomes an item here or a spec scenario in the same change — no file of rounds is kept (the owner, 2027-01-02). A limit set at his request carries a comment at its place, and `git log -S` finds its commit.

- **"A class of problems" ≠ "shrink everything in a row" (item 4 of R.13).** The complaint "the meters panel stretches over half the screen" did NOT mean "shrink the neighbouring panels too". The limit of the left column was cut "by analogy" — and it broke the user's work with the media bin for the THIRD time in a row. A remark may be generalised to uniform DEFECTS, but not to settings nobody asked about.
- **Before changing a numeric limit — `git log -S '<place>'`.** If the limit was already moved AT THE USER'S REQUEST, there is a comment next to it saying "set per item N of round M" — such a limit is not touched without a new request. If you set a limit yourself, leave the same kind of comment with the reason.
- **When changing the appearance, do not reorder layers.** The drawing order (backing → glow → elements → highlight) is part of the look, not an implementation detail: moving the backing on top of the glow killed the "real" look of the meters for two rounds. If a layer gets in the way, the SOURCE must be fixed (for example the tail of the gradient), not an opaque slab placed on top.
- **Symptom ≠ cause.** "The dimmed part of the scale looks lit" turned out to be not a partial fill of the segments but a soft glow tail 22 px above the level. The diagnosis without reading the code cost two rounds and a spoiled look.
- **A remark is a CLASS of problems, not one case.** It gives one or two examples ("the diagnostics icon does not fit the theme", "the track name sticks out"), and the program usually has more such places. Having gone over one icon — check the WHOLE set (this is how two wrong glyphs were found at once); having fixed one hint — clean up all the popups; having fixed the width of one panel — check the others.
- **A repeated remark = the rule was not written down.** If the user writes about the same thing a second time — first record the rule here, then fix the code.
- **If unclear — ask RIGHT AWAY**, before implementation, and do not pass a guess off as a decision. One question is cheaper than a round of rework.

### Content edits ≠ convenience edits (item 5 of R.11)

- "Content" — clips, FX, morpher, marks, tracks, media: only they raise `dirty_content`, only they put an asterisk in the title, and only they trigger autosave.
- "Convenience" — region, loop, zoom, scroll, cursor, bin layout, track names: they raise `dirty_ui`, are saved incidentally with any project write and on exit, but they NEVER pretend that the user changed something.
- **THE ORDER OF ROWS moved from "convenience" to "content" (R.35).** A morpher layer acts on "everything BELOW it", so the arrangement of tracks changes the picture and MUST go through undo. The order lives in `Project.lane_order`, is read through `project().rows()`, and is edited by the `SetLaneOrder` command; dragging a row raises `dirty_content` and rebuilds the render. The order no longer has its own mirror in `KtApp`.
- Do not introduce a new "something changed" flag: any new state must land in exactly one of the two buckets.

## Layout testing rule (requirement of item 9 of R.8)

- Any change to layout or interactive behaviour is accompanied by a harness test in `apps/kt-app/src/layout_tests.rs` (egui_kittest runs real frames without a window or GPU): panel width, dragging the separator, the cursor on the edge, sending `BeginResize`, button clickability, "the preview did not collapse".
- **A harness test that SETS the preview's state draws until a frame lands no composite** (t2415): the
  compose thread answers asks on its own clock, and an answer to an earlier ask (its 5 s grace outlived
  under a full workspace load, or a version the deferred build moved) lands in the next frame and
  overwrites `preview_key`/`preview_catching_up` — the program's news, not the test's state. Set, step,
  and repeat while `composites` moved or `preview_asked` is set; read only then.
- **In the harness, the button release is sent as an EXPLICIT event.** `Harness::drop_at` puts into the queue BOTH ButtonRelease AND PointerGone, and `step()` runs one frame FOR EACH event — `output()` after it shows the frame already without the command. When checking a `ViewportCommand` from a click (Close/Minimized), send `Event::PointerButton{pressed:false}` by hand and collect the commands after THAT frame (t101).
- **The harness is NOT proof that the feature works for the user** (lesson of item 7 of R.11). The meters panel width limit was green in t97, and yet "the panel stretches over half the window" in the live window: the user was launching a DIFFERENT binary (`target/debug/kinetren` — since 2026-10-22 this is what the kt-app package's binary is called — it is not rebuilt by `cargo test`, which builds a separate test binary). Before saying "done", build what the user launches and check by hand or by script.
- **Live scenarios — `scripts/live-check.sh`** (R.27, item 161): Xvfb + openbox +
  the real `target/debug/kinetren` in software rendering; the scenarios live in
  `scripts/live/*.py`, they check themselves (they read the .otio file the program saved and the screen pixels), artifacts go to `target/live-out/`. Coordinates are taken
  from the PROGRAM ITSELF (`KT_GEOM_DUMP=<file>` — a dump of the timeline geometry), and are not guessed. `finish.sh` runs them itself if Xvfb is installed.
- **Modal windows are probed through the `fields` of the same dump** (R.49). A button
  inside `egui::Modal` is not found in the accessibility tree, and its offset inside
  the window must not be guessed: the program reports the rectangles itself
  (`widgets::field_probe::note("ask.*", rect)`), and the scenario presses
  `app.click_probe("ask.restore")`. The same dump carries the `clips` of the LIVE model —
  a scenario that checks the guard of unsaved work must not save: Ctrl+S would test the save, not the guard.
- **`KT_AUTOSAVE_SECS` speeds up background writing** for scenarios (default
  30 s). The timer must not be faked from inside — that would no longer be the same program
  the user launches.
- **The window's close cross — `app.close_window()`** (WM_DELETE_WINDOW): exactly this path is intercepted by the guard of unsaved work, and `CancelClose` in eframe 0.36
  works for the ROOT window.
- **Double click in a live scenario: the gap between clicks is SMALL** (item 232).
  egui takes the click time from the FRAME in which it landed; in software rendering a frame
  takes ~0.2 s, so a "generous" pause of 0.1 s becomes 0.3+ s for egui
  and the double click falls apart into two single ones. test-stability: at a frame of 0.55 s,
  0.01 s between the four events gave 12 of 12, the former 0.09 s and 0.04 s gave 8 of 12. And a click within 0.6 s of the click before last is egui's
  TRIPLE, which is no double click: the gesture waits that window out. Earlier: 0.04 s — 5 of 5,
  0.10 s — 0 of 5.
- **A quoted dotted string in a kt-app source IS a published place for the coverage guard**
  (`scripts/live-coverage.py`, t804): its `SHAPE` pass reads every `"word.word"` literal outside
  `*_tests.rs` — in a comment and in a `#[cfg(test)]` module too — as a probe name, and an
  untouched one counts against `UNTOUCHED_LIMIT`. A catalog key a plugin manifest names is written
  by its constant (`i18n::key_name(k::…)`) there, not as a literal (plugin-api-stage1 2.5: a test
  plugin's `"fxreg.cat.color"` and a comment's example turned t804 red).
- **A failed scenario must kill kt-app** (item 232): an exception from
  `Live.__enter__` does not call `__exit__`, and a forgotten program keeps running at hundreds of percent CPU, turning software rendering into a slideshow. The symptom —
  "suddenly ALL scenarios turned red at once": before looking for a regression in the
  code, look at `ps` and `uptime`.
- **A red first try keeps its evidence** (test-hygiene): the worker empties a scenario's folder before
  a try, and the lone retry keeps the red try in `<scenario>/first-try/` with its `said.txt`, dumps,
  screenshots and trace. Read it before calling a red noise.
- **The playback tempo is measured on the RELEASE build, and one must sample more often than the length of the region** (R.43, item 299). Two traps, both caught on the user's project: a probe once per second on a region of 0.89 s gives progress MODULO the region length (1.0 − 0.891 = 0.109, that is "0.13×" at an honest
  1.0×); and the debug build cannot keep up resampling three simultaneous chains
  "reverse + slowed" and honestly runs at 0.34× where the release runs at 1.00×. Debug
  is good for answering "running/stalled", but not "at what tempo".
- **A scenario that measures PLAYBACK must first prove that the media has resolved** (R.43, item 299). An unavailable source gets a placeholder (item 209) — this is standard behaviour, so the program silently opens, plays and wraps the region, looking entirely healthy. A copy of the project in a temporary directory loses the relative paths `sources/…`, and a whole run of "all sixteen regions play exactly" turned out to be a measurement of decoding PLACEHOLDERS. Put the copy next to the media (or a symlink `sources` next to the
  copy) and check the thumbnails in the bin.
- **The screenshot of a live scenario is taken with `xwd`, not `import -window root`**
  (item 227): ImageMagick on the GL window of eframe returns a BLACK frame (a 32-bit visual against the root window of depth 24), and the scenario compares black with black, printing "ok". The harness also waits for the FIRST drawn frame (the brightness spread has stopped being zero), instead of sleeping a fixed 2 s.
- **A click arrives before it presses, and a chord holds until its key is read** (test-stability).
  egui decides what is under a press from the frame before: a move and a press in one slow frame
  press what the pointer was over before (`Live._arrive`). A modifier released before its key is
  read lands in that frame with it (`Live.key`).
- **`settle()` also ends on a still picture** (test-stability): frames may go on for a long time
  (the meters falling), and at a frame step past 0.1 s the wait burned its deadline.
  `poll_step` and `wait_playhead` stretch with the frame time (`stretched`), so a loop that counts
  attempts is not a clock limit in disguise.
- **Input is judged by frame starts, never by when a frame happened to handle it** (test-hygiene).
  egui hands a frame's events without their moments: on a 600 ms frame several keys arrive at once.
  `Controls::pressed` keeps them in order (`Pressed`) and `handle_keys` runs every press; Space's
  edges run in order, a hold is proven by a frame that began `SPACE_HOLD_MS` after the read and saw no
  release, and an unproven release is a tap. A window measured between two reads (the double press,
  egui's double click and click) widens by `KeyClock::busy`, the smoothed gap before a frame the one
  before asked for at once. A new gesture with a time window measures it on `key_clock.frame_at` and
  widens it the same way (t2211–t2214).
- **A button is judged where it happened** (found-defects 924): egui hits a press at the pointer's LAST position in
  the frame, so `raw_input_hook` holds back the moves after a button's event (`clicks::hold_back`). Input fed to
  a harness test in one frame goes through `KtApp::hold_back_input` the same way (t3277).
- **A live "rest" names who woke it** (`bench::rest_wakes`, the dump's `rest_wakes`): frames with no
  input counted by egui's repaint cause, the bench only. A new rest check prints `idle.woke`.
- **A hotkey chord is what was held when its key went down**, read from `Event::Key`, not from
  `i.modifiers`, the state at the frame's end: a stalled frame made Ctrl+S a bare S, a split (t1672).
- **A gesture in a live scenario is released WITH A PAUSE** (item 216): between the last pointer movement and the button release — 0.35 s, otherwise in software rendering the application does not manage to process the last position and the gesture runs PARTIALLY. This is exactly what for years looked like "live scenarios are flaky".
- **The pixel after a gesture is read with `Live.pixel_settled`, not `pixel`** (R.37).
  The cursor moves before the decoded frame arrives, and the preview normally HOLDS the last frame — a bare read returns the picture of the PREVIOUS
  position. Waiting "until two reads match" is not enough: it will settle on the stale value.
  One must wait for a CHANGE (`differs_from`), and black must not be counted as a frame at that moment —
  this means "the composite is not yet complete".
- **`x_at` handles only what is ON SCREEN** (R.37). The view follows the cursor, and a moment that was visible at the start of the scenario drifts past the edge by the middle: `x_at` returns a negative x, the click goes past the window, and the view check "cursor > X" passes by itself, which hides it. The target moment must first be brought into view (Home) and one must CONVINCE oneself via `view_start` from the geometry dump. This is exactly how the `loop` step "checked" a stale pixel for three rounds. **A press outside the program's window is refused** (`Live._inside`, datamosh under load): the
  window manager took the focus, and every key after it went elsewhere ("key ctrl+z was not read; the X
  focus is …") — the red named the key, not the click.
- **Manual live checking — `scripts/ui-probe.py`** (python3-xlib + XTest): finds the window, moves the real mouse, presses keys, takes a screenshot, prints panel boundaries by a row of pixels. This is how the meters limit (90 px), the left column limit (420 px) and the timecode mask were verified. The drag there is done in three steps — see the next item.
- A screenshot is a supplement, not proof: all three earlier breakages "looked" perfectly fine in the picture.
- Debugging "who ate the click" — `KT_DEBUG_HITS=1` (egui's built-in highlighting).
- **A drag in the harness is repeated IN THREE STEPS**: press → move by ~8 px → keep moving. egui recognises the drag as started only after a threshold, and the code reads the pointer position IN THAT frame: if the test jumps from the grab point straight to the target, the grab offset is computed already at the target and the object stays in place — the test is "green on broken code" or the reverse. A human behaves the same way, so this is not a crutch of the test.
- **The test MUST check the CLICK, not the hover.** `t76_top_area_gives_space_to_preview` hovered EXACTLY over the centre of the "Close" button and was green all this time: hovering is not disturbed by the resize zone — only the press dies (the zone sends `BeginResize` on `primary_pressed` and takes the pointer away from the WM). A check that "the hint appeared" says nothing about whether the button works; press with `drag_at` + `drop_at` and check the CONSEQUENCE (a window command, a change of state).
- **Check at the WORKING resolution, not the smallest one.** A batch of export frames fit in the cache at 320×180 and did not fit at 640×360+ — a "live check" at a small resolution missed a black render (item 1 of R.15). The same goes for duration, number of tracks and frame rate: take a typical working case, not the minimal one.
- **Video tests must run with the project's fps ≠ the source's fps and rate ≠ 1** (item 14 of R.14). Matching grids degenerate the frame selection (floor and ceil give the same frame), and unit speed degenerates the playback clock — both errors lived for years precisely because all fixtures were 30 fps and all simulations ran at 1×.
- **A test MUST fail on the old code.** Before counting a regression test as written, temporarily restore the old formula and make sure it turns red (for t95 the old code gave 93910 instead of 90000). A test that is green both before and after checks nothing.
- The panel in egui 0.36 grows to fit its content: its ACTUAL edge (`PanelState::outer_rect`) may not coincide with the requested width, and then the separator "drifts" away from the border. The test MUST take `outer_rect`, and the content must not push the panel (see the section "Panels must not be inflated by content").

## Panel order decides (item 1 of R.9 — cost three rounds)

- Anything that is FILLED in during the frame (`hover_hint`) cannot be read in a panel that was drawn before its sources. The status bar is the second panel of the frame, and the buttons are drawn later: the hints were not visible at all, except for the bell (which sits inside the status bar itself). Such lines are drawn at the END of the frame in a separate layer (a painter layer, not an area — otherwise the layer steals the window drag; the RESTING line is in `under_windows()`, a live one in Foreground).
- **What the main window draws over its panels goes into `app::under_windows()`** (window-chrome D1): an area of `Order::Background`, over every panel and under every window. A `layer_painter` on `Foreground` shows through the windows (W1, T9), and one on an unregistered `Middle` layer is painted over them too. A maximized window goes back through `restore_window` and every strip drags by `window_drag_from` (T5).
- The test MUST check what was DRAWN (`status_line_shown`), not an internal field: `hover_hint` is already filled after the frame, and the test turns green with a dead feature.
- The root `Ui` from eframe is framed by a default 8 px — because of it the whole interface did not reach the edges of the window ("the gap to the right of the meters"). We draw on the full `ctx.content_rect()`.

## Numerical stability of UI animations (item 7 of R.9 — the "painful to the ears" defect)

- `stable_dt` is NOT equal to 1/60: after idling it arrives equal to the idle-redraw delay (up to 250 ms, clamped to 0.1 s), and the economy mode gives 33 ms. Explicit integration schemes diverge on such dt: the fader animation flew off to 400 dB in three frames.
- To approach a target, use an analytic solution (exponential) or exponential smoothing — they do not diverge at any dt; the test MUST run BAD dt values (0.1, 1/30, alternation), not only 1/60.
- Everything that goes into sound is clamped IN THE ENGINE (`set_master_gain` — ceiling +24 dB, suppression of NaN/inf): the engine must not depend on the correctness of the UI.

## Icon and taskbar (item 6 of R.9)

- `with_icon` is mandatory, otherwise the window has no icon at all. **One application ID** (`app::APP_ID` = `com.kinetren.Kinetren`, flatpak-flathub D1): `with_app_id(APP_ID)` is the Wayland `app_id` AND, through winit, the X11 WM_CLASS class (measured with xprop: `"", "com.kinetren.Kinetren"`; an earlier note here said WM_CLASS was the binary name — it was `kinetren` because the id was `kinetren`). `StartupWMClass`, `Icon=`, the desktop file, icon and MIME package names are the same string, or the taskbar does not tie the window to its entry; `dist-check.py` (t966) keeps every copy equal.

## Time units: the playhead lives in AUDIO FRAMES (item 7 of R.10)

- `Transport` keeps the position in 48 kHz frames, and the model in 90 kHz ticks. The round-trip "tick → frame → tick" **truncates downwards** and is exact only on ticks that are multiples of 15. Any navigation of the kind "strictly to the right of the current position" MUST work on aligned values (`Tick::align_audio_up`), otherwise the cursor after a seek ends up one tick to the left of the target and the button silently sticks at one point — exactly how "Forward" did not work while "Back" worked (the downward truncation helped it).
- "End" for navigation is not only the end of the material: a marker or a region boundary may lie further right, and then pushing against the end drags the cursor back.

## Non-printing characters must be in the fonts (item 6 of R.10, rule and test — item 12 of R.11)

- The program loads EXACTLY six fonts (`install_fonts`, list — `icons::VENDORED`): Ubuntu-Light, NotoEmoji, emoji-icon-font (the egui default), the vendored Phosphor, and two Noto subsets (Simplified Chinese, Arabic; built by `scripts/subset-fonts.py` from the characters of the catalogues, 75 and 61 KB instead of 19 MB). What is missing from them, egui draws as a square placeholder, and the user sees it. This is how `●` U+25CF (the change indicator), `≡` U+2261 (the menu button of the narrow toolbar) and `✓` U+2713 (the checkmark in the "Reverse" item) got into the interface.
- **Rule: any ICON outside ASCII/Cyrillic is taken from Phosphor** (`icons.rs`, PUA codepoints) or drawn as a vector (like the window buttons). Do not substitute a "similar Unicode symbol" — check first. There is only one exception and it is not about icons: the writing systems of the translation catalogues (ideographs, Arabic script) come from the Noto subsets, and `scripts/subset-fonts.py` adds them there, not a hand.
- **Test 100 (`font_tests.rs`) checks this automatically**: it scans the kt-app sources RECURSIVELY (since R.19 part of the code lives in `src/i18n/`) and the `i18n/*.toml` catalogues, extracts the contents of string and character literals (expanding the `\u{...}` in which the icons are written), and requires a glyph for every non-ASCII character. Test code is excluded (the text of assertions is not seen by the user) — a test module in a file MUST begin with a line `#[cfg(test)]` at ZERO indentation, otherwise the scanner will not cut it out.
- The codepoint of a new Phosphor glyph is looked up through the GSUB ligature table (there are no post names in the font):
  ```python
  from fontTools.ttLib import TTFont
  f = TTFont('apps/kt-app/assets/Phosphor.ttf'); cmap = f.getBestCmap()
  g2c = {}; [g2c.setdefault(g, cp) for cp, g in cmap.items()]
  for lk in f['GSUB'].table.LookupList.Lookup:
      for st in lk.SubTable:
          for first, ligs in getattr(st, 'ligatures', {}).items():
              for l in ligs: print(first + ''.join(l.Component), hex(g2c.get(l.LigGlyph, 0)))
  ```
  Names in ligatures use `hyphen` instead of a hyphen (`lockhyphensimple` = `lock-simple`).

## The jump zones and the header (R.72)

- **In a jump zone a click jumps, whatever lies under it**, unless Ctrl or Shift is held, or the left
  zone has nowhere to go (the project's start on screen). The jump neither selects nor clears the
  selection. A drag is never a jump: `clicked()` decides.
- **The gradient of the left zone runs through the header, so the header's free part is the hot end**;
  a badge is a button, and a double click renames and gives the view back.
- **`self.drag.take()` in an `if let` chain consumes the drag whatever the pattern says.** The height
  drag's release did this for years, and a track reorder died silently with it (t1637). One release, one
  `match` on `self.drag`.
- **`edge_heat` ends at `jump_right`**: a shown scrollbar takes `VSCROLL_GRAB_W` from the right zone.

## Gestures on the event's top strip (R.28, item 12)

- `top_strip_h(lane_h)` (35% of the lane height, at most 12 px) — the Vegas-style gesture zone:
  the fade handle at each edge. Below the strip everything works as before: the body, trims,
  transition windows (test 157 holds this).
- **`event_zone` is the one order of gestures** (U5, R.72): fades in the strip, trims, level, body. The
  trims come before the level, so a bottom corner is a length drag. The level gesture exists only from
  `LEVEL_MIN_ROW_PX` and `LEVEL_MIN_W_PX`, its grab follows the row (`level_grab`), and below them
  the menu's number field reaches the level. The line is still drawn: it shows a value.
- **Corner fade** — a `TransitionEvent` with a ZERO external offset (entirely
  inside the event). Its handle is the corner of the clip, not the edge of the transition window: in
  the top strip `transition_at` skips such a fade. The handle snaps to the
  corner within 3 px, so a fade pushed in disappears entirely.
- **Level line** — ONE for both kinds (item 176): for video it is
  `ClipEvent.opacity`, for audio `gain_db`: the upper half is the v1 rail (0 dB — the midpoint,
  +6.02 dB — the top), the lower half a square law down to `EVENT_GAIN_FLOOR_DB`, and the last 2 % of
  the travel is mute, rendered as exact zero (`event_gain_linear`, R.72); conversion —
  `clip_level`/`gain_to_level`/`level_to_gain`. A non-default level is the chip after the source name.
  The vertical volume rail is REMOVED: it stood inside the fade zone and made
  the fade on audio look unlike the fade on video. Live preview goes through
  `live_gain`/`live_opacity`, the write to history happens on release.
- Handles are drawn at the SELECTED event: a gesture that is not visible
  does not exist.

## Layout & Controls styles (control-layouts)

- **A key lives in the table of `controls.rs`, nowhere else.** A new command: a row in `Cmd` with the next number (frozen: the settings code stores it), in `COMMANDS` with a catalog name, a branch in `handle_keys`. A menu item prints `controls.label(cmd)`, a hint goes through `hint_key` (built only while hovered: a `tf!` per frame on a toolbar is an allocation per frame). Never a literal `"Ctrl+…"`: t1715.
- **`KEYS`, `Cmd`, `Style`, `Arrangement`, `WheelAct` are frozen, append only.** t1702 holds two literal codes. A new setting in `Choice` means a new code version with a reader for version 1.
- **Our style is the owner's: a change to `OWN` is a change to his default,** t1700 lists it. `lookup`'s falling-off of modifiers exists for that table: Shift+S split, Ctrl+Home jumped.
- **Anything that moves panels goes through `draw_timeline_area` / `draw_bin_column` / `draw_meters_column` / `draw_centre`.** The menu lives in the bin column and the window buttons in the meters column in Classic only; the other arrangements have `draw_header_row`.
- **A question in a scrolling window goes to the row outside the scroll.** The Taken question first stood under its command's row: under the fold, where a person who just pressed a key had no reason to look (found by the harness, t1712).
- **The first entry holds the welcome window back** (`controls_ui.first_entry`): both are ordinary windows, and the later one covered the tiles. Green in the harness, seen in the first live run.
- **`kt_live` seeds `controls_offered` in its stores;** only `live/controls.py` meets the first entry (`first_entry=True`).
- **`field_probe::note` keeps a test-only map** for `rect_of`: a harness test presses what a live scenario presses, by the same name. `take()` stays the dump's.

## Effect windows and input fields (R.33, items 217–219)

- **A numeric effect parameter is drawn ONLY by `widgets::param_row` /
  `params_grid`**: the range, step and unit are taken from `ParamSpec`
  (kt-model) — one source of truth. A custom form with its own
  bounds is exactly the mismatch that made Gain −24…24 in one
  window and −48…24 in another. Parameter labels come from the `[fxp]` catalogue,
  not from literals in the code.
- **A form uses the width it is given** (fx-form-width, kkt-26.11.07 line 13). The shared grid
  lays ONE field a row (an `_x`/`_y` pair stays one row) into as many columns as `form_cols` fits
  by the measured labels; in ONE column two fields share a row wherever two fit (`pack_rows`) —
  one a row there made a form taller than before at the default width and pushed what stands
  under it (the automation graph) out of the window (found-defects 904, t3290); a form of groups lays them as cards into the shortest column
  (`widgets::CardFlow`, a card's minimum is the window's own minimum width). A new form of rows
  draws through these, never a `vertical` that takes the whole row (the ducking halves did). A
  harness test aims at a field by its published rectangle (`field_probe::rect_of(<param>)`), not
  between two labels. Guards t3591, t3593 (every kind at 420/560/1600 pt), t3593b (every
  registry window widened), t3594, live `form_width`.
- **The chain strip is one for all places** (`widgets::chain_strip`): both the
  event and the morpher. It has the master checkbox, a checkbox and a cross on each
  slot, reordering with the MOUSE, and copy-paste. A new place with a chain MUST
  call it, not draw its own.
- **The morpher's strip is ONE and starts with the purple morph slot** (R.35
  item 3). Effect kinds in the patch are stored separately (`video_fx`/`audio_fx`),
  but this is not shown to the user: `merge_chains`/`split_chains`
  glue them into one strip and split them back by
  `FxInstance::class()` — the kind of a slot is a function of the effect itself, so the gluing is reversible without side tables.
- **The strip's head is `ChainEdit.head`, and the selection is `ChainSel`, not a number.**
  "Head = index 0" reliably gives an off-by-one on effects;
  the head cannot be dragged, it has no cross, and it is NOT in the effects registry
  (t48 turns red on an attempt to add it) — the picker shows it as a separate
  first line in its own colour, so that it can be found by search.
- The FX window drives the WHOLE link group: a pair has one window session, the chains are in
  folds, and "Cancel" rolls back all of them. Opening FX from the partner
  finds the existing window instead of creating a second one.
- Copy-paste of chains and envelopes goes through the model (`kt_model::ops`) and
  at the same time puts JSON on the system clipboard; keys are re-hung
  on the entry point of the target on insertion.
- **The paste-prefix window (R.35 item 4)** opens ONLY when the buffer
  holds something NAMED: otherwise the paste goes silently and all the earlier scenarios stay intact.
  The paste position in it is FROZEN (the cursor under the window does not move it), Enter
  pastes, Esc cancels (and is first in the Esc cascade), on close
  the focus is HANDED BACK — otherwise the hotkeys die until a click elsewhere (rule 14).
  Confirmation is given by ONE `paste_block` → ONE `apply_batch`.

## Generator — the FIRST CRUMB of the event window (R.52 item 404 → R.59 stage 2)

There are no separate generator and title windows any more. Their form lives in
`gen_ui.rs` and is drawn by `fx_editor` in the pinned head of the chain strip
(`widgets::HeadSlot`, `ChainSel::Head` — the same machinery as the source substitution of the morpher). The owner's requirement: to see the source next to
everything that is edited on the event, not in a separate window.

- **Values are ON the EVENT** (`Command::SetClipGen`), curves —
  `SetClipGenAuto`, "edit in all places at once" — a separate command
  `ApplyGenToAll` (its own history step, the label carries ×N). The generator's kind
  remained a property of the MEDIA: this is its address and its cache strip (the decision of R.53
  stands), therefore a change of kind is `SetMediaPath`, and the model itself re-dresses the events
  (`fit_gen_to_media`), and this is also its OWN history step (rule 20).
- **The generator's head has NO switch** (`HeadSlot.on == None`):
  a disabled source would leave the event with no picture at all, and a dead checkbox would violate rule 9. The morpher has a checkbox, and these are different things.
- **Title presets set VALUES AND CURVES.** The animation formulas live in
  `kt_model::text_anim_curves`/`text_anim_values` — these are also what read
  old files, and if the migration diverged from the preset, a project from the previous build
  would come out wrong. The active preset is determined by the INVERSE function over
  BOTH halves (`active_preset(kind, curves)`): by the values alone an empty title matches the "typewriter",
  and without the curves a new title would be declared as typed out.
- **Everything that shows the frame of a generator event asks
  `kt_engine::clip_source_addr`** — the filmstrip, the coverage strip, the base frame of the picker gallery. `c.media` knows only the KIND, and by it a title would be drawn empty.
  The thumbnail source of the event is registered at the address `gen_source_addr(clip)` by its full path with the values
  (`format_gen_path`): the thumbnail service needs a frame, not an address.
- **The sync of sources is TWO snapshots.** `media_paths` (the set of media) and
  `gen_states` (generator values per EVENT). The first is kept by
  `sync_media_sources`, the second by `sync_gen_sources`: structural edits of the plan touch
  and arrive through `set_project` → `sync_generators`, while the VALUES of the plan are not touched (law P) and arrive through `Player::update_gen`.
  Recreating a source remains for exactly one case — the kind's passport
  changed (`can_retune_gen` says "no").
- **Any edit of the model goes through `sync_media_sources()`** (called from
  all apply wrappers AND undo/redo): the diff of paths `document().media` against
  the snapshot `media_paths` → replace/add/remove on the player + thumbnails. A new path of
  adding media MUST EITHER pre-register the snapshot and raise the source itself (as `add_media_clip_at`/`create_generator` do), OR
  rely on the sync — but not both at once (a double worker).
- Generator card: the caption is the kind's name, zero duration is hidden,
  the thumbnail is real (a factory source, bypassing the DB). A kind with defaults may
  give an EMPTY frame (for a title the default is an empty string): then the card
  writes the kind's name right in the thumbnail (rule 16, `gen_ui::blank_default`).
  The kind is changed from the card's menu even without events on the timeline — the list of
  kinds is ONE for all entries (`gen_ui::generator_kind_menu`).
- **Frame fractions are shown as percentages** (`ParamUnit::Percent`), the conversion
  lives in one place — `widgets::param_value`; in the model, in the file and in
  the curves the value stays a fraction. **A double click on a label** resets the
  parameter to the spec's default — "restore as it was" must not require
  remembering a number.
- **Hints of the shared widgets** (`param_row_bound`, `color_row`) go
  through the sink `widgets::hint_sink`: inside `Window::show` there is no `&mut
  KtApp`, and the place of display must remain one (rule 10). The mechanism
  is the same as for `field_probe` — the widget puts it there, `KtApp` picks it up at the end of the
  frame.
- Presets live ABOVE the rest of the form: they are reached for first, and scrolling to them would be a mockery (rule 1).
- **Harness trap:** the title form is the tallest in the program, and its
  "+ curve" menu in the harness window opens already beyond the bottom edge —
  the popup does not get into the accessibility tree. Curves are a property of ANY
  generator, so they must be probed in the compact view (t666).

## Transition window (R.33, item 226)

- The transition kind is chosen in TWO equal ways (item 17 of R.28):
  the submenu "Transition with next/previous" in the event's context menu, and
  the properties window (a double click on the transition window on the lane, or the item
  "Transition properties…"). Both take the list from `TransitionKind::all()`; a plugin kind's
  category and name come from its manifest, its direction, iris shape and flag rows are drawn by
  the window's own arrows, buttons and checkboxes (they are not grid rows).
- The kind's parameters are drawn by THE SAME `widgets::params_grid` (through the trait
  `kt_model::HasParams`) — a transition has no form of its own and must not have one.
  Non-numeric things (direction, iris shape, colour) are handled by their own controls.
- The kind's name is written INSIDE the transition window on the lane; we do not create a separate lane for it — if it does not fit, a marker dot. The crossfade simply remains "X".

## Automation in the UI (R.33, item 221)

- The KEYFRAME curves are drawn by ONE widget — `automation::draw` (graph ↔ table). No effect
  may have its own KEYFRAME editor: this is exactly
  how slowed (graph) and pan3d (a table row per parameter) diverged. A value-axis curve (a
  colour curve) is drawn by the curve editor (`curve_editor.rs`), which takes its point
  gestures from the same module the keyframe graph does (`point_gestures`) — one grab zone, one
  press rule, two editors that cannot drift apart (color-curves D6).
- The graph's time axis is the event's MATERIAL; the ruler and label format are taken
  from the project timeline (`ruler_steps`/`format_ruler_time`), and keys snap
  to the frame grid.
- **The value scale is computed from the curve's keys, not from the spec's range**:
  over the full range (for speed 0.25…32) an ordinary curve degenerates into a straight line. During a drag the window is frozen (`AutoView.drag_win`),
  otherwise the scale "breathes" under the cursor.
- **Editing a parameter while a LIVE CURVE exists is `SetFxAuto`, not `SetFx` (R.43
  item 291).** The field edits exactly what it shows (the curve's key), so the command too must be a curve command. `param_row_bound`/`params_grid_bound`/
  `draw_video_fx_params` return `widgets::ParamsChanged { base, curve }`, and
  the carrier puts BOTH sources of the edit into the command — the field AND the graph. The reference on which this always worked is the morpher (`morpher_editor.rs`, one flag for both): there an edit of the curve drifted back into the patch by the same flag as the edit of the base. While the FX window had one flag for five people, the number typed into the field died together with the frame — "resets to the previous value".
- **A field test asserts the MODEL, not the field's readings.** t265 checked `bound_value`/`bound_apply` as pure functions and was green on a broken program. t281 types characters into the field of the live window and reads `fx_auto` from the model. `DragValue` has NO node in the accessibility tree — it cannot be found by its label: the coordinate is taken from the real layout (between the label of its own parameter and the label of the next one), and the parameter label occurs twice — in the grid of values and in the curve selection button below, so the UPPER one is needed.
- **Editing a time in the table sorts the keys only on release**
  (`AutoView.t_edit`): sorting on every character moves the row out from under the hand — a direct user complaint.
- Conversion "material ↔ timeline" goes only through `kt_model::clip_material_at` /
  `kt_model::clip_timeline_at`. They take REVERSE into account and nothing else: since R.37
  speed does NOT compress the automation axis (otherwise the axis of the `rate` curve would depend on the `rate` curve itself, and the right part of the graph would be unreachable — that is where the auto-key sat which the editor seeds itself). The pair
  `kt_engine::material_at`/`timeline_at_material` has been removed; still do not introduce your own formula in the UI.

## Event selection (R.33, items 202–205)

- `KtApp.selected` is a SET (`BTreeSet<ClipId>`), not a single event.
  Operations on the "selected" take `selected_with_groups()` (the selection plus
  link partners); operations that make no sense on a set (A/V magnet, breaking a link, moving to a track, trim to the cursor) require
  `require_one_selected()` and honestly complain instead of staying silent.
- The rubber band (`Drag::Rubber`) starts ONLY from an empty spot: Ctrl+drag
  always, a plain drag — in the "Selection tool" button mode. Ctrl pressed
  ON an EVENT still removes the move magnet (item 2 of R.11) — the two gestures share the press zone, not a modifier. The hit test is computed by the pure
  `rubber_hits` through `TlGeom`.
- Moving a batch: `DragState.extra` (the other selected items + their original
  starts). An empty `extra` is the former single drag with its full semantics
  (crossfade from an overlap, sticking to the lane). A batch moves only
  in time, the limit is the pure `plan_move_block`, the commit is a batch `MoveClip` from the
  ORIGINAL starts through `apply_batch_restoring`.
- A double click on an event = the FX window; Shift+double and the menu item = a region
  from the event (one body `region_from_event`). A double click on the lane of a range marker =
  a region from its boundaries + selection of its events.
- **The harness and double clicks**: a double click in egui is time-based (two clicks
  closer than 0.3 s), and the default egui_kittest step is 0.25 s — a "double click" test without `with_step_dt(0.02)` checks a SINGLE click. The click history is
  shared across the harness: a second such gesture in a row becomes a triple click,
  so each double click needs its own harness.

## Missing sources (R.33, items 206–209)

- An unavailable file gets `kt_media::placeholder::PlaceholderSource`
  (a frame with the file name, silence) and works like ordinary media: the project
  opens, the preview is complete, rendering goes on. The set of placeholders is
  `KtApp.placeholder_media`.
- `open_source_indexed` remains STRICT (an error is an error): a placeholder is harmful
  when media is added to the project and when source permissions are polled. A separate
  `open_source_or_placeholder` substitutes it.
- A file that has come back is reopened IN THE BACKGROUND and substituted through
  `Player::replace_media` (stop the worker → clear its cache → raise the
  new one → bump the project version, otherwise idle prefetch would not notice).

## Impossibility of an action (R.28, item 5)

`KtApp.blocked` — the obstacle of the current gesture: a red highlight on the timeline,
`HintKind::Error` in the status line (it overrides the hover), and if the obstacle lies outside the view — the side, the distance and a red arrow at the
edge of the row. It lives for exactly one frame: it is set by the drag handler and cleared at the
start of the next pass.

## User library and paired widgets (R.48)

- **The user's file ≠ the model.** The library of FX presets lives in
  `user_store` (the autosave directory, `KT_USER_STORE_DIR` for tests and live
  scenarios) and does NOT get into the project's undo: undo edits the editing, not the
  library. The delete dialog and hint say so (rule 19).
  Under `cfg!(test)` the storage works only in memory — otherwise a test that
  opened the picker would read the developer's file.
- **Chain insertion is one function for all** (`kt_model::ops::
  append_chain_block`): it is called by the strip's copy-paste and by preset insertion, for an event and for a morpher. The domains differ (material against block time),
  the rule is one — "input to input". `ChainEdit.auto` is NO LONGER an `Option`:
  a silent branch that drops curves is impossible by type (t343).
- **A paired widget writes to the same place as the field.** The frequency-response graph of the equaliser edits values through the same `CurveBind` (the base or the selected key)
  as the numeric field — rule 17 literally. Values are read once per
  frame, and a write goes only on a real change (otherwise the model's revision
  grows every frame of the gesture). The wheel is absorbed ONLY over its own point,
  otherwise the FX window would be scrolled by it.
- **A window that grows from input breaks the test's coordinates.** The live
  preview of a name adds a row — the buttons slide down: they must be probed
  AFTER the redraw (a relative of the "drag in three steps" rule).

## Render settings (render-settings, F-EXP-006)

- `RenderSetup` is the window's state; `options()` makes the `ExportOptions`, `pairs()` the text form
  kt-cli reads too (`kt_engine::export_settings`). A new setting goes into the text form first, then
  the window — never a window-only field, or a preset and kt-cli cannot carry it.
- What FFmpeg can write (`avail`) is asked once per opening in `start_render` (a device candidate
  opens its device), never per frame; an option it lacks is listed DISABLED with the reason
  (`choice`), never hidden. The window has a harness opener (`render_settings_scene`) and so stands
  under t779/t918; t2813 keeps it free at rest.
- **The window says what the render costs against the preview** (render-honest D3, row 711):
  `KtApp::render_cost` (the range and size the window would render, the preview's size now, the
  player's `preview_cost` over the range) gives the size line, the predicted time and, held on the
  `RenderJob`, the journal line at the result (predicted against actual). A new way to change the
  range or size of a render goes through `render_setup`, or the prediction names another render.
- Presets and the last settings live in `render-presets.json` (`RenderPresetStore`); a record with a
  key this build does not know is listed with it and kept verbatim. Factory presets are named by
  codec, size and rate, never by a platform.

## Coverage strips and the decode scale step (R.46)

`coverage_runs` asks `BurstCache::coverage` by the DECODE QUALITY
of the clip (`Player::video_decode_qualities`), not by the preview's Quality: since R.46
a clip with a zooming chain warms up at a larger size than Quality, and a query by Quality
would show a warmed clip as cold. Pieces of one clip (a morpher layer)
may have different steps — the union of ranges is taken
(`merge_runs`). In the performance panel the line "Decode ×N" is shown ONLY when
the step is > 1.

## Three kinds of project and one sender to the player (R.50 item 392, R.55 item 434)

The model has THREE kinds of project, and confusing them means either writing the wrong thing to disk or playing the wrong thing:

| | what it is | for whom |
|---|---|---|
| `model.project()` | **working view**: the contents of the current reel sit in place of the root | the whole interface — drawing, hit testing, gestures, snapping, selection, windows |
| `model.document()` | **document** in the true layout: the root as root, reels as reels | the file, export |
| `model.reel_document()` | **the current reel AS ROOT** | offline counting on what is at hand, and the PLAYER inside a reel |

**What the player plays is decided by `KtApp::player_project()`, and no one else.**
At the root it is the document, inside a reel it is the reel itself from its own zero.
The sender is also one: `push_project_to_player()`.

The rule is not cosmetic. Before R.55 `set_project` was called from eight places,
each with its own `model.document()`, and standing inside a composition a person saw
on the timeline its events, but HEARD the ROOT. Substituting `reel_document` at a single
entry is not enough: the first edit (`apply_batch`, undo, a live level drag)
would return the root to the player, and there is nothing to notice it by — the defect leaves no
visible trace, the sound is simply wrong. Two guards: **t456b** (the working view does not leave
the module) and **t554** (direct forms `set_project(model.document())` and
relatives are forbidden, and the decision point is exactly one).

A consequence to rely on: **the event that a person drags
always lies in the ROOT of what is playing.** A live level drag therefore does not look for
its target through the tree of reels — it did, while the player was playing the root.

What goes to the file and to export is still `document()`. The discrepancy is named
to the person (rule 16): "Render" pressed from inside a composition says that the whole project is being exported.

**Entering seats the cursor ON THE MATERIAL (item 447).** The translation `source_in + (t − start)`
is clamped to the content of the reel: if a person entered without moving the cursor, the
translated position would end up beyond the material, and the view would honestly drift into
emptiness. The end of the content is taken AFTER the swap (`project().clips`):
`sequence(c.media)` after `set_editing` returns the record that holds
the contents of the ROOT.

**A test trap that cost a defect (item 436).** In all scenes of R.50
an event standing at ZERO was collapsed: the instance had `start == 0` and
`source_in == 0`, and the cursor translation `source_in + (t − start)` degenerated into an identity. t456 was green even on code that did not translate the cursor at all.
A scene with an offset is mandatory, and the test itself MUST contain a guard of the scene
(`assert_ne!(want, outside)`) — otherwise the degeneration will return silently.

## Track rows: number = rank (R.56, item 449)

Reordering of rows is ONE command for any kind (`reorder_rows` →
`SetLaneOrder`), and the model renumbers the contents. There is no second branch any more
("moving clips" for video and "a purely visual shift" for everything
else): because of it a video row dragged next to a morph or camera
row changed its place on screen and did NOT change the composite layer.
Consequences to rely on:

* an empty row moves on a par with a full one (previously there was a refusal
  "there are no events on these tracks");
* row names and heights live OUTSIDE undo and travel with the same `LanePerm` as
  the contents — otherwise a label would stick to another track;
* edits of ROWS are incompatible with an expanded band: the application collapses
  it itself and says so (`collapse_bands_for_rows`), because
  the model rejects such commands while a band is open.

## Expanding a composition IN PLACE (R.55, item 445)

The DEFAULT mode. From the root one does NOT LEAVE: the whole program plays,
the cursor is in its axis, the neighbours and transitions stay in place. Full entry (`enter_nest`)
remains the second mode — there the reel itself plays from its own zero.

**The gesture rule (refined by R.56, item 451):** a quick gesture gives the DEFAULT
mode, a named menu item gives the named mode. A double click → expand
in place, a repeated double click → collapse. **Enter is a DEEPENING CASCADE**:
the first expands in place, the second on an already expanded one gives full entry (the owner's
decision). Esc leads outward, and it too is a cascade. The decision "what Enter does" lives in
`enter_pressed_on_nest` and nowhere else.

**The selection of an instance survives the expansion and collapse of ITS band**
(`after_bands_changed(keep)`): without this, the second gesture finds no target and silently
does nothing. The rule "the selection lives in exactly one reel" stands —
the instance is an event of the ROOT, the band's addresses were protected.

**The chord lives in the chord column** (`widgets::menu_item`), not in the catalogue
row, and is promised only where it really does that: "Enter again" appears on "Enter the reel" ONLY when the band is open.

**Esc cascade:** … → clear the region and the selection → **collapse the expansion** →
leave the reel (and leaving under R.58 restores the band of the abandoned context —
see the R.58 section below). Collapse deserves less attention than leaving, so it comes
earlier; but later than clearing the selection — one key does not do two things.

**Three things that are easy to break:**

1. **`model.clip()` searches the WORKING VIEW.** The event of an expanded band lies in
   the canon inside the reel; if the function searched the canon, every gesture on the band would silently
   do nothing (an `Option` without explanation). Guard t571.
2. **The veil of the tails is drawn AFTER the events**, on top of them: otherwise "inside the window" and
   "outside the window" would differ only by a frame, not by the filmstrip and the waveform.
3. **The selection lives in exactly one reel.** A mixed selection looks ordinary, and a
   batch over events of different reels will not pass. A click on another band replaces
   the selection and SAYS so (t572).

**The rows of a band are labelled with the REEL'S NAME** and its own track number:
the root's `lane_names` would lie about them. (The `lane_names` themselves live in
`Project.ui`, and `swap_reel` does NOT swap them — a separate known defect;
because of it the full entry shows the root names on the reel's tracks.)

**One band at a time** — the limit is stated explicitly and is lifted with one line
plus a test: four levels of expansion are unreadable.

**Warning ×N** — once per reel per session (`shared_warned`), at the
first edit within the expansion of a shared reel. On every edit it would be noise.

## A band inside a reel, bands across contexts, the zone down to zero (R.58, items 460–462)

**Expansion in place works also INSIDE the full entry (item 460).** The guards
"one may expand only at the root" (`expand_in_place`, `enter_pressed_on_nest`)
stood with a wrong comment "the band is counted from the root, and another reel stands as the root". The model never forbade this: after `swap_reel` the canon is
exactly the current reel, `Band::of` counts the bases from IT, and `simulate`
(unmerge → swap → validate → swap) assembles a band inside a reel with the same
code. The decision "what Enter does" depends only on `bands.any(inst == id)`,
the context is irrelevant; the cascade inside is the same as at the root (t634, t635).
Lesson: a guard without a test of the CONSEQUENCE (t450 built a project but did not expand
it) has lived for years.

**Bands survive a change of context (item 461; the owner's decision of R.58 —
REVISION of R.56 item 5).** The former "Esc/crumb returns to the root WITHOUT the band" is
cancelled: EVERYTHING is restored, including the band through which one entered by the second
Enter — the Enter/Esc cascade is symmetric. Two memories, both store a `ClipId`, not a
`Band`:

* `NestStep::band` — the band of the context being LEFT at the moment of entry
  (taken BEFORE `set_editing`: the latter clears the bands unconditionally — a model invariant,
  restoration is the application's job); it is returned in `leave_nest`;
* `KtApp::reel_bands` — the band expanded INSIDE a reel at the moment of leaving it;
  it is returned on the next entry into the same reel.

The band is RECOMPUTED by `expand_band(inst)`: the contents of the reel could
have changed inside (bases and length are different). If the instance has disappeared or ceased to be an attachment — silently without a band. Undo across a context boundary carries ITS OWN
`bands` in the snapshot, and the snapshot wins — `nest_path` does not dispute it (t636;
t457 was rewritten for the new decision).

**The zone down to zero inside the full entry (item 462; the owner's decision: show it with
a veil, the cursor and playback do not go there).** Zero was a wall
only in the interface: `.max(0)` over the gesture's tick. The format and the model allow `start < 0` in
a reel, the instance's window does not play it. Rule: **inside the full entry the axis of the screen = the axis of the reel, and its zero is not a wall.** Two floors by name:

* `KtApp::time_floor()` — gestures over EVENTS (drag, edges, the band window,
  morph/camera, insertion by click, a drop from the bin): 0 at the root,
  "minus infinity" inside a reel;
* `timeline::CURSOR_FLOOR` — the cursor, region, markers, areas: always zero.

Bare `.max(0)` over `x_to_tick`/`snap` in `timeline.rs` does not exist — guard
t637c. Scrolling: `view_floor(tpp)` — at the root the former −40 px, inside a reel
down to the earliest event minus 40 px. The ruler and timecode left of zero carry a
sign (`format_timecode`, `format_ruler_time_step`; t98), the track background —
`BAND_TAIL_VEIL` with the same mesh as the band's tails, AFTER the events. At the root
nothing changed (t637, t637b). In the file a negative `start` travels as
`kt.start` (kt-otio, v8 by content; t638).

## Transport speed: scale, Shift, numeric input (R.57, item 455)

- **A limit without a recorded reason is a suspect, not a fact.** Before R.57
  the speed slider stopped at 0.25×, because that number stood in
  the clamp of the warp map. The coincidence was taken for a rule, and the interval
  (0, 0.25) became unrepresentable BY CONSTRUCTION: a dead zone of 7 % of the travel
  gave exactly 0, and its edge immediately equalled 0.25×. The program's real limit
  is different — the engine accepts `|rate| >= 0.001`. Before repeating a number in a neighbouring
  place, ask what it follows from THERE.
- **The scale is piecewise and lives in one place** (`slider_to_rate` /
  `rate_to_slider`, the constants `RATE_STOP`/`RATE_FLOOR`/`RATE_KNEE`/
  `RATE_KNEE_T`/`RATE_MAX`): linear 0.01→0.25 over the first 30 % of the travel,
  then a logarithm 0.25→2. Exactly 0 is given only by `|t| < RATE_STOP`
  (1.5 px from the centre). A pure logarithm cannot be here — it has no zero, and a freeze frame is needed.
- **Fine adjustment accumulates INCREMENTS** (`speed_drag_vx` +
  `drag_advance`), rather than dividing the absolute pointer position: Shift
  pressed in the middle of a gesture would otherwise drag the value to the centre in a jump.
  The "second wind" (item 81) is counted from the same virtual `raw`.
- **Numeric input — the field IN PLACE of the lane**, in the same 170×20 rectangle
  (the height was fixed by the owner in R.7) and the same font; the model is
  the timecode mask in the toolbar (`toolbar.rs`, `tc_edit`). There must be no
  window here (rules 3, 8, 13). An empty field shows the current speed
  muted — the first digit replaces it entirely. An unreadable value does NOT close
  the field and colours the underline with the error colour (rule
  16). Opening — right click AND Ctrl+click, both in one body (rule 17).
  `surrender_focus` stands on every closing path, including the external one:
  the Esc cascade clears `speed_entry` as its FIRST line, and the guard in
  `draw_speed_control` returns focus on the next frame (rule 14).
- **An absolute delta written for one scale breaks when the range is widened.** The hysteresis of the space-bar boost was 0.02 — 2 % of
  the base 1× and 40 % of the base 0.05: the boosted speed did not reach the
  player, while the widget showed the boost. Now `boost_needs_update` counts
  2 % OF THE BASE with a floor. Check in the same way any other constant written
  "by eye from one".

## The reel in the bin and an abandoned project (R.55, item 446)

**The reel's card lives next to the files and generators**, but distinguishes them by
a SET OF ADDRESSES (`reels: HashSet<MediaId>`), not by a string prefix: pseudo-paths
are parsed only by `kt_media::factory` (footnote to item 211), and a sequence has
deliberately NO `MediaRef` (item 378) — give it a path, and the watchdog will paint it offline, and the index service will start building peaks with ffmpeg.

The reel's card has: a mini-map of the contents instead of a thumbnail, a ×N badge ONLY when there are several places
(the same rule as on the event, t458), and the verbs — place, expand,
enter, rename, remove by address. Each verb is THE SAME BODY as the
event's menu item (rule 17).

**Dropping a `.otio` ASKS.** "Open as project" MUST go through
`guard_unsaved` and `claim_project` — the same door as the menu item: before R.55
here stood `*self = app`, and unsaved work vanished silently, bypassing
all of R.49.

**Why the guards of R.38 did not catch this** (and what to look at next
time): t253 is exhaustive over the entities of the TIMELINE, and the bin is a panel; t395
asks whether the panel responds to the right button, not WHAT is shown in it.
"Reachable" and "the person will find it" are different assertions.

## Public parameters of a composition (R.59, stage 3, item 470)

Two sides and one door. The **author** declares the handles with a right click on the
LABEL of a field INSIDE the composition; the **consumer** fills in what is declared in the
"Composition parameters" window of the instance.

- **One door — the field's label.** The context travels as `widgets::PublishCtx`
  (the owning reel, the event, the carrier, what is already declared), the claim goes through the sink `widgets::publish_sink` (the `hint_sink` mechanism: inside
  `Window::show` the model cannot be reached). The carrier of the window decides whether to give
  the context: a morpher-PATCH slot has no address (`ParamOwner` does not know it), and it passes `None`.
- **There is NO item outside a reel** (rule 9), and the hint explains why (rule 16) — but ONLY when compositions exist in the document
  (`explain_outside`): in a project without reels it would be a phrase about a mechanism
  that the person never set up, on every label. Guard — t518.
- **There is no door where one cannot enter.** A title has no paint properties at all
  (F-TXT-001), and `color_row` asks the carrier ITSELF
  (`value_type(stem).is_some()`), not a list of exceptions.
- **The owning reel — `KtApp::owner_reel_of` by the WORKING view.** An event of an
  expanded band belongs to the band's reel, not to the one you stand in; publishing into the "wrong" reel would die in `reconcile_published` in the same
  batch. Therefore the confirmation, if needed, ENTERS the right reel
  with the same body as the verb "enter" (rule 17), and for the same reason the
  "Public parameters" window opens only from inside: the publishing commands do not name the reel.
- **The handle's name is the AUTHOR'S TEXT**: it is drawn as it is, bypassing `tr()`, like the name
  of an event or a reel. This must be checked by the GALLERIES (`painted_texts`), not by the accessibility tree: the accessible name of the reset button is compound
  ("Reset <name>", the cell-reuse of the R.54 picker) and contains the name too —
  the first version of t684 was green on code that drew the catalogue string.
- **Each window's session is ONE history step** (a common gesture token, as with
  the FX window); "Cancel" returns the snapshot with the SAME token.
- **There are two badges and they differ**: on the event a pin at the TAIL of the label
  ("name ×N 📌"), on the reel's card — at the HEAD of the number ("📌6"). Zero is not
  written (noise of the same kind as "×1"), and what the pin means is said by
  the event's hint "Overridden: N of M".
- **The reel's preview is keyed by the INSTANCE** (`KtApp::reel_keys`:
  `ClipId → ReelKey{seq, instance_content}`), and `invalidate_seq`
  takes a SET of live revisions: one reel now has as many of them
  as there are differing instances. An empty set gives the former
  `content_hash` — the disk tier and projects without publications do not move.
- **Field labels give up their own rectangle** (`lbl.<param>`): the label is the
  target of a gesture (double click, right click), and a `Label` in the accessibility tree
  cannot be found by a live scenario.

## Clipboard states do NOT exist in the program (R.61)

The owner identified the defect by an indirect sign: "judging by the fact that the button can be "disabled" — there is some clipboard state in the code — which is bad."

- There is no clipboard mirror; the paste button NEVER goes grey. The contents are read ON PRESS, and only then is it decided whether pasting is possible. Guard — t699b.
- **Reading only by a background task** (`envclip::spawn_read`). On X11 the clipboard
  is OWNED by a window; after a copy the owner is our own window, and a synchronous request
  would go into our own event loop, which at that moment is drawing. It would hang
  in exactly the scenario for which the feature is made.
- Unparsed content is a NAMED error in the status line, not a greyed-out control.
- Pasting into another effect's kind lays out the fields (`ops::fit_envelope`): those matching
  by name AND type silently, the remainder — in a window; the refusal names the number of lost items.
- **A derived curve is not edited with the mouse** and has no key markers: the probe
  walks over what is drawn. Next to it there MUST be an action "Unlink", otherwise the control
  stays greyed out for good (rule 9).
- **The formula field checks the text on the fly and does not apply a broken one**: half-erased
  text has no right to drop the curve on every keystroke.

## R.63 — four rules of the owner (items 8, 12)

All four come from one list of remarks, and all four are about one thing: the interface is assembled where the person ALREADY stands, and remembers what it was told.

1. **Name by industry** (checklist 21, guard t756c). "Mute under the track"
   → "Ducking (muting background under speech)". The industry word comes first, the explanation in brackets.
2. **Windows only from the registry** (checklist 22, guard t757). `WINDOWS` in
   `reach_tests.rs` — the list of ids and REASONS. The order of searching for a place for a form:
   the head of the chain strip → a section of an existing window → a panel → a window.
   In R.63, two windows were removed by this rule: the composition parameters (it became
   the head of the strip, t754) and ducking (it became a section of the track window, t756).
3. **The tool remembers its parameters and gives up curves** (checklist 23, guards t756/t756b). The tool's settings — in `user_store`, values with time — via
   the common automation widget.
4. **One widget — not a copy** (checklist 24). Ducking is a compressor with a
   sidechain; with the next change (`sidechain-ducking-compressor`) it will become the live sidechain instead of a curve snapshot. The snapshot is left exactly until then.

Where to look in the code: `track_window.rs` (the ducking section), `pubparam.rs`
(`draw_inst_head` — the head of the strip), `fx_editor.rs` (`head_slot` of the reel instance and of the generator), `user_store.rs` (`Workspace::duck`).

## The start, the Guide and the tour (welcome-window-and-tour)

- **The start order lives in `welcome::plan_start`** (design D4): the facts are gathered once —
  the recent rows with one `exists()` each, a pending recovery, FFmpeg, the switch — and the pure
  `welcome::primary` decides: a project on the command line or a recovery → the former start; the
  switch off → the last project silently; otherwise the welcome window over an EMPTY project,
  after the FFmpeg window when FFmpeg is missing. `run` only executes the plan; t984 holds the
  order, t986 the restart with the switch off.
- **`KtApp::start` survives the in-place rebuild.** File → New/Open, a template, a recent card and
  a lesson all go through `KtApp::replace_with`, which swaps `start` (the user store's
  between-projects records, the welcome/Guide/lessons state) into the new app, queues the closing
  project's poster and puts the new named project at the top of Recent. A new `*self = app`
  outside it loses the store's in-memory state and the poster.
- **`Start::default()` is a MEMORY store**: only `run` installs the real one. The harness never
  reads the person's files; a test that needs disk sets `start.store = StartStore::at(Some(dir))`.
- **The between-projects records are written tmp + rename WITHOUT fsync** (`StartStore::write`):
  they are conveniences, and two fsyncs per open stalled t985 for 90 s on a busy disk — the same
  would stall the UI thread on every open.
- **Posters (D5) are a SERVICE that outlives every app** (`welcome::request_poster`, the `posters`
  lane of the scheduler, coalesced by file, paused while playing by the votes): a poster is queued exactly when a project CLOSES,
  i.e. when its app is replaced. The frame comes from `reel_preview::render_poster` (the offline
  path's one body with the reel strip, t602) into `<store>/posters/<xxh3>.png`, never next to
  the project. `on_exit` waits for it within 3 s. **A poster never waits on a compile** (found-defects 1151, t3642, t3643): a kept
  composite of its moment first, read by `poster_picture_reader` (nothing while the display device warms); else, while `kt_gpu::offline_warming()`, it is skipped (the previous one stays, the next
  close or save renders it). A test that wants a poster right after an opening settles the offline engine first.
- **The start window is three panes, each its own `window_body`** (welcome-window-and-settings
  D1): Start, Recent, What's new side by side, widths from `welcome::pane_widths`, the window
  SIZED (`.size`), never fitted. Between the panes there is no `ui.separator()`: in a horizontal
  row a `Separator` takes ALL the height left, pushed the action row down and grew the window by
  itself (t918) — `pane_gap` reserves the width and the rule is painted over the row's height.
  What's new is `guide::whats_new_from` (the running section down to the oldest) drawn by
  `guide::render`. The window has no switch of its own.
- **Program preferences live in `prefs_window.rs` and the user store** (D5, D8, D9): the start
  switch, Language, Economy UI, statistics, the update check, FFmpeg. View keeps Detach/Dock,
  Diagnostics…, Notices. `KtApp` has no `ui_economy`/`lang_choice` fields any more — they died
  in `replace_with` (File → New forgot the language): read `self.start.store.start`. A new
  preference gets its writer in `prefs_window.rs` only; t1294 counts the writers.
- **An auto-sized window must not hold a right-to-left layout or an unwrapped label in a
  horizontal row**: the welcome window grew to 2010 points (off both screen edges) from the
  action row's `right_to_left` and from guide labels laid out with `TextWrapMode::Extend` inside
  `horizontal_top`. t986 checks that the window fits the screen.
- **Lessons close on state, not gestures** (`lessons::done`, a closed `Predicate` enum), and are
  re-evaluated when ANY input of a predicate changes: the key is a `Copy` value of
  `(model_rev, region, loop, open-window bits, render result)` (tour-lessons-fixes D1). The region
  and the loop do not bump `model_rev` (R.43 item 296), so keying on the revision closed "Play a
  part in a loop" only when a window closed (kkt-26.11.01 item 2). A new predicate input goes INTO
  the key.
- **Every step names where to act** (`Step::targets`: a menu path, an event, a marker, the ruler,
  a transition, the morpher block, an event's right-click item, a named control of `CONTROLS`).
  Targets draw their STATIC outline themselves: menu items and window controls through
  `widgets::lesson_mark::{item, control}` (a thread-local of the current targets — the closures
  have no `&mut KtApp`), timeline targets in `draw_lesson_outline` from `tl_geom`. A renamed
  control must keep its `lesson_mark::control(ui, "<name>"` call — t1092. "Show" POINTS (scrolls,
  opens a menu root by `("kt_menu_root", key)`) and never performs the step: it once opened the
  morpher window, which closed the step and taught nothing (kkt-26.11.01 item 5).
- **Lesson text is catalog LINES** (`Step::text`: a paragraph or a `- ` item, ≤ 160 chars) in the
  Guide's inline markup — `<kbd>` for what is pressed, `**` for names — drawn by `guide::render`;
  control labels are `{n}` arguments from the control's own key (`Arg`). Arabic is parsed from
  `ar_logical` and reordered per run: the build's visual table mirrors the tags. The parse is
  memoized per (language, lesson). `no_teaching_layer_over_the_ui` keeps the layers above
  `Order::Middle` a closed named list — a lesson is a panel, never a layer.
- **The lesson sandbox** is `<store>/lessons/lesson-<n>.kt`, built by `kt_model::demo` from
  generators (kt-cli `demo` calls the same builder); `lessons::is_sandbox` keeps it out of Recent
  and out of posters.
- **The Guide renders `docs/guide/*.md` compiled in** (`guide::PAGES`, guarded against the
  directory by t989). No font of ours has `→`/`←`: the pages get Phosphor arrows at parse time,
  and catalog text writes menu paths with `›` (Arabic `‹`).

## Masks on the picture (shape-masks)

- `maskctl.rs` edits masks over the preview; `masks.rs` is the ONE list widget, drawn in three
  places: the Geometry node (the picture), under a slot's parameters (an effect) and the track
  window. While `KtApp.mask_ctl` is set, `mask_controls` takes the picture and the R.64 frame is not
  drawn — from the one call site in `draw_preview`.
- **The preview's right-click menu has one body** (`KtApp::preview_menu_ui`), attached to the picture,
  to the R.64 frame and to the mask editor: the frame covers the picture, and with only the picture
  holding the menu a right click over an event opened nothing (found by t1276).
- `font_tests::sources()` cuts every file at its FIRST `#[cfg(test)]`: UI code appended after a test
  module is invisible to t100/t125 (the menu body was, and t125 called its keys unused).
- **A following wand seed stands on its path** (wand-follow D5): `mask_controls` puts each following seed of the
  owner's wands at the path's sample of the frame on screen (`KtApp::wand_paths_of`, asked once per model revision and
  store generation), so the handle, the contour (the contour memo is keyed by the plan's seed positions) and a drag's
  start agree with the picture; `write_mask_gesture` puts every seed the gesture did not move back on its keys
  first. A new gesture on a wand goes through it, or every seed is keyed at the frame. The row reads
  `WandFollow::mask_state` and `progress`; it opens no source. t4625.
  **A composition is a source since wand-follow 2.4 (D9)**: an instance's wand and an event's wand inside a composition
  follow; kt-app hands the pass its executor through ONE kt-gpu function (`Config { executor: Some(Arc::new(kt_gpu::wand_engine)) }`
  in `set_persistent_cache`), asked by the pass only when a composition's span is first to be laid — never at a start. The
  row greys the switch for the two reasons that remain: a file inside the composition cannot be opened
  (`follow_off_composition`), or this place has no executor (`follow_off_executor`); `follow_off_warp` is gone. A seed's key
  stays on the animation ruler (`mask_curve_at`): the engine takes the key's frame as the one the plan shows there. t4625's
  instance case composes (the test hands `wand_engine`).

## The effect chain is a node editor (fx-graph v1b)

- `node_editor::chain_graph` is the ONE chain widget (the effects, morpher and track windows); the
  strip is gone. It edits `ChainEdit` as the strip did — a new chain feature goes there, not into a
  window. Nodes are `new_child` UIs clipped to the canvas (a widget outside it grows the window). The
  graph stands on the shared `CanvasView` (canvas-view D2): the layout's numbers are canvas units times
  the zoom, the type is scaled and QUANTIZED to whole pixels (`scale_ui`; the glyph atlas holds one set
  per size, t4442), never a layer transform (accessibility rectangles ignore it: the harness and the
  live scenarios press nodes by them). The level of detail follows the zoom (`Lod`: widgets, text,
  chips at 0.75/0.45 with hysteresis). Ctrl+wheel zooms about the pointer, the plain wheel is the
  window's. A node's row label is painted: the row's doors live on the form's label. Graph keys go
  through the key table (`controls.rs`). t2994, t2995, t2999, t3001, t3003, t4440–t4443, live `node_graph`.
- **Branches (fx-graph-dag v2d).** Every gesture is an `Op` carried out by `node_editor::perform`: it
  re-wires `ChainEdit::links` by slot address (`kt_model::fx_strip`), finds the processing order, asks
  the model's `check_lane` and only then writes; a refusal sets `ChainChanged::refused` and changes
  nothing. Never push into `edit.fx` yourself. An owner keeps its parallel lists by
  `ChainChanged::from` (new slot → old slot) and sends slots, wires and slot masks as ONE
  `apply_batch` when `ChainChanged::wires` is set (a `SetFx` alone is validated against the old
  wires); a chain that does not branch stays the window session's coalesced step, its wiring the empty
  list. The layout (`graph_layout`) is kept per wiring in egui's memory: a hover lays nothing out
  (t3221). A picker cell stands where the click puts it (`Place::After`, `Place::Arm`).
- **A test that reads or drains what a process has one of starts with `crate::alone::own_process!();`**
  (one-process-tests): the work counters, the compute host, the posters, the cache notices, frame processor time. `cargo test` runs the crate
  in one process; the pause mask of the scheduler is every test's — read `Player::holds_background`.
