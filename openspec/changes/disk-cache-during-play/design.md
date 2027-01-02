# Design: disk-cache-during-play

## Context

- render-cache-disk and render-cache-codec built the disk frames tier as a prerender **at rest**: not playing, no export, 1.5 s
  with no input.
- Their requirement says why. In kkt-26.11.17 S5 the owner chose a slow-region prerender "On its own in the background", his one exception to "the
  program at rest costs nothing". In U4 he refused a processor codec ("I hardly believe ffv1 is hardware accelerated").
- durable-history-and-mix D11 wrote the kept mix's blocks at rest on the `mix-disk` lane. That lane is `Background`, which a play
  pauses.
- cache-graphs D4 asked what a machine with no hardware encoder should do (Q92). The owner answered with more than the question
  (kkt-26.12.06 I2):
  - encode always;
  - cache NOT only at rest;
  - otherwise a region loop never builds its cache until the person stops.

## The class (owner's rule: a problem is a class)

**The mechanism: a cache that the play itself produces, but that reaches the disk only when the play stops.** In a region loop,
the person's commonest way of working, it never does. Every cache tier walked:

| Tier | Produced by the play? | Written today | Must fill during play? | Why |
|---|---|---|---|---|
| Disk frames (`results/…/frames`) | yes: the display and render-ahead compose and keep each moment | at rest only, hardware encoder only | **yes** (D1, D2) | the owner's I2; H11 and H13 are this |
| Disk mix (`mix/`) | yes: the render thread keeps the final mix per burst | at rest, `Background` lane; pending bound 2.9 min | **yes** (D3) | a long play kept only its tail; a crash or kill during play lost all |
| Memory kept composites, kept mix | yes | during play already | — | already so |
| Rest-time prerender (composing moments never played) | no: it composes what the play did not | at rest, input-gated | **no** — stays at rest | it adds device and decode work the person did not ask for; its gates stay, and it now only feeds the writer |
| Reel previews (strips, envelopes; `reels/`) | no: an offline render of the reel's inside, not the frame the play shows | `Visible`, paused while playing | **no** | its decodes and device work compete with the play for what the play needs, and it serves the timeline's look, not the play. Unchanged |
| Media index (thumbs, peaks, packets, loudness) | no: built from the sources by the index lane | `Background`/`Visible`, paused while playing | **no** | not produced by the play. A file imported during a play shows its waveform after the stop. Said here so nobody takes it for this defect |
| Source copies (proxies) | no: a transcode job of its own | `Background` copy job | **no** | a heavy encode of a whole source, unrelated to what plays |
| Stream history (Datamosh's walk) | — | not stored (the owner withdrew it: "Only final frames") | — | his decision stands: final frames only |
| Compiled pipelines' disk tier | at compile, whenever it happens | at compile | — | already independent of rest |
| The trace | yes | during play already | — | — |

So two tiers change: frames and mix. The others keep their pause, each for a reason that is not "the play is running".

## Decisions

### D1. One disk writer for frames, fed by everything the preview keeps

- **Who offers.** Every complete composite the preview keeps is offered to ONE writer:
  - the display's compose while playing or paused;
  - the render-ahead producer;
  - the rest-time prerender.
  The offer is the moment's durable key plus a handle to the kept composite on the display's executor. No copy is made at the offer.
- **Which moments it takes.** Every moment the preview kept: what the bars draw bright is written (ruling of 2026-12-06 on
  mosh-sharp's `ad9c07c6`, which replaces the "pays" rule of this decision's first text).
  - The owner's H11 (kkt-26.12.05): he played a region of a saved project, reopened, and "there is no cache". His I2: "encode
    the preview always … caching even NOT AT REST". A played range of light material is the H11 case itself; a rule that skips
    it brings H11 back (built, the restart drew 0.1 s of a two-second loop's picture).
  - Invariant 4 says the same from the other side: what the bars draw bright plays without work, after a restart too.
  - "Pays" stays only where the tier itself would compose: the rest-time scan of moments nobody played keeps today's heavy
    rule. A kept moment costs no compose, only its readback and its encode on the lowered writer.
  - The store's bound (`cap`, LRU) is what limits it, as for every tier; the live `reopen_cache` checks the picture
    (`after[0] >= before[0] * 0.95`) as well as the sound.
- **Thread and priority.**
  - The encode runs on a thread of its own, a lowered leaf (deadline-thread-priority: a new thread inherits nice, so a lowered
    thread must create no other; and an unprivileged thread cannot raise its priority back, so one thread cannot lower itself
    only around the encode).
  - So the tier has two threads (ruling of 2026-12-06): `render-cache` at normal priority keeps the prerender's composing and
    is the one that opens the store's segment readers, which serve the display; `render-cache-write`, lowered, takes the
    offers, reads each kept composite back and feeds the muxer. Neither waits on the other except through the bounded offers.
  - Its readback and conversion run at the device arbiter's class `background`, so a now-frame always goes first. On a hardware
    path it hands over by surface (t4133).
- **Back-pressure.** It holds at most two segments' worth of frames.
  - A moment offered while it is full is **skipped**, never waited for.
  - A loop offers it again on the next lap, and the prerender offers it at rest.
  - The display, the render thread and the device callback never wait on it. Neither invariant 6 nor 12 may feel it.
- **Segments.** Consecutive moments form one segment. A loop's wrap or a gap ends the segment, as `SEGMENT_FRAMES` and the run
  rules do today (t3600, t3601).
- **Rest.** With nothing left to write the writer ends its work and wakes for nothing (rest-costs-nothing, t4529).

### D2. The encoder cascade gains the processor

- **The order.**
  1. hardware H.264 (VAAPI, NVENC, QSV, AMF), as today, with its real open check;
  2. the system FFmpeg's processor H.264 (`libx264` when the build has it: ultrafast, all-intra, the same quality class);
  3. FFmpeg's built-in `mpeg4` (all-intra, a fixed quantiser 2). It is always in libavcodec, so a machine that plays video can
     always write. (The first text named MJPEG; `mpeg4` is the export cascade's existing tail and equally built in, so the
     cascade stays one list: ruling of 2026-12-06.)
- **What does not change.**
  - The manifest names the encoder.
  - The durable key does not change: it names the picture, not the codec.
  - The reader is libav's, for any of them.
- **The cost** goes on the writer's lowered thread, and cache-graphs' V-enc series shows it.
- **Measured before archive:** on the heavy showcase in a region loop on a release build, with the writer on (processor encoder
  forced) and off:
  - the callback underruns, V-fps and V-skipped;
  - the device's busy share.

  The writer must not raise underruns, and V-fps must stay within the run-to-run spread. If a low-core machine shows otherwise,
  the writer's share is limited (one segment held instead of two, and a pause while the ring is low), not removed.
- **Measured (2026-12-06, release, `kt-cli preview heavy.ktren 20 22 --cold --loop 20`, footage in /dev/shm).** The
  heavy showcase of the showcase fixtures (605 events, Slowed, VHS Tape, Camera ISP) in a 2 s region loop, 1920×1080. The
  machine has no GPU: its device is llvmpipe on 32 cores, 377 ms a frame, the process holds 20–25 cores. The writer
  takes the processor encoder there (libx264), so the measurement is the worst case: the writer's encode and the
  composite compete for the same cores.

  | run | writer | V-fps | V-skipped | callback underruns | written while playing |
  |---|---|---|---|---|---|
  | 1 | off | 2.4 | 29 | 0 | — |
  | 1 | on | 1.8 | 90 | 0 | 12 of 12 kept |
  | 2 | off | 2.9 | 38 | 0 | — |
  | 2 | on | 4.9 | 94 | 0 | 26 |

  - No underrun in any run: the sound is not touched.
  - V-fps stays within the run-to-run spread (1.8–4.9; the second writer-on run shows the restored moments).
  - V-skipped is higher with the writer on in both runs (90 and 94 against 29 and 38). The number is a count of grid
    frames passed over, and both writer-on runs also showed more frames, so this alone does not show a cost. A machine
    with a GPU, where the composite does not hold the processor, is the case that would show it cleanly.
  - The device's busy share is not separable here: on llvmpipe the device IS the processor.

  The writer's share is not limited: no underrun and no V-fps loss beyond the spread.
- **Why the owner's U4 does not stand in the way.** U4 refused a processor codec in place of the hardware one. I2 asks for the
  processor exactly where no hardware one opens.

### D3. The mix writer writes while playing

- **Thread.** `mix_disk` leaves the `Background` lane, which a play pauses, for its own lowered leaf thread.
- **What it writes.** Kept bursts as they are kept, in 64-burst blocks: guard manifest, then samples, then manifest, as before.
  It writes raw f32 at 23 MB a minute and encodes nothing.
- **What stays.** The pending bound stays as back-pressure. The render thread only hands bursts over (invariant 2) and never
  waits.
- A five-minute play now reaches the disk whole (t4527). Before, it was its last 2.9 min.

### D4. The rest-time prerender stays, and only composes

- It still composes moments never composed (heavy and their unmeasured neighbours, the loop first), with its gates: input within
  1.5 s, Play, an export, the close.
- It hands what it composed to the writer. Its gates stop its composing, not the writer.

### D5. What is said

- The trace records each write as today, with its encoder, plus a `during play` flag, and `trace cache` counts the moments written
  while playing.
- The Persistent cache control says "writing" while the writer has work, and names a processor encoder (cache-graphs D3).
- The guide's cache paragraph says the cache is written while playing.

## Rejected

- **Composing extra moments during play to write them.** That is the prerender's job at rest. During play only what the play
  already composed is written.
- **A lossless or raw store to save the encoder's processor time.** U4 refused raw. And during play a raw 360p frame is about
  0.35 MB against about 95 KB encoded, so the disk itself would take the bandwidth.
- **Waiting for room in the writer.** A full writer skips. A loop brings the moment again, and the display may never wait.

## Tests (reserved t4526–t4531)

- **t4526.** The prerender's gates stop composing but not the writer: a heavy loop played three laps with input throughout is on
  disk after its laps. The writer skipped while full and wrote on a later lap, and the display never waited.
- **t4527.** A five-minute mix play reaches the disk whole, and the render thread never waited.
- **t4528.** The cascade:
  - no hardware encoder → processor H.264, or `mpeg4` where FFmpeg has no H.264 encoder;
  - the fake driver → hardware;
  - each reads back within its codec's tolerance;
  - the key is the same across encoders.

  This extends t2986.
- **t4529.** The writers rest when drained: no run and no wake after the last write. A live idle check on the heavy showcase.
- **t4530.** What is taken (ruling of 2026-12-06):
  - a light moment over a light source that the play kept is written;
  - the rest-time scan composes only moments over the heavy rule;
  - the encode runs on `render-cache-write`, lowered, and the segment readers are not its children (t4174's walk names it).
- **t4531.** Spare. t2988 (live `render_cache`) is rewritten: written while playing, closed while playing, restored after the
  restart.
