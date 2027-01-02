# Kinetren — new feature-request prompts (draft, 2026-11-01)

Not repeated: VHS, camera ISP, datamosh, multicam, point tracker, classic and magic-wand masks, nor what R.72–R.78 and the open changes already take. Web: Resolve 20, FCP 11, Premiere/AE 26.x, Vegas 23, CapCut desktop release notes (searched 2026-11-01). Reddit threads did not surface, so "what people complain about" rests on my own knowledge. ★ = top 5.

## Editing

**1. ★ Ripple and trimming modes.** There is no ripple — after every deleted piece of an interview I drag the whole tail by hand. I want it as in Vegas: auto-ripple by a button (a track / all tracks) with a red indicator, ripple-delete, roll, slip, slide, "close all gaps on the track", and scissors over a region from the keyboard, which collapse the gap at once.
*Source: F-TL-001 (A), F-TL-002, F-TL-008, ktprompts v26.10 U9. Covered: no ripple; slip partial. Why: the edit a dialogue cutter makes dozens of times an hour.*

**2. Source monitor and three-point editing.** I want to open a source in its own monitor, set In/Out and throw a piece onto the timeline at the playhead with one key — as an insert with a shift, or over. And back: from an event jump into the same frame of the source (match frame), replace an event with another take of the same length.
*Source: no note (Vegas Trimmer, Premiere Source Monitor); next to ktprompts MW1. Covered: bin scrub only. Why: picking from long material without dragging whole files.*

**3. Cut detector.** A finished clip or a stream recording is brought in — I want "find the cuts": a run in the background, at first markers on the scene changes with a threshold; I look them over — I cut with one Undo.
*Source: no note (Resolve Scene Cut Detector, Premiere Scene Edit Detection); ktprompts N5 (MD-SAD). Covered: nothing; home is the sidecar offline-analysis pass. Why: re-editing someone else's render.*

## Audio

**4. Voice-over recording into the timeline.** I want to record voice from the microphone straight onto a track: chose the input, a countdown, punch-in over a region, each pass a separate take, then I choose the best one; the input level on the same meters.
*Source: no note; Resolve 20 voice-over palette. Covered: no input stream in the code (cpal output only). Why: narration and tutorials are recorded into the edit.*

**5. A denoiser.** Sound from a phone and a lavalier always has noise, a 50 Hz hum and clicks. I select a piece of silence — "remember the noise", remove it; separately de-hum and de-click. The analysis in the background, like the peaks; the playback does not suffer.
*Source: F-AUD-003 (candidate: spectral reducer as the offline-analysis pilot). Covered: no. Why: the most common audio rescue.*

**6. Even out the loudness of events.** Three people and music, all at different loudness. I want to select the events and "even out to −16 LUFS" or "as this one", the gain is written into the event and is visible by a badge; YouTube/podcast/broadcast templates.
*Source: F-AUD-005; Premiere Essential Sound, Resolve 20 Audio Assistant. Covered: LUFS measured at export; the spec forbids a master "normalize", event gain is the allowed place. Why: uneven speakers are the first thing viewers hear.*

**7. Several audio tracks in a file.** OBS writes the microphone and the game as separate tracks into one mkv, and only one is taken. I want to see all of them at import and put each onto its own track, and the channel layout: two lavaliers from one stereo — into two events.
*Source: F-MED-006, F-AUD-006. Covered: no; the stream number is not stored (an invariant 11 hole). Why: streamers and podcasts deliver exactly this.*

## Colour

**8. ★ Scopes.** I turn the colour by eye on an uncalibrated monitor. Waveform, RGB-parade, vectorscope, histogram and false color are needed, by the preview frame or by an event.
*Source: F-CLR-005 ("first in the colour branch"). Covered: no. Why: zero risk to invariants 7/11, every colour tool needs it.*

**9. Proper colour correction.** I want the Lift/Gamma/Gain/Offset wheels, RGB- and luma-curves, "hue versus saturation", a white-balance eyedropper and a `.cube` LUT with a strength.
*Source: F-CLR-001, F-CLR-002, F-CLR-004. Covered: ColorGrade/Duotone/Posterize only. Why: the decade-old minimum of every NLE.*

**10. Log, HDR and 10 bit.** An iPhone shoots HLG and Apple Log — with us the picture is washed out. I want the file's colour space read, one working space, and the export — 10-bit HEVC/HDR10 with tags, or an honest tone mapping into SDR.
*Source: F-CLR-008, ktprompts v26.10 FUT "HDR10". Covered: no. Why: phones shoot HDR by default.*

## Motion / compositing

**11. Stabilisation.** For handheld shaking I want "stabilise": an analysis in the background, smoothness, crop or without, a "tripod" mode. The analysis is shared with the tracker I already asked for.
*Source: F-MSK-006 (after F-MSK-005). Covered: no. Why: handheld footage is most of what people bring.*

**12. Optical flow and motion blur.** There is frame blending, but below 10–20 % the slowdown doubles the frames. Optical flow (fruc) and motion blur from the movement of the geometry and the camera are needed, as with the layers in AE, with a shutter angle.
*Source: F-SPD-003, ktprompts FUT "fruc_vulkan". Covered: frame repeat and blending (R.37). Why: speed ramps and fast moves look cheap without it; needs a decision on invariants 7/11.*

**13. Track matte.** I want an event to set the transparency of another: text as a window into the video, by luma or alpha, with an inversion and the gesture "the upper one — a stencil".
*Source: F-MSK-003 (luma matte by explicit clip reference). Covered: no; alpha waits on F-MED-003. Why: text reveals and wipes are built on mattes.*

## Titles

**14. ★ Subtitles and text-based editing.** A subtitle track is needed: SRT/VTT back and forth, a burn-in with a text style, word-by-word animation as in CapCut. Recognition — whisper from FFmpeg 8, the model downloaded by a click like FFmpeg itself; in the text panel I look for a phrase, delete words — the video is cut, the pauses and "uh" — by markers.
*Source: F-TXT-004, F-AUD-008, ktprompts N4; FCP 11 Transcribe to Captions, CapCut Auto Captions. Covered: rasteriser ready (F-TXT-001); the note rejected bundled weights, so this revises it. Why: most social video plays muted.*

## Export / delivery

**15. ★ One project — several frame formats.** I made 16:9, I also need 9:16 and a square. I want variants of the frame of one timeline: each has its own correction of the event geometry over the common one, safe-area grids, in the render "all formats at once".
*Source: no note; FCP Smart Conform, Premiere/CapCut Auto Reframe. Covered: frame rule and per-event Geometry, no per-format layer. Why: every piece also goes to Shorts/Reels/TikTok.*

**16. A render queue.** I want to throw renders into a queue (regions, formats, projects) and keep editing while they go in the background below the playback; then a list — what came out, what fell.
*Source: F-EXP-002 (internal queue). Covered: one render from the dialog. Why: delivery means several files.*

**17. Render in place.** A heavy composition I want to "freeze": render into a file next to the project, swap it in, then return the live one with one button — as Render in Place in Resolve.
*Source: no note; Vegas, Premiere Render and Replace, Resolve. Covered: reel previews have a disk tier, nothing pins an event. Why: the standard answer to a spot that will not play in real time.*

## Workflow / UI

**18. ★ Proxies.** 4K HEVC 10 bit from a phone stutters on scrubbing. I want "make a proxy" in the background, a proxy/original switch by one click, an indicator, and the render — always from the originals.
*Source: F-MED-002; half exists (`Player::replace_media`, sidecar DB, muxer). Covered: partial. Why: long-GOP 10-bit HEVC is the default phone format.*

## Collaboration / media management

**19. Relink and gather a project.** I moved the project to another disk — everything is red. I want: I point at one folder, the rest is found by name, size, hash; and "gather the project into a folder" with all the sources.
*Source: F-MED-005 (`MediaRef::path` is immutable). Covered: no. Why: every handoff breaks paths.*

**20. A review copy and the edits back.** I hand a draft to the client — a render with the timecode and the version burned in, and his edits (timecode + text, even from an email) I put back as markers with notes on the frames.
*Source: F-COL-025, F-COL-026, ktprompts U8. Covered: markers yes, text notes no. Why: client review is the loop of every paid edit, offline.*
