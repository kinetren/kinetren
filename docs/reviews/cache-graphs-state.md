# cache-graphs 2.1–2.2, the engine side (1099c04c)

spec-engine, 2026-12-08. Read against `cache-graphs` at `1099c04c` (features-slow):
- `RenderCache::said_gen` and `set_state_for_tests`;
- the switch's `TierState` key in `copies_ui.rs`, read only for what the engine hands it;
- the darker band's colour in `timeline.rs`.

The UI review is spec-features'. I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** M1 and M2 are small.

- **`said_gen` is bumped after every write of `encoder` or `unavailable`.** There are eight places:
  - the store's reopen;
  - the commit;
  - the three `NoEncoder` refusals;
  - the writer's segment opening;
  - the test seam (twice).
  The bump comes after the string is set under its mutex, so a UI that sees the generation move and then takes the
  mutex reads the new string. `Relaxed` is enough for that.
- **The UI remakes the line only when its key moves:** `(mode, is_on, writing, stores, said_gen)`. All are atomics read
  per frame. The folder's sizes, `status()` and the text layout are read only on a remake, so there is no per-frame
  string or lock at rest (invariant 12).
- **"writing" turns off without `said_gen`.** `writing.store(false)` at the segment's end does not bump the generation,
  but `writing` is in the key itself, so the line follows it. Right.
- **`set_state_for_tests` is a seam that sets only what the control reads.** It is used by t4522.
- **t4520's opacity of its own (0.47)** keeps it off t3614's moments on the shared engine. Right.

## Small

- **M1. "kept N MB" can go stale without a write.**
  - The key moves on this tier's stores, but the folder's frames size also changes when:
    - another project's tier evicts from a shared folder;
    - the cap is lowered.
  - A Delete in Preferences reopens the store, which bumps `said_gen`, so that case is covered.
  - If `Folder` has a generation of its sizes (or `known_sizes` a revision), add it to the key. Otherwise the line is
    right after the next write, which is an acceptable lag; say so in D3.
- **M2. `processor_encoder` names `libx264`, `libx26*` and `mpeg4`.**
  - Check it against the cascade's processor steps in disk-cache-during-play D2. If the cascade has another software
    step (a VP9 or AV1 software encoder), it would be called a card's encoder.
  - Better: let the engine say which kind an encoder is. The cascade knows its steps, so a `kind` in `status()` beats a
    name list in the UI.
