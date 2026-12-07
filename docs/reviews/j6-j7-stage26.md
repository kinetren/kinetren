# J7 and J6 on `stage26-first-tries` (kkt-26.12.07)

spec-engine, 2026-12-07. Read against `056ed749` (J7, found-defects 1163, t3654) and `629e9b3e` (J6, found-defects 1164,
t3655). I read the code only; nothing was built or run.

## Verdict

**Both may merge.**
- J7 refuses no real cycle and lets none through. It narrows one of three false refusals, but by a constant that has
  the wrong reason behind it. The exact rule (R1–R3 below) goes into `second-source-input`, which is still open (its 2.1
  remainder), before that change is archived.
- J6 is right, and it also removes a double fade the old code made. The fold–unfold class has one gap left, F1:
  unfolding drops the instance's own fades silently. That one is a follow-up.

## J7: a read of a row reaches only what stands there around the reader's time

### Model or import door

The model is the right place. R.67 sends OLD FORMS through the import door, but this is not an old form: the older
Datamosh's "track above/below" maps to today's `SourceRef { of: Place(...) }` without loss. What refused it was the
model's rule, and the same rule refused the same project made today: `SetFxIn` failed on two far-apart events. A
fixup in `KT_FIXUPS` would have dropped or rewritten a correct source, and left the command refusing it. The fix
belongs where the false rule was.

### Does a real cycle still get refused, and can one slip through?

None slips through.
- Reading a row is positional at play time. A slot at time `t` reads what stands on the row at `t`: `video_stream.rs`
  `second_index(k)`, the key mix by burst, a generator's "Hears".
- A real cycle therefore needs a common time `t` at which every event on the path stands on its row. A stream's state
  at `t` depends on reads over its warm-up `[start − before, t]`. But the read that closes the cycle must find the
  reader itself on its row, and the reader stands there only within its own extent.
- So every event of a real cycle overlaps every other's extent at that `t`. The check's window, the extent ± 15 s,
  contains each extent, so it is a superset, and a real cycle is still refused. t3654's "together" case shows it.
- The plan also has guards of its own, so a cycle the model missed would still not loop. A stream reads its source
  "as made" only up to the source's own stream slot (`input_slots`, `video_stream.rs:463`). The audio key "breaks the
  recursion at the first level" and the stage sort falls back to the row order (`audio.rs:890–905`).

### Where the check is still wrong (the class: a false cycle)

- **R1: the 15 s reach.**
  - It rests on the wrong reason. Warm-up cannot close a cycle (above), so the window needs only the extents'
    overlap.
  - Its arithmetic holds only at about 24 fps. 300 frames is 25 s at 12 fps and 30 s at 10 fps, so the comment's
    "12.5 s" is the reach at one rate.
  - As it stands it still refuses two events that read each other's rows 1–15 s apart and never overlap. That is the
    owner's J7 at a shorter distance.
  - The fix: the window is the extent itself, `o.start < c.end && o.end > c.start`. Add a read offset only if a kind
    ever declares reading at another time; none does today.
- **R2: a stream kind reads its source only up to that source's stream slot.**
  - A Datamosh reading B's row reads B's front slots (`input_slots`), never B's own Datamosh.
  - So two overlapping Datamosh events reading each other's rows are no cycle at play time, yet the model refuses
    them. This is the same complaint for events that stand together.
  - The fix: the cycle check works on (event, slot) nodes, not events.
    - A slot `s` of A depends on A's slots before `s`.
    - A read "as made" of B by a stream kind depends on B's slots before B's first stream slot. Any other read
      depends on all of B's slots.
    - A cycle is a path back to A's slot `s` or a slot after it.
- **R3: a raw read is no edge.** `SourceAs::Raw` reads the decoded material, not the event's picture or sound, yet
  `check_reel` adds the edge whatever `src.as_` is. A raw read can never close a cycle.

The tests go into `second-source-input`'s 2.1. Use t3654's scaffold, plus three cases:
- two events 5 s apart that never overlap → valid;
- two overlapping Datamosh events reading each other's rows → valid;
- two overlapping events reading each other's rows through a non-stream key slot → refused.

**Not this defect, noted in passing:** `link_stages` keys a stream's `second` with EVERY event on the source row
(`video_stream.rs:524`). An edit far away on that row therefore re-keys the whole stream. That is a cache-width
question for `cache-graphs`/`frame-work-by-edit`, not a correctness one.

### By source kind

| Kind | At play time | J7's window |
|---|---|---|
| second-source-input picture (event, track, place, instance) | reads the row at `t`; a stream reads B's front only | sound (a superset); R1, R2, R3 |
| the compressor key (sound, track or place) | the key branch at the burst, one level; stages sorted by key | sound; also R1 |
| reactive generators' "Hears" | the row's sound at `t` (an analysis window of a few bursts) | sound; also R1 |
| Datamosh (track above/below) | a stream: reads over `[start − before, t]`, B's front only | sound; R2 is the main case |

## J6: a collapse no longer hangs the folded events' edge fades on the instance

**What the old code did.** `surviving_transitions` already copied an edge fade (one end `None`) INSIDE with its
event: `side(None) = Some(None)`. The re-hang loop in `collapse_into_sequence` then saw `ia != ib` (`None` counts as
outside) and hung a copy on the instance too. So every collapse of an event with an edge fade faded it twice:
- inside, on the event;
- outside, on the instance's sum.

With two such events the instance got two fades on one edge and the batch was refused. That is the owner's error.

**What it does now.** Each fade goes inside only, so the sound and picture after a collapse are what they were before
it.

**A fade at the REGION's edge sounds the same.**
- Before the collapse it was a fade of that one event.
- Inside the composition it is still that event's fade, and a fresh instance has no chain or level to put after it.
- The old instance copy faded the whole sum, every member that sounds in the fade's window, and on top of the
  inside one.
- So the new result is the one that equals the uncollapsed project.

**Picture.** A video edge fade inside reveals what is under its event within the composition, then the composition's
transparent background shows the outer rows. That equals the uncollapsed picture, provided the composition composites
with alpha, which it does by R.56/R.58. Add a picture case to t3655: one video event with a fade-in over an outer
track, the frame at the fade's middle equal before and after the collapse within `FrameTol`. Then the claim is tested,
not argued.

**Class walk.**
- **Copy and paste chains** (`copy_block`/`paste_block` via `surviving_transitions`): an edge fade goes with its event.
  Already right.
- **Nest of a selection** (`collapse_into_sequence`): fixed here.
- **Split and morph slicing** (`Command::Split` → `clip_slice` + `after_cut`): the fades follow their ends, and the
  restore of handles skips fades (`restore_handles`, `ops.rs:679`). Nothing to change.
- **Unfold** (`expand_sequence`):
  - The inside fades come out with their pieces. Right.
  - **F1, a gap:** the instance's own transitions are dropped silently when the instance is removed. That covers an
    edge fade on the instance and a crossfade with an outer neighbour.
  - `ExpandReport` reports a dropped chain, level, reverse and speed, but not a dropped fade. That is the same law-G
    case: a fade of the sum is not a fade of each piece.
  - The fix: carry the fade onto the single piece of that kind touching the edge, when exactly one does and the
    instance has no chain; otherwise report `fade_dropped`.
  - This is a follow-up, not part of J6: J6 only stopped making such fades.
