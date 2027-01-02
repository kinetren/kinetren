# Proposal: property-system

> PROPOSE (documents only), 2026-12-26, base orch `7f179cd8`. The owner's z6 of 2026-12-25
> (`docs/ktprompts/kkt-26.12.25.txt` lines 9–10, registry `kkt-26.12.25-index.md`), his own priority order makes this
> P4 — before the tracker (P6), after the CI (P1), the wand (P2) and classic masks (P3). The complaint was recorded in
> `docs/user-feedback.md` before this document (the section "2026-12-25 … z6"). Nothing is built or run here.

## Why

The owner, z6, verbatim:

> A cool pointracker, or whatever it is called in AE.
> And we have nowhere to even apply it, even the property system probably still is not made good, to
> bind one thing to another and so on - this is a separate request, a property system needs to be introduced, we kind of already tried but
> I especially see no results.

He said the same a second time — "this is a separate story" stood at `kkt-26.11.01` T1 a year ago — and a repeated
remark means the first answer did not reach him. The system was really tried (R.59–R.63, 2026-09-20…24): the ground
exists, is spec'd and is tested — the passport by address, a value-source on every animatable row (keys, link,
formula), addresses `<event>/<owner>/<param>`, resolution once per renderer build in topological order, published
handles of a composition with overrides on the instance, slot addresses that follow the slots, zero cost when
nothing binds. What did not follow is the person's half, and his verdict "I especially see no results" is exact about
it:

- **The one door stands behind three others.** To bind radius of one event's Blur to position of another event's
  Geometry today: open the effects window, create a NAMED curve on the row ("+ curve"), find the curve block below
  the graph, press "Driven by…" there. Nothing about the row itself says a value can follow another one; a person
  who does not already know the door never finds it. This is the R.60 class again ("I don't see automation curves
  anywhere" — a hidden recording mode, not a single button about automation); F-AUT-008's history says it plainly:
  before R.67 "there was NOTHING to assign it to a person with", and R.67 put ONE item in ONE block.
- **The picker offers a fraction of what the model accepts.** It lists the numeric rows of three owners (geometry,
  effect slots, generator) — `link_events` in `src/apps/kt-app/src/automation.rs:514`. The model's address space
  also accepts the event's own attributes (`clip/opacity`, `clip/gain_db`), the masks' rows (`mask<id>`, the wand
  and shape masks live there), and resolves a nested composition's published handle (`addr_spec`'s `Nested` branch)
  — none of the three is offered. The rig trick of F-AUT-008 ("one handle, many parameters") has no source form at
  all: `LinkPath::parse` answers nothing for `pub<id>`, and `to_text` prints `"?"`.
- **A binding is invisible where the value is edited.** After the link is set, the driver's name lives only in the
  curve block's caption ("radius <- 12/geometry/pos_x"). The parameter row — the place the person looks (C33,
  2026-12-20: a state is shown where the person looks, for as long as it stands) — looks exactly like an ordinary
  number.
- **There is no place that answers "what drives what".** To review or remove bindings one rediscovers them curve by
  curve. Nothing lists them for the event.
- **The non-numeric half of the model has no editing place.** A flag by threshold, a choice, text, media and colour
  by snapshots — decided in R.61, built in the model (`LinkStop`, `stop_value`), never given a door.
- **And nothing rich to bind FROM exists yet** — that is his point about the tracker: "nowhere to even apply it".
  The tracker's outputs (`point-tracker`, design revision 4) become one more address owner on this ground; nothing
  here builds the tracker.

So the ground is kept whole; this change makes the system a thing a person can see, use and review, and completes
the address space so every consumer the tracker names is bindable the day it lands.

## What Changes

- **The binding is set from the parameter row.** Every animatable row (an effect slot's, the Geometry node's, a
  generator's, a mask's curves, a transition's, a camera's — everywhere the automation widget already draws) gains
  "Driven by…" on the row itself: pick a source, and the curve with its link is created in the SAME gesture, one
  undo step. No curve needs to exist first. "Unlink" and "Curve…" stand beside it on the row. A row that cannot be
  driven (the warp's own `rate`, a track's rows, an override's curve) shows why, as it does today.
- **A driven row says so at itself.** The row's caption carries a quiet mark and the short name of its driver; the
  status line's hint door names the full address in words. It stands as long as the binding stands; nothing flashes
  (C33). The compiled value shown in the field is the resolved one, as today.
- **The picker offers every resolvable source.** The model enumerates them in ONE walk over the passports
  (`link_sources`): the Geometry node, the effect slots and their masks, the event's masks, the generator's numeric
  rows, the event's own numeric attributes, and a nested composition's published handles — with the address text
  `pub<id>` added to `LinkPath` so the handle is nameable both ways (the rig half of F-AUT-008: one handle, many
  parameters). Numeric sources for numeric targets; for a flag, choice, text, media or colour target the same list
  drives threshold and snapshots. A new owner of the future (the tracker's outputs, the outer speed of
  `motion-driven-params`) joins the picker by its passport and its address branch alone — no per-place interface
  work, which is exactly what lets the tracker land later without a second system.
- **The bindings of an event stand in one list.** A "Bindings" section of the event's effects window lists every
  row of the event that is driven by something and every row of the event that drives something elsewhere, each
  with "remove"; "show" (opens that curve) stands on the entries whose carrier opens in the block — the chain's
  slots and the Geometry node (AS CURED, the re-review's must-fix 4: the first shape drew a dead Show on the
  masks' entries). No new window, no new panel (z5 prohibition, rule 22).
- **Threshold and snapshots get their door.** Where a link is set on a non-numeric target, the stops are edited
  right there: the marks of the driver's value axis and the value taken between marks, as the model has held them
  since R.61.
- **Nothing changes underneath.** The evaluation model stands: sources resolve ONCE per renderer build in
  topological order (`links::resolve_derived`), sampled on the frame grid of each target's domain; cycles are
  refused by validation with the path; a link does not cross a reel boundary; a project without bindings pays
  nothing; unresolvable addresses are rejected loudly on load and on command. No format change — `CurveSource::Link`
  and its stops are already in the file.

## Capabilities

### Modified Capabilities

- `automation`: the resolvable sources of a link are enumerated by ONE function of the model, the same list the
  interface's picker and the validation use; a new owner appears in it with its passport and its address branch
  alone; the address text completes its own set (`pub<id>` for a nested composition's published handle, readable as
  a source).
- `ui-reach`: the bind gesture on the parameter row; the driven mark at the row; the bindings list of the event with
  show and remove; the threshold/snapshot door where a non-numeric target is bound.

## Impact

- kt-model: `Project::link_sources(seq, me)` (the enumeration, typed by `ParamType`), `LinkPath::parse`/`to_text`
  gain `pub<id>`, `read_link`/`check_links` resolve the new address through the existing `Nested` value path;
  validation rules unchanged.
- kt-app: the shared parameter-row edit (`widgets::param_edit`, the rows of `fx_editor`, `gen_ui`, `masks.rs`,
  `camera_editor`, the transition window) gains the mark and the row menu; `automation::link_events` is replaced by
  the model's enumeration; the effects window gains the Bindings section; the curve block keeps the formula field
  and the layer expression where they are; i18n ×5.
- Format: no change. OTIO: no change (bindings already flatten to static values on export — "What OTIO export
  loses" carries them).
- Out of scope, named: **the point tracker** — its own change (`point-tracker`, revision 4) stands ON this one; its
  apply gestures ("Attach event…", "Effect centre", "Corner pin", "Attach a mask…", "Stabilize") write links, and
  its per-point `tracker<id>` outputs become a link owner by the enumeration contract above. Also out: live
  per-frame sources (the outer speed — `motion-driven-params` keeps its own propose), track envelopes (the track's
  time domain stays reserved; curves on tracks are refused loudly today and stay so), a drag-the-whip gesture
  across the timeline (rejected here; see design).
- Feature note: F-AUT-008 (`docs/features/automation/keyframes/parameter-linking.md`, done) holds the editors'
  reconnaissance (AE's pick-whip, FCP's rigs, Resolve's macros); a done note is frozen (rule 7), so this change is
  its visible half recorded in the specs, not a second note.
- Idle cost: the enumeration is built ON PRESS of a picker (as `link_events` is today), never per frame; the marks
  are words of rows already drawn; nothing at rest asks a frame. AS CURED (the re-review's must-fix 1): the
  Bindings section's lists are cached by the model's (instance, revision) and built only while the section's
  header stands open — the picker's once-per-press class, never per frame at rest (t1914: ten frames 344.4 ms
  against 5.7 ms before the cure, 5.6 against 5.6 after).

## Questions to the owner

None. His P4 order says "now, before the tracker"; C33 decides how the state shows (designed, then shown by a live
scenario's screenshot — never asked as a word choice); the places follow the z5 prohibition (no new window, no new
panel). The section's name is decided here — "Bindings" — and a rename after seeing it in his hands is one catalog
line.
