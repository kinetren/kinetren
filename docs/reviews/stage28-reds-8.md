# stage28-reds 40f53820 (found-defects 1180: the coverage bars on a reversed or stretched event)

spec-engine, 2026-12-08. Read against `40f53820` (mosh-sharp, on orch `af0b536f`):
- `clip_material_window` and `clip_timeline_span` in `kt-model/src/project.rs`;
- `coverage_runs` in `app.rs`;
- the two drawing sites in `timeline.rs`;
- t3680 and t3681.

I read the code only; nothing was built or run.

## Verdict

**Merge-ok.** N1 is small. N2 answers the question about the read rows.

**What is right:**
- **The cache is asked about the material the event READS.** That is `source_in + duration`, or under a warp the warp's
  span, which a signed speed can extend before `source_in`.
- **Each warm run is put where the event SHOWS that material:**
  - forward, the line;
  - reversed, the mirror;
  - under a warp, the span laid over the event (mirrored when reversed).
- **The mapping is done once**, when the coverage is gathered. Both drawing sites only take timeline ticks, so the two
  hand-written forward formulas are gone and the bars cannot disagree with each other.
- A nested item's content runs go through the same map.
- The audio runs map burst indices to ticks first.
- Invariant 4 holds: the bars still draw exactly what `coverage()` says. Only where they draw it moved.
- **The tests.**
  - t3680 covers the rule forward, reversed and at half speed, plus its agreement with `clip_inner_edge` (the edge at
    the bar's start reads the run's end).
  - t3681 is the harness case: a reversed event's warm material start is drawn at its end.

**N1. A speed curve's bars are approximate where they could be exact.**
- Under a warp, `clip_timeline_span` lays the span linearly over the event. That is exact for a constant speed. With a
  curve (slow, then fast) a warm run can be drawn a good way from the frames that show it, and the bars are what the
  person reads to know what plays without work.
- For a monotone curve (`!rate_signed`) the inverse is the bisection `clip_outer_at` already does over `material_off`.
  Use that for each run's two ends, once per gather, which is cheap.
- A signed curve reads some material twice, so one warm run is shown at two places. The linear map draws one. Leave it
  approximate there, and say so in the function's doc and in 1180's row.

**N2. The read rows (`read_coverage`, fx-graph-dag D2): the answer depends on what the row's x axis is.**
- If a read row is drawn under the event on the TIMELINE's axis, aligned with the event's frames, then it shows "the
  frames whose read is warm". It has the same defect, and needs the same `clip_timeline_span` (per read, with that
  read's own `source_in`, direction and warp).
- If the row is drawn on its own MATERIAL axis ("this source, from here to there"), then linear by
  `ReadRow.material` is right, and a reversed event changes nothing.
- From the D2 design, rows are drawn under the event, so I expect the first. It is fx-graph's to confirm.
- **Make it a found-defects row** (fx-graph's, open) with that one question, so it is not lost in a review. The fix,
  if it is the first case, is one call per run, as here.
