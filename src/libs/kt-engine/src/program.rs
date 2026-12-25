//! The program stage in the engine (loudness-norms D3): what the document's stage asks of the kernel
//! (`kt_fx::audio::program`), its life in the player's render loop, and the fingerprint of what is heard.
//!
//! It stands at the OUTPUT, after the kept mix: its gain never enters `scene_hash`, so a change of it
//! drops no kept burst. It is fed the mix `LOOKAHEAD` frames ahead.

use crate::export::render_raw_audio_range;
use kt_fx::audio::loudness::{Loudness, LoudnessMeter};
use kt_fx::audio::program::{LOOKAHEAD, Params, Stage};
use kt_media::MediaSource;
use kt_model::{ClipEvent, ClipId, ClipKind, MediaId, PROGRAM_GAIN_DB, ProgramMeasured, ProgramStage, Project};
use kt_time::{AUDIO_CHANNELS, Tick};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The stage's parameters of `p`; `None` — no stage: the output is the mix, byte for byte.
pub fn params(p: &Project) -> Option<Params> {
    p.program.map(|g| Params {
        // the stage plays the computed part + the person's trim, held in PROGRAM_GAIN_DB (D13)
        gain_db: (g.trim_db + g.measured.map(|m| m.gain_db).unwrap_or(0.0)).clamp(
            -*kt_model::PROGRAM_GAIN_DB.end(),
            *kt_model::PROGRAM_GAIN_DB.start(),
        ),
        ceiling_dbtp: p.loudness.ceiling_dbtp,
    })
}

/// The stage in a play: made when the document gets one, kept as a plain delay when it is taken away
/// while it sounds (until the next seek: the head does not jump by the look-ahead).
#[derive(Default)]
pub(crate) struct PlayStage {
    stage: Option<Stage>,
    /// What the document asks; `None` with a `stage` — leaving.
    asked: Option<Params>,
    primed: bool,
}

impl PlayStage {
    pub fn new(p: Option<Params>) -> PlayStage {
        PlayStage { stage: p.map(Stage::new), asked: p, primed: false }
    }

    /// A new build's parameters.
    pub fn ask(&mut self, p: Option<Params>) {
        if p == self.asked {
            return;
        }
        self.asked = p;
        match (&mut self.stage, p) {
            (Some(s), p) => s.set(p.unwrap_or(Params::PASS)),
            (None, Some(p)) => {
                self.stage = Some(Stage::new(p));
                self.primed = false;
            }
            (None, None) => {}
        }
    }

    /// A seek, a change of direction, a loop armed or disarmed: the signal starts anew.
    pub fn reset(&mut self) {
        self.primed = false;
        match (self.asked, &mut self.stage) {
            (None, s) => *s = None,
            (Some(_), Some(s)) => s.reset(),
            (Some(_), None) => {}
        }
    }

    /// Frames the mix is read ahead of the head in a forward play.
    pub fn lead(&self) -> i64 {
        if self.stage.is_some() { LOOKAHEAD as i64 } else { 0 }
    }

    pub fn wants_prime(&self) -> bool {
        self.stage.is_some() && !self.primed
    }

    pub fn prime(&mut self, ahead: &[f32; LOOKAHEAD * AUDIO_CHANNELS]) {
        if let Some(s) = &mut self.stage {
            s.prime(ahead);
        }
        self.primed = true;
    }

    /// The forward chunk, in place; the deepest reduction in hundredths of a decibel.
    pub fn process(&mut self, chunk: &mut [f32]) -> u32 {
        let Some(s) = &mut self.stage else { return 0 };
        s.process(chunk);
        (s.take_deepest_db() * 100.0) as u32
    }

    /// Without the look-ahead (reverse): the gain and a clamp.
    pub fn clamp(&self, chunk: &mut [f32]) {
        if let Some(p) = &self.asked {
            p.clamp(chunk);
        }
    }
}

/// What is heard, as one number: the fingerprint of `kt_model::sound_bytes`.
pub fn sound(p: &Project) -> u64 {
    xxhash_rust::xxh3::xxh3_64(&kt_model::sound_bytes(p))
}

// ---- the measuring jobs (loudness-norms D2, D4) -----------------------------------------------

type Sources = Vec<(MediaId, Box<dyn MediaSource>)>;

/// A stage over a stream that is fed as it comes: its output into a meter, the look-ahead dropped.
struct Through {
    stage: Stage,
    skip: usize,
    meter: LoudnessMeter,
    buf: Vec<f32>,
}

impl Through {
    fn new(p: Params) -> Through {
        Through { stage: Stage::new(p), skip: LOOKAHEAD * AUDIO_CHANNELS, meter: LoudnessMeter::new(), buf: Vec::new() }
    }

    fn feed(&mut self, x: &[f32]) {
        self.buf.clear();
        self.buf.extend_from_slice(x);
        self.stage.process(&mut self.buf);
        let drop = self.skip.min(self.buf.len());
        self.skip -= drop;
        self.meter.feed(&self.buf[drop..]);
    }

    fn finish(mut self) -> Loudness {
        self.feed(&[0.0; LOOKAHEAD * AUDIO_CHANNELS]);
        self.meter.finish()
    }
}

/// How far past the plain gain "Match the program" looks for what the limiter takes: copies 1 dB apart.
const TRIED: usize = 4;

/// "Match the program": the gain that brings the document's mix to its target after the limiter, and
/// what was measured. `None` — the mix is silent. The first pass renders the mix; a second one only
/// where the limiter acts, through `TRIED` copies of the stage a decibel apart. `progress` gets the
/// frames done of both passes' total as (done, total); `sources` opens the document's files.
pub fn match_program(
    p: &Project,
    sources: &mut dyn FnMut(&Project) -> Sources,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<Option<ProgramStage>> {
    let target = p.loudness.target_lufs;
    let Some(found) = gain_toward(p, None, None, target, p.loudness.ceiling_dbtp, sources, cancel, progress)? else {
        return Ok(None);
    };
    // two decimals: a number a person can read, finer than any meter
    let gain_db = (found.gain_db * 100.0).round() / 100.0;
    let measured = ProgramMeasured {
        lufs: found.lufs,
        dbtp: found.dbtp,
        reached: found.reached,
        target,
        ceiling: p.loudness.ceiling_dbtp,
        gain_db,
        sound: sound(p),
    };
    Ok(Some(ProgramStage { trim_db: 0.0, measured: Some(measured) }))
}

/// What a gain search found: the gain, the loudness and true peak it measured, and what the gain reaches after the
/// limiter.
struct Found {
    gain_db: f64,
    lufs: f64,
    dbtp: f64,
    reached: f64,
}

/// The gain that brings the mix of `range` (through `stage`) to `target` after a limiter at `ceiling`: the first pass
/// measures; a second one only where the limiter acts, through `TRIED` copies of a stage a decibel apart. `None` — the
/// mix is silent. One search for "Match the program" and a render's normalization (program-loudness-levels D8).
#[allow(clippy::too_many_arguments)]
fn gain_toward(
    p: &Project,
    range: Option<(Tick, Tick)>,
    stage: Option<Params>,
    target: f64,
    ceiling: f64,
    sources: &mut dyn FnMut(&Project) -> Sources,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<Option<Found>> {
    let len = match range {
        Some((a, b)) => (b - a).to_audio_frames().max(1) as u64,
        None => crate::export::project_range(p).to_audio_frames().max(1) as u64,
    };
    let mix = render_raw_audio_range(p, sources(p), range, stage, cancel, |n| progress(n, 2 * len), |_| Ok(()))?
        .loudness
        .expect("an audio pass measures");
    let Some(lufs) = mix.lufs else { return Ok(None) };
    let clamp = |g: f64| g.clamp(*PROGRAM_GAIN_DB.start(), *PROGRAM_GAIN_DB.end());
    let g0 = clamp(target - lufs);
    let (gain_db, reached) = if mix.dbtp + g0 <= ceiling - kt_fx::audio::program::INNER_DB {
        (g0, lufs + g0)
    } else {
        let tries: Vec<f64> = (0..TRIED).map(|k| clamp(g0 + k as f64)).collect();
        let mut through: Vec<Through> = tries.iter().map(|g| Through::new(Params { gain_db: *g, ceiling_dbtp: ceiling })).collect();
        render_raw_audio_range(p, sources(p), range, stage, cancel, |n| progress(len + n, 2 * len), |c| {
            for t in &mut through {
                t.feed(c);
            }
            Ok(())
        })?;
        let got: Vec<(f64, f64)> =
            tries.into_iter().zip(through).map(|(g, t)| (g, t.finish().lufs.unwrap_or(lufs))).collect();
        toward(&got, target)
    };
    Ok(Some(Found { gain_db, lufs, dbtp: mix.dbtp, reached }))
}

/// A render's normalization (program-loudness-levels D8): the step that brings the rendered range's mix, after the
/// program stage, to `target` under `ceiling`. `None` — the range is silent. The project is not changed.
#[allow(clippy::too_many_arguments)]
pub fn normalize_step(
    p: &Project,
    range: Option<(Tick, Tick)>,
    target: f64,
    ceiling: f64,
    sources: &mut dyn FnMut(&Project) -> Sources,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<Option<crate::export::NormalizeStep>> {
    let found = gain_toward(p, range, params(p), target, ceiling, sources, cancel, progress)?;
    Ok(found.map(|f| crate::export::NormalizeStep { gain_db: (f.gain_db * 100.0).round() / 100.0, target, ceiling_dbtp: ceiling }))
}

/// The gain whose loudness is `target`, between the tried ones; past them all — the last, and what it
/// reached.
fn toward(got: &[(f64, f64)], target: f64) -> (f64, f64) {
    let Some(k) = got.iter().position(|(_, l)| *l >= target) else { return got[got.len() - 1] };
    if k == 0 {
        return got[0];
    }
    let ((g0, l0), (g1, l1)) = (got[k - 1], got[k]);
    let t = if l1 > l0 { (target - l0) / (l1 - l0) } else { 0.0 };
    (g0 + (g1 - g0) * t, target)
}

/// What "Match loudness" found: the new event levels, and the events it could not match.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Matched {
    pub gains: Vec<(ClipId, f32)>,
    pub silent: Vec<ClipId>,
    /// Events whose level ends short of the target: the level has no more travel.
    pub held: Vec<ClipId>,
    /// What each matched event's material measured, and the target it was matched to (its mark, D7).
    pub measured: Vec<(ClipId, f64)>,
    pub target: f64,
}

/// The levels a match may give an event: above its mute, up to what its level line takes (twice the
/// amplitude).
const GAIN_DB: (f64, f64) = (kt_model::EVENT_GAIN_FLOOR_DB as f64 + 1.0, 6.0206);

/// An event shorter than this is measured with its like: a gated average needs at least so much.
const SHORT: Tick = Tick(3 * kt_time::TICK_HZ);

/// The materials of a match: an event alone, or the short events of one track and source together, in
/// the order of the timeline.
pub fn match_groups(p: &Project, ids: &[ClipId]) -> Vec<Vec<ClipId>> {
    let mut clips: Vec<&ClipEvent> =
        p.clips.iter().filter(|c| c.kind == ClipKind::Audio && ids.contains(&c.id)).collect();
    clips.sort_by_key(|c| (c.start, c.id));
    let mut out: Vec<Vec<ClipId>> = Vec::new();
    let mut short: std::collections::HashMap<(u32, MediaId), usize> = Default::default();
    for c in clips {
        if c.duration >= SHORT {
            out.push(vec![c.id]);
            continue;
        }
        match short.entry((c.lane, c.media)) {
            std::collections::hash_map::Entry::Occupied(e) => out[*e.get()].push(c.id),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(out.len());
                out.push(vec![c.id]);
            }
        }
    }
    out
}

/// The event alone: its chain, its curves and the layers over it; no track stage, no neighbour, no fade.
fn alone(p: &Project, id: ClipId) -> Project {
    let mut q = p.clone();
    q.clips.retain(|c| c.id == id);
    q.transitions.clear();
    q.program = None;
    for t in &mut q.tracks {
        t.fx.clear();
        t.fx_bypass.clear();
        t.fx_auto.clear();
        t.fx_in.clear();
        (t.gain_db, t.mute, t.solo) = (0.0, false, false);
    }
    q
}

/// "Match loudness": each material's events take the one correction that brings its integrated
/// loudness to `target`. `progress` gets (materials done, all).
pub fn match_clips(
    p: &Project,
    ids: &[ClipId],
    target: f64,
    sources: &mut dyn FnMut(&Project) -> Sources,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<Matched> {
    let groups = match_groups(p, ids);
    let all = groups.len() as u64;
    let mut out = Matched { target, ..Matched::default() };
    for (k, g) in groups.iter().enumerate() {
        let mut meter = LoudnessMeter::new();
        for id in g {
            let q = alone(p, *id);
            let Some(c) = q.clips.first() else { continue };
            let range = (c.start, c.start + c.duration);
            render_raw_audio_range(&q, sources(&q), Some(range), None, cancel, |_| progress(k as u64, all), |b| {
                meter.feed(b);
                Ok(())
            })?;
        }
        let found = meter.finish().lufs;
        for id in g {
            let Some(c) = p.clips.iter().find(|c| c.id == *id) else { continue };
            match found {
                Some(l) => {
                    let want = c.gain_db as f64 + target - l;
                    let to = ((want * 100.0).round() / 100.0).clamp(GAIN_DB.0, GAIN_DB.1);
                    if (to - want).abs() > 0.1 {
                        out.held.push(*id);
                    }
                    out.gains.push((*id, to as f32));
                    out.measured.push((*id, l));
                }
                None => out.silent.push(*id),
            }
        }
    }
    progress(all, all);
    Ok(out)
}

// ---- the live meter and the play's record (program-loudness-levels D1, D4) ---------------------

use kt_fx::audio::loudness::{LiveMeter, LiveReading};

/// What a play measured and how it went: the record that says whether its integrated loudness may stand in for an
/// analysis pass (D4). Positions are timeline frames.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayRecord {
    /// Anything measured since the last start.
    pub fed: bool,
    /// The first frame measured (before the stage), folded into the loop region when one plays.
    pub start: i64,
    /// Frames measured.
    pub frames: i64,
    /// The position after the last frame measured, folded likewise.
    pub end: i64,
    /// The loop region it played in, and the laps it finished there.
    pub region: Option<(i64, i64)>,
    pub laps: u64,
    /// The first frame of a chunk that rendered with a starve (a late or missing source: silence went in).
    pub starved_at: Option<i64>,
    /// A rate other than exactly 1× was seen (a speed change, a reverse play).
    pub off_rate: bool,
    /// It started anew at a seek made while playing.
    pub sought: bool,
    /// Before the stage, the integrated loudness and true peak when the first whole lap of the region ended (a play
    /// that started at the region start): a measurement of the region, laps after it counted twice.
    pub lap: Option<(Option<f64>, f64)>,
}

/// What the meter shows: the program output (after the stage, before the monitoring gain), the same output before
/// the stage, and the play's record.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LiveState {
    pub post: LiveReading,
    pub pre: LiveReading,
    pub record: PlayRecord,
    /// Counts the publishes: a reader that saw this number has nothing new to draw.
    pub seq: u64,
}

/// The player's side of the live meter: the render thread publishes, anyone reads.
#[derive(Default)]
pub struct LiveShared {
    state: std::sync::Mutex<LiveState>,
    /// Reset asked (the panel's Reset): the render thread starts the meter anew.
    pub reset: AtomicBool,
}

impl LiveShared {
    pub fn read(&self) -> LiveState {
        *self.state.lock().unwrap()
    }

    /// A reading as the render thread would publish it: the interface's tests have no sound device, and a play there
    /// never fills one 400 ms block (the ring holds 341 ms). The engine's own path is t4500's.
    #[doc(hidden)]
    pub fn publish_for_tests(&self, mut s: LiveState) {
        let mut st = self.state.lock().unwrap();
        s.seq = st.seq + 1;
        *st = s;
    }
}

/// How often the render thread publishes, in frames measured: the meter's own step.
const PUBLISH_FRAMES: i64 = 4800;

/// The render thread's meters. Fed only by a forward play; at rest nothing feeds it, nothing is published.
pub(crate) struct LiveMeters {
    pre: LiveMeter,
    post: LiveMeter,
    rec: PlayRecord,
    since_publish: i64,
    seq: u64,
    /// The project's end in frames: a linear play past it measures nothing (the export measures up to it).
    end: i64,
}

impl LiveMeters {
    pub fn new() -> LiveMeters {
        LiveMeters { pre: LiveMeter::new(), post: LiveMeter::new(), rec: PlayRecord::default(), since_publish: 0, seq: 0, end: i64::MAX }
    }

    /// The project's end, from each build.
    pub fn set_end(&mut self, p: &Project) {
        self.end = crate::export::project_range(p).to_audio_frames();
    }

    /// The part of `chunk` at `at` before the project's end (all of it in a loop region).
    fn before_end<'a>(&self, chunk: &'a [f32], at: i64, region: Option<(i64, i64)>) -> &'a [f32] {
        if region.is_some() {
            return chunk;
        }
        let n = (self.end - at).clamp(0, (chunk.len() / AUDIO_CHANNELS) as i64) as usize;
        &chunk[..n * AUDIO_CHANNELS]
    }

    /// A seek, a change of direction, a loop armed or disarmed, Reset: the meter starts anew. `sought` — a seek
    /// while playing.
    pub fn restart(&mut self, sought: bool, shared: &LiveShared) {
        if !self.rec.fed && !sought {
            return;
        }
        self.pre.reset();
        self.post.reset();
        self.rec = PlayRecord { sought, ..PlayRecord::default() };
        self.publish(shared);
    }

    fn fold(pos: i64, region: Option<(i64, i64)>) -> (i64, u64) {
        match region {
            Some((rs, re)) if re > rs && pos >= re => (rs + (pos - rs).rem_euclid(re - rs), ((pos - rs) / (re - rs)) as u64),
            _ => (pos, 0),
        }
    }

    /// The mix before the stage, `chunk` starting at the linear render position `at`.
    pub fn feed_pre(&mut self, chunk: &[f32], at: i64, region: Option<(i64, i64)>, rate: f32, starved: bool) {
        let whole = chunk.len();
        let chunk = self.before_end(chunk, at, region);
        if chunk.len() < whole {
            // the play reached the project's end: what it measured is said now, not a step later (nothing follows)
            self.since_publish = PUBLISH_FRAMES;
        }
        if chunk.is_empty() && rate == 1.0 {
            return;
        }
        let n = (chunk.len() / AUDIO_CHANNELS) as i64;
        let (pos, laps) = Self::fold(at, region);
        if !self.rec.fed {
            self.rec.fed = true;
            self.rec.start = pos;
            self.rec.region = region;
        }
        if rate != 1.0 {
            self.rec.off_rate = true;
        }
        if starved && self.rec.starved_at.is_none() {
            self.rec.starved_at = Some(pos);
        }
        self.pre.feed(chunk);
        self.rec.frames += n;
        self.rec.laps = laps;
        self.rec.end = Self::fold(at + n, region).0;
        // the first whole lap of a play that began at the region start
        if let Some((rs, re)) = region
            && self.rec.lap.is_none()
            && self.rec.start == rs
            && self.rec.frames >= re - rs
        {
            let r = self.pre.reading();
            self.rec.lap = Some((r.integrated, r.dbtp));
        }
        self.since_publish += n;
    }

    /// The program output, `chunk` at the linear position `at` (the stage's look-ahead is behind the mix it reads).
    pub fn feed_post(&mut self, chunk: &[f32], at: i64, region: Option<(i64, i64)>) {
        let chunk = self.before_end(chunk, at, region);
        self.post.feed(chunk);
    }

    /// After a fill: publish when a step's worth was measured. A reader holding the lock costs this pass nothing.
    pub fn maybe_publish(&mut self, shared: &LiveShared) {
        if self.since_publish >= PUBLISH_FRAMES {
            self.publish(shared);
        }
    }

    fn publish(&mut self, shared: &LiveShared) {
        if let Ok(mut s) = shared.state.try_lock() {
            self.seq += 1;
            *s = LiveState { post: self.post.reading(), pre: self.pre.reading(), record: self.rec, seq: self.seq };
            self.since_publish = 0;
        }
    }
}

/// Why a play's record may not stand in for an analysis of `scope` (frames), or `None` — it may. `heard_then` and
/// `heard_now` are the scope's sound fingerprints at the play's start and now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayRefusal {
    Nothing,
    Starved(i64),
    Rate,
    Sought,
    /// It started at this frame, after the scope's start.
    Started(i64),
    /// It ended at this frame, before the scope's end.
    Short(i64),
    SoundChanged,
    Silent,
}

/// The play's measurement of the scope `[s, e)`: the pre-stage integrated loudness and true peak, or why not. A region
/// scope is measured by the first whole lap; the project scope by a play from its start to its end.
pub fn play_measurement(r: &PlayRecord, pre: &LiveReading, scope: (i64, i64), region_scope: bool, same_sound: bool) -> Result<(f64, f64), PlayRefusal> {
    let (s, e) = scope;
    if !r.fed {
        return Err(PlayRefusal::Nothing);
    }
    if let Some(at) = r.starved_at {
        return Err(PlayRefusal::Starved(at));
    }
    if r.off_rate {
        return Err(PlayRefusal::Rate);
    }
    if r.sought {
        return Err(PlayRefusal::Sought);
    }
    if r.start > s + AUDIO_BURST as i64 {
        return Err(PlayRefusal::Started(r.start));
    }
    let (lufs, dbtp) = if region_scope {
        match r.lap {
            Some((l, tp)) if r.region == Some(scope) => (l, tp),
            _ => return Err(PlayRefusal::Short(r.start + r.frames)),
        }
    } else {
        if r.region.is_some() || r.start + r.frames < e {
            return Err(PlayRefusal::Short(r.start + r.frames));
        }
        (pre.integrated, pre.dbtp)
    };
    if !same_sound {
        return Err(PlayRefusal::SoundChanged);
    }
    lufs.map(|l| (l, dbtp)).ok_or(PlayRefusal::Silent)
}

const AUDIO_BURST: usize = kt_time::AUDIO_BURST_FRAMES;

/// The stage a measurement `(lufs, dbtp)` gives without a second pass: `None` when the ceiling would be crossed (the
/// limiter acts, and what it takes needs the pass through stage copies — `match_program`).
pub fn stage_from(p: &Project, lufs: f64, dbtp: f64) -> Option<ProgramStage> {
    let target = p.loudness.target_lufs;
    let g0 = (target - lufs).clamp(*PROGRAM_GAIN_DB.start(), *PROGRAM_GAIN_DB.end());
    if dbtp + g0 > p.loudness.ceiling_dbtp - kt_fx::audio::program::INNER_DB {
        return None;
    }
    let gain_db = (g0 * 100.0).round() / 100.0;
    let measured =
        ProgramMeasured { lufs, dbtp, reached: lufs + g0, target, ceiling: p.loudness.ceiling_dbtp, gain_db, sound: sound(p) };
    Some(ProgramStage { trim_db: 0.0, measured: Some(measured) })
}

// ---- a scope's reading and the track match (program-loudness-levels D2, D3) --------------------

/// What the program output measures over `range` — the region or the selection's span — through the stage, as a
/// render of that range reports it. A reading: it moves nothing.
pub fn measure_range(
    p: &Project,
    range: (Tick, Tick),
    sources: &mut dyn FnMut(&Project) -> Sources,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<Loudness> {
    let len = (range.1 - range.0).to_audio_frames().max(1) as u64;
    let s = render_raw_audio_range(p, sources(p), Some(range), params(p), cancel, |n| progress(n, len), |_| Ok(()))?;
    Ok(s.loudness.expect("an audio pass measures"))
}

/// The track's stem alone: every other track silent, no stage; the track's own effects, gain and events as they are.
pub fn track_alone(p: &Project, id: kt_model::TrackId) -> Project {
    let mut q = p.clone();
    q.program = None;
    for t in &mut q.tracks {
        let me = t.id == id;
        t.mute = !me;
        t.solo = false;
    }
    q
}

/// What "Match track loudness" found: per track its new gain and what its stem measured, the silent ones, and those
/// whose gain ends short of the target.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TracksMatched {
    /// (track, new gain, measured LUFS, the stem's sound fingerprint)
    pub gains: Vec<(kt_model::TrackId, f64, f64, u64)>,
    pub silent: Vec<kt_model::TrackId>,
    pub held: Vec<kt_model::TrackId>,
}

/// A track's gain a match may give: what the track's level takes (the clip match's travel up, its floor down).
const TRACK_GAIN_DB: (f64, f64) = (kt_model::EVENT_GAIN_FLOOR_DB as f64 + 1.0, 6.0206);

/// "Match track loudness": each track's stem, measured alone over the project, takes the gain that brings it to its
/// target. `progress` gets (tracks done, all).
pub fn match_tracks(
    p: &Project,
    want: &[(kt_model::TrackId, f64)],
    sources: &mut dyn FnMut(&Project) -> Sources,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<TracksMatched> {
    let all = want.len() as u64;
    let mut out = TracksMatched::default();
    for (k, (id, target)) in want.iter().enumerate() {
        let Some(t) = p.track(*id) else { continue };
        let q = track_alone(p, *id);
        let s = render_raw_audio_range(&q, sources(&q), None, None, cancel, |_| progress(k as u64, all), |_| Ok(()))?;
        match s.loudness.and_then(|l| l.lufs) {
            Some(l) => {
                let wanted = t.gain_db + target - l;
                let to = ((wanted * 100.0).round() / 100.0).clamp(TRACK_GAIN_DB.0, TRACK_GAIN_DB.1);
                if (to - wanted).abs() > 0.1 {
                    out.held.push(*id);
                }
                out.gains.push((*id, to, l, sound(&q)));
            }
            None => out.silent.push(*id),
        }
    }
    progress(all, all);
    Ok(out)
}

/// An event's own sound, as a match measures it (the event alone): its mark's fingerprint (D7).
pub fn clip_sound(p: &Project, id: ClipId) -> u64 {
    sound(&alone(p, id))
}

/// A track's own sound: its events and its own fields, nothing of the other tracks — its mark's fingerprint (D7).
pub fn track_sound(p: &Project, id: kt_model::TrackId) -> u64 {
    let mut q = track_alone(p, id);
    let lane = (0..p.tracks.len() as u32).find(|l| p.track_at(kt_model::LaneKind::Audio, *l).is_some_and(|t| t.id == id));
    q.clips.retain(|c| c.kind == ClipKind::Audio && Some(c.lane) == lane);
    q.tracks.retain(|t| t.id == id);
    sound(&q)
}
