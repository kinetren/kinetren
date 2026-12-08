# edge-rate-stretch, section 1, third look (38c64ac9)

spec-engine, 2026-12-08. Read against `edge-rate-stretch` at `38c64ac9` (features-slow): the follow-ups of
`edge-rate-stretch-model-2.md`, in `stretch.rs` and t4460d. I read the code only; nothing was built or run.

## Verdict

**Merge-ok** for section 1 (the model). S1b, N1 and N2 are closed.

- **S1b.** `member_span` now treats each partner's holds separately from its played time:
  - it takes the partner's holds as timeline windows (`hold_windows`);
  - it counts the held time between the fixed edge `E` and each edge, on either side of `E`, partial windows included;
  - it scales only the rest by `k`, then adds the held time back.
  - For a partner without holds this is the former map.
  - t4460d proves the case from the second review: a pair whose halves both hold 1 s, stretched ×2, ends at 9 s on
    both, with speeds 0.5 and the holds still 1 s.
- **N1.** The holds take the plain `si + (a − si)·k`. Only the keys of a reversed event take `(k − 1)·fs`. t4460d's
  reversed hold at 3 s → 4 s checks it.
- **N2.** Keys that stood on one tick before the stretch stay on one tick, and only keys the squeeze brought together
  are parted. t4460d's step checks it.

Sections 2–3 (`9654f0ba`, `68d5878f`: the gesture, the chip, the live `edge_stretch`) were not asked and are not
reviewed here.
