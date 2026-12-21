# stage28-reds e0d0be85 (1178 M1)

spec-engine, 2026-12-08. Read against `e0d0be85` (mosh-sharp): `clip_outer_at` in `kt-model/src/project.rs`. I read the
code only; nothing was built or run.

**Merge-ok.** M1 is closed.

- **A speed that never goes backward** (`!rate_signed`) is monotone, and is inverted by bisection again: O(log frames)
  on the UI thread.
- **A zero plateau.** The run of frames that show one moment is walked from the bisection's frame, and `near` is clamped
  into it. So a cursor that went in on a held frame comes back there.
- **Only a signed curve** pays for the full look. t3677 now guards that its signed case really is `rate_signed`, so the
  test cannot pass on the bisection by accident.
- **One edge, not a change.** An instance that is a whole freeze (rate 0 with no curve) is one long plateau. The
  plateau's walk is then O(frames) once per `leave_nest`. That is rare and bounded, so it is fine as it is.
