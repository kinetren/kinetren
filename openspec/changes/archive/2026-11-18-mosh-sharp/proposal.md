## Why

The owner's list `kkt-26.11.18b` (his answer of 18.11.2026 to found-defects 734):

- **U1** — "at 144p the breaks come out beautiful but they are mushy — is there a way to make them not mushy?
  … not to turn on pixelation but for the calculation itself to be that clever so it turns into the project's
  resolution if I want". At a low encoded height Datamosh's break has the look he wants (a coarse block
  grid moving as one) but its picture is the codec's 144-line picture stretched over the frame.
- **U2** — "yes - here one should of course somehow account for the project's preview settings so there is less work to do".
  Row 734: the effects in front of a Datamosh (his Camera ISP) run at the codec's size; with a codec coding
  more lines than the 640×360 preview a history position cost 59 ms of his iGPU against ~14 ms at 360p.

## What Changes

- Datamosh gets an opt-in structural row `sharp` (off by default). On, the codec still runs at `lines`
  and decides the break there (the GOP and every breakage, the block grid, the motion vectors, which blocks
  are coded); a CARRIER decoder executes those decisions at the layer's size: each block of the codec grid
  is the same part of the large picture, its vector scaled by the size ratio, and a coded block adds the
  full-size residual of the same prediction (the source frame minus the previous source frame moved by the
  block's own vector). An intact stream reproduces the source; every difference is a break.
- The stream's INPUT size (the frames the host decodes and the slots in front of the stage run at) follows
  the layer's size: the layer's size with `sharp`; otherwise the codec's size, but never above the
  layer's. In the preview the layer's size is the preview's, in an export the project's. The codec
  resamples its input to `lines` when the two differ; with the input at the codec's size the bytes are
  the former ones.
- The paired sound needs no change: `sharp` moves no node of the stream's schedule.

## Capabilities

### New Capabilities

### Modified Capabilities
- `video-fx`: Datamosh's carrier (`sharp`); the stream's input size follows the layer's size.

## Impact

`kt-plugin-api` `stream.rs` (`StreamKernel::carried`, `stream::coded_size`); `fx-video-codec` (`mosh.rs`,
`walk.rs`, `codec.rs`, `lib.rs`, shaders `resample`, `coded`, `carry`); `kt-engine` `video_stream.rs`
(`stream_quality`); kt-app catalogs (the row's name). File format: a new row omitted at its default.
