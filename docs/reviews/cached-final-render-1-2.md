# Review: cached-final-render 1.2 (e08931b8, from orch 34f5d8e6)

Read only, against `moment_key.rs`, `video_plan.rs` (`LayerSrc`, `FramePlan`, `NestSrc`), the plugin trait and the
plugin crates. No build or run.

Verdict: **merge-ok after F1. F2 and F3 are small.**

## What holds

- **The picture key hashes what the kernels are given and leaves the place out.** It takes:
  - the leaf's name and `cache_idx`, not the media id;
  - the blend pair and the mix;
  - the chain as resolved (`LayerSrc.fx` is the chain with the curves already applied when the plan is built, R.30),
    so a curve's value at the frame is in it;
  - the wiring, the reads recursively, the masks, `src_scale`, `cam3d`, the lead and the blend mode;
  - a reel's sub-plan without `seq`, `content_hash` or `inner_t`.

  `None` unless the plan is durable. Inside a reel, a layer whose chain reads time hashes the sub-plan's own `t`,
  which is the reel's inner time. That is right: it is what that kernel gets.
- **The tick per layer, the question for D2: yes.** A kernel of one layer never sees another layer's tick, so a grain
  on one event must not rename its neighbours' layers. D2's "the plan's `t` where a slot reads time" means the
  slot's layer. Write that word into D2.
- **`shape`** takes roles, sources, the reels' `seq`, the plugin ids, the wiring and the kind of transition, and no
  values. GOP boundaries only compare neighbours within one render, so process ids such as `SourceId` and `seq` are
  enough there.
- **t3335 has teeth.** It mutates each field of a built plan, holds the place fields still, and cooks every `false`
  plugin at three ticks over its passport's corners, with noise as the control.
- **t4139** runs on the device. The new rule is in both CLAUDE.md files.

## Findings

**F1 — `reads_progress` defaults to `true` for a value that no plugin kernel is given.** The kt-plugin-api CLAUDE.md
line this commit adds says it: "the progress reaches no kernel today". Yet every plugin that does not override the
method answers yes, which is every family except the 12 colour and distort ones. So `u` goes into the picture key of
every chain with a blur, a glow, a tape, VHS, a stylize effect and so on.

`u` is progress over the event's length. Trimming the event's tail changes `u` on every frame of it, so all of its
frames get new keys and are rendered again. That is the case this change exists for (t4139), and it now works only
for a chain without such an effect. t4139 passes because its title's chain has none.

A plugin cannot read what the contract does not give it, so this answer is not the plugin's to make. Fix:
- drop `reads_progress` from `Plugin`;
- hash `u` only for `CamMotion` and a `Missing` slot, as now;
- say in the trait's documentation that the day a kernel context gains the progress, the method comes back with
  `true` as its default;
- t3335 keeps its progress corners for `CamMotion`;
- t4139 gets a second event with a blur, trimmed the same way, whose keys stay.

`reads_time` stays as written: the tick IS given (`TapCtx`/`GpuCtx`/barrier `burst_index`), so `true` is the safe
default there.

**F2 — transitions are left out of the time rule without a guard.** `put_mix` hashes the transition's kind and `p`,
never the tick. That is true today: no transition kernel reads `burst_index` (none of the `transitions-*` crates
names it). But transitions are plugins, and a glitch or grain transition seeded by the tick would bring a stale frame
back silently. Either:
- (a) hash `plan.t` beside the mix when the transition plugin's `reads_time()` is true, and give the current ones
  `false`, covered by t3335's corners; or
- (b) a test that the transition context carries no tick.

(a) is the same rule as the slots', so I would take (a).

**F3 — D2 names "the matte (track-stream-stage)" among the hashed fields. `LayerSrc` has no matte field, and the code
hashes none.** If the track matte reaches the kernels through `reads` or `masks`, it is covered: say so in D2.
Otherwise the field is missing from the key.

## Follow-up (not this task)

Only colour and distort answer `reads_time() == false`. Blur, glow and edges probably read no tick either. Widening
the `false` set, each one with t3335's corners, raises the hit rate further. It is safe to leave for later: a wrong
`true` only renders a frame again.
