# Review: cached-final-render 2.2 (cc629169, merged with orch as 32e61df0)

Read only, against `kt-engine/src/{cached_render.rs,export.rs,moment_key.rs,video.rs}`, kt-ffmpeg `format.rs` and
`tests/cached_render.rs`. No build or run.

Verdict: **merge after P1, which blocks. P2 is a number D4 promised.**

## What holds

- **`gop_plan` matches D4.**
  - A GOP starts at frame 0, at each change of `shape`, and every `keyint` frames from that start.
  - Each frame's id is the picture key plus `Made::salt`, or `NONE` when there is no picture key.
  - It can be cancelled between frames, and it has its own `cached_plan` span, named in `kt-cli trace`.
- **`plan_for` builds the plan from what the export's renderer will have:** its own sources and generators,
  `adopt_sources`, `follow_wands` and a stream memo. t3322 holds that a frame's id equals the export plan's picture
  key and salt.
- **The export.** With `cached` off the file is the former one byte for byte (t3324). With it on, the plan is made
  before the open, a cancel is a cancel, and a failure is logged and is an error.
- **H1 is closed.** `FingerprintName` gives fixed words. `fingerprint_names_are_pinned` holds the text, and the
  fingerprint has no `{:?}` left.
- **The tests:**
  - t3323 makes each line of D3 change the text, and the reason names the line;
  - t3325 puts keyframes at exactly 0/30/60/90/105, each IDR with SPS and PPS;
  - t3326 checks MP4 `avc3`/`hev1` with an index that verifies.
- **The find is right, and its D4 line too:** two events of one source and one chain met at a cut that started no
  GOP.

## Findings

**P1 (blocks) — on a Datamosh event `shape` changes on every frame, so every frame becomes a GOP.** The new line in
`put_src_shape` hashes `s.fx_hash`. For a layer with a stream stage, `layer_src` sets `fx_hash = mix(clip.fx_hash,
key)`, where `key` is the stream's decoded frame key: the leaf key of THAT frame (`video.rs` ~2883, ~2708). It is
different on every frame. So a Datamosh, or any stream-stage, event gets a GOP per frame: an all-intra stretch, many
times the size, and no copy that ever matches the shot as a whole.

The comment "the same on every frame of it" holds only for a layer with no stream.

Fix: let `shape` hash the event, not the post-FX key. Either:
- a field of `LayerSrc` with the clip's own `fx_hash`, before the stream's mix; or
- a separate event id (the clip id is enough within one render).

Test: t3325's scene with a Datamosh event in it. Its GOPs follow `keyint` only, with no start inside the event that
is not a keyint step.

The class: `fx_hash` is a post-FX cache key, and the stream mixes per-frame data into it on purpose (its comment says
so). Any other per-frame mix into `fx_hash` would break `shape` the same way, so name in `put_src_shape`'s comment
that it must not read a per-frame key.

**P2 — the cost of the plan, which D4 says is measured.** D4: "Cost: a plan per frame; measured on the showcase in
the trace (a `Job` span `cached_plan`)". The span exists, but no number is given. Run `kt-cli trace` over one cached
export of the showcase and write into D4 the plan's time against the export's time. If the plan is a noticeable
share, it is where a person waits before the first frame.

## Not findings

- `follow_wands` runs twice, once in `plan_for` and once in the export. The second finds the paths laid.
- The plan's cache holds 1 byte of each kind: keys only, no frames. Right.

## Re-review: 13285912, 0dd9d3de (P1)

P1 is closed.
- `LayerSrc.event` is the event's chain hash before the stream's mix. A track stage uses its `content` and a single
  frame its `fx_hash`, both the same on every frame. `shape` reads `event`, and its comment forbids any per-frame key.
- The moment key still reads `fx_hash`, as it must.
- t3325's moshed 2 s shot gives keyframes exactly at 0 and 30 under a 1 s rule. It is red with `fx_hash` in the shape,
  which was checked.
- The 27 `LayerSrc` literals have the new field, and `cargo check --workspace --all-targets` is clean.

Verdict: **merge-ok once P2's number is in D4**, sent separately. Nothing else is open.

## Re-review: d93c963d (P2)

Verdict: **merge-ok.** P2 is in D4: 1060 frames named in 3.7 ms, against a 41.24 s export (0.01 %), release, on the
showcase. The plan costs keys, not pictures. `kt-cli export --cached` is the start of 4.2, and what is left of it is
recorded in tasks.

One sentence for D4, not blocking. The `cached_plan` span covers `gop_plan`'s loop only. `plan_for` first builds its
own renderer, adopts the sources and runs `follow_wands`, all outside the span. On a project with a wand seed,
`follow_wands` can take seconds when the paths are not laid yet. Either put the span round the whole of `plan_for`,
or write both numbers: the loop, and `plan_for` as a whole. The 0.01 % then holds for what a person waits before
the first frame.
