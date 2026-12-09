# Review: fx-graph-outputs 3.2b step A, datamosh-vectors (f94e1bc5; the branch tip 3c52b93b merges orch in)

Read only, against `kt-plugin-api/src/stream.rs`, `kt-engine/src/{video_plan.rs,video_stream.rs,video.rs,moment_key.rs,
render_cache.rs}`, `kt-gpu/src/engine.rs` and `tests/stream_outputs.rs` (t4307o), and D14.4 as agreed in 07a94eeb.
No build or run.

Verdict: **merge after Q1, which blocks. Q2 is a sentence.**

## What holds against D14.4

- **The road is the held picture's.**
  - `StreamKernel::render_outputs(.., wanted, held)` is asked right after `render` or `render_held` of the same
    frame, only for the bits a wire reads (`video_stream::wanted` from the clip's wiring). It is empty by default.
  - `ExtraPic::Held` keeps the picture on the compute host's device. Its rows are padded to 256 bytes
    (`extra_row_bytes`), so the copy into a texture needs no repacking.
  - kt-gpu's `FxOp::HoldExtra` copies a buffer into a texture on a shared device, with no readback. Off that device
    it is read back as `held_frame` is, the same cost class as the main picture.
  - An output not given is transparent black.
- **`LayerInput::Outputs(base, extras)` wraps the input.** `frame`, `held` and `nest` see through it, and `base()`
  and `outputs()` are explicit. `durable`, `starved`, `put_rows` and `plugins_of` read `base()`. The layer is still
  the picture it was.

## Findings

**Q1 (blocks) — the probe plan's moment key and the real plan's differ as soon as an output is wired.**
`moment_key::put_src` now hashes each extra: `out`, `key`, `w` and `h`. The real plan has them, because `layer_src`
calls `stream::run(.., wanted)`. The probe plan has none, because `stream::key_only` returns no extras
(`ctx.probe` → `(f, key, None, Vec::new())`).

So for a wired Datamosh layer `moment_key(probe_plan(t)) ≠ moment_key(build_plan(t))`. Every place that asks the
probe for the key looks under one key, while the composite was kept under another:
- the player's `present_key`/`kept` lookups (`player.rs` ~1030, ~1038);
- render-ahead (`render_ahead.rs` ~365);
- the disk tier (`render_cache.rs` ~1896).

The bars would never show that moment as kept, render-ahead would make it again and again, and the disk tier would
miss. That is invariant 4 broken: one key, asked the same way by the bars, prefetch, the composite and the export.

What decides the extras is already in the key:
- the stream's frame key (`leaf.key`, the same `key` the extras derive from, since `StreamExtra.key` is "keyed as
  `StreamOut::key` is");
- the wiring (`fx_in`, hashed as `put_debug(fx_in)`), which decides `wanted`.

So the fix is to hash nothing extra. Either:
- (a) drop the extras' loop from `put_src` and write there why: an extra is a function of the leaf key and the
  wiring, both hashed; or
- (b) if an extra could ever depend on more, make `key_only` give the extras' keys and sizes as the real run does,
  so the probe and the plan hash the same.

(a) is right today and is the smaller change.

Test: on a wired Datamosh scene, `moment_key(probe_plan(t)) == moment_key(build_plan(t))` at a few moments. The same
equality for the unwired scene is the guard.

The class: every field the moment key hashes must exist in the probe plan with the same value. Check the other keys
the same way:
- the picture key: `put_src_picture` has no extras, and is right as it stands;
- `render_cache::put_rows` and `plugins_of` read `base()`, which is fine.

**Q2 — the memory bound, for step B.** In step A the extras live only in the frame's plan and the executor's
registers, so nothing outlives a frame and there is no bound to hold. 96e2dbe2 states the rule for the memo:
the vectors' picture counts in the memo's bound and account. Step B, when `walk.rs` keeps it, carries a test that
fills the memo with wired frames and finds the account within its cap. Name that test in tasks now, so B does not
close without it.

## Not findings

- `wanted` counts a read even from a slot whose result reaches no Output. That costs one extra render for nothing,
  not a wrong picture. Restrict it to live readers later if it shows up in a trace.
- 654dcde0 (4.3: the dot asks the plan whether an output is made beside) follows my note on 88f8acb0.

## Re-review: 0e01c29c (Q1, Q2)

Verdict: **merge-ok.**

- Q1 is fixed by way (a). The extras are not keyed, and `put_src` says why: the leaf key and the wiring decide them,
  and both are in the key. The wiring is in the key twice, through `fx_hash` and through `put_debug(fx_in)`. The
  comment names the cost of the old form.
- t4307p compares `probe_plan`'s key with `frame_plan`'s at three moments, with the unwired scene as the guard.
  As fx-graph says, it cannot bite yet: Datamosh gives no extra until step B, so the old `put_src` would also pass.
  Step B closes only after showing it red with the old `put_src`.
- Datamosh declares `fxout.vectors`. The registry now admits a picture output from a stream-class kind with a
  `stream()` kernel, not only from a barrier graph. The name is in all five catalogs.
- Q2: the memo's account test is in task 3.2b.
