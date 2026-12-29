//! Tests 166–168 — regression of R.28 playback,
//! complaints 8.1–8.4 (“the computer is noisy”, underruns grow, “the picture freezes”).
//!
//! Root cause: the wrap of the loop region tore the clip-local position of the FX clip, and
//! `ClipProcessor` treated it as a seek — a full `Freeverb::reset`,
//! re-creating the sinc resampler and a pre-roll of ≈1.25 s ON EVERY CYCLE (for a
//! region shorter than a burst — several times within one callback). The pre-roll at
//! that point read the source BEYOND the warmed window, and each of its misses
//! went into `underruns`.
//!
//! 166 — FX in the loop region: the wrap is a SEAM (the reverb rings on through the cycle),
//!       warm-up misses are not underruns;
//! 167 — a region shorter than a burst: no repeated warm-ups, no avalanche of reads;
//! 168 — a complex edit (overlaps, transitions, fades, FX, reverse): a linear run
//!       and a loop without a single underrun with an available source.

use kt_engine::{AudioFetcher, AudioRenderer, DirectFetcher, FxStateStore, RenderStats};
use kt_media::AudioBurst;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, AUDIO_SAMPLE_RATE, Tick};
use std::sync::Arc;

const CH: usize = AUDIO_CHANNELS;
const BURST: i64 = AUDIO_BURST_FRAMES as i64;

/// Fetcher over DirectFetcher: counts the accesses and can “not have” bursts
/// below `floor` — a model of a cold cache to the left of the warmed window
/// (that is exactly where the pre-roll goes after a hard_seek).
struct Probe {
    inner: DirectFetcher,
    floor: i64,
    fetches: u64,
    misses: u64,
}

impl Probe {
    fn new(pattern: AudioPattern, floor: i64) -> Probe {
        let mut inner = DirectFetcher::new(None);
        inner.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 600), pattern)));
        inner.add_source(
            MediaId(2),
            Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Sine { hz: 220.0 })),
        );
        Probe { inner, floor, fetches: 0, misses: 0 }
    }
}

impl AudioFetcher for Probe {
    fn audio_burst(&mut self, media: MediaId, idx: i64) -> Option<Arc<AudioBurst>> {
        self.fetches += 1;
        if idx < self.floor {
            self.misses += 1;
            return None;
        }
        self.inner.audio_burst(media, idx)
    }
}

fn base_project() -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    p.media.push(MediaRef::new(MediaId(2), "synth:sine"));
    p
}

fn clip(id: u64, media: u64, lane: u32, start: i64, dur: i64, src_in: i64) -> ClipEvent {
    ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Audio,
        lane,
        start: Tick::from_audio_frames(start),
        duration: Tick::from_audio_frames(dur),
        source_in: Tick::from_audio_frames(src_in),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn slowed_reverb(rate: f64, mix: f32) -> FxInstance {
    kt_model::FxInstance::plugin_with("slowed_reverb", &[rate, (mix) as f64, 60.0, 0.4, 0.7, 1.0, 0.0, 0.0, 1.0]).unwrap()
}

/// One output burst from position `at`, with the wrap across the region.
fn looped_burst(
    r: &AudioRenderer,
    f: &mut dyn AudioFetcher,
    store: &mut FxStateStore,
    region: std::ops::Range<i64>,
    at: i64,
    out: &mut [f32],
) -> RenderStats {
    r.render_looped_with(f, store, region, at, out)
}

// ---- Test 166: FX in the loop region -------------------------------------

#[test]
fn t166_loop_wrap_is_a_seam_not_a_seek() {
    kt_plugins_builtin::install();
    let mut p = base_project();
    let dur = 10 * AUDIO_SAMPLE_RATE as i64;
    let mut c = clip(1, 1, 0, 0, dur, 0);
    c.fx = vec![slowed_reverb(0.8, 0.5)];
    p.clips.push(c);
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);

    // a region of ~2 s offset from the burst boundary (the start is not aligned);
    // its length is a multiple of the burst, so that the head of the second cycle falls exactly on
    // a call boundary — otherwise there is nothing to compare its head with the first one's
    let region = {
        let s = 3 * AUDIO_SAMPLE_RATE as i64 + 137;
        s..s + 94 * BURST
    };
    // warmed exactly from the burst at which the source READ begins at the start of the region
    // (rate 0.8 → the source runs slower than the output); everything to the left is “cold”: only the
    // pre-roll goes there
    let floor = (region.start as f64 * 0.8) as i64 / BURST;
    let mut f = Probe::new(AudioPattern::Sine { hz: 440.0 }, floor);
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);

    let mut out = vec![0f32; BURST as usize * CH];
    // the first burst: a cold start — the pre-roll is legitimate and must miss
    let first = looped_burst(&r, &mut f, &mut store, region.clone(), region.start, &mut out);
    assert_eq!(first.underruns, 0, "PRE-ROLL misses are not underruns (8.1)");
    assert!(first.warmup_misses > 0, "pre-roll after a cold start must be present");
    let head_turn1 = out.clone();

    // we spin ~3 cycles; a wrap must not produce ANY new warm-up
    let span = region.end - region.start;
    let turns = 3;
    let bursts = (span * turns) / BURST;
    let mut head_turn2: Option<Vec<f32>> = None;
    let mut pos = region.start + BURST;
    let mut total = RenderStats::default();
    for i in 0..bursts {
        let s = looped_burst(&r, &mut f, &mut store, region.clone(), pos, &mut out);
        total.underruns += s.underruns;
        total.warmup_misses += s.warmup_misses;
        // a burst that lies entirely on the start of the second cycle
        let tl = region.start + (pos - region.start).rem_euclid(span);
        if head_turn2.is_none() && i > 4 && tl == region.start {
            head_turn2 = Some(out.clone());
        }
        pos += BURST;
    }
    assert_eq!(total.underruns, 0, "there must be no underruns at the wrap (8.1)");
    assert_eq!(
        total.warmup_misses, 0,
        "the wrap is a SEAM: not a single new pre-roll over {turns} lap(s) (8.2/8.4)"
    );

    // the FX state survived the wrap: the same position on the second cycle sounds
    // DIFFERENT from a cold start — the reverb rings on through the seam
    if let Some(h2) = head_turn2 {
        let diff =
            h2.iter().zip(head_turn1.iter()).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!(diff > 1e-6, "the reverb tail must survive the wrap (a seam, not a reset)");
        assert!(h2.iter().all(|s| s.is_finite() && s.abs() <= 4.0), "the seam gives no outliers");
    } else {
        panic!("over {turns} lap(s) the second lap must have started");
    }
}

// ---- Test 167: region shorter than a burst ----------------------------------

#[test]
fn t167_short_region_does_not_re_seek_every_wrap() {
    kt_plugins_builtin::install();
    let mut p = base_project();
    let dur = 4 * AUDIO_SAMPLE_RATE as i64;
    let mut c = clip(1, 1, 0, 0, dur, 0);
    c.fx = vec![slowed_reverb(1.0, 0.4)]; // without a warp, but with reverb
    p.clips.push(c);
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);

    // a region of 700 frames — SHORTER than a burst: previously each output burst
    // accounted for two hard_seeks with a pre-roll of 60187 frames
    let region = AUDIO_SAMPLE_RATE as i64..AUDIO_SAMPLE_RATE as i64 + 700;
    let floor = region.start / BURST;
    let mut f = Probe::new(AudioPattern::Sine { hz: 330.0 }, floor);
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);

    let mut out = vec![0f32; BURST as usize * CH];
    let bursts = 20i64;
    let mut total = RenderStats::default();
    let mut first_warmup = 0u64;
    let mut energy = 0f64;
    for i in 0..bursts {
        let s = looped_burst(
            &r,
            &mut f,
            &mut store,
            region.clone(),
            region.start + i * BURST,
            &mut out,
        );
        total.underruns += s.underruns;
        // the first burst is a legitimate cold pre-roll, there are no warm-ups after it
        if i == 0 {
            first_warmup = s.warmup_misses;
        } else {
            total.warmup_misses += s.warmup_misses;
        }
        energy += out.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>();
    }
    assert!(first_warmup > 0, "a cold start must warm up");
    assert_eq!(total.underruns, 0, "a short region must not give underruns (8.4)");
    assert_eq!(total.warmup_misses, 0, "there are no repeated warm-ups at the wrap");
    assert!(energy > 1.0, "playback must not degenerate into silence (8.3)");
    // An avalanche of reads: one hard_seek is ≈59 pre-roll bursts, and for 20
    // output bursts there are ~30 wraps. The real cost is a few reads per burst
    // (the region as a whole lies in two source bursts).
    assert!(
        f.fetches < 20 * bursts as u64,
        "an avalanche of source reads: {} accesses for {bursts} bursts",
        f.fetches
    );
}

// ---- Test 168: complex edit ----------------------------------------------

#[test]
fn t168_complex_montage_plays_without_underruns() {
    kt_plugins_builtin::install();
    let sr = AUDIO_SAMPLE_RATE as i64;
    let mut p = base_project();
    p.overlap_layers = true;
    // 12 clips: two tracks, overlaps, FX, reverse, different gains
    for i in 0..6i64 {
        let mut c = clip(1 + i as u64, 1 + (i % 2) as u64, 0, i * sr - i * 900, sr + 400, i * 1000);
        c.gain_db = -3.0 * (i % 3) as f32;
        if i % 2 == 0 {
            c.fx = vec![slowed_reverb(if i == 0 { 0.75 } else { 1.0 }, 0.35)];
        }
        c.reversed = i == 3;
        p.clips.push(c);
    }
    for i in 0..6i64 {
        let mut c =
            clip(10 + i as u64, 2 - (i % 2) as u64, 1, i * sr + 300, sr - 200, i * 700 + 50);
        c.gain_db = -1.5;
        p.clips.push(c);
    }
    // crossfade at the junction of a pair of clips on the second track + fade on the first clip
    p.transitions.push(TransitionEvent {
        id: TransitionId(1),
        a: None,
        b: Some(ClipId(10)),
        in_offset: Tick::ZERO,
        out_offset: Tick::from_audio_frames(2000),
        kind: TransitionKind::Crossfade,
        audio: Default::default(),
        auto: vec![],
        invert: false,
    });
    p.normalize(); // tracks fitted to the content (R.62)
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);

    let mut f = Probe::new(AudioPattern::Ramp, i64::MIN);
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);
    let mut out = vec![0f32; BURST as usize * CH];

    // 1) a linear run of the whole edit
    let end = p.clips.iter().map(|c| (c.start + c.duration).to_audio_frames()).max().unwrap();
    let mut total = RenderStats::default();
    let mut pos = 0i64;
    while pos < end {
        let s = r.render_frames_with(&mut f, &mut store, pos, &mut out);
        total.underruns += s.underruns;
        pos += BURST;
    }
    assert_eq!(total.underruns, 0, "a full edit with an available source — no underruns");

    // 2) a loop across the junction with a transition and overlaps, 3 cycles
    let region = sr + 12_000..3 * sr + 5_000;
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);
    let mut looped = RenderStats::default();
    let turns = 3;
    let bursts = ((region.end - region.start) * turns) / BURST;
    for i in 0..bursts {
        let s = looped_burst(
            &r,
            &mut f,
            &mut store,
            region.clone(),
            region.start + i * BURST,
            &mut out,
        );
        looped.underruns += s.underruns;
        if i > 0 {
            looped.warmup_misses += s.warmup_misses;
        }
    }
    assert_eq!(looped.underruns, 0, "a loop over a complex edit — no underruns (8.2)");
}

// ---- Prefetch lookahead window (item 167) ----------------------------------

#[test]
fn t167b_prefetch_lookahead_stays_inside_loop_region() {
    kt_plugins_builtin::install();
    use kt_engine::lookahead_windows;
    // cursor outside the region — a linear window
    assert_eq!(lookahead_windows(10, 100, Some((500, 900))), vec![10..110]);
    assert_eq!(lookahead_windows(10, 100, None), vec![10..110]);
    // inside the region — to the end and the wrap into the head
    assert_eq!(lookahead_windows(800, 300, Some((500, 900))), vec![800..900, 500..700]);
    // a window shorter than the remainder of the region — one range
    assert_eq!(lookahead_windows(600, 100, Some((500, 900))), vec![600..700]);
    // a window longer than a cycle — no more than a cycle (otherwise dozens of identical orders)
    assert_eq!(lookahead_windows(500, 10_000, Some((500, 900))), vec![500..900]);
    // the region's end edge is inclusive (transport semantics, item 132):
    // a cursor at the end is already the head of the next cycle
    assert_eq!(lookahead_windows(900, 100, Some((500, 900))), vec![500..600]);
}

// ---- Test 175: “black box” of playback (item 10) ------------------------

/// User: “we need to think through a clever logging system that
/// will help future agents with floating playback bugs; it must be done compactly,
/// because I can take and jump over several super-small loop regions, which could
/// produce tons of logs.”
/// Verified exactly this: a thousand events do not produce a thousand lines.
#[test]
fn t175_flight_recorder_stays_compact() {
    kt_plugins_builtin::install();
    use kt_engine::flight::{CAP, Ev, FlightRecorder, Snap};
    let f = FlightRecorder::new();

    // 1000 wraps of one loop — ONE line with a counter
    for _ in 0..1000 {
        f.push_at(0, Ev::Wrap, 48_000, 0, Snap::default());
    }
    let recs = f.records();
    assert_eq!(recs.len(), 1, "consecutive identical events are deduplicated");
    assert_eq!(recs[0].n, 1000);
    assert!(f.dump().contains("×1000"), "repeats are visible as a count: {}", f.dump());

    // jumps across DIFFERENT small regions are still limited by the ring
    for i in 0..(CAP as i64 * 4) {
        f.push_at(i as u64, Ev::Region, i * 100, i * 100 + 700, Snap::default());
    }
    assert_eq!(f.records().len(), CAP, "the ring does not grow: {} entries", f.records().len());

    // an empty snapshot is not written at all (the log is silent in silence)
    f.clear();
    f.push_snap(Snap { head_frames: 48_000, ..Default::default() });
    assert!(f.records().is_empty(), "a snapshot without a single miss is not written");
    f.push_snap(Snap { render_underruns: 3, head_frames: 48_000, ..Default::default() });
    assert_eq!(f.records().len(), 1, "a snapshot with misses is written");

    // the dump is readable by a human and contains the essence
    f.clear();
    f.push_at(0, Ev::Play, 0, 0, Snap::default());
    f.push_at(100, Ev::Region, 48_000, 96_000, Snap::default());
    f.push_at(200, Ev::Stall, 1200, 48_000, Snap::default());
    let d = f.dump();
    assert!(d.contains("PLAY"), "{d}");
    assert!(d.contains("REGION") && d.contains("1.000..2.000"), "region in seconds: {d}");
    assert!(d.contains("STALL") && d.contains("1200 ms"), "stickiness with duration: {d}");
}

// ---- Test 280: the underrun unit is one for both paths (R.43, item 289) ----------

/// The user's claim: “specifically in this place underruns broke a very long time ago,
/// we will not do a bisect.”
///
/// The bisect is not needed: this is not a regression but DIFFERENT UNITS from the very start.
/// `render_plain_clip` (a clip without FX) counted a miss in FRAMES of the body, and
/// `fill_source` (a clip with FX) — one unit per BURST miss. The same starvation gave numbers
/// that differ by `AUDIO_BURST_FRAMES` = 1024 times, and they could not be compared
/// either between events or over time.
///
/// The test asserts the CONSEQUENCE: two identical events on a fully cold source give
/// comparable numbers. Exact equality is not required — the path with FX pulls the source
/// through the warp and cuts the reads differently — but the difference must be
/// several-fold, not a thousand-fold.
#[test]
fn t280_underruns_are_counted_in_frames_on_both_paths() {
    kt_plugins_builtin::install();
    let sr = AUDIO_SAMPLE_RATE as i64;
    let span = sr / 2; // half a second of body

    let mut plain = base_project();
    plain.clips.push(clip(1, 1, 0, 0, span, 0));
    plain.validate().unwrap();

    let mut fxp = base_project();
    let mut c = clip(1, 1, 0, 0, span, 0);
    c.fx = vec![slowed_reverb(1.0, 0.0)];
    fxp.clips.push(c);
    fxp.validate().unwrap();

    // the source is unavailable ENTIRELY: floor above any burst
    let run = |p: &Project| -> u64 {
        let r = AudioRenderer::new(p);
        let mut store = FxStateStore::new();
        r.sync_fx(&mut store);
        let mut f = Probe::new(AudioPattern::Ramp, i64::MAX);
        let mut out = vec![0f32; BURST as usize * CH];
        let mut total = 0u64;
        let mut pos = 0i64;
        while pos < span {
            total += r.render_frames_with(&mut f, &mut store, pos, &mut out).underruns;
            pos += BURST;
        }
        total
    };

    let a = run(&plain);
    let b = run(&fxp);
    assert!(a > 0 && b > 0, "a fully cold source must give underruns: {a} and {b}");
    // both — in frames, so both are of the same order as the length of the body
    let (lo, hi) = (a.min(b), a.max(b));
    assert!(
        hi <= lo * 4,
        "the counter unit is the same on both paths: without FX {a}, with FX {b} \
         (before R.43 it was ~{span} against ~{}, a 1024-fold difference)",
        span / BURST
    );
    assert!(
        lo >= span as u64 / 4,
        "the counter in FRAMES: over {span} frames of the body we expect hundreds, not units — {a}/{b}"
    );
}

// ---- Tests 906–907 (pitch-loop-silence, ktprompts 26.10.18 item 7) ---------------

fn pitch(semitones: f32) -> FxInstance {
    // a plugin slot since plugin-api-stage1 (stage 3)
    kt_plugins_builtin::install();
    FxInstance::plugin_with("pitch_shift", &[semitones as f64, 0.0]).expect("a built-in plugin")
}

/// A pitched 440 Hz clip of 10 s on a project with the given pitch engine.
fn pitched(engine: PitchEngine) -> Project {
    let mut p = base_project();
    p.settings.pitch_engine = engine;
    let dur = 10 * AUDIO_SAMPLE_RATE as i64;
    let mut c = clip(1, 1, 0, 0, dur, 0);
    c.fx = vec![pitch(7.0)];
    c.fx_bypass = vec![false];
    p.clips.push(c);
    p.validate().unwrap();
    p
}

/// `frames` of looped output from the region start, in calls of `step` frames (the player's
/// bursts or odd pieces), on a warm source.
fn looped(p: &Project, region: std::ops::Range<i64>, frames: i64, step: i64) -> (Vec<f32>, RenderStats) {
    let r = AudioRenderer::new(p);
    let mut f = Probe::new(AudioPattern::Sine { hz: 440.0 }, i64::MIN);
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);
    let mut out = vec![0f32; frames as usize * CH];
    let mut total = RenderStats::default();
    let mut done = 0i64;
    let mut pos = region.start;
    while done < frames {
        let n = step.min(frames - done);
        let s = r.render_looped_with(
            &mut f,
            &mut store,
            region.clone(),
            pos,
            &mut out[done as usize * CH..(done + n) as usize * CH],
        );
        total.underruns += s.underruns;
        total.warmup_misses += s.warmup_misses;
        done += n;
        pos += n;
    }
    (out, total)
}

/// Runs of at least `min` frames below −80 dBFS on both channels, as (start, length).
fn silent_runs(buf: &[f32], min: usize) -> Vec<(usize, usize)> {
    let quiet = 1e-4f32;
    let frames = buf.len() / CH;
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for i in 0..=frames {
        let q = i < frames && buf[i * CH].abs() < quiet && buf[i * CH + 1].abs() < quiet;
        match (q, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s >= min {
                    out.push((s, i - s));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

fn rms(buf: &[f32]) -> f64 {
    (buf.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>() / buf.len().max(1) as f64).sqrt()
}

/// Test 906: a loop with pitch has no silent run after a wrap.
///
/// The owner: "the pitch audio FX has some strange buffering: on a loop a piece of silence is always
/// heard". A 1 s region aligned neither to a burst nor to the pitch hop, four laps in bursts of
/// 1 024 frames, both engines: after the first output frame no run of 64 frames below −80 dBFS,
/// and (WSOLA) every lap within 1 dB of the first.
#[test]
fn t906_loop_with_pitch_has_no_silent_run() {
    kt_plugins_builtin::install();
    let start = 2 * AUDIO_SAMPLE_RATE as i64 + 137;
    let span = AUDIO_SAMPLE_RATE as i64 + 61;
    let region = start..start + span;
    let mut problems = Vec::new();
    for engine in [PitchEngine::Wsola, PitchEngine::Vocoder] {
        let (out, _) = looped(&pitched(engine), region.clone(), 4 * span, BURST);
        // the first lap's head may carry the cold pre-roll of the look-ahead — skip it
        let runs: Vec<(usize, usize)> =
            silent_runs(&out, 64).into_iter().filter(|(s, _)| *s > 0).collect();
        if !runs.is_empty() {
            let rel: Vec<String> = runs
                .iter()
                .map(|(s, n)| format!("{n} frames at lap {} + {}", *s as i64 / span, *s as i64 % span))
                .collect();
            problems.push(format!("{engine:?}: silent runs {}", rel.join(", ")));
        }
        // the LEVEL of every lap — WSOLA only. The vocoder's level depends on the phase its
        // synthesis starts from (no vertical phase coherence between bins): measured on COLD
        // renders at twelve start positions it is 0.56 or 0.25 RMS (−6.5 dB) by position, with no
        // loop at all; a seam lands on such a phase too. That is the vocoder's own defect, kept
        // for its own change (the algorithm is out of this one's scope, design Non-Goals).
        if engine == PitchEngine::Vocoder {
            continue;
        }
        let lap = |k: i64| rms(&out[(k * span) as usize * CH..((k + 1) * span) as usize * CH]);
        let first = lap(0);
        for k in 1..4 {
            let db = 20.0 * (lap(k) / first.max(1e-12)).log10();
            if db.abs() > 1.0 {
                problems.push(format!("{engine:?}: lap {k} is {db:.1} dB from the first"));
            }
        }
    }
    assert!(problems.is_empty(), "a loop with pitch has silence: {}", problems.join("; "));
}

/// Test 907: a short loop with pitch still sounds.
///
/// The owner: "and on a small loop — total silence". Regions of 700 frames (shorter than a
/// burst), 3 000 (shorter than the look-ahead) and 6 000 (just longer): every burst carries
/// signal, no repeated warm-ups, no underruns.
#[test]
fn t907_short_loop_with_pitch_still_sounds() {
    kt_plugins_builtin::install();
    let dry = 0.5f64.sqrt() * 0.5; // the synthetic sine's RMS at half the amplitude bound
    let mut problems = Vec::new();
    for engine in [PitchEngine::Wsola, PitchEngine::Vocoder] {
        for span in [700i64, 3_000, 6_000] {
            let start = 2 * AUDIO_SAMPLE_RATE as i64 + 137;
            let (out, stats) = looped(&pitched(engine), start..start + span, 20 * BURST, BURST);
            let quiet: Vec<usize> = (1..20)
                .filter(|b| {
                    let s = &out[(b * BURST as usize) * CH..((b + 1) * BURST as usize) * CH];
                    rms(s) < 0.5 * dry
                })
                .collect();
            if !quiet.is_empty() {
                problems.push(format!(
                    "{engine:?}, region {span}: {} of 19 bursts are (near) silent {:?}",
                    quiet.len(),
                    &quiet[..quiet.len().min(6)]
                ));
            }
            if stats.underruns != 0 {
                problems.push(format!("{engine:?}, region {span}: {} underruns", stats.underruns));
            }
        }
    }
    assert!(problems.is_empty(), "a short loop with pitch is silent: {}", problems.join("; "));
}

/// A fetcher that remembers every burst read (for `wanted ⊇ read`).
struct Recorder {
    inner: Probe,
    read: std::collections::BTreeSet<i64>,
}

impl AudioFetcher for Recorder {
    fn audio_burst(&mut self, media: MediaId, idx: i64) -> Option<Arc<AudioBurst>> {
        self.read.insert(idx);
        self.inner.audio_burst(media, idx)
    }
}

/// Test 908: the looped pitch is deterministic, sliced or not, and reads only what was ordered.
#[test]
fn t908_looped_pitch_is_deterministic_and_reads_what_was_ordered() {
    kt_plugins_builtin::install();
    let start = 2 * AUDIO_SAMPLE_RATE as i64 + 137;
    let span = AUDIO_SAMPLE_RATE as i64 + 61;
    let region = start..start + span;
    let la = 4_608i64; // PITCH_LOOKAHEAD_FRAMES
    for engine in [PitchEngine::Wsola, PitchEngine::Vocoder] {
        let p = pitched(engine);
        let (a, _) = looped(&p, region.clone(), 4 * span, BURST);
        let (b, _) = looped(&p, region.clone(), 4 * span, BURST);
        assert!(a == b, "{engine:?}: two looped runs differ");
        let (c, _) = looped(&p, region.clone(), 4 * span, 333);
        assert!(a == c, "{engine:?}: bursts of 1 024 and pieces of 333 differ");

        // the first lap up to `region end − la` is the plain (non-looped) render
        let r = AudioRenderer::new(&p);
        let mut f = Probe::new(AudioPattern::Sine { hz: 440.0 }, i64::MIN);
        let mut store = FxStateStore::new();
        r.sync_fx(&mut store);
        let plain_n = span - la;
        let mut plain = vec![0f32; plain_n as usize * CH];
        let mut done = 0i64;
        while done < plain_n {
            let n = BURST.min(plain_n - done);
            r.render_frames_with(
                &mut f,
                &mut store,
                start + done,
                &mut plain[done as usize * CH..(done + n) as usize * CH],
            );
            done += n;
        }
        assert!(
            a[..plain_n as usize * CH] == plain[..],
            "{engine:?}: the first lap before the input fold is not the plain render"
        );

        // everything read is in the prefetch request for the looped window
        let r = AudioRenderer::new(&p);
        let mut rec = Recorder { inner: Probe::new(AudioPattern::Sine { hz: 440.0 }, i64::MIN), read: Default::default() };
        let mut store = FxStateStore::new();
        r.sync_fx(&mut store);
        let mut out = vec![0f32; BURST as usize * CH];
        let mut pos = region.start;
        for _ in 0..(4 * span / BURST) {
            r.render_looped_with(&mut rec, &mut store, region.clone(), pos, &mut out);
            pos += BURST;
        }
        let wanted = r.wanted_audio_bursts(region.clone());
        let pre = r.wanted_audio_bursts((region.start - 2 * AUDIO_SAMPLE_RATE as i64)..region.start);
        let has = |idx: i64| {
            wanted.iter().chain(pre.iter()).any(|(m, rg)| *m == MediaId(1) && rg.contains(&idx))
        };
        let outside: Vec<i64> = rec.read.iter().copied().filter(|i| !has(*i)).collect();
        assert!(
            outside.is_empty(),
            "{engine:?}: the looped render read bursts nobody ordered: {:?}",
            &outside[..outside.len().min(8)]
        );
    }
}


// ---- t3366 (track-stage-preroll): a sign flip pre-rolls the stages, a wrap does not ---------

/// t3366: the wrap of a loop region stays a seam for a track stage (t166's rule): three laps of a
/// region over a track delay's echo count a stage pre-roll at the seek only. A rate sign flip back
/// to forward is a reset (the player's `store.reset_all()`), and the next forward render pre-rolls
/// again — once.
#[test]
fn t3366_a_sign_flip_prerolls_the_stages_a_wrap_does_not() {
    kt_plugins_builtin::install();
    let mut p = base_project();
    p.clips = vec![clip(1, 2, 0, 0, AUDIO_SAMPLE_RATE as i64, 0)].into();
    p.ensure_tracks(LaneKind::Audio, 1);
    let id = p.track_at(LaneKind::Audio, 0).unwrap().id;
    p.track_mut(id).unwrap().fx = vec![FxInstance::plugin_with("delay", &[600.0, 0.0, 1.0, 0.0]).unwrap()];
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);
    let sec = AUDIO_SAMPLE_RATE as i64;
    let region = sec + sec / 10..sec + sec / 4; // inside the echo, past the event's end
    let len = region.end - region.start;
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut f = Probe::new(AudioPattern::Ramp, i64::MIN);
    let mut out = vec![0f32; AUDIO_BURST_FRAMES * AUDIO_CHANNELS];
    let mut prerolls = Vec::new();
    let bursts = (3 * len) / AUDIO_BURST_FRAMES as i64 + 1;
    for k in 0..bursts {
        let at = region.start + k * AUDIO_BURST_FRAMES as i64;
        let s = looped_burst(&r, &mut f, &mut store, region.clone(), at, &mut out);
        prerolls.push(s.stage_prerolls);
    }
    assert!(prerolls[0] > 0, "the seek into the echo pre-rolls the stage");
    assert!(prerolls[1..].iter().all(|&n| n == 0), "a wrap pre-rolled the stage: {prerolls:?}");
    // the player's sign flip back to forward
    store.reset_all();
    let s = looped_burst(&r, &mut f, &mut store, region.clone(), region.start + len / 2, &mut out);
    assert!(s.stage_prerolls > 0, "a flip back to forward pre-rolls");
    let s = looped_burst(&r, &mut f, &mut store, region.clone(), region.start + len / 2 + AUDIO_BURST_FRAMES as i64, &mut out);
    assert_eq!(s.stage_prerolls, 0, "once");
}
