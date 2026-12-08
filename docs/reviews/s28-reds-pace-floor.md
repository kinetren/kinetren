# s28-reds be550dc2 (found-defects 1025–1028), and the pace floor against 1182

spec-engine, 2026-12-08. Read against `be550dc2` (features-slow, from orch `5d6ffb76`):
- `wake.rs`;
- the vendored eframe's `native/pace.rs` and both integrations' repaint callbacks;
- `KINETREN.md`;
- the 1025–1027 fixes.

Read beside 1182 as merged in orch `53152085` (`wake::after`). I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** The floor and 1182 do not fight. M1 (the floor's test never runs) and M2 (say who owns the cadence) are
small, and can follow.

## Do the floor and 1182 overlap or fight?

**They act at two different places, on the same instant.**
- **1182 (kt-app, `wake::after`).** While the pace is set, a zero is sent as a delayed ask with egui's prediction added
  back. egui takes the prediction off again, so the window is told "now", and a delayed ask sets no second repaint.
  `wake::paced` has already moved the app's own asks to one period after the frame began.
- **The floor (eframe, `pace::due`).** It is applied in the repaint callback, to every ask from any source: egui's own
  `animate_bool` fades included. It moves the asked instant to no earlier than the last frame's start plus the floor.
- **Both read the same two numbers.** `wake::frame_began(at)` stores `at` in kt-app and calls
  `eframe::pace::frame_began(at)` with the same `at`. `wake::pace(period)` stores the period and calls
  `pace::set_floor(period)`.
- **So for the app's own asks the floor yields exactly the instant `wake::paced` already chose.** It is redundant there,
  and harmless. For egui's own asks it is the only pacing, and that is the 1028 fix.
- **The double repaint.** An egui-internal immediate ask still yields its second repaint. That second one is asked from
  inside the next frame, so it is floored relative to that frame's start: at most one frame per period either way.
  Nothing fights.
- **Input is untouched.** winit's events start frames on their own, not through the callback. **At rest** the floor is
  0 and the callback is upstream's.

**Which request has two owners.** The app's own asks during play are paced twice:
1. in kt-app by `wake::paced_at`, to the instant;
2. in eframe by `pace::due`.

That is the one double ownership. It is consistent now because both read the same `at` and period. It would drift if
one of them changed how the cadence counts (for example, from the frame's end).

## Small

- **M1. The floor's test does not run.**
  - `a_floor_holds_an_asked_frame_to_the_cadence` lives in `src/vendor/eframe`, which is not a workspace member, so
    `cargo test --workspace` never runs it.
  - It also has no t-number.
  - Move it into kt-app's tests as a numbered test (it can call `eframe::pace::due` directly), or add the vendored
    crate's tests to the workspace run.
  - Add a harness check of the 1028 case: an egui fade asking at once on every frame while the pace is set gives no
    frame sooner than the period.
- **M2. Name the cadence's owner once.**
  - The floor is now the ceiling for every frame while playing. `wake::paced` remains what places the app's own asks.
  - Say that in kt-app's CLAUDE.md (the cadence bullet) and in `KINETREN.md`, so that a later change to one of them is
    made to both.
  - `KINETREN.md`'s upgrade rule lists the tests to rerun on an eframe bump. Add the floor's test (after M1) and
    t3670/t3684 to it.
- **The notes match the code.** `KINETREN.md` names `pace.rs`, `mod.rs`, the `lib.rs` re-export and both callbacks,
  which is what the diff touches, and the patch is regenerated.

## 1025–1027, 1028 (1)

- **1025.** t4521 now waits for the sampler's own count to move by two, not for the clock. That is test-stability's rule.
- **1026.** kt-cli's `#[cfg(test)] mod alone` moved to the end, so it no longer hides the file's rest from the source
  guards. The other includes were walked.
- **1027.** The catalogue note lists `slowed` and counts 23. kt-plugins-builtin's new-id line now names the note too: a
  third place a new id owes, after the references.
- **1028 (1).** The scenario hovers the stable `diag.pcache.frames` probe, not the `writing` one, which leaves with the
  writer. The worst second's askers in the dump make the next cadence red name its source.
