# Proposal: motion-driven-params

> IMPLEMENTATION-READY (spec-engine, revision 3, 2026-11-25, orch `fc60a5d9`) after the owner's answer (`kkt-26.11.20b` B7). Registry
> `v26.10-index.md` TD2. Note F-AUT-014. Tests: t3947–t3951, t3967, t4146, t4147.

## Why

The owner, `docs/ktprompts/v26.10.txt` lines 160–164, whole:

> TODO: also into the piggy bank of falling letters on acceleration-deceleration, one could attach a fisheye effect and at the moment
> of acceleration-deceleration start activating it, and when usually everything moves - switch it off smoothly. this goes into the piggy bank too,
> I do not want to catch by hand and adjust to the already existing deceleration-sliding curves that belong to
> another event.
> Well, and the moments matter:
> 1. the acceleration can be laid over a whole composition or the whole morpher - and this binding has to be thought out conveniently with the same
> fisheye/
> 2. at the moment of the ordinary playback of some span t0-t1 - our fisheye must not activate, but at the moment
> of scrubbing the same span of the event/composition t0-t1 it will already be with fisheye, i.e. an ambiguity-compositionality arises. This
> is like the smoothness of the letters' movement when slowing down.
> One has to think very hard about this and about how it is connected, for example, with physics.

Asked with this whole item (2026-11-22, `kkt-26.11.20b.txt` line 19), he chose "The editing speed": "scrubbing" is the
EDIT's speed — a speed curve put on a composition, a morpher or an event — not the playhead's motion. Revision 1 read it
as the playhead and is withdrawn.

So: the same stretch t0–t1 of a composition plays at normal speed in one instance (no fisheye) and sped up or slowed in
another instance (fisheye while it accelerates or brakes). An effect INSIDE must read the speed of the time map OUTSIDE
it — the speed at which its container plays it — not a curve copied from another event.

## What Changes

- **The outer speed as an input of any parameter**: an effect inside a composition, under a morpher layer, or on an
  event reads the rate of the time map that plays it — the instance's speed for everything inside a reel, the morpher
  layer's warp for what the layer covers, the event's own warp for its own effects — composed when maps nest (a reel
  inside a sped-up reel inside a slowed instance: the product).
- **Three channels of it** for a link: **outer speed**, **outer acceleration** (its slope per second), **speed change**
  (0 while steady, up to 1 while accelerating or braking, falling back smoothly: a peak-hold with attack and release).
  Pure functions of the edit at the moment: preview, render, seek and loop agree.
- **Per instance**: two instances of one reel compute the channels from their own speeds, so the same t0–t1 is plain in
  the normal instance and fisheyed in the sped-up one — the owner's "ambiguity-compositionality".
- **One gesture**: a parameter's link menu → "Follow the outer speed change" writes the link with a default mapping
  (0 → the value now, 1 → the parameter's maximum), editable as any link; no source to pick — the container is known.
- The playhead's motion is not an input (revision 1 withdrawn).
- Physics later (F-FX-005): falling letters read the outer acceleration as a force.

## Capabilities

### Modified Capabilities

- `automation`: the outer-speed channels as a link source, resolved per instance and composed through nested maps.
- `compositions`: an instance's speed is visible to the reel's content as its outer speed; its picture and its sub-mix are
  keyed by it.
- `ui-reach`: "Follow the outer speed change".
- `project-format`: the new link source by content.

## Impact

- kt-model: `CurveSource::Outer`, `outer.rs` (the path of time maps and its three channels), `AutoPlan` evaluated with it. kt-engine: the picture reads the channels at the OUTER moment while the plan is
  built (a composition that stands still has one inner moment and a fisheye that must die away: keys cannot say that), one sub-renderer per reel as today; the sound samples them into keys per instance.
- kt-app: the "Driven by…" menu; i18n ×5.
- Format: the next free `.kt` version by content; OTIO: a row in "What OTIO export loses".
- Idle: nothing at rest.
- Refused, with a reason: the speed's own row, generator and title rows (`simulated-elements`), track chains.

## Questions to the owner

Decided (2026-11-22, B7, his line 19): "The editing speed" — the edit's speed, preview and render agree. No open question.
