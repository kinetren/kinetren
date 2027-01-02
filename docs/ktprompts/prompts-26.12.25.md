# Kinetren — new feature-request prompts (draft, 2026-12-25)

Written on the owner's word of 25.12.2026 (z8): «Besides what I listed in the feature requests — new
feature-request prompts must be composed from kt-prompts, from the already indexed foreign features of docs/features,
and also from the internet — what editors live on.» The successor of [`kkt-26.11.01-candidates.md`](kkt-26.11.01-candidates.md)
feature-request prompts must be composed from kt-prompts, from the already indexed foreign features of docs/features, and also from the
internet — what editors live on.» The successor of [`kkt-26.11.01-candidates.md`](kkt-26.11.01-candidates.md)
(same shape: the request in the person's words, the source, what covers it, why it is worth his word).

**Not repeated here.** The owner's claims z1–z8 of 25.12 — wand rework, masks, the property system, multicam,
the tracker, memory, and z8 itself (this document). The in-flight and designed changes of
[`docs/build-queue.md`](../build-queue.md). The cards that already exist — where a card covers a gap, the card is
named in the mapping below, not re-drafted. The FX catch-up is `F-FX-007`'s waves W1–W7 and is not re-listed.

**Where this came from.** (a) kt-prompts: the `*-index.md` registries (open rows of `v26.10`, `kkt-26.11.*`,
`kkt-26.12.*`) and [`docs/future-items.md`](../future-items.md) F1–F28. (b) The indexed foreign features:
the summary table of [`docs/features/README.md`](README.md) (257 cards) and `_editors.md`'s version lines.
(c) The web (searched 25–26.12.2026): Resolve 20 (2025) and 21 (06.2026) what's new, Adobe Premiere 26.x
(01.2026–), Final Cut Pro 11.2/11.3 (2025) and 12 (28.01.2026), VEGAS Pro 2026/2027 (Boris FX), CapCut desktop
2026, and the forums (digitalfaq, videohelp, Adobe Community, KVR) — links at the foot.

---

## The ranking

Value first (what a person gets), then the ground (how much of the engine already stands under it), then the
owner's tastes — flows and convenience, no feature-throwing, no AI where a physical or measured answer exists.

| № | Prompt (one line) | Draft card | Source | Ground | Cost | Wave |
|---|---|---|---|---|---|---|
| 1 | Interlaced sources: fields at decode, not combing | F-MED-012 | forums (VHS/DVD captures); no card | DECODE, sidecar | S–M | now; one decoder change |
| 2 | Voice-over recording straight into the timeline | F-AUD-015 | Resolve 20's voice-over tool; batch 26.11.01 №4 | NEW cpal input, bounded | M | after a free seat; own area |
| 3 | "What plays and is drawn here" — a point inspector | F-UI-013 | our own `kt-cli probe` (R.43) has no UI door | PROBE exists whole | S | any seat; kt-app only |
| 4 | Match a frame's colour by a sample | F-CLR-010 | FCP 12 Match Color (01.2026), Resolve | COLOR-FX (wheels/curves in flight) | M | after color-wheels/color-curves merge |
| 5 | Split music into voice/bass/drums/rest | F-AUD-016 | CapCut in-editor; Vegas users exit to UVR/MVSEP | offline-analysis pass; model by `download-library` | L | after `download-library` 2+4 |
| 6 | Choice of the sound output device | F-AUD-017 | Windows device switching pain; no card | cpal enumeration exists | S | any seat; small |
| 7 | Export without picture: WAV/FLAC/MP3 (+ a GIF loop, a PNG series) | F-EXP-013 | no card; containers verified absent | EXPORT whole (mix, muxer) | S | any seat; cheapest |
| 8 | Assemble a reel from the selection in the bin | F-TL-018 | quick-assembly flows; no card | MODEL ops + bin exist | S | any seat |
| 9 | The used pieces of a source — strips on the bin card | F-MED-013 | FCP used-range marks; no card | model + sidecar (read-only) | S–M | beside F-MED-001 |
| 10 | A built-in library of sounds and textures — by a click | F-PRJ-007 | CapCut's library is its moat | `download-library` (designed) | M + content | his decision on content first |

---

## The drafts

### 1. Interlaced sources — F-MED-012 (media/sources)

**The person's words.** «VHS and DVD digitizations in the program go in combing on every movement — nobody
separates the fields. I want: at decode the program sees the interlacing and the field order, shows it at the
source, and by default honestly separates the fields (or blends — a switch on the source: fields / blend / leave
as is). The preview and the render always from whole frames; the source's field order I remember in the index,
by hand it can be overridden.»
separates the fields. I want: at decode the program sees the interlacing and the field order, shows it at the source, and by
default honestly separates the fields (or blends — a switch on the source: fields / blend / leave as is).
The preview and the render always from whole frames; the source's field order I remember in the index, by hand it can be overridden.»

**Why.** Every digitized tape and DVD rips shows combing on a progressive monitor the whole session; the fix
today lives in external transcoders. The owner's own domain: he simulates the tape, he digitizes real ones.
**Covered.** No card; verified absent: `src/libs/kt-ffmpeg/src/` has no deinterlace filter, `export`'s design
line 419 names interlacing among what the export does NOT do, `F-EXP-006`'s note says the composite is
progressive. **Ground.** DECODE area: one decode-side filter after the decoder, the field flag into the sidecar
media table (invariant 5's offline path is not touched; invariant 11 holds — the filter is part of the key).
**Wave.** Now: one bounded decoder change, no format change, the tests in `media-index`. Cost S–M.

### 2. Voice-over recording straight into the timeline — F-AUD-015 (audio/, a recording subcategory at note time)

**The person's words.** «I want to record voice straight into the project: I chose the input, I see the level on
the same meters, I record at the playhead or into the loop (punch-in over a region), each pass its own take
beside the track; the bad ones I deleted, the best one I kept. Without an external recorder and fitting files
over the wave.»
playhead or into the loop (punch-in over a region), each pass its own take beside the track; the bad ones I deleted, the best one I
kept. Without an external recorder and fitting files over the wave.»

**Why.** Narration, tutorials and voice replacement are recorded INTO the edit; the round trip through another
program loses the moment. The batch of 26.11.01 proposed it (№4) and it is still unclaimed and uncarded; since
then Resolve 20 shipped a dedicated voice-over tool (record + monitor), the market now expects it.
**Covered.** No card; no input stream in the code — cpal today opens only the output.
**Ground.** New but bounded: one input stream (cpal input is the same crate the output uses), the takes as
ordinary audio events + files beside the project, the meters already exist. Invariants 6 and 12 keep: the input
runs in its own thread, never in the callback; at rest it costs nothing.
**Wave.** After a free seat; its own area (AUDIO + a small kt-app surface), nothing of the two current seats
touches it. Cost M.

### 3. A point inspector: what plays and is drawn here — F-UI-013 (ui/viewer)

**The person's words.** «When something "wrong" sounds or is visible at a point — now I go to the console for
`kt-cli probe`. I want the same in the window: under the playhead a list of what really plays and is drawn in
this frame — the event, the source, the effect, why it was taken (covered/muted/morph); by a click I jump to the
culprit. Like a status line, but by the point.»
I want the same in the window: under the playhead a list of what really plays and is drawn in this frame — the event, the source, the effect,
why it was taken (covered/muted/morph); by a click I jump to the culprit. Like a status line, but by the point.»

**Why.** The engine already answers the whole question — `kt-cli probe` (R.43: effective events after morpher
layers, the prefetch order, the build cost) — but a person in the GUI has no door to it. This is the owner's
own complaint class («the sound here is from another event») and his taste: no new engine, one surface over the truth.
**Covered.** No card; the status line says what IS under the cursor of a widget, not what plays at a tick.
**Ground.** Whole: the probe's logic lives in kt-engine/kt-cli; the UI lists its output for the playhead's
tick. Invariant 12: read-only, repaint only with the playhead moving.
**Wave.** Any free seat; kt-app only. Cost S.

### 4. Match a frame's colour by a sample — F-CLR-010 (color/grading)

**The person's words.** «I shot with one phone in two rooms — the colour jumps between the frames. I select the
sample frame, then the other events — "match by the sample": the program itself takes the difference into the
wheels/curves and writes it as ordinary correction, which I then edit by hand.»
sample frame, then the other events — "match by the sample": the program itself takes the difference into the wheels/curves and writes it
as ordinary correction, which I then edit by hand.»

**Why.** Mixed cameras and mixed rooms are the everyday colour problem; every core editor answers it (FCP 12's
Match Color of January 2026, Resolve's Color Match on the Primaries, Premiere's auto-match). The assist must
land as ORDINARY editable correction, not a black box — the owner's rule on algorithms: they set, he corrects
(the loudness decisions of kkt-26.12.09 K4).
**Covered.** No card (the colour branch stops at F-CLR-009); wheels and curves are in flight
(`color-wheels`, `color-curves`) — this rides on them.
**Ground.** The measurement is a histogram/statistics pass per event (the offline-analysis pass of the first
wave's conclusion), the result written as the wheels'/curves' own parameters. Invariant 11 holds: the match is
deterministic arithmetic, no model.
**Wave.** After `color-wheels`/`color-curves` merge — their parameters are what the match writes. Cost M.

### 5. Split music into voice/bass/drums/rest — F-AUD-016 (audio/processing)

**The person's words.** «For a rework I need a foreign track without voice — or voice without music. Now I go off
to the splitter sites and pull the files back. I want it in the program: right click on the music — "split" —
four events (voice, bass, drums, rest), each edited and muted separately. The model downloads by a click, like
FFmpeg itself; the split is computed in the background, the playback does not wait.»
to the splitter sites and pull the files back. I want it in the program: right click on the music — "split" — four events
(voice, bass, drums, rest), each edited and muted separately. The model downloads by a click, like FFmpeg itself;
the split is computed in the background, the playback does not wait.»

**Why.** CapCut keeps its crowd partly by doing this in-editor; Vegas has nothing native and its users exit to
UVR/MVSEP and reimport (the forums' standard advice). ACID Pro ships "Stem Maker"; iZotope RX sells "Music 4
Stems". The owner already accepted a downloaded model for whisper (`v26.10` N4) — the same door, one model more.
**Covered.** No card.
**Ground.** The offline-analysis pass writes four audio events linked to the source (the sidecar is where the
first wave said all background passes live); determinism: the model's inference on CPU is fixed for a stored
model version, the version rides the sidecar row (invariant 11's "stored reference" form); `download-library`
carries the model by click.
**Wave.** After `download-library` stages 2+4 (the door must exist). Cost L.

### 6. Choice of the sound output device — F-AUD-017 (resilience/environment)

**The person's words.** «Windows itself jumps to HDMI or to headphones — the program silently plays somewhere
else, and I think the sound is gone. I want a choice of the output device in the settings and a label in the
panel of where it plays now; if the device is gone — say so and go to what there is.»
else, and I think the sound is gone. I want a choice of the output device in the settings and a label in the panel of where it plays
now; if the device is gone — say so and go to what there is.»

**Why.** The most mundane Windows audio pain; every editor has a device picker (Vegas/Premiere/Resolve all do).
The program today opens cpal's default device silently (`transport` opens the output on the first Play).
**Covered.** No card; `F-RES-006` is about drivers' presence, not the choice.
**Ground.** cpal enumerates hosts and devices already; the choice is one setting read when the output thread
opens the device (invariant 6's own thread) plus one line in the performance panel. A missing device already
has the silence-not-stop path.
**Wave.** Any free seat; TRANSPORT's edge only. Cost S.

### 7. Export without picture: WAV/FLAC/MP3 — and a GIF loop, a PNG series, in the same window — F-EXP-013 (export/presets)

**The person's words.** «Often only the sound is needed: to listen to the mix draft on the road, to hand the
sound to a translator or a sound editor. I want in the render "without picture": WAV/FLAC/MP3. And beside it —
a GIF loop for the web and a PNG series by frames, in the same window and with the same presets.»
sound to a translator or a sound editor. I want in the render "without picture": WAV/FLAC/MP3. And beside it — a GIF loop for the web and a PNG series
by frames, in the same window and with the same presets.»

**Why.** The mix exists as a first-class thing (invariant 2's final mix; the loudness report measures it), but
it cannot leave without a picture. GIF loops and frame sequences are the small forms people keep another
program open for. All three are the same door: one more branch of the muxer's format row.
**Covered.** No card; verified: `Container` is Mp4/Mov/Mkv/Webm only, `VideoCodec` has no "none", no GIF
encoder in `kt-ffmpeg` (`src/libs/kt-ffmpeg/src/format.rs`). `F-EXP-006` (done) froze the current forms — this
extends them by his word.
**Ground.** EXPORT whole: the audio path and the encoder cascade exist; audio-only drops the video stream; the
loudness report applies unchanged.
**Wave.** Any free seat; the cheapest row of this list. Cost S.

### 8. Assemble a reel from the selection in the bin — F-TL-018 (timeline/assembly)

**The person's words.** «The reel is split into parts — "part 1", "part 2"… — or the footage lies in name
order. I select in the bin in the needed order — "assemble the reel": the pieces lie in a row onto the track in
this order; further I cut as usual. By a button — and not to drag every file by hand.»
order. I select in the bin in the needed order — "assemble the reel": the pieces lie in a row onto the track in this order; further I cut
as usual. By a button — and not to drag every file by hand.»

**Why.** The first minute of any assembly edit is exactly this gesture; CapCut and the slideshow flows of every
editor answer it, Vegas answers it with multi-select drag (which loses order on small screens). Kinetren has
the bin, the drag-from-moment, the order of a multi-drop — but no "lay the selection as a tape" command.
**Covered.** No card (`F-TL-004`/`F-TL-011` are about nests, not assembly).
**Ground.** MODEL ops only: one command builds `Move`-sized events in sequence; the bin's sort order and
multi-select exist (the bin cards are merged into groups and selected already). Undo is one step.
**Wave.** Any free seat; a small branch beside TIMELINE-UI work that does not write `ops.rs` the same day.
Cost S.

### 9. The used pieces of a source — strips on the bin card — F-MED-013 (media/organization)

**The person's words.** «I do not want to take the same moment twice and do not remember what I already took. On
the source's card in the bin let the strips of the used pieces be visible: where the source already lies on the
timeline. I hover — I see into which events; a click — a jump there.»
the source's card in the bin let the strips of the used pieces be visible: where the source already lies on the timeline. I hover — I see into which events;
a click — a jump there.»

**Why.** FCP marks used ranges on bin clips; for anyone cutting interviews or long tapes this is the map of
what is spent. Today the answer lives only in a person's memory or a `kt-cli probe`.
**Covered.** No card; `F-MED-008`/`F-MED-009` (done) connect a bin card to ONE moment — this shows ALL
moments.
**Ground.** Read-only over existing truth: the model already knows every event's source and `source_in`/len;
the sidecar caches the computed ranges per media id, invalidated by the project revision (the caches-allowed
rule: keyed by what determines the result). No engine work at all.
**Wave.** Beside `F-MED-001`'s bin work (same surface, different data). Cost S–M.

### 10. A built-in library of sounds and textures — by a click — F-PRJ-007 (project/structure, next to F-PRJ-004)

**The person's words.** «In CapCut people live by the library: sounds, transitions, textures — took it and put
it. I want my own: free sounds and textures download by a click into a common store (as FFmpeg itself is
downloaded), lie in the bin with a search. What to put into the store — I decide myself; the program gives only
the door and the shelf.»
it. I want my own: free sounds and textures download by a click into a common store (as FFmpeg itself is downloaded), lie in the bin with a search.
What to put into the store — I decide myself; the program gives only the door and the shelf.»

**Why.** The library is CapCut's moat and FCP ships a large SFX set for the same reason. Kinetren's door is
already designed — `download-library` (his F24: «everything that downloads — in the form of a library») — but the CONTENT
decision (what a free, licensable set holds) is not made anywhere, and it is his word to give.
**Covered.** The DOOR is carded (`download-library`, designed; `F-PRJ-004` user storage) — this prompt asks
only about the content and the bin surface.
**Ground.** `download-library` stages 1–4 stand under it; the bin renders any folder of media already.
**Wave.** His decision on content first; then it rides `download-library`'s stages. Cost M + the content work.

---

## The market's 2025–2026 currents, mapped to cards we already have

What the foreign editors shipped or what their users praise and miss — and the card (or the claimed work)
that answers it. Nothing here needs a new prompt.

| The current | Who shipped it | Our card / change |
|---|---|---|
| Beat detection and cutting video to music | Resolve 20 (AI Beat Detector, Music Editor), FCP 12 (⌥B beat marks) | `edit-analysis` (designed: beats, find moments); F-FX-007's W4 |
| Transcript search and captions from speech | FCP 12 (Transcript Search, Generate Captions), Resolve 20 (AI subtitles), Premiere | `subtitles-and-text-editing` (designed, ★14); whisper = `v26.10` N4 |
| Content search in the bins ("find the shot where…") | Resolve 21 IntelliSearch, FCP 12 Visual Search, Premiere Media Intelligence | `edit-analysis` stage B (faces) + F-MED-001 |
| Voice isolation / speech cleanup | FCP 11.2+ (Voice Isolation), Premiere Enhance Speech, Resolve AI Dialogue Manager | F-AUD-003 (candidate; the offline-analysis pilot) |
| Auto-reframe to vertical | Premiere (matured), CapCut, FCP auto-crop | `frame-format-variants` (designed, A17) |
| AI masking, rotoscoping, object masks | Premiere 26 Object Masks, FCP 12, VEGAS 2027 | **claimed** (z of 25.12: masks, tracker; `point-tracker`, `pro-keyer` designed) |
| Auto multicam by who speaks | Resolve 20 SmartSwitch | **claimed** (`multicam` designed, ★) |
| Colour management and HDR lines | VEGAS 2027's new system, Premiere, Resolve | F-CLR-008 (researched), `hdr-sources-to-sdr` (in flight) |
| Adjustment layers as an everyday tool | CapCut 2026 tutorials lead with them | the morpher cards F-MPH-001…008; F-MPH-007 is the deliberate divergence |
| Keyframe graph over the timeline | Resolve 20's curve view and drawer | F-AUT-003 (researched), F-AUT-001 (candidate) |
| Overview/dual timeline and ruler | CapCut 2026 (dual timelines), Resolve Cut page | F-TL-009 (candidate) |
| Scopes in a prosumer editor | CapCut 2026 added an "oscilloscope" | F-CLR-005 (candidate; `scopes` in flight) |
| Foreign effect packs as the funnel | VEGAS 2026 ships Continuum; Premiere 26.2 adds Film Impact sets | F-EXT-001/F-EXT-003 (hosts, accepted), `wasm-plugin-host` before `openfx-host` |
| Render reuse and faster renders | VEGAS 2027 "faster renders" | `cached-final-render` (in flight), F-EXP-008 done |
| Generative/AI footage (EditPilot, Dreamina, generative extend) | CapCut 2.0, Premiere | rejected domain: F-FX-007's AI row (invariant 11's CPU reference and byte-for-byte sound) |
| Photo stills as a first-class page | Resolve 21 Photo page | F-MED-003 (in progress: images, sequences, alpha) |
| VFR phone/screen recordings drifting | the forums' eternal advice: HandBrake to CFR | F-SPD-005 (researched: frame conform; VFR is its main special case) |
| Interlaced VHS/DVD captures in combing | digitalfaq/videohelp threads (the sources of draft 1) | **no card — draft 1 above** |
| Half-speed review, shuttle keys | FCP 11.3 (Play Half Speed Forward) | F-TL-003 (candidate: JKL, dynamic trim) |
| Silence and filler removal | CapCut, Premiere text-based editing | `pause-detection` (designed, N4) + subtitles' text cutting |
| Save-state backups on every save | Kdenlive 26.08 (the reference of `_editors.md`) | F-RES-001 done (autosave and versions) |
| Burn-in timecode for review copies | Premiere, Frame.io flows | F-COL-025 (candidate), batch 26.11.01 №20 |

## Still open from the batch of 26.11.01 — no card, no claim, unchanged

Two drafted requests of the previous batch never got a card and were not claimed; they stay open as written
there (the texts are not repeated):

- **№2 — Source monitor and three-point editing** (In/Out in a source view, insert/overwrite at the playhead,
  match frame, replace with a take of the same length). Still nothing in the model for a source view's edit.
- **№17 — Render in place** (bake a heavy part to a file beside the project and swap it, with a way back).
  `cached-final-render` (in flight) is adjacent but transparent — the explicit person's bake is still uncarded.

The batch's other rows are now covered: №1 ripple done (`ripple-and-trim-modes`), №3 scene cuts →
`edit-analysis`, №5 → F-AUD-003, №6 → `program-loudness-levels` (in flight), №7 → F-MED-006/F-AUD-006,
№8 → `scopes` (in flight), №9 → `color-wheels`/`color-curves` (in flight), №10 → `hdr-sources-to-sdr`,
№11 → F-MSK-006, №12 → F-SPD-003 + future F5, №13 → F-MSK-003, №14 → `subtitles-and-text-editing`,
№15 → `frame-format-variants`, №16 → F-EXP-002, №18 → F-MED-002, №19 → F-MED-005, №20 → F-COL-025/026.

## Sources (the web, read 25–26.12.2026)

- Blackmagic, Resolve what's new (20 and 21): https://www.blackmagicdesign.com/products/davinciresolve/whatsnew
  and the New Features Guide https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_20_New_Features_Guide.pdf
- Premiere 26.x what's new and release notes: https://helpx.adobe.com/premiere/desktop/whats-new/whats-new.html ,
  https://helpx.adobe.com/premiere/desktop/whats-new/release-notes.html ; 26.0 overview:
  https://www.newsshooter.com/2026/01/20/whats-new-in-adobe-premiere-pro-26-0
- Final Cut Pro 12 (January 2026) — Match Color, Transcript Search, Visual Search, Beat Detection: Apple's
  release notes at https://support.apple.com/en-us/102825 (read by the search's summary; the anchor not opened
  directly), Larry Jordan/Ripple Training coverage by the same search
- VEGAS Pro 2026/2027 under Boris FX (color management, AI masking, auto-captions, Continuum pack):
  https://borisfx.com/news/vegas-pro-2027-more-creativity-less-effort-2
- CapCut desktop 2026 (2.0, EditPilot; August 2026: dual timelines, ruler, "oscilloscope"):
  https://www.capcut.com/tools/desktop-video-editor
- Interlaced captures' combing (the person's pain of draft 1):
  https://www.digitalfaq.com/forum/video-restore/6380-deinterlacing-combing-vhs.html ,
  https://forum.videohelp.com/threads/381452-Interlacing-issue-and-restoration-on-VHS-capture ,
  https://community.adobe.com/questions-729/interlace-artifacts-in-a-vhs-capture-1405323
- Stems: nothing native in Vegas — its users exit to UVR/MVSEP (r/mashups threads by the search); MAGIX put
  "Stem Maker 2" into ACID Pro 10, not Vegas: https://www.kvraudio.com/news/magix-releases-acid-pro-10---stem-maker-2-audio-source-separation-tool-acid-morph-pads-and-melodyne-essential-47854
- Reddit quote hunts of 25–26.12 returned rate-limit errors twice; where a live quote is therefore missing, the
  claim above rests on the search's summary and says so. NO QUOTES marks are owed in the notes themselves when
  a card opens.
