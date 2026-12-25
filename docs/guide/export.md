# Export and kt-cli

## Render

![The render settings](../images/render-dialog.webp)

**File → Render…** (or the render button) exports the region, or the whole project — the window
shows which, and with a region set you can choose the whole project instead.

| Setting | Values |
|---|---|
| Preset | the factory presets (named by codec, size and rate) and your own; *Save as preset*, *Delete preset*. The last settings come back at the next render |
| Codec | H.264, H.265, AV1, VP9, ProRes 422 HQ — each tries the hardware encoders first |
| Encoder | *Auto (hardware first)* or any encoder of that codec your FFmpeg can open |
| Rate | Quality (CRF/CQ 0–51, lower is better), VBR (average and maximum, Mbit/s) or CBR |
| Encoder speed | fastest, fast, balanced, slow, slowest — mapped onto the encoder's own presets |
| Keyframes, B-frames | a keyframe at least every N seconds (a scene cut may bring one earlier); 0–4 B-frames |
| Bit depth, colour | 8- or 10-bit (the profile follows); BT.601 or BT.709, limited or full range — written into the file and used for the conversion |
| Size and rate | the project's, 720p, 1080p, 1440p, 2160p, the largest source or a custom size; the project's frame rate or 24, 25, 30, 48, 50, 60 |
| Audio | AAC or Opus (with a bitrate), PCM 16/24-bit, FLAC, or none — 48 kHz stereo |
| File | MP4, MOV, MKV or WebM; the range; a title and a comment; the estimated size |

A choice your FFmpeg or the container cannot take is shown greyed with the reason. Two-pass encoding is
not offered: it needs a temporary file and a second full render, and the quality mode reaches the same
goal in one pass.

The file is named after the project, region marker and length, with the container's extension,
e.g. `kt-song-chorus-4s.mp4`. The window says how many times more pixels than the preview it will draw and, once you have played
the range, how long it will take. Before starting, it warns about missing sources and
about muted or solo tracks.

Rendering runs inside the editor through the system's libavcodec and libavformat. There
are no temporary files and no external `ffmpeg`. It uses the same composition code as
the preview, so the file contains what you saw. It can be paused.

While it runs, the render window names the encoder it opened, shows the frames, elapsed
and remaining time, the size and bitrate so far and a speed graph, and keeps a log. At the
end it gives the [loudness](#loudness) of the result and buttons to open the file, its
folder or the log. If the file already exists, it asks before replacing it. A render on a card
that also encodes (h264_vaapi, hevc_vaapi) hands its frames to the encoder without a copy through
memory.

## A frame as a picture

Right-click the preview and choose **Save frame as image**, or File › Export › **Frame as image**, or press
<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> (it saves at the size picked last). The frame under the playhead is
rendered exactly as the render renders it — not taken from the preview — at the video's full size, half of it, or
1280×720 for a 16:9 video larger than that, and saved as PNG or JPEG by the name's extension. The name is the
project's, the marker's at that frame and the frame's time, like `kt-demo-hook-00h00m03s12f.png`. Inside a
composition it is the composition's own frame. An existing file is asked about before anything is written.

**Into the bin** (the last line of the same submenu) saves the frame into a `<project> frames` folder beside the
project file and adds it to the media bin as a still card. Right-click the card › **Sync**: *Off* keeps the picture as
it was taken; *By hand* marks the card when its moment changes and offers **Update the frame**; *Automatic* renders it
again by itself once you stop working. A card placed on the timeline over its own moment cannot follow it, and says so.

## Loudness

**File → Project settings… › Audio › Loudness** sets the project's target: EBU R128, ATSC, Streaming
(−14 LUFS), Podcast or your own number, with a true-peak ceiling. While the project plays, the line under
the meters reads the program's loudness since the play started and its true peak, green near the target,
amber off it, red over the ceiling; the **M** under it mutes only what you listen to. Click the line for the
**Loudness** panel: the live meter (momentary, short-term, integrated, range, true peak, Reset), what to
measure over (the project, the region or the selection), the program stage and the tracks. **Auto-level
loudness** (the panel's top, the Edit menu) levels every audio event to the project's target plus its
track's aim — Dialogue at the target, Music −8, Effects −4, a number, or a track switched Off — and the
staged tracks and the program stage are compensated so nothing they do is lost; **Level again** re-measures
only what is new or changed since, any number of times. The program's part and yours are kept apart: a
level line stands at the heard level with a tick where the program put it, dragging it moves only your
part, the chip reads "≈−14" and your correction ("≈−14 +2"), and "Remove my correction" and "Leveled by
the program" are in the event's menu. This is not a leveler: nothing inside an event changes, nothing moves
by itself while you edit — the program's numbers are re-laid only when you ask — and your corrections stay
yours after any number of re-measurements. **Match the program** measures the whole edit and sets the stage's gain, and a limiter holds the
peaks under the ceiling, the same in the preview and in the render; a play from the start to the end at
1×, with nothing late and nothing edited, measures it too: **Use the measurement of this play**, or the
panel says why not. The
programme's loudness is one number by the standard's own definition: the delivery is judged over the
whole programme, so corrections that differ along the edit live on its events and tracks. In
**File → Render… › Audio › Normalize** a render can bring itself to the project's target or one of its own
without changing the project: it measures the sound first and says what it did. After a render
the table compares integrated loudness, true peak, range and channels with the target, and names the
places where a channel is silent or the ceiling is passed: click one to go there.

## kt-cli

`kt-cli` is the same engine without a window:

```bash
cd src
cargo run -p kt-cli -- <command> …
```

| Command | What it does |
|---|---|
| `version` | print the version |
| `ffmpeg [--probe-encoders]` | which FFmpeg was loaded and which folders were rejected and why; `--probe-encoders` opens every hardware encoder to see which work |
| `new <out.ktren>` | an empty project |
| `demo <out.ktren> [--files \| --generators]` | a demo project on synthetic sources (renders with no media at all); `--generators` draws every picture with generators, as the tour does |
| `showcase <out.ktren> --sources <dir>` | a dense montage cut from every video in a directory — the README project |
| `import <in.otio\|in.ktproj> <out.ktren>` | import OpenTimelineIO or an old Kinetren project |
| `export-otio <in.ktren> <out.otio>` | export OpenTimelineIO |
| `roundtrip <in.otio> [out.otio]` | read and write OTIO back (a check of the exchange door) |
| `render <in.ktren> <out.wav> [--allow-missing]` | render the audio |
| `export <in.ktren> <out.mp4\|.mov\|.mkv\|.webm> [encoder] [--set key=value]…` | render video and audio with the render window's settings: `--container`, `--video`, `--rate`, `--quality`, `--bitrate`, `--audio`, `--size`, `--fps`, and `--set` for any key (`keyint`, `bframes`, `speed`, `depth`, `matrix`, `range`, `maxrate`, `abitrate`, `title`, `comment`, `encoder`); the extension picks the container |
| `frame <in.ktren> <time_s> <out.png\|.jpg> [--size WxH] [--allow-missing]` | save the frame at that time as a picture, rendered as the render renders it; `--size` keeps the project's proportions |
| `trace [<dir>] loading\|loop\|during\|slow\|summary…` | read the structured trace of a run: why the preview was Loading, what ran, the slowest frames |
| `preview <in.ktren> <from_s> <to_s>` | play a range through the real player and print what was shown |
| `cache <in.ktren> [size\|prune\|clear]` | the project's cache folder |
| `probe <in.ktren> <from_s> <to_s> [--time]` | what plays in that range: effective events after morph layers, prefetch order, decode order; `--time` measures whether audio rendering keeps up with real time |

`--force` lets any command overwrite an existing file. Without it, nothing is
overwritten.

Judge speed only on a release build (`cargo build --release -p kt-cli`); the debug build
is several times slower.

## OpenTimelineIO

**File → Export ▸ OpenTimelineIO…** writes a self-contained `.otio`:

- standard schemas for everything OTIO can express;
- Kinetren's own data under `metadata["kt"]`;
- data from other programs kept untouched.

**File → Import older Kinetren project…** reads an `.otio` back into a new `.ktren`.
