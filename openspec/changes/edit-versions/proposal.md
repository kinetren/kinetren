# Proposal: edit-versions

> DESIGN, revision 2 (2026-11-30), base `de970e81`: rebuilt from the owner's answer to Q88 (`docs/ktprompts/kkt-26.11.30.txt`
> line 19, row G14). Revision 1 (2026-11-20) put a version switch above the timeline; he refused it. Tests reserved: t4370–t4389.

## Why

The owner's channel (`docs/ktprompts/kkt-26.11.20-channel.txt`): "The point is that these very videos are made in this same editor...";
2026-11-20: "I would like them too but also with a voiceover. like short youtube reels and an extended version of the video". His answer to Q88, whole:

> item 1. but several things about the approach displease me, that some separate crap appears above the timeline. maybe there is another way
> of creating variability? something convenient is needed after all, without too much extra work in the form of "fits" and "synchronizations". I am not against
> some logic like compositions or the compositions themselves but also something adaptive. by the way we have no mechanism of adaptivity - like,
> the same text will be in two variants - but it is in the same shorts and must be read and so on. this is a small example

Read whole: (1) versions without a separate thing above the timeline — the logic of compositions, or compositions themselves;
(2) no fitting and syncing work between them; (3) an ADAPTIVE mechanism, a system: the same content reads right in another frame
(the readable text of a short is his small example, not the request).

## What Changes

- **A version is a composition that is delivered** ("Deliverable"): nothing new above the timeline. "Make a version…" on a
  selection or the whole edit creates a composition with its own frame (9:16, 1:1, 16:9 or any) and length limit, whose content is
  the chosen events placed as SHARED pieces (each a composition used in both, the existing rule: an edit inside it shows in both),
  so a fix in the shared piece reaches every version with no syncing. A deliverable is entered as any composition (the existing
  composition path), is listed in the render window beside the project, and renders by itself. The project's root stays the main
  edit.
- **Adaptive content, as a system** (design D3–D6): every property that places, sizes or wraps something reads the frame it is
  rendered in — the CONTEXT (the frame's width, height, aspect, short side, safe area; the deliverable; the frame format) —
  through four mechanisms, for every event of every kind:
  - **relative units** (a fraction of the short side, of the width, of the safe area) instead of pixels;
  - **anchors**: a picture's placement pinned to an edge or a corner of the frame or of its safe area, with a margin;
  - **text rules**: a title keeps its share of the short side, wraps inside the safe width, never goes below a readable size, stays
    inside the safe area — `frame-format-variants` D3 generalised to every context;
  - **context overrides**: a value per context (per deliverable or per frame format: `frame-format-variants`' corrections are this
    store) and context variables in formulas (`w`, `h`, `aspect`, `short`, the safe area).
- **No syncing work**: a shared piece is one piece; adaptivity makes it readable in each frame; a per-context override is the only
  hand fix, and it is rare.
- **Render all**: the render window lists the project and every deliverable (× their frame formats), checked ones render in one press.

## Capabilities

### New Capabilities

- `edit-versions`: deliverable compositions, "Make a version", shared pieces by default, the length limit, the render list.

### Modified Capabilities

- `video-plan`: the context of a frame and the adaptive resolution of placement, size and wrap for every event.
- `compositions`: a composition's own markers and length limit; a deliverable is never "unused".

## Impact

- kt-model: `Sequence.deliverable: Option<Deliverable { limit, formats }>`, `Sequence.markers`; `Context`; `Project::in_context(ctx)`
  (`frame-format-variants`' `in_format` generalised); `EventGeometry.anchor: Option<Anchor>`; relative units on placement rows;
  `ContextOverride` (the framing table renamed and widened); context variables in formulas.
- kt-text: `wrap_lines` (from `frame-format-variants`), a readable-size floor.
- kt-app: "Make a version…" (the selection's menu, the bin), the deliverable badge on the card, the anchor control in Geometry, the
  render list; i18n ×5. No new strip, crumb or panel above the timeline.
- Format: the next free version by content (deliverables, anchors, context overrides). OTIO: a deliverable is written as its own
  timeline file on "export all" (a planned row).
- Idle: a context is resolved when a frame is planned; at rest nothing runs.

## The owner's answers

- Q88 (2026-11-30, row G14), whole above: revision 2. Revision 1's option (a) mechanics are kept where he did not object (shared
  pieces are compositions); the switch above the timeline is gone.
