# Proposal: track-graph-picture

> Found-defects 1067 (task 1.0 of `track-stream-stage`, taken out of it by the orchestrator's order,
> 2026-11-25: the branch editor ships in this stage). Tests t3396, t3254–t3257.

## Why

The track's window draws branches since fx-graph-dag v2d, and the sound track's stage runs them. The
picture track's stage handed its executor an empty wiring: the picture of a branched track was the line
of its slots, and moving a wire changed neither the picture nor the stage's key.

The mechanism: **a reader of a chain takes its slots as a list and not the wiring beside them.**

## What Changes

- A video track's stage carries its wiring into the plan, and the wiring joins the stage's revision.
- The event's map of time (`clip_warp`: the waveform, the filmstrip, a cut's anchor, the trims) is its own
  read's: a Slowed in an arm does not move it. A layer takes to the picture only the sound's own warp.
- A layer's Slowed over a branched event slows the whole event and leaves its graph (the render read it as
  a line); the same slot of a stream effect passes the frame.
- What the model adds to a branched chain (the pair's speed, a device's stream half, a frame hold's slot)
  joins its trunk; the gesture was refused. The masks, switches, curves and links follow.

## Capabilities

- `video-fx`, `automation`.

## Out of scope

Stream stages of a track (track-stream-stage).
