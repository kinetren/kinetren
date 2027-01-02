# Properties and automation — why it is this way

## What hurt and for whom

A parameter was a FIELD OF A VARIANT of an enumeration with three hand-written tables (spec, write, read), and they diverged: the same Gain had −24…24 in one window and −48…24 in another, Pan3d `pos_*` was ±100 000 in the spec, while in the UI it had no limit. Curves existed only for video effects; slowed&reverb had its own domain and its own graph; pan3d had a table "a row per parameter"; a keyframe sat at a fraction of the event's length, so trimming stretched the animation, and Split copied the curve into both halves. The owner (R.33) asked "why do we work in normalized time?", demanded automation of ALL parameters, a single widget graph ↔ table with a preview, copy-paste of effects/chains/envelopes, and a master toggle for the chain.

Further down the chain, it hurt too. The warp speed of the A/V pair was edited separately — the picture and the sound drifted apart. Inserting a chain into a morpher silently lost the curves. Cutting a stretched clip put a piece on the wrong material (60 of 120 frames diverged). Substituting the source with a layer moved the anchor `source_in`, leaving the keys in the old place — "pan3d does not apply until I disable the source replacement". There were no presets with curves, and no place outside the project for them to live. Finally (R.59): the text of a title was part of the MEDIA ADDRESS, shared by all places — "change the heading in the second issue" had nowhere to be written; a static passport expressed neither a plugin nor a handle that the author renames; video with curves cloned the chain on every frame and looked up parameters by comparing strings — a simple project paid for other people's curves.

## Decisions and why

- **One passport declaration (a macro), the spec is typed, the passport is referenced by the owner.** A desynchronization of three tables is impossible by construction; `&'static` was dropped, because for a public parameter and a plugin the passport is known only at runtime. The color is derived from the rows `_r/_g/_b/_a`, not declared — the format does not move, and hand-written color lists in the UI would be a second source of the same fact.
- **A clamp in the passport macro, index == name.** One rule for all owners and both paths; test t642 found that generators had no clamp at all.
- **The key's domain is the material tick.** The owner's direct answer ("as in Premiere"); five geometric commands received the correct behavior without a line of code — they simply do not touch the keys. A second domain for clips (track envelopes in the sequence's time, a global switch "bind to events") is intentionally absent: there is not a single place where the answer to "will the animation move" depended on a setting.
- **One automation widget that knows nothing about the clip.** The context is the spec, the range in the domain of the curve, and a pair of conversions "domain ↔ timeline". Otherwise each carrier would get its own editor, as slowed and pan3d had diverged. The domains of the carriers differ and are recorded (a clip — material, a camera — from the start of the event, a transition — from the start of the window): "nothing grows by itself" — editing the length shows/hides keys, rather than stretching them.
- **CamMotion merged into Pan.** "CamMotion with keyframes" is "Pan with curves"; the conversion on read removed the duplicate mechanism rather than porting it.
- **Compiled video automation.** As with audio from the very beginning: curves → a plan (slot, row index, keys) once at renderer build time. A clip without live curves borrows the chain — the owner's requirement of zero cost (R.59 item 4). The hash of the post-FX is taken from the raw curves, so that the cache keys do not shift by a single bit.
- **The master switch turns off, it does not delete.** The slot states and curves remain intact; one field covers the chain hash, the audio fingerprint, and the GPU preflight — all of them query the active chain.
- **Copy-paste — blocks in the model, insertion by one function.** The system clipboard uses the same form (serde); insertion returns commands — a single undo. A "start-to-start" rebase without scaling, otherwise "rubber" would return. Six orphaned copy-paste functions with diverging semantics were removed: two truths are worse than one inconvenient one.
- **The warp speed is synchronized IN THE MODEL.** `SetFx` arrives from the buffer, bake, the format reader, and kt-cli — a rule in the FX window would bypass all of them; the precedent is `reconcile_transitions`. The video slot's checkbox is itself "disable slowing of the picture", and a second switch with the same meaning is not introduced.
- **The warp map has two axes.** The position P = ∫rate is signed and irreversible, the consumption A = ∫|rate| is monotonic; only A is inverted. The mirror axis is the span, not "consumed". The split at zero is enabled strictly on a sign change — positive curves remain bit-for-bit the same as before (a guard with a frozen oracle inside the test; GOLDEN_* rests on this).
- **Presets — in a shared user store.** The first persistent place outside the project, made shared (four features were waiting on it). The project is self-sufficient; raw records survive another version's copy; a broken file goes to `.broken`. The library was created ONLY after the loss of curves in the morpher was closed by a type (verdict F-AUT-004 fulfilled literally).
- **Blending two states of one kind** — deterministic arithmetic under the axis of the picker's strength; the ends are byte-for-byte, so that a click on a cell gives exactly its variant.
- **Generator parameters — on the event** (the owner's decision); the media remains a kind and a cache strip. The generator's curves are resolved by the source itself at its own tick: the frame MUST remain a pure function (state, tick, quality), otherwise the cache key would not determine the frame.
- **Public parameters: an instance overrides only what is published.** The template's value is not stored (it is read live from the target); overrides come before the morpher layers; an empty set is the previous path without a clone. The handle's name is free text by the author, the content of the document. The edit of a reel became a pair (reel, set); the address of a generator is salted by the hash of the set, the salt is zero when the handles do not reach the source — the root and projects without publications receive the previous addresses byte for byte.
- **Expressions, physics, and plugins — only the slot and the interfaces** (the owner's decision: the scope of the round is the foundation). A curve has a source (`Keys`/`Formula`/`Link`), a formula is rejected loudly. Further order: a link (rig) before a formula — a formula without a target degenerates into an expensive way to draw a curve; plugins — built-in → dlopen → OFX, contract: a pure function, without clocks, I/O, or state, outside the golden cycle.

## Rejected and why

- **"A zigzag is a source of a value, not the shape of a segment"** — REVISED by the owner's decision (R.61). Note F-AUT-009 item 3 claimed that a zigzag cannot be expressed by keys and would not fit into the closed list of a sixth kind ("a direct path to Smooth 2"). The owner decided: a zigzag is a shape on the segment between two neighboring keys. Reason: a zigzag between two keys has a start and an end, and they are set by keys, whereas a source describes the curve as a WHOLE and has no keys at all. The consequence accepted along with the decision: the shape is an enumeration WITH DATA (each kind has its own parameters), not a number plus a common "stiffness". **Do not "fix" this back**: an attempt to make the zigzag a source would bring back the requirement of a formula exactly where a person wants "to jitter on this piece".

- **The domain "share of the event" / "timeline tick"** — rubber on trimming, duplication on Split; the timeline domain loses the animation on a shift.
- **Scaling keys on insertion to the length of the receiver** ("Scale" mode of Premiere, "Stretch to Fit" in FCP) — there is no multiplication of curve time anywhere in the code; it must be introduced deliberately (tick rounding, reverse, hidden keys), not as the default on insertion.
- **Speed sync in the FX window** — bypasses the buffer, bake, the reader, and kt-cli.
- **A separate "slow down video" field** — a second switch with the same meaning (item 9 of the checklist).
- **`LinkClips` aligns the speed after the fact** — a silent overwriting of work.
- **A stored copy of the template's value on a public parameter** — a second source of the fact, which silently lies after the first edit inside the reel; the list of `Choice` variants does not travel to the file for the same reason.
- **"The instance overrides any property inside by address"** — the template loses its interface and breaks on an edit inside (the owner's decision).
- **Publishing via "show everything interesting outward"** — no editor does it this way; the template's interface is assembled by hand, the door is one.
- **An external expression interpreter** (rhai/lua/py/js) — determinism requires a reproducible evaluator; a change of engine in AE changed the results of finished projects.
- **Physics as state between frames** — cancels memoization and determinism; the answer is a simulation from the start of the event at a fixed step, with the state at a frame being a pure function.
- **A hand-made list of colors in the UI** — a second source; the color is derived from the rows of the passport.
- **`Choice` by variant number** — the number would move when a variant is inserted in the middle.
- **A silent render of a formula "by keys"** — the person sees the picture and believes it; a refusal is better.
- **Presets in the static effects registry** — the t48 check compares it with the templates, and user records there would be a lie; presets are their own section of the picker.

## Non-obvious details

- **The default shape of a segment is computed by EXACTLY the old `smoothstep01`** (R.61, `src/libs/kt-model/src/project.rs`, `SegShape::at`). At tension 1 and 0 the value is taken exactly, not by a blending formula: `s + (w − s)·1` is arithmetically equal to `w`, but in floating point it is not, and the last bit moved `GOLDEN_AUDIO`/`GOLDEN_VIDEO`. The guard is a test against a frozen oracle of the previous edition. The window of the zigzag is the parabola `4s(1−s)`, not a sine: `sin(π)` equals 1.2e−16, and the right end did not converge exactly with the key.
- **A new key inherits the shape of the segment it divides** (`insert_key`); a new curve takes the project default (`ParamCurve::constant`). Two places, one per rule. Without them a click on the graph would silently turn a zigzag into smoothing, and for the warp speed a smoothed key would become a validation rejection in the same second.
- **The text of the formula is NOT put into the post-FX hash**, and this is not an oversight. Derived sources are resolved into numbers BEFORE the engine computes the key (`links::resolve_derived` is called from `morph_pass`), so an edit of the formula changes the values themselves, and the key changes by itself. Two different formulas with identical values give one key — and this is correct: their frames are identical. One must assert the consequence ("there is no stale data"), not the mechanism.
- **A derived curve is sampled on the grid of frames** — the same grid on which any other curve is read: a human key cannot be placed finer than it either. The keys obtained are DIRECT, so a resolved formula is legitimate even at the warp's speed.
- **One evaluator per link and formula** (`src/libs/kt-model/src/formula.rs`). The set of operations is closed; `now` and `rand` are rejected as unknown names — an environment in the language would break determinism. Division by zero is a refusal, not infinity: infinity would propagate into a frame as a black screen.

- **The label of a curve of a DYNAMIC owner is taken from `ParamSpec::label`, not from the catalog** (`AutoCtx::label`, `src/apps/kt-app/src/automation.rs`). The field was introduced in R.59 for exactly this: the name of a composition's public parameter was invented by the author, and it cannot get into the translation catalog. The widget draws it verbatim, bypassing `tr()` (t684).
- **The passport by address is the single source of limits** (`Project::addr_spec`, `src/libs/kt-model/src/project.rs`, R.60): a mirror of `addr_type` with an exhaustive `match` by owner. For a nested publication outward, the target's passport travels NARROWED by the limits of the internal handle — a consumer of the external reel has no right to get more than the author of the internal handle allowed. A new property owner will not build until its branch is added here.
- **Windows that change a value over time bypassing the common widget do not exist** — the guard t693 (`src/apps/kt-app/src/reach_tests.rs`) scans the sources: the primitives `bound_apply`/`bound_value` are called only from `widgets.rs` (through `CurveBind`) and `automation.rs`, and every carrier has a call to `automation::draw`. Without the guard the decision "one animation mechanism for everything" (R.34) would be bypassed silently: that is how an invisible key editor appeared.

- **The translation "timeline tick → material" is one for the whole project** — `clip_material_at` (`src/libs/kt-model/src/project.rs`); the engine, the FX window, and the tests call that same function. The curve is sampled at the position ALIGNED to the grid of frames — "the key stands on its own frame" holds literally, and the determinism of the video rests on this. `curve_value` there does not clamp the domain: beyond the body of the clip (a transition handle, a pre-roll) it continues with the edge value.
- **`source_in` carries two jobs**: the anchor for reading the material and the start of the automation axis. Under a warp they diverge, so `clip_slice` (`src/libs/kt-model/src/ops.rs`) and `MorphPatch::apply_to` (`src/libs/kt-model/src/project.rs`, item 300) shift the keys by the same delta; on a clip without a warp the delta is zero and the block is not executed — the promise "key commands do not touch the keys" holds. The scanning guard t273 forbids arithmetic on `source_in` outside a single rule (capability `ui-reach`).
- **Rebase on insertion — "input to input", clamp to zero**: `rebase_curves` and `append_chain_block` (`src/libs/kt-model/src/ops.rs`). For the morpher the domain is the block's time, input = 0; the transfer works in both directions with one function. The `fx_off` of the block is deliberately NOT applied (the master switch is a property of the event, not of the piece), and this is written in the function's docs. `ChainEdit.auto` (`src/apps/kt-app/src/widgets.rs`) is no longer an `Option` — the silent branch "curves have nowhere to go" was removed by the TYPE.
- **The warp sync finds the slot BY KIND** — `sync_warp_to_link_group` (`src/libs/kt-model/src/model.rs`, inside `mutate_on`): audio may have `[Gain, Slowed]`, video `[Blur, Slowed, Mirror]`. Mirroring falls into the same undo step by construction, including under `apply_coalesced`. Synchronized are the presence of the slot, `rate`, and the curve `"rate"`; the reverb, the frame mode, and the bypass are their own.
- **The warp profile is trimmed in `segments`, not in the consumers** — `source_progress`/`consumed_abs` (`src/libs/kt-model/src/warp.rs`): T = S⁻¹ remains the inverse, because both see one profile. The `ease` of a rate curve is ignored — the ln/expm1 formulas of the map require a piecewise-linear profile; a new kind of segment shape MUST be discarded there and shown as an error. The mirror of the reverse lives in the NORMALIZATION (`AutoProfiles::from_curves`, there too); the DSP knows nothing about reversal.
- **A compiled plan without its own clamp** — `AutoPlan::compile` (`src/libs/kt-model/src/autoplan.rs`): the limit is imposed by the owner through `set_param_idx` (`src/libs/kt-model/src/project.rs`); the clamp lives in one place. The frozen oracle t643 is a verbatim copy of the previous named path INSIDE the test (`src/libs/kt-model/tests/props.rs`, `mod frozen`), not subject to edits: otherwise a change of addressing method could not be verified, and the cache keys would not change because of it.
- **The post-FX hash is taken from the raw curves, via the Debug representation** — `fx_chain_hash` (`src/libs/kt-engine/src/video.rs`). Everything that affects the value (the source of a curve, a future formula text) MUST get into this representation in full, otherwise an edit would leave old frames on the screen.
- **Structural parameters are not automated** — `auto_params` (`src/libs/kt-model/src/project.rs`): a change of the length of the reverb's comb lines recreates the DSP, and a curve on it would click; the UI takes its candidates precisely from there.
- **Editing a curve does not reset the FX state** — the profiles reach the processor through `FxStateStore::sync_clip` (`src/libs/kt-engine/src/fxstore.rs`) BEFORE `apply_params`; `set_auto` without a reset — the reverb tail survives the edit of a key.
- **The scale of the graph is separate for each curve and is frozen during a drag** — `src/apps/kt-app/src/automation.rs`: by the range of the spec (0.25…32 for speed) a curve of 0.66…1.0 would degenerate into a straight line; without freezing, the scale would "breathe" under the cursor. Time input lives in the view's buffer, sorting happens on release. The mini-timeline moves the main cursor through the same warp map as the render (`material_at` in `src/apps/kt-app/src/thumbs.rs`).
- **A numeric field is drawn ONLY by `param_row`/`params_grid`** (`src/apps/kt-app/src/widgets.rs`) according to the spec; a custom form with its own bounds is the very mismatch of Gain. A drag over the frequency-response graph (`src/apps/kt-app/src/eq_graph.rs`) writes through `CurveBind` (there too, `widgets.rs`) to the same place as the field: the base or the selected key of the live curve. The curve of the graph is `eq_mag_db` (`src/libs/kt-fx/src/audio/nodes.rs`), computed with the same `tune` as the DSP; a write happens only when the value has really changed, otherwise the model revision would grow on every frame of a gesture and flush the caches.
- **The preset store under `cfg!(test)` lives only in memory** — `FxPresetStore` (`src/apps/kt-app/src/user_store.rs`): otherwise any test that opened the picker would read the developer's file. `KT_USER_STORE_DIR` replaces the directory in live scenarios. A preset's compatibility is checked against a registry built from slot tags, not by guesswork.
- **The generator: the invariant "values ⇔ media generator" holds by construction** — `AddMedia`/`SetMediaPath` canonicalize the path, `AddClip`/`SetClipMedia` fit the values (`fit_gen_to_media`), `migrate_gen_to_events` is the only place of migration; the guard is `check_clip_gen` (`src/libs/kt-model/src/project.rs`). An orphan curve on a generator is REJECTED (unlike `fx_auto`, where a slot could change its kind). The five animation modes of a title became presets of curves — the formulas are in one place, `text_anim_curves` (`src/libs/kt-model/src/genmedia.rs`): they are called by both the migration and the window.
- **Retune inside a reel gave stale data** — the memoization key of a sub-composition does not carry the serial numbers of the leaves; the list of addresses for invalidation travels INSIDE the retune message and is processed by the worker (`src/libs/kt-engine/src/player.rs`): invalidation from the caller's side loses the race with the compositor's pass.
- **Overrides — BEFORE the morpher layers, one door** — `Project::resolve_reel` (`src/libs/kt-model/src/project.rs`); `effective_reel` is a wrapper with an empty set. The morpher appends slots to the end and, with `fx_off`, clears the chain — `FxSlot(i)` after it would point to the wrong place. There are three carriers of a curve (`owner_takes_curves`, `src/libs/kt-model/src/published.rs`): a transition and a camera's move have no domain conversion, and an "almost correct" curve is worse than a refusal.
- **The fate of the target — `reconcile_published` next to `reconcile_transitions` in `simulate`** (`src/libs/kt-model/src/model.rs`), on every batch and without a list of triggers: a list is a place where a line gets forgotten. The address is glued to the `ClipId` (piece No. 0 keeps the id, as in the morpher cut).
- **The salt of the generator's address is computed by TWO places and they MUST match** — `gen_salt` and `gen_source_addr_in` (`src/libs/kt-engine/src/video.rs`) call `build_reel` (the plan) and `gen_sources` (who raises the sources); if they diverge — a permanent miss by address. The salt is the hash of the set, zero when `overrides_touch_sources` (`src/libs/kt-model/src/published.rs`) is false. There are no free bits in the address (clip < piece < generator < reel), and the hash is legitimate for the same reason as `content_hash`.
- **`instance_content` with an empty set equals `content_hash`** (`src/libs/kt-engine/src/video.rs`) — otherwise the memo, sidecar, and GPU-plan keys would shift for all projects without publications. As a side effect, the `Debug` of `ClipEvent` changed with the `overrides` field, and all the revision hashes shifted ONCE — the sidecar previews will be recomputed on opening; no migration is required.
- **The expansion strip shows the template, `expand_instance` bakes it in** — `src/libs/kt-model/src/ops.rs`, `ExpandReport.overrides_baked`. `effective_clips` also applies the set: it is the oracle of the law E and what `kt-cli probe` prints.
- **The reel that owns a publication — by the WORKING VIEW** — `owner_reel_of` (`src/apps/kt-app/src/pubparam.rs`): an event of an expanded strip belongs to the strip's reel; publish in the current one — `reconcile_published` would remove the handle in the same batch. The publication request is placed into the sink `publish_sink` (`src/apps/kt-app/src/widgets.rs`) — inside `Window::show` the model cannot be reached. `PublishCtx::explain_outside` explains the absence of an item only when there ARE compositions in the document.
- **There is no door where one cannot enter**: the colors of a title are not properties (they lie in the variant, bypassing the passport); `color_row` (`src/apps/kt-app/src/widgets.rs`) asks the carrier itself (`value_type(stem).is_some()`), not a list of exceptions.
- **The author's name is checked against the DRAWN glyphs**, not against the accessibility tree (`src/apps/kt-app/src/layout_tests.rs`, t684): the composite name of the reset button carries the handle's name, and the test was green on code that drew a catalog string. The same applies to the badges (t685).
- **The guard of the generator's curves probes the compact generator, not the title** (`src/apps/kt-app/src/layout_tests.rs`): the title's form is the tallest, the "+ curve" popup opens below the edge of the harness and does not get into the accessibility tree at all.
- **A formula is rejected in `validate`** — `CurveSourceUnsupported` (`src/libs/kt-model/src/project.rs`, `check_fx_auto`); `ParamCurve.source` with `skip_serializing_if` — the bytes of files with keys do not move.

## R.67: a curve — layers, and they combine

- **A formula is a SHAPE OF THE SEGMENT and a LAYER, not a third source.** The owner: "I can EITHER place the points myself, or enter them in a table, or assign a curve to the whole range, or a formula, or put something on separate areas, AND A COMBINATION OF ALL OF THIS". The order is fixed: keys with shapes give `k`; on top — an optional layer (`k`, `t`, `src`). Setting a layer does NOT erase the keys — the previous behavior ("entered a formula — the points disappeared") was the complaint. `CurveSource::Formula` of earlier files is read as a layer over empty keys: the bytes and the sound do not move.
- **`SegShape` stays `Copy` through an interner of the text** (`ExprId`): the shape lives in `AutoKey`, which is copied on hot paths. A `String` in the shape would take `Copy` away from the key and drag clones through the whole model — the price is not justified.
- **`t` of any formula is from the start of the MATERIAL.** The preview counted it from the left edge of the graph window: the line diverged from the render and drifted on scrolling. One variable — one origin of counting, in the render and in the display.
- **Override curves are resolved IN THE REEL'S DOMAIN** — before translation during the target's time. A formula typed in the instance's window along its axis MUST sound along that same axis; resolution after `retime_curve` would give a different `t`.
- **A key is placed only by a human gesture.** `DragValue`/`Slider` with limits clamp the incoming value and report "changed": a field with a live curve, showing the value under the cursor, wrote a key on every frame of playback. On the owner's project this is how keys appeared that he had not placed: 66.1→0.20, 69.7→0.98, 69.9→0.07, 72.3→0.99, 74.7→0.16. The display now shows the already clamped passport, and the write happens by gesture only (drag, focus+edit, reset).

## Deferred

- **Formula** (F-AUT-007, accepted): its own mini-formula, a closed set of operations, the text in the post-FX key, resolution before the audio stream, the counter of references in a project without formulas = 0.
- **Plugins** (F-EXT-003, accepted): the built-in stage is DONE — capability `plugins` (`openspec/specs/plugins/`, plugin-api-stage1, 2026-10-31); the order of external hosts was revised to wasm (stage 2) before dlopen/OFX (stage 3), see its design.md D10; the barrier kinds move in `plugin-api-barriers`.
- **Parameter links / rig** (F-AUT-008, candidate): decide right after the public parameters — a published handle driving several properties is a rig; the question "is the curve or the link more important" MUST have one answer for the whole program.
- **Shapes of segments and Bezier handles** (F-AUT-006/F-AUT-001, candidate): in one decision — a shape is a polynomial in `curve_value`, `rate` stays an exception, "turn it on for all" is a command, not a machine setting.
- **Track envelope** (F-AUT-003) — to be opened only with an answer to "does it move with the events".
- **An indicator of hidden keys** at the edges of the graph and a domain label in the widget's header.
- **Unification of the domains of transitions and cameras** — a marked debt, not a surprise.
- **Physics** — a simulation from the start of the event at a fixed step, supplying numbers to the generator; the speed of the event must reach the generator as numbers.
- **The command "edit in all places at once"** exists for a generator (`ApplyGenToAll`); a mode of transferring curves "to the length of the receiver" does not.

## The shape of one segment and of a selection (segment-shape-fields, 2026-11-01)

- **What hurt.** kkt-26.11.01 item 10, the owner: "I want to set the zigzag's parameters and there
  is nowhere to write them; if I set the zigzag for the whole curve, then there is… and what if I
  have 100 segments with parameters?" Numbers existed only in "Shape of all segments"; one segment
  had the R.67 drag handle (no number, no profile); several segments could not be selected at all.
- **One row, two scopes.** `widgets::shape_fields` (`src/apps/kt-app/src/widgets.rs`) is the row
  for "all segments" and for the selection; `shape_all_control` is a thin call over every key. The
  handle drag and the fields read the same bounds (`TENSION_BOUNDS`, `PERIODS_BOUNDS`,
  `AMP_BOUNDS`). The "all" row now shows "—" when the segments differ — it used to show the FIRST
  segment's shape as if it were everyone's.
- **Mixed values: a typed number SETS, a drag SHIFTS.** Setting every segment to the first one's
  value on a drag would destroy the differences the person built; shifting by one amount keeps
  them (the behaviour of several selected keyframes in AE/Resolve), each clamped to its bounds.
  A shape pick keeps the parameters of the segments already of that kind (`widgets::pick_shape`,
  the same body for the row's list and the segment menu).
- **Writes only from a gesture** (`clamp_existing_to_range(false)`, write on `dragged()` or
  focus+`changed()`): the former "all" row clamped periods 500 (legal in the model, the field stops
  at 256) and wrote 256 into every key on the first frame of the open window — the R.67 class "a key
  only from a gesture" in a shape field. t1120 is red on the former row.
- **The selection is keyed by the left key's TIME** (`automation::SegSel`), not by its index: an
  index shifts when a key is inserted before the segment. A key dragged to a new time leaves the
  selection — the person is then working on keys, not segments.
- **A drag over empty space sweeps segments.** Before this change that drag did nothing; a plain
  click still places a key (and clears the selection), so no former gesture changed meaning.
  Ctrl+click toggles, Shift+click extends from the last clicked segment or from where the sweep
  ended.
- **Rejected:** a segment column in the table view (rows are moments, a segment is BETWEEN rows —
  a second editor of the same thing); a selection across curves (the block belongs to one curve,
  and a tension of one parameter has no meaning on another's axis).

## Mask rows and the path keyed as a whole (shape-masks, 2026-11-01)

A mask's passport is built per mask; a vertex row is named by the vertex's STABLE id (`v3.x`), so
deleting a point renames nothing — its curves and the links pointing at it survive. This is what the
point tracker (T1) needs: it writes a track as a property, and a mask point LINKS to it; no second
mechanism. A path is keyed as a whole (AE's "Mask Path" stopwatch): once animated, a gesture keys
every shape row at that tick, so the shape interpolates point by point (F-MSK-001 trick 3:
correspondence by vertex, accepted explicitly). Inserting a point keys it at every key of the path
at the same curve parameter of the split segment — the shape at the keys does not change, which is
what the editors that "forbid changing the number of points" could not offer. Track masks stay static
(the track has no time domain yet).

## Speed takes every shape: sampling instead of a refusal (slowed-reverb-is-an-event, archived 2026-11-04)

The owner's claim (ktprompts v26.10.18): slowed reverb behaves like a special case — the morpher does
not offer audio effects, speed refuses shapes and formulas, the morpher does not cut a slowed event.
Each refusal was read in the code for the reason it states, and whether the reason holds today.

- **R2. The reason holds for the profile, not for the curve.** The closed-form warp map
  (`segments`/`source_progress`/`consumed_abs`) integrates a piecewise-LINEAR rate exactly, and that is
  what the old text "Speed takes the linear shape only" protected. But it constrains only the PROFILE
  the map reads. Sampling was already accepted: a formula layer on `rate` was legal because
  `resolve_one` samples it on the frame grid into Linear keys (t707 asserted the resolved speed passes
  `check_fx_auto`), so the spec's own scenario "at speed the formula is rejected" contradicted its test.
- **D2. One sampling function (`rate_profile_keys`) feeds the profile.** Linear segments pass bit for
  bit; every other shape and a segment formula is evaluated on a fixed grid, 240 audio frames = 450
  ticks (5 ms), fps-independent so the raw-clip readers (timeline, trim limit) need no project. The 10 ms
  trapezoid left 4.4 ticks of error over 10 s on `1 + 0.5·sin(6t)`, over the one-audio-frame bound of
  t913. The profile is long, so nothing per chunk walks it (binary search in `param_at` and
  `AudioClip::src_ends`). Rejected: a closed-form integral per shape (a formula cannot integrate, and
  the inverse map would need a numeric root per shape); sampling on the project frame grid (the raw-clip
  readers have no fps at hand). `check_fx_auto` lost `RateShapeMustBeLinear`; the UI's refusal lines and
  `shape_rate_linear` went with it.
- **The suspected neighbour was real.** The formula layer was resolved only in `effective_clips`, while
  the interface's warp readers read the RAW clip and `from_curves_rev` skipped a curve with no keys — the
  timeline's material map would have ignored a speed formula that the render obeys (t913 proves the
  readers agree).
- **Revised rule (R.61):** "a new kind of segment shape MUST be discarded in `segments` and shown as an
  error" — shapes are now sampled; the closed form stays exact on what it reads. The owner decided it
  explicitly (2026-10-28: "yes, invert t696, t696b and t238"), which is why those named tests flipped.
- Open and recommended: a LINK on the speed curve (needs other events, so only `effective_clips` can
  resolve it; the material map would need the resolved snapshot the morpher preview already builds).

## A build costs what the project holds, not its square (builder-cost-guard, 2026-11-08)

- **What hurt**: `resolve_derived` resolved one more link of a chain per pass (copying the reel each pass) and scanned the reel for the leader per sample.
- **Decision**: leaders first (a depth-first post-order over the links), the leader by index once per curve; a link to the event's own other curve reads the event as it stood before its step, as the former pass snapshot did (t2067).

The whole walk, the axes and the numbers: `openspec/changes/archive/2026-11-08-builder-cost-guard/design.md`.

## Formulas compiled once per text (compiled-curves, 2026-11-09)

- **What hurt**: a segment formula took a global lock, a text clone, a string-keyed lookup and a map of four allocated names per reading; layer and link formulas the map per frame.
- **Decision**: `Formula::compile(vars)` — closures over numbered slots, sharing the operator and function bodies (`bin`, `call`) with the interpreter; interned segment formulas compiled once per text per thread (`ExprId::compiled`). The interpreter's bits and errors (t2100, t2101). Links resolve with compiled formulas and a cursor, and an event with nothing pending is not cloned (t2109); a stream stage applies its own slot (t2110).
- **Rejected**: a bytecode with jumps (no gain over closures at formula sizes); Cranelift (nothing measured is bound by interpretation once the map and allocations are gone; engine-audit §3.3).
- **Left**: the per-frame chain copy of an animated layer (row 168) and name-addressed curves on transitions, generators, cameras, masks (row 169).

The class walked and the numbers: `openspec/changes/archive/2026-11-09-compiled-curves/design.md`.

## One resolved chain per moment, carriers by row (frame-work-by-edit, 2026-11-15)

A layer with live curves copied its whole chain for every plan of a frame — the probe, the composite, a
retry, the loop fill each made their own. `LayerChain::Shared` hands one copy per (layer, material tick)
from a four-entry memo on the layer (a pure function of the two: invariant 11 holds), `Owned` remains
for a plan that changes the chain (a stream stage's front). An overlay of values on a borrowed chain was
rejected: every executor path reads parameters from `FxInstance`s. Transitions, cameras and generators
applied their curves by NAME per frame and masks rebuilt their whole passport per keyed row; `RowCurves`
and `MasksPlan` compile the rows once and set them through the same setter (`set_param_idx` is the row's
`set_param`), with the bits of the by-name path (t2667).

## curve-key-selection (2026-11-19, v26.10 A1, kkt-26.11.18b U9)

### D1. One selection, keys derived from segments

`SegSel` keeps segments by their left key's tick (segment-shape-fields D4). It gains two tick lists:
`keys` (taken in by Shift+click) and `off` (a segment end taken out by Shift+click). A key is selected
when it ends a selected segment or is in `keys`, and is not in `off`. Ticks, not indices: an index
shifts when a key is inserted before it. Derived, not copied: the segment rows, the shape menu and
the key drag all read the same selection, and there is nothing to keep in step (his answer item 1: "the
keys of the selected segments").

Rejected: a separate key set beside the segment set (his option b) — two selections that disagree is
the Resolve trap the F-AUT-005 note records (Keyframe Editor vs Curve Editor).

### D2. The joint drag

At the press the curve's keys are copied once (`KeyDrag.orig`) and the selection with them; every
frame of the drag writes `orig` shifted, so the shift never accumulates rounding. The grabbed key
follows the pointer and snaps to the frame grid as a single key does; `dt` is its shift. `dt` is
clamped so no selected key reaches an unselected neighbour (the order never changes, so no re-sort and
no two keys on one tick — trap 3 of F-AUT-005) and the block does not leave the visible axis (a block
already partly outside may still move inward). The value shift is taken on the graph's scale
(`Axis::map`), with the value window frozen for the gesture, so a logarithmic parameter moves by the
same visual distance; each value is clamped to its passport. The selection's ticks move by `dt` with
the keys. The carrier coalesces the gesture's edits into one history step, as for one key.

### D3. Modifiers

Shift+click on a key toggles it (before: it selected the key as a plain click). Shift on a sweep adds
(before: only Ctrl). Shift+click on a segment keeps its run behaviour. A plain press on a key outside
the selection drops it, as a plain click on empty space already did; a press on a selected key keeps
it, or the drag could not start.

### Class walk

The mechanism: one point moved at a time where a person wants a group. Checked:
- every curve carrier — the effect slot, the generator, a composition parameter, the camera, the
  transition, a mask's curve: all draw `automation::draw`, so all get the selection (one widget, item
  221);
- the curve table (`automation::table`): a row per key, edited by number; a group move there is a
  typed shift, not asked for — noted, not done;
- mask vertices (`maskctl.rs`): one selected vertex; moving several contour points is a different
  request, not asked for — noted;
- timeline events already have a set selection and a batch move (items 202–205); markers and the
  level line have no group gesture asked for.

### D4. A key drag keeps its zone (found on the way)

The graph decided "a gesture on the ruler" by the pointer's CURRENT height: a key at the top of the
value window pulled upward crossed into the ruler strip, the key stopped and the main playhead jumped.
The zone is now decided by the press point, as the shape handle's grab already was. t3114 drags the
top key up past the plot.

The same mechanism had a twin: `hit` (the key under the pointer) was read at the CURRENT position on
the frame egui declares the drag, which is past its threshold — a quick pull left the key's grab
before the drag began, and the gesture became a sweep over empty space. A drag's key is now taken at
the press point too. Both are the class "a gesture's target read where the pointer IS, not where it
was pressed"; the other gestures of the graph (the shape handle, the sweep's start, the menu target)
already read the press point.
