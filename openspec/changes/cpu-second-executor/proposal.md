# Proposal: cpu-second-executor

> ONE TASK, the measurement (spec-engine, 2026-11-25, orch `780d6436`). Nothing is built of the second executor until its
> number stands above the threshold. Test: t4173.

## Why

The owner, kkt-26.11.17 line 7 (2026-11-17), asked by the architecture review: "The processor as a second computer for the final render (frames match within tolerances, not byte for byte)? — yes and I am not against a second
computer for the preview either". His 2026-11-04 decision does not close it: that one deleted the processor's COPIES of the kernels; here the same passes run on a software adapter (llvmpipe, WARP on
Windows), which is a device like any other (invariant 7), as review R4 proposed it.

R4 names its own gate: "measure llvmpipe on a Zen4 against the Raphael iGPU per effect. If llvmpipe is less than ~30 % of the iGPU, drop it." It has never been measured on a machine with a card, and three things have
changed since he answered:

- `export-into-surface` draws a frame into the encoder's surface only where ONE device composes ("composed on N devices" goes by upload): a second executor takes that from the card's frames unless each device has its own way;
- `device-decode-sources` takes the decode off the processor: the threads a second executor would use are freer, and only after it can they be counted;
- his complaint since (kkt-26.11.18 item 2) was of a card and a processor that stood idle: waits, answered by `render-ahead` and `ahead-kept`, not capacity.

## What Changes

- `kt-cli pass-cost` and `kt-cli export` take `--adapter software|card`: the machine's software adapter or its card, named in the output; a machine without the one asked refuses by name.
- The measurement on a machine with a card (design D2), its numbers into the design, the threshold's verdict, his row in the registry.

## Capabilities

### New Capabilities

### Modified Capabilities

- `telemetry`.

## Impact

`kt-gpu` (`context.rs`, `lib.rs` `export_engines`), `kt-cli`. No model, no format, no default moves: without the flag the devices are chosen as today.
