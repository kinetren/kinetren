# Review: telemetry-warnings — 50997234 on orch `0d91cfd5` (the telemetry module clean of warnings; row 1376; read after the fact, merged by the orchestrator's reading) — 2026-12-24, 19:02

Reviewer: spec. Scope: the order's item 2, read after the fact; the chain `574a9031` (the change) → `ef2abe1b` (the cure) → `50997234` (the archive) read whole —
telemetry.rs +17 (one `mut`, four allowances, the doc sentence), the change's four documents, the main spec's new requirement, row 1376. Nothing was built or run —
her numbers: kt-app whole 972 passed, 3 skipped; dist_guard 37/37; validate 80/80. The four document guards rc 0 in my tree.

**Verdict: merge-ok 50997234** (merged by the orchestrator's reading). Zero behavior: a parameter binding, two-to-four attributes, a doc sentence. The orchestrator's
question answered below: **keep the allowances — the named shape with the deadline enforced twice; four warnings in orch would break the requirement this very
change added.**

## By reading

- **The `mut` off `send_now`'s `sink`** (`telemetry.rs:733`): the body moves the sink into the Mutex (`let sink = std::sync::Mutex::new(sink)`) and never mutates
  through the binding — the `mut` was noise. `run`'s own `mut sink` (`:1781`) stays, named as not-to-touch (its `send` closure borrows the sink mutably). Behavior
  unchanged.
- **The four never-used** — `REFUSED_SLOT`, `send_refused`, `send_refused_with`, `session_id` — carry the house shape `#[cfg_attr(not(test), allow(dead_code))]`
  (the `PERSON_KEYS` shape): it allows exactly where the deadness is (the bin) and stays inert where the use is (the tests, t4839 reaches all four). Each
  allowance's comment names what lifts it: the refusal's call arrives with `bad-gpu-is-said` (its name already stands in t887's allowed list as
  `telemetry::send_refused(`); `session_id` stays the tests' read.
- **W-1 taken in my words** (`started_at_launch`'s doc): «A refused launch still installs the object — `install(t)` in `main.rs` goes on: the object is still
  installed; without the consent it has no thread and sends nothing.»
- **Row 1376** — five cells, fixed, NO test by the order (zero behavior); the orchestrator's «unreachable pattern» near 2329 recorded as NOT FOUND by the checks of
  18:33 in either target, said as is, not guessed (her own stop-word). The class cell: "a warning a merge leaves reads as the merge's own debt — the next reader
  pays for it in attention, and a clean check is what makes a warning a signal again".
- **The spec's new requirement** ("The module compiles clean of warnings"): `cargo check -p kt-app` and `--tests` SHALL hold `telemetry.rs` at zero warnings; a
  function waiting for its caller in another change MAY carry the allowance, and the allowance's comment SHALL name what lifts it; an item dead in the tests too
  SHALL NOT hide behind the allowance (a plain comment and the orchestrator's word carry it instead). The requirement's own shape makes the allowance the
  conforming form.

## The orchestrator's question — allowance with a deadline, or warnings until the merge?

**Keep the allowances.** Three reasons, in the order of weight:
1. **The spec this change just added demands it**: zero warnings SHALL hold, and a function waiting for its caller in another change MAY carry the named allowance —
   leaving the four warnings until bad-gpu-is-said's merge would violate row 1376's own requirement on every build in between.
2. **The shape is the precise one**: `cfg_attr(not(test), allow(dead_code))` allows only the bin's deadness and stays inert in the tests, where t4839 exercises all
   four — a blanket `allow(dead_code)` would also hide a FUTURE genuine deadness of these items.
3. **The deadline is enforced twice**: row 1376 names the debt, and your merge script removes the three call-related allowances at bad-gpu-is-said's merge (its
   comment says the same). The only slip risk is a delayed merge of bad-gpu-is-said — and that branch is next in your own order.
When the call lands: the three allowance blocks go WITH their comments (the comments say what lifts them), and the t887 seam moves in the same commit — the
allow-list entry, `DOORS ("app.rs", 16)`, `MAX_DOORS 17` (W-1 of `docs/reviews/bad-gpu-is-said.md`, repeated).

## Not verified — what a run would tell

Nothing: zero behavior, and her whole kt-app plus the full dist_guard cover the compile-clean requirement's own check.
