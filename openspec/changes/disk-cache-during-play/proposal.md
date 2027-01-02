# Proposal: disk-cache-during-play

> DESIGN (spec-engine, 2026-12-06, orch `4149fc29`). The owner's answer to Q92, kkt-26.12.06 line 7 (I2). Built by mosh-sharp after
> the H25 crash. Tests reserved t4526–t4531.

## Why

The owner (kkt-26.12.06, I2), answering "without a hardware encoder, encode the preview on the processor while the program rests?":

> "encode the preview always. and what does rest have to do with it? are you nuts? we are caching even NOT AT REST! that is the whole point!!! otherwise it
> will never build the cache in a region loop at all until the user stops!?!?!"

What the program does:
- **The disk frames tier writes only at rest.** That means not playing, no export, and 1.5 s with no input.
  - A region loop that plays never reaches the disk until the person stops.
  - The restart then composes it again: the owner's H11, "I reopen the program and there is no cache".
- **It writes only through a hardware encoder.** Without one, it writes nothing (H13).
- **The kept mix's disk tier writes only at rest too.** A long play keeps only its last 2.9 min there.

## What Changes

- **One disk writer for frames**, fed by every complete composite the preview keeps (the display's, render-ahead's, the
  prerender's). It writes the moments that pay while playing, while paused and while editing.
  - It runs on its own lowered thread.
  - Its readback is at the device's background class.
  - It holds at most two segments; when it is full, a moment is skipped, never waited for, and the next lap brings it again.
  - The display, the render thread and the device callback never wait on it.
- **The encoder cascade** gains the processor: hardware H.264, then the system FFmpeg's processor H.264 (all-intra), then its
  built-in MPEG-4 Part 2 (the export cascade's existing tail, in every libavcodec). The manifest names which encoder wrote; the key does not change.
- **The rest-time prerender stays** for moments never composed, with its input and Play gates. Those gates no longer stop the
  writer.
- **The mix tier's writer** writes kept bursts while playing too, on its own lowered thread. A long play reaches the disk whole.
- **The class walk** (design) names every other disk or offline cache and why each one does or does not fill during play.

## Capabilities

- `video-plan`: the prerender requirement is rewritten (renamed: "kept on disk as video while playing and at rest").
- `audio-render`: the mix tier writes while it plays.
- The durable mix requirement of the active change `durable-history-and-mix` is edited in place ("written as they are kept").

## Impact

- kt-engine:
  - `render_cache.rs`: the writer thread, offers from the display, render-ahead and the prerender, the skip-when-full rule;
  - `mix_disk.rs`: the writer leaves the `Background` lane for a lowered thread.
- kt-media `segment.rs`: the processor encoders in the cascade.
- kt-prio: two lowered leaves (deadline-thread-priority D6's table gains them).
- Invariants:
  - 2: the render thread only hands over;
  - 6 and 12: nothing waits on the writers;
  - rest-costs-nothing: the writers end when drained, tested;
  - 11: an encoder change is a store change, not a picture change for the export (an export never reads the store).
