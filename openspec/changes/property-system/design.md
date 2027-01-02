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

**Why "I especially see no results".** Not because the system is absent and not because it is broken — because a
person meets it only through a door behind three others, sees a fraction of what it can bind, and sees nothing of a
binding where the value is edited. This is the third round of the one class: R.59's "crutches instead of a system"
was answered with the model (correctly); R.60's "I don't see automation curves anywhere" was answered with one item
in one block (t693's guard keeps the widget single); the owner's z6 verdict measures the result where he works and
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
- **The resolver plumbing, AS BUILT (the review's must-fix):** the value of `pub<id>` is the instance's EFFECTIVE
  handle value, and both of its legs are in the tree — the override leg lives on the ClipEvent (`inst.overrides`),
  the fallback leg is `Project::instance_value`'s read (the override first, else `published_value(inst.media, id)`
  — the target's live value; the fallback is the COMMON case, an instance without overrides). The way down from a
  `&dyn Reel` to the project went as ONE threaded parameter (`links::NestedOf` — the resolver closure), passed
  from the two callers that hold `&Project` (`morph_pass` and `resolve_reel`/`apply_overrides`) down to
  `read_at_clip`'s `Nested` branch, with `Project::instance_value_at(inst, id, at_reel)` as the implementation (an
  override's curve is sampled at the instance's material position, which IS the reel moment). `resolve_derived`,
  `resolve_curve_in`, `derived_at`, `check_links` carry the parameter; a caller without a project passes `None`.
  A `pub<id>` therefore resolves WITH and WITHOUT an override — the partial only-when-overridden resolution named
  in the review is impossible by construction. The Reel-trait door sketched here was NOT built: the resolve-time
  reel adapter (`Leaders`) has no project, and one mechanism beat two. A numeric handle yields `ParamValue::Num`;
  a non-numeric one is `None` and validation refuses it loudly with the address, as for any unresolvable source
  (`VanishedPub`/`NotNumericPub`; a `self/…` handle names the ASKING event, not the reel's first clip). The reel
  boundary is not crossed in either direction (the value is computed IN the reel that holds the instance) and law
  E stands.
  Transitions' and cameras' rows stay out of the address space (no text form, as today): their curves are carriers
  without links, which the widget already says by passing `links: None`.
- Sorted: its own event first ("this event"), then by place — the order the picker shows today.
- Cost: built ON PRESS (the interface throws the closure away after the menu closes, as today's `link_events`
  closure does); nothing per frame, nothing at rest.
- A new owner of the future (the tracker's `tracker<id>`, the outer speed's channels) appears here by its passport
  and one `addr_spec`/`read_link` branch — the contract this change fixes so `point-tracker` needs no second system.

## D2. The row speaks (kt-app)

- **The mark, AS BUILT.** A driven row's caption carries a quiet ASCII arrow and the driver's short caption
  ("Radius Y: ← This event Blur 2" — the occurrence stands in the words); the hint door (the status line) names
  the address in full. The mark is TRUNCATED at the plain caption's own size: an unwound mark widened the grid's
  column and moved the preview's handles (t5109 red before the fix). It stands while the binding stands; nothing
  flashes (C33, 2026-12-20); no extra strip (rule 13).
- **The row door, AS BUILT: a small LINK button beside the value** — visible where the person edits, for the
  binding was invisible and a hidden gesture answers invisibility with invisibility. It takes NO ROOM OF ITS OWN:
  the icon sits in the GAP between the caption and the number — an inline button widened the grid's column and
  moved the preview's handles (t3598 red), and the field's right edge is a person's click target (t786 red); both
  lessons stand in the code's comment. The menu carries "Unlink" and "Curve…" first, then D1's enumeration FLAT
  (egui nests no submenus under a popup), and the list SCROLLS in its own area — the enumeration of a whole reel
  is longer than the screen, and a choice list that hangs past the edge is a defect (rule 32; found live). On a
  plain row (no curve yet) picking a source creates `ParamCurve` with `CurveSource::Link` in the same command
  batch — one undo step. On a row with a curve it replaces the source (the keys stay under it). "Unlink" returns
  the source to `Keys`; "Curve…" asks the window to open the block on this row. The field of a freshly bound row
  shows the RESOLVED value at the cursor (the door's document resolves the fresh link for display — the
  `derived_at` pattern the geometry form already used; a raw zero the render does not hold is a lie about the
  state). The harness/live quirk learned here: the click right after a popup of the same button has closed is
  swallowed by egui — a person clicks a second time; the live form sends it, the harness helper repeats it.
- **A row that cannot be driven, THE BUILT TRUTH:** the door lives on the rows that carry the automation
  widget's bind — carriers without it (a track's properties window, a wand-followed mask's numbers) carry NO door
  at all, and their refusal stays where it has always been: loud at validation (the track's time domain, the
  spec's own requirement). The LinkDoor's `refused` field exists for the day a wired carrier needs it. The
  warp's `rate` turned out DRIVABLE (t707) — the greyed-entry refusal sketched here for it was wrong and is
  withdrawn.
- The carriers keep their domains: the camera's curves run from the event's start, the transition's from the
  window's start; the link's resolved keys are written on THAT domain, by the same pair of conversions the widget
  already receives (`AutoCtx::to_timeline`/`to_curve`). The widget stays ignorant of the clip (the R.34 rule,
  t693's guard).

## D3. The bindings list (kt-app)

- A "Bindings" section of the event's effects window (the window already exists; rule 22 — no new window; rule 24 —
  not a copy of a form). Two lists: IN — this event's rows a source drives (each: the row, the source's address in
  words, "show" opens that curve in its block, "remove" unlinks in one undo step); OUT — this event's rows that
  drive rows of OTHER events (each: the target as "#19 Blur: radius", the same two actions).
- The lists are built from the document (a walk over `CurveSource::Link`) — AS CURED (the re-review's
  must-fix, t1914): ONLY while the section's header stands open, and CACHED by the model's (instance,
  revision) — rebuilt when the model edits or is replaced wholesale, never per frame at rest, and never
  built at all with the header closed. The first shape of this section called the walk "the same on-press
  cost class as the picker" and drew it unconditionally per frame: the picker walks once per press, the
  section drew every frame the window stood open — with 200 000 events outside the view ten frames cost
  344.4 ms against 5.7 ms. The cured section matches the picker's class: one walk per state of the model
  while it is on the screen. The entries carry their probes (`bindings.in/out.<address>`). AS BUILT:
  the IN list covers the chain's slots, the Geometry node and the masks (the generator's rows keep their own door
  on the window's head); IN entries of the chain/Geometry carry "show" (selects the carrier, opens its curve),
  every entry carries "remove" — one command per click, one undo step (`SetFxAuto`/`SetGeometry`/`SetMasks`
  applied after the shell, the window's deferred-ops path); the masks' entries have remove without show —
  and the Show button is DRAWN only where it acts (the first shape drew it on every IN row and the
  handler had no Mask arm: clicking Show on a mask's entry did nothing — a dead control, the re-review's
  must-fix). The OUT list walks other events' chains, Geometry nodes, generator rows and masks. The
  header's first frame keeps the fold: BOTH branches open (an empty closed first frame would keep the
  entries hidden for ever — t5107 caught it), and an event without bindings shows the section OPEN with
  one line ("no bindings"). The section stands with the anchor's own form, after its masks section and
  before its curve block, and SHOWS at the stand size (t4606; the first shape stood at the body's end,
  culled by the scroll below the fold). The window's default height keeps found-defects 810's 520: the
  section's place alone brings it above the fold (a 560 default was tried and withdrawn — the pair
  editor's fit-to-room canvas grew over the wire-drop picker's anchor and the node editor tests' branch
  picker lost its cells). The automation graph's band gives back 20 points (150 → 130, R.33 S3's number,
  the reason in the code): the curve block's formula field stays inside the fold beside the section, and
  the row's focused field is never scrolled out from under a test's or a person's re-aim.
- The section lives in the effects window because every binding of an event is visible from it today (the chains,
  the generator's block, the masks' blocks are its sections). A mask row bound from another event appears here too,
  with its remove; "show" is the chain's and the Geometry node's consequence — a mask's carrier has no block of
  the automation widget to open, and a button that says nothing it does is not drawn (rule 33).

## D4. The threshold/snapshot door — WITHDRAWN at the apply, with the proof

- The stops table was built and then taken out: STAGING a link with marks on a real non-numeric target (the
  title's text row) is refused by validation — the generator's automatable set holds numeric `Smooth` rows alone
  (`GenAutoOrphan(ClipId(1), "text")`), and a non-numeric target's curve has NO home in the model at all. R.61's
  marks are data and round-trip (t704) — `stop_value` has no caller outside the tests; the application path was
  never built. A door to nowhere is not a door: the ui-reach delta carries the honest requirement instead (the
  marks stay data, still validated), and the follow-up's ground is named — the target's automatable home (a
  per-frame readable store for choice/text values, which the generator's source could sample) comes FIRST, the
  door after.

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
| a track's rows and its chain's rows | refused loudly today, stays (the track's time domain is reserved — F-AUT-003); the carrier carries no door — the refusal's words live in the spec and in validation |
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
- t5106 (kt-app, reach): a plain numeric row gains a link by the row door in ONE undo step — the curve exists,
  the field shows the RESOLVED value (the door's document resolves the fresh link for display), Ctrl+Z removes
  both; a driven row's mark names the driver; Unlink from the row. The door works again after a popup of its own
  has closed (egui swallows the first click; the live form sends the second, the harness helper repeats it).
- t5107 (kt-app, reach): the Bindings section lists an incoming and an outgoing binding of the event, inside
  the window's body at its own size; "remove" unlinks; "show" opens the curve — the carrier selected, its
  curve active in the block — and is drawn on the chain's and the Geometry node's entries alone (the masks'
  entries have remove without show); no bindings — the section OPEN with its one line. (AS CURED: the first
  shape said "no bindings — the collapsed section" and codified the below-the-fold cull; the re-review's
  must-fixes 2, 4, 5, 6.)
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
