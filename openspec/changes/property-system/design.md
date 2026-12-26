# Design: property-system

> PROPOSE (documents only), 2026-12-26, base orch `7f179cd8`. Every fact about the previous attempt is read from the
> tree and from `git log --all --grep propert` of the main repo; every fact about today's interface is read from
> `src/apps/kt-app/src/automation.rs`, `fx_editor.rs`, `gen_ui.rs`, `masks.rs`, `camera_editor.rs` at this base.
> Nothing is built or run. The point tracker is another change (`point-tracker`, revision 4, base `685861ac`); this
> design only keeps its ground whole.

## D0. The previous attempt: what exists, and why the owner saw no results

The attempt is real and is five rounds deep. Its commits (read-only `git log` of the main repo):

- `964991f2a` R.59 stage 0 — notes in the feature base and the properties chapter of `docs/architecture.md`;
- `2cc743b09` R.60 stage 1 — the property passport by address (`Project::addr_spec`), the narrowing as narrowing
  (`PubRange::narrowed` — a limit equal to the target's is the absence of narrowing, not a number);
- `37c910402` + `5f6acab55` R.61 stage 3 — the link: `LinkPath` text addresses, the reel boundary, cycles refused
  with the path, resolution in topological order once per build, non-numeric targets through thresholds and
  snapshots;
- `cdf32871d` R.61 stage 4 — the formula as a source: the closed evaluator (`formula.rs`), a validating field;
- R.62 B (`df08ed445`, `c9923dbc1`, `718fe6476`, `1d784dd44`, archived `2026-09-24-track-object-and-track-fx`) —
  the track's properties typed in the passport, curves on tracks refused loudly (the track's time domain reserved);
- `c432a6bf4` R.63 — the Geometry node published and leading links as an effect does.

The ground is in the tree now and is NOT thrown away:

| Piece | Where | State |
|---|---|---|
| Passport by address, one source of limits | `Project::addr_spec`/`addr_type`/`addr_value` (`src/libs/kt-model/src/project.rs`) | built, spec'd (`automation`: "One widget shows the curves of any carrier…") |
| Value source per curve: Keys / Link / Formula | `CurveSource` (`src/libs/kt-model/src/project.rs`) | built; `Keys` default, not serialized |
| Address text and its parsing | `LinkPath` (`src/libs/kt-model/src/links.rs`) | built for `gen`, `clip`, `geometry`, `mask<id>`, `fx<slot>`, `fx<slot>.mask<id>`; **`pub<id>` missing — `to_text` prints `"?"`** |
| Resolution | `links::resolve_derived`, `check_links` — topological, once per build, from `morph_pass`; curves compiled by `AutoPlan` | built; zero cost without bindings; a derived curve is sampled on the frame grid |
| Non-numeric targets | `LinkStop`, `links::stop_value` | built in the model, **no editing place** |
| Published handles + overrides | `published.rs` (`PubId`, `PubRange`, `ParamOwner::Nested`) | built; the handle is nameable as an OVERRIDE address, **not as a link source** |
| Slot addresses follow the slots | `slot_addr.rs`, `Command::MapFxSlots` | built (found-defects 906) |
| The interface's one door | "Driven by…" in the curve block of the automation widget (`src/apps/kt-app/src/automation.rs:2200`), built by R.67 (archived `2026-09-27-r67-curves-stills-import`, t788) | built, **and it is the whole visible half** |

**Why «результатов особо не вижу».** Not because the system is absent and not because it is broken — because a
person meets it only through a door behind three others, sees a fraction of what it can bind, and sees nothing of a
binding where the value is edited. This is the third round of the one class: R.59's "crutches instead of a system"
was answered with the model (correctly); R.60's "I don't see automation curves anywhere" was answered with one item
in one block (t693's guard keeps the widget single); the owner's з6 verdict measures the result where he works and
finds the visible half still missing. The diagnosis is F-AUT-008's own history line: before R.67 "there was
NOTHING to assign it to a person with". What is thrown away is nothing of the model — what is reworked is the
delivery: where the door stands, what the picker offers, what the row says, and the one list that answers "what
drives what".

## D1. The enumeration (kt-model)

```rust
pub struct LinkSource { pub path: LinkPath, pub label: String, pub ty: ParamType }
impl Project {
    pub fn link_sources(&self, seq: Option<MediaId>, me: Option<ClipId>) -> Vec<LinkSource>
}
```

- **Signed against `&Project`**, as the address doors already are (`addr_spec`, `addr_value`) and as the
  interface's `link_events(doc, me)` is today: a nested composition's published handle is reached only through the
  project that holds the instance (`Project::sequence`). ONE walk over the reel's events and passports, the only
  list the picker offers and the only list validation explains addresses with. Per event: the Geometry node's
  numeric rows, each effect slot's numeric rows and its masks' numeric rows, the event's masks' numeric rows, the
  generator's numeric `Smooth` rows, the event's own numeric attributes (`opacity`, `gain_db` — `clip_attr_spec` is
  already the passport of these), and the published handles of a nested composition (`12/pub0/radius`: the target's
  passport narrowed by the handle's limits — the same `addr_spec` `Nested` branch publications already use).
- `LinkPath::parse`/`to_text` gain `pub<id>` (the rig half of F-AUT-008 — "one handle, many parameters": one
  published handle of a nested composition drives many rows of the outer reel).
- **The resolver plumbing is named before the apply starts.** The value of `pub<id>` is the instance's EFFECTIVE
  handle value, and both of its legs are in the tree: the override leg lives on the ClipEvent
  (`inst.overrides`), the fallback leg is `Project::instance_value` (`project.rs`: the override first, else
  `published_value(inst.media, id)` — the target's live value; the fallback is the COMMON case, an instance without
  overrides). What `read_link`/`resolve_derived` miss is the way down from a `&dyn Reel` to the project, so the
  `Reel` trait gains one door:
  `fn instance_value(&self, inst: &ClipEvent, id: PubId) -> Option<ParamValue>` — default `None`, implemented by
  `Project` by delegating to `Project::instance_value`; `read_at` (which holds `reel`) adds the
  `ParamOwner::Nested` branch over it, and `resolve_derived`/`check_links` inherit through the same path. A `pub<id>`
  therefore resolves WITH and WITHOUT an override — an apply that lands it resolving only when an override exists
  is the failure this naming exists to avoid. A numeric handle yields `ParamValue::Num`; a non-numeric one is
  `None` and validation refuses it loudly with the address, as for any unresolvable source. The reel boundary is
  not crossed in either direction (the value is computed IN the reel that holds the instance) and law E stands.
  Transitions' and cameras' rows stay out of the address space (no text form, as today): their curves are carriers
  without links, which the widget already says by passing `links: None`.
- Sorted: its own event first ("this event"), then by place — the order the picker shows today.
- Cost: built ON PRESS (the interface throws the closure away after the menu closes, as today's `link_events`
  closure does); nothing per frame, nothing at rest.
- A new owner of the future (the tracker's `tracker<id>`, the outer speed's channels) appears here by its passport
  and one `addr_spec`/`read_link` branch — the contract this change fixes so `point-tracker` needs no second system.

## D2. The row speaks (kt-app)

- **The mark.** A driven row's caption carries a quiet arrow and the driver's short caption ("pos_x ← #12
  Geometry"); the hint door (the status line, `KtApp::hint`) names the address in full. The mark stands while the
  binding stands; nothing flashes (C33, 2026-12-20). It is a word of the row already drawn — no extra strip, no
  extra row (rule 13).
- **The row menu.** "Driven by…" on the row itself (the same menu the curve block has, fed by D1's enumeration).
  On a plain row (no curve yet) picking a source creates `ParamCurve` with `CurveSource::Link` in the same command
  batch — one undo step, and the row's field immediately shows the resolved value. On a row with a curve it
  replaces the source (the keys stay under the source, as the block's behaviour is today). "Unlink" returns the
  source to `Keys` at the resolved values (the block's "Unlink" wording). "Curve…" opens the curve block on this
  row — where the formula field, the layer expression and the shape controls already live; they do not move.
- **A row that cannot be driven** (the warp's `rate`, a track's rows, an override's curve, a choice's row) shows
  the menu entry greyed with the reason in its hint — the same words validation refuses with (rule 16: an
  impossibility is shown as an error, not hidden; a greyed control's hint says why it is greyed).
- The carriers keep their domains: the camera's curves run from the event's start, the transition's from the
  window's start; the link's resolved keys are written on THAT domain, by the same pair of conversions the widget
  already receives (`AutoCtx::to_timeline`/`to_curve`). The widget stays ignorant of the clip (the R.34 rule,
  t693's guard).

## D3. The bindings list (kt-app)

- A "Bindings" section of the event's effects window (the window already exists; rule 22 — no new window; rule 24 —
  not a copy of a form). Two lists: IN — this event's rows a source drives (each: the row, the source's address in
  words, "show" opens that curve in its block, "remove" unlinks in one undo step); OUT — this event's rows that
  drive rows of OTHER events (each: the target as "#19 Blur: radius", the same two actions).
- The lists are built from the document (a walk over `CurveSource::Link`) when the section is open — the same
  on-press cost class as the picker. A project without bindings shows the section collapsed and one line ("no
  bindings") when opened.
- The section lives in the effects window because every binding of an event is visible from it today (the chains,
  the generator's block, the masks' blocks are its sections). A mask row bound from another event appears here too;
  "show" jumps to the mask's block.

## D4. The threshold/snapshot door (kt-app)

- Where the target is a flag, choice, text, media or colour (the row's passport type), the row menu says so after
  picking a source: the stops are edited in the curve block under the link field — a small table "driver's value →
  the value taken" (the model's `LinkStop`), a flag's target edited as its threshold. Between marks the previous
  snapshot holds; below the first mark the first — the model's `stop_value` semantics, unchanged and now reachable.
  A snapshot of a non-numeric type into a numeric target stays refused by validation, loudly.

## D5. What does NOT change (the invariants this design rests on)

- The evaluation order and the moment: sources resolve ONCE per renderer build, in topological order, before the
  audio stream; the picture reads compiled keys; nothing computes in the callback; a seek, a loop and an export
  give the same bytes. Live per-frame sources stay `motion-driven-params`' subject (its D3 removed the keys model
  FOR the outer speed only; this change does not touch it).
- Zero cost without bindings: no enumeration at rest, no plan, the chain borrowed, the bytes the former ones.
- The reel boundary, the timeline tick as the common denominator between events, the extreme value outside the
  source's body, cycles refused with the path — `links.rs` as it stands.
- Determinism: the formula's evaluator stays closed (no clock, no environment); the enumeration's sort is total;
  the `pub<id>` resolution reads values already defined in the reel.
- The loud refusals: an address that does not resolve is an error on load and on command, never a silent render "by
  keys".

## D6. The class walk (the rule of 2026-11-07: every subsystem where bindings can act)

| Place | Here |
|---|---|
| an effect slot's rows (event's chain) | D2 mark + row menu; the block keeps its formula field |
| the Geometry node's rows | D2; the node leads links already (R.63) |
| a generator's rows | D2; the source resolves at the generator's own tick (the frame stays a pure function) |
| a mask's curves (event's mask, an effect slot's mask) | D2 (the block passes the door through today — `masks.rs` inherits `ctx.links`); the wand's seed rows ride links per `point-tracker` later |
| a track's rows and its chain's rows | refused loudly today, stays (the track's time domain is reserved — F-AUT-003); the row hint names it |
| a transition's, a camera's curves | carriers without link sources (no address form today, D1); their rows are DRIVEN never by text address — stated, not changed |
| a published handle's override curve on an instance | the override replaces the curve, as it replaces keys; not touched |
| a nested composition's published handle as a SOURCE | D1 (`pub<id>`) — the rig half |
| the warp's `rate` | DRIVABLE (t707: a formula on the speed resolves into straight keys) — the door's menu treats it as any row; this design's earlier "the value would be its own cause" refusal was wrong and is withdrawn |
| value displays (pinned rows, the curve panel at the playhead, the field itself) | already show the resolved value; the mark adds who drives it |
| copy, paste, presets of a chain | the source travels, it names no place — unchanged; a pasted link to a vanished address is refused loudly on command |
| cut, trim, split | keys stick to the material; links re-resolve from the document — unchanged |
| the status line and the bell | a refused bind or a vanished address is an ERROR there (rule 16), once, not a per-frame flash |
| Undo | one gesture = one step: the curve and its link land together (the block's `apply` path already batches; the row path joins it) |
| i18n | every new word through the catalog, ×5; a driven mark's caption has no obvious label (rule 33: the words say what the person cannot see) |
| the idle cost | the enumeration on press only; the mark is a word of a drawn row — nothing asks a frame (measured by the live `idle` scenario) |

## D7. Tests (red first; the tree's next free numbers from t5104)

- t5104 (kt-model): `link_sources` enumerates the owners the picker never offered — a mask's row, `clip/opacity`,
  a nested handle `pub0` — each parses back through `LinkPath::parse` and matches `addr_type`; the sort puts the
  own event first.
- t5105 (kt-model): `pub<id>` as a link source: with an override the outer row follows the overridden value,
  without it the target's live value; the reel boundary holds; law E on a reel that reads a handle inside it.
- t5106 (kt-app, reach): a plain numeric row gains a link by the row menu in ONE undo step — the curve exists, the
  field shows the resolved value, Ctrl+Z removes both; a driven row's mark names the driver; Unlink from the row.
- t5107 (kt-app, reach): the Bindings section lists an incoming and an outgoing binding of the event; "remove"
  unlinks; "show" opens the curve; no bindings — the collapsed section.
- t5108 (kt-app, reach): a flag row bound by threshold — the stops edit in the block; the flag switches at the
  threshold; a snapshot into a numeric target is refused with its reason.
- t5109 (kt-app, layout): the mark does not move the row's width (rule 3: nothing jumps) and the row menu opens
  during playback (rule 2).
- t5110 (kt-app, idle): with a project of bindings the idle check stays at rest — the enumeration on press only
  (the live `idle` covers the marks' frames).
- The live scenario `bindings` (screenshots per step, our fixtures): bind a Geometry row of one event to another
  event's effect row from the row menu; the mark; the Bindings section; Unlink. The PATH lines stand in the delta
  spec.
- The guards stand: t693 (one widget, no second editor), t788 (the block's door — kept, the row adds the near way,
  rule 17: paired ways behave the same), t252/t253 (no orphan commands; the row menu's verbs are the row's).

## D8. Rejected, with reasons

- **A pick-whip drag across the timeline (AE's gesture).** It needs drop targets on other events' rows and a
  preview affordance — a second way of the one action before the first way has words (rule 17), and a gesture
  across the timeline drags the selection model with it. The row menu binds ANY event of the project already (the
  picker's list is the project's). The whip stays a candidate after the picker proves itself in his hands; it is
  not thrown away, it is not promised either.
- **A bindings inspector window.** Rule 22 (R.63: "I am putting a ban on any agents producing any additional
  windows without an obvious purpose") — the list lands in the effects window the event already has.
- **Live per-frame evaluation of links.** The compiled model is what determinism, the caches and zero cost rest on;
  the one case that needs live values (the outer speed of a container) is `motion-driven-params`' subject with its
  own design (its "Why not keys"). Not generalized here.
- **Moving the link state out of `ParamCurve`.** It would break the format, the compiled automation and the
  slot-remap for nothing: a source IS a property of the curve it drives.
- **Offering non-numeric rows as direct sources.** The model drives a non-numeric target through the VALUE AXIS of
  a numeric leader (`stop_value`'s `at: f64`); listing text rows as sources would promise a mechanism that does not
  exist. The stops door (D4) is the honest form of the same wish.
- **Extending addresses to transitions and cameras now.** Their carriers' domains are their own and their windows
  pass `links: None` today; a text form for them is a format question with no person waiting on it. Stated in D1;
  the enumeration contract will carry them the day an owner asks.
- **Track envelopes in this change.** A track has no material: its key would be a TIMELINE tick, a second
  automation domain beside the material tick (note F-AUT-003), and the refusal is loud today by the spec's own
  requirement ("Track properties — in the passport, static; curves on a track are rejected loudly"). The domain is
  reserved, not dropped: the track's envelope arrives as its own change on its own domain, and this change's row
  door answers it with the same refusal words, not with silence.
