# Design: cpu-second-executor (the measurement)

## D1. The flag

`GpuContext::headless_where(kind: Adapter)`, `Adapter::{Software, Card}`: the first adapter of the primary backends whose `device_type` is `Cpu`, or is not, under `context::opening()` with the process's instance (segv-crashes D4).
`export_engine(Some(kind))` from `kt-cli export`: the pinned device, and on a software adapter `engines_for` devices as today's; the compute host opens the same adapter (a stream effect measured on the card's compute while its
passes run on the processor would be neither). Not an environment variable: `VK_DRIVER_FILES` does it on Linux alone and is not said in the output. `pass-cost` the same. Nobody else reads the flag.

## D2. What is measured, on one machine with a card (the reference mini-PC, S7; until it is bought, a person's)

Release build, after `device-decode-sources` and `export-into-surface` are in, 1920×1080, the footage in memory, minima of three:

1. `pass-cost` of every video effect at its defaults, card against software: the ratio per effect, and the share of effects above the threshold.
2. `export --time` of `showcase --heavy`, a plain cut of 4K H.264 sources, and a chain of three pointwise effects over 1080p: each on the card, on the software adapter, the same encoder (the card's).
3. What a second executor would give, with no second executor built: the film's two halves exported at once, one process on the card and one on the software adapter (`--range`), against the card alone on both halves one after the
   other. This counts what item 2 cannot: the threads both need (decode, history, audio, the encoder), the memory's bandwidth that an integrated card shares.
4. The same as 3 with the preview playing the first half (`kt-cli preview`): does the display's frame stay (V-fps, the frame's p95).

## D3. The threshold

R4's 30 %: the software adapter composes the showcase (item 2) at 30 % of the card's speed or more AND item 3's pair is at least a fifth faster than the card alone. Below either: the change closes with its numbers, S6 says
"measured, dropped" and the owner is told the numbers. 30 % alone is not enough: at 30 % with every thread taken from the decode the pair can be slower than the card. The fifth is this design's, not the owner's: it goes to
him with the numbers.

## D4. What the design will have to answer, if it is written (not now)

- A frame's device is chosen by its PLACE (an event's run between cuts), never by the load: invariant 11 becomes "byte for byte between runs on one machine"; inside a shot one device, or `FrameTol` (THRESHOLD kinds: 0 ↔ 255)
  is a shimmer between neighbours.
- A stream's history, a track stage and a composition's instance stay on one device.
- The surface path per device: the card's frames by surface, the processor's by upload, in one ring's order.
- The preview: kept composites and the disk tier are keyed by adapter; a moment belongs to the device its place says, so neither is kept twice. The display frame is never the software adapter's.
- video-plan design "export does not mix backends" is rewritten with the owner's words.

## Class walk

The flag reaches the two commands only. The window, the preview, the render window, the probes, the tests and the live stand choose their devices as today (`display_power_preference`, `new_headless_for_export`). The trace
names the adapter already (`gpu.export.adapter`).
