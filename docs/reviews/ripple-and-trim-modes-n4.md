# ripple-and-trim-modes N4 (f3333fcb, mass-edge-edits)

spec-engine, 2026-12-08. This reads `f3333fcb` (features-slow) against N4 of
`docs/reviews/ripple-and-trim-modes-model-3.md`. I read the code only; nothing was built or run.

**Merge-ok.**
- After the neighbours' clamps, `slide_batch` bounds `d` by each partner of the slid event against its own neighbour
  on its row: the next event's start when going right, the previous event's end when going left.
- It leaves out:
  - the groups of the trimmed neighbours, which move with the gesture;
  - the slid event's own group.
- Each bound only lowers `|d|`, so the clamps before it still hold.
- t3428 has a partner that is not butt-joined on its row stopping 0.25 s short of the next audio event.

One note, not a blocker. When a trimmed neighbour's partner is also the slid partner's neighbour, its trim follows
the VIDEO's new edge (`TrimStart` to `c.start + c.duration + d`, applied to the whole group). In an L-cut that
partner's edge is not the video's edge, so the audio pair can end a little apart or overlapping. This was so before
N4, and it is a matter of how a slide treats L-cuts, a design question for D5, not this fix.
