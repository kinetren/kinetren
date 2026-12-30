//! loudness-norms (audio-render): the program stage in the export and in the match jobs. A test binary
//! of its own.

use kt_engine::export::{ExportStats, render_raw_audio_range};
use kt_engine::program;
use kt_media::MediaSource;
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_CHANNELS, Tick};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const S: i64 = 90_000;

fn clip(id: u64, lane: u32, start: i64, dur: i64, media: u64, gain_db: f32) -> ClipEvent {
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
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db,
        reversed: false,
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// Media 1 — a 1 kHz tone of amplitude 0.5; media 2 — the same at 440 Hz; media 3 — silence.
fn project(clips: Vec<ClipEvent>) -> Project {
    kt_plugins_builtin::install();
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    for m in 1..=3 {
        p.media.push(MediaRef::new(MediaId(m), format!("synth:{m}")));
    }
    p.clips = clips.into();
    p.ensure_tracks(LaneKind::Audio, 3);
    p.ensure_tracks(LaneKind::Video, 1);
    p.normalize();
    p.validate().unwrap();
    p
}

fn sources(_: &Project) -> Vec<(MediaId, Box<dyn MediaSource>)> {
    [(1, AudioPattern::Sine { hz: 1000.0 }), (2, AudioPattern::Sine { hz: 440.0 }), (3, AudioPattern::Silence)]
        .into_iter()
        .map(|(m, a)| (MediaId(m), Box::new(SyntheticSource::new(Tick(S * 60), a)) as Box<dyn MediaSource>))
        .collect()
}

fn off() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

fn render(p: &Project, with: bool, range: Option<(Tick, Tick)>) -> (Vec<f32>, ExportStats) {
    let mut out = Vec::new();
    let stage = with.then(|| program::params(p)).flatten();
    let s = render_raw_audio_range(p, sources(p), range, stage, &off(), |_| {}, |c| {
        out.extend_from_slice(c);
        Ok(())
    })
    .unwrap();
    (out, s)
}

fn matched(p: &Project) -> Project {
    let stage = program::match_program(p, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap();
    let mut q = p.clone();
    q.program = stage;
    q.validate().unwrap();
    q
}

fn lufs(s: &ExportStats) -> f64 {
    s.loudness.unwrap().lufs.unwrap()
}

/// t3919 (the export's half): a mix with a wide crest at −19.5 LUFS is matched to −14 under −1 dBTP;
/// the export measures it; a louder event is another sound and a moved title is not.
#[test]
fn t3919_match_the_program_then_edit() {
    // a steady bed and short loud hits over it
    let mut clips = vec![clip(1, 0, 0, 20 * S, 1, -14.0)];
    for k in 0..10 {
        clips.push(clip(10 + k, 1, k as i64 * 2 * S, S / 250, 2, 6.0));
    }
    let mut p = project(clips);
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    let (_, plain) = render(&p, true, None);
    let (before, peak) = (lufs(&plain), plain.loudness.unwrap().dbtp);
    assert!((-21.0..-18.0).contains(&before) && peak > -0.5, "the scene: {before:.2} LUFS, {peak:.2} dBTP");
    assert_eq!(plain.program, None, "no stage, no report of one");

    let q = matched(&p);
    let stage = q.program.unwrap();
    let m = stage.measured.unwrap();
    assert!((m.lufs - before).abs() < 1e-9 && (m.dbtp - peak).abs() < 1e-9, "the mix before the stage: {m:?}");
    assert!(m.gain_db >= -14.0 - before - 0.01, "the limiter takes loudness away, the gain makes up for it: {stage:?}");
    let (y, after) = render(&q, true, None);
    assert!((lufs(&after) + 14.0).abs() <= 0.2, "the export measures {:.2} LUFS", lufs(&after));
    assert!(after.loudness.unwrap().dbtp <= -1.0, "true peak {:.2}", after.loudness.unwrap().dbtp);
    let rep = after.program.unwrap();
    assert!(rep.gain_db == m.gain_db && rep.took_lu > 0.0 && rep.deepest_db > 3.0, "{rep:?}");
    assert_eq!(y.len() / AUDIO_CHANNELS, 20 * 48_000, "the frame count does not change");

    assert_eq!(program::sound(&q), m.sound, "nothing changed since measured");
    let mut louder = q.clone();
    louder.clips[0].gain_db += 6.0;
    assert_ne!(program::sound(&louder), m.sound, "a louder event is another sound");
    let mut title = q.clone();
    let mut t = clip(99, 0, 0, S, 1, 0.0);
    t.kind = ClipKind::Video;
    title.clips.push(t.clone());
    assert_eq!(program::sound(&title), m.sound, "a picture is not heard");
    let last = title.clips.len() - 1;
    title.clips[last].start = Tick(5 * S);
    assert_eq!(program::sound(&title), m.sound);
    let mut faded = q.clone();
    faded.tracks.iter_mut().find(|t| t.kind == LaneKind::Audio).unwrap().gain_db = -3.0;
    assert_ne!(program::sound(&faded), m.sound, "a track's level is heard");
    // the number survives the file
    let back = project_file::from_text(&project_file::to_text(&q, None)).unwrap().project;
    assert_eq!((back.program, program::sound(&back)), (q.program, m.sound));

    // a mix too dynamic for its target: the last gain tried, and what it reached
    let mut hits = project((0..10).map(|k| clip(1 + k, 0, k as i64 * 2 * S, S / 20, 1, 6.0)).collect());
    hits.loudness = LoudnessTarget { standard: LoudnessStandard::Custom, target_lufs: -5.0, ceiling_dbtp: -1.0 };
    let g = program::match_program(&hits, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap().unwrap();
    assert!(g.measured.unwrap().reached < -5.5, "the limiter holds it back: {g:?}");
    // silence has no loudness to match
    let silent = project(vec![clip(1, 0, 0, 4 * S, 3, 0.0)]);
    assert_eq!(program::match_program(&silent, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap(), None);
    let cancelled = Arc::new(AtomicBool::new(true));
    assert!(program::match_program(&p, &mut |q| sources(q), &cancelled, &mut |_, _| {}).is_err());
}

/// t4200: with no stage the bytes are the mix's; a stage at 0 dB over a mix under its inner ceiling gives
/// the same samples, whatever the range starts at.
#[test]
fn t4200_no_stage_no_change() {
    let mut p = project(vec![clip(1, 0, 0, 6 * S, 1, -3.0), clip(2, 1, 2 * S, 3 * S, 2, -6.0)]);
    let (mix, _) = render(&p, false, None);
    let (same, s) = render(&p, true, None);
    assert!(mix == same && s.program.is_none(), "no stage changes the sound");
    p.program = Some(ProgramStage::default());
    let (thru, s) = render(&p, true, None);
    assert_eq!(mix.len(), thru.len());
    let bad = mix.iter().zip(&thru).filter(|(a, b)| a.to_bits() != b.to_bits()).count();
    assert_eq!(bad, 0, "{bad} samples changed under the ceiling");
    assert_eq!(s.program.unwrap().deepest_db, 0.0);
    let r = Some((Tick(S + 12_345), Tick(3 * S + 7)));
    assert!(render(&p, false, r).0 == render(&p, true, r).0, "a range reads the mix it stands in");
}

/// t3920: five dialogue lines of different loudness and two short ones are matched to −14, a music event
/// to −22: each long line measures it, the short ones take one correction of their own material, an
/// event of silence is left and named; the commands are one undo step.
#[test]
fn t3920_clips_are_matched_short_ones_together() {
    let long = [-21.0f32, -13.0, -9.0, -17.0, -7.0];
    let mut clips: Vec<ClipEvent> =
        (0..5).map(|k| clip(1 + k, 0, k as i64 * 5 * S, 4 * S, 1, long[k as usize])).collect();
    clips.push(clip(6, 1, 0, S, 1, -2.0));
    clips.push(clip(7, 1, 2 * S, S, 1, -12.0));
    clips.push(clip(8, 2, 0, 8 * S, 2, -4.0));
    clips.push(clip(9, 2, 10 * S, 4 * S, 3, 0.0));
    let p = project(clips);
    let lines: Vec<ClipId> = [1, 2, 3, 4, 5, 6, 7, 9].map(ClipId).to_vec();
    assert_eq!(program::match_groups(&p, &lines).len(), 7, "six long materials and one of the two short lines");
    let go = |ids: &[ClipId], target: f64| {
        program::match_clips(&p, ids, target, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap()
    };
    let m = go(&lines, -14.0);
    assert_eq!(m.silent, vec![ClipId(9)]);
    let music = go(&[ClipId(8)], -22.0);
    let mut model = TimelineModel::new(p.clone());
    let cmds: Vec<Command> =
        m.gains.iter().chain(&music.gains).map(|(id, g)| Command::SetGain { id: *id, gain_db: *g }).collect();
    model.apply_batch(cmds).unwrap();
    let alone = |id: u64| {
        let mut q = model.document();
        q.clips.retain(|c| c.id == ClipId(id));
        let c = &q.clips[0];
        let r = (c.start, c.start + c.duration);
        lufs(&render(&q, false, Some(r)).1)
    };
    for id in 1..=5 {
        assert!((alone(id) + 14.0).abs() <= 0.3, "line {id} measures {:.2}", alone(id));
    }
    assert!((alone(8) + 22.0).abs() <= 0.3, "the music measures {:.2}", alone(8));
    let gain = |id: u64| model.document().clips.iter().find(|c| c.id == ClipId(id)).unwrap().gain_db;
    let (a, b) = (gain(6) + 2.0, gain(7) + 12.0);
    assert!((a - b).abs() < 0.02, "the two short lines got different corrections: {a} and {b}");
    assert!((alone(6) + 14.0).abs() > 1.0, "the short line was matched on its own");
    // an event has at most +6.02 dB: what it cannot reach is said
    let quiet = project(vec![clip(1, 0, 0, 4 * S, 1, -3.0)]);
    let over = program::match_clips(&quiet, &[ClipId(1)], 4.0, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap();
    assert!(over.gains[0].1 <= 6.0206 && over.held == vec![ClipId(1)], "{over:?}");
    model.undo().unwrap();
    assert_eq!(model.document().clips, p.clips, "one Undo restores every level");
}

/// t4504 (program-loudness-levels D2): a region of a matched project measured alone equals a render of that region
/// as its report measures it, and the stage is not moved by the reading.
#[test]
fn t4504_a_region_measured_alone_equals_its_render() {
    let p = matched(&project(vec![clip(1, 0, 0, 4 * S, 1, -12.0), clip(2, 0, 4 * S, 4 * S, 2, -3.0)]));
    let region = (Tick(5 * S), Tick(7 * S));
    let read = program::measure_range(&p, region, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap();
    let (_, s) = render(&p, true, Some(region));
    let (a, b) = (read.lufs.unwrap(), lufs(&s));
    assert!((a - b).abs() < 0.05, "the region reads {a}, its render {b}");
    let whole = lufs(&render(&p, true, None).1);
    assert!((a - whole).abs() > 1.0, "scene guard: the region is not the whole ({a} vs {whole})");
}

/// t4505 (program-loudness-levels D8): normalization off renders byte for byte as before; the project target −14 under
/// −1 dBTP measures −14.0 ±0.2 with the true peak at or under the ceiling, two renders are byte-equal and the report
/// names the gain; a region normalized to its own −23 under −2 dBTP measures that over the region; the project is not
/// changed.
#[test]
fn t4505_two_norms_from_one_project() {
    use kt_engine::export::render_raw_audio_normalized;
    let p = matched(&project(vec![clip(1, 0, 0, 4 * S, 1, -12.0), clip(2, 0, 4 * S, 4 * S, 2, -3.0)]));
    let before = p.clone();
    let norm = |range, target, ceiling| {
        program::normalize_step(&p, range, target, ceiling, &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap().expect("not silent")
    };
    let run = |range, step| {
        let mut out = Vec::new();
        let s = render_raw_audio_normalized(&p, sources(&p), range, program::params(&p), step, &off(), |_| {}, |c| {
            out.extend_from_slice(c);
            Ok(())
        })
        .unwrap();
        (out, s)
    };
    let (plain, _) = render(&p, true, None);
    let (off_bytes, s_off) = run(None, None);
    assert!(plain.iter().map(|v| v.to_bits()).eq(off_bytes.iter().map(|v| v.to_bits())), "off is not byte for byte the render");
    assert!(s_off.normalized.is_none());
    let step = norm(None, -14.0, -1.0);
    let (a, sa) = run(None, Some(step));
    let (b, _) = run(None, Some(step));
    assert_eq!(a.len(), plain.len(), "the step hands out the frames it was fed");
    assert!(a.iter().map(|v| v.to_bits()).eq(b.iter().map(|v| v.to_bits())), "two normalized renders differ");
    let l = sa.loudness.unwrap();
    assert!((l.lufs.unwrap() + 14.0).abs() < 0.2, "the normalized render reads {:?}", l.lufs);
    assert!(l.dbtp <= -1.0 + 0.05, "over the ceiling: {}", l.dbtp);
    let r = sa.normalized.expect("the report names the step");
    assert_eq!(r.step, step);
    assert!(kt_engine::export::normalize_line(&r).contains("render normalization"), "{}", kt_engine::export::normalize_line(&r));
    let region = Some((Tick(2 * S), Tick(6 * S)));
    let step = norm(region, -23.0, -2.0);
    let (_, sr) = run(region, Some(step));
    let l = sr.loudness.unwrap();
    assert!((l.lufs.unwrap() + 23.0).abs() < 0.2 && l.dbtp <= -2.0 + 0.05, "the region reads {:?} / {}", l.lufs, l.dbtp);
    assert_eq!(p, before, "the project changed");
}

// ---- program-loudness-levels 5.2 (the revision of 2026-12-09, D10–D17) -------------------------

/// The event's heard level alone (the test's own isolation, the job's measurement rule): the
/// event's computed part in, its track's stage, fader and computed part out (D11). A placement is
/// heard over its reel's leveled insides.
fn heard_alone(p: &Project, id: ClipId) -> f64 {
    let mut q = p.clone();
    q.clips.retain(|c| c.id == id);
    q.transitions.clear();
    for t in &mut q.tracks {
        if t.kind == LaneKind::Audio {
            t.fx.clear();
            t.fx_bypass.clear();
            t.fx_auto.clear();
            t.fx_in.clear();
            t.gain_db = 0.0;
            t.mute = false;
            t.solo = false;
        }
    }
    let tid = q.clips.first().and_then(|c| q.track_at(LaneKind::Audio, c.lane)).map(|t| t.id);
    for l in &mut q.levels {
        if matches!(l.target, LevelTarget::Track(t) if Some(t) == tid) {
            l.computed = None;
        }
    }
    let range = { let c = q.clips.first().unwrap(); (c.start, c.start + c.duration) };
    render_raw_audio_range(&q, sources(&q), Some(range), None, &off(), |_| {}, |_| Ok(()))
        .unwrap().loudness.unwrap().lufs.unwrap()
}

/// The track's aim choices the person set before the switch (D11: the aim is the track's property,
/// not a correction) — the aims land while the switch is still off.
fn set_aims(m: &mut TimelineModel, aims: Vec<Level>) {
    let mut levels = m.doc().levels.clone();
    levels.extend(aims);
    m.apply(Command::SetLevels { auto_level: false, levels, reels: vec![] }).unwrap();
}

/// The switch on (D12): one explicit action, keeping the lists the document holds. Returns the
/// revision the job's landing joins.
fn switch_on(m: &mut TimelineModel) -> u64 {
    let (levels, reels) = {
        let doc = m.doc();
        (doc.levels.clone(), doc.sequences.iter().map(|s| (s.id, s.levels.clone())).collect())
    };
    m.apply(Command::SetLevels { auto_level: true, levels, reels }).unwrap();
    m.revision()
}

/// The switch off: the computed parts stop being heard and stay stored (D12).
fn switch_off(m: &mut TimelineModel) {
    let (levels, reels) = {
        let doc = m.doc();
        (doc.levels.clone(), doc.sequences.iter().map(|s| (s.id, s.levels.clone())).collect())
    };
    m.apply(Command::SetLevels { auto_level: false, levels, reels }).unwrap();
}

/// The job on the document's canon.
fn run_level(m: &mut TimelineModel) -> program::Leveled {
    program::level(m.doc(), &std::collections::HashSet::new(), &mut |q| sources(q), &off(), &mut |_, _| {}).unwrap()
}

/// The job's landing, joined to the switch's step while nothing else happened since (D12,
/// amend_batch); a "Level again" press whose revision moved since lands as a step of its own.
fn land(m: &mut TimelineModel, rev: u64, job: &program::Leveled) {
    let mut cmds = vec![Command::SetLevels { auto_level: true, levels: job.levels.clone(), reels: job.reels.clone() }];
    if let Some(st) = &job.program {
        cmds.push(Command::SetProgram { stage: Some(*st) });
    }
    m.amend_batch(cmds, rev).unwrap();
}

fn entry<'a>(list: &'a [Level], target: &LevelTarget) -> Option<&'a Level> {
    list.iter().find(|l| &l.target == target)
}

/// The resolved gain of an event: what the door hands the engine.
fn resolved(p: &Project, id: ClipId) -> f32 {
    p.resolve_reel(None, &[]).clips.iter().find(|c| c.id == id).unwrap().gain_db
}

/// t4541 (program-loudness-levels 5.2, D17): a re-analysis keeps the correction — the computed part
/// moves with the sound, the person's part stays, and the heard level is the new computed + his
/// part; five times over.
#[test]
fn t4541_a_re_analysis_keeps_the_correction() {
    let mut p = project(vec![clip(1, 0, 0, 6 * S, 1, -6.0)]);
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    let mut m = TimelineModel::new(p);
    let rev = switch_on(&mut m);
    let job = run_level(&mut m);
    assert_eq!(job.passes, 1, "one event, one material");
    land(&mut m, rev, &job);
    let lv = m.doc().levels.clone();
    let c0 = entry(&lv, &LevelTarget::Clip(ClipId(1))).unwrap().computed.unwrap();
    assert!((heard_alone(m.doc(), ClipId(1)) + 20.0).abs() <= 0.3, "the event sits at the aim plus his −6 dB");
    // the person corrects +2 dB, then an effect moves the loudness; level again — five times
    m.apply(Command::SetGain { id: ClipId(1), gain_db: -4.0 }).unwrap();
    for k in 0..5 {
        let db = if k % 2 == 0 { -6.0 } else { -3.0 };
        m.apply(Command::SetFx { id: ClipId(1), fx: vec![FxInstance::plugin_with("gain", &[db]).unwrap()] }).unwrap();
        let job = run_level(&mut m);
        assert_eq!(job.passes, 1, "the edit made the event stale, and it is the only one");
        land(&mut m, rev, &job);
        let lv = m.doc().levels.clone();
        let c = entry(&lv, &LevelTarget::Clip(ClipId(1))).unwrap().computed.unwrap();
        assert_eq!(m.doc().clips.iter().find(|c| c.id == ClipId(1)).unwrap().gain_db, -4.0, "the person's part is never written");
        assert!((c.db - c0.db).abs() > 0.5, "the computed part moved with the sound: {} vs {}", c.db, c0.db);
        assert!((resolved(m.doc(), ClipId(1)) - (c.db as f32 - 4.0)).abs() < 1e-4, "the heard gain is the new computed + his part");
        assert!((heard_alone(m.doc(), ClipId(1)) + 14.0 - (-4.0)).abs() <= 0.3, "the heard level is the aim plus his correction");
    }
}

/// t4542 (5.2, D17): turning the switch on reaches everywhere — three tracks (aims 0, −8, Off), a
/// stage on the second, a reel placed twice: every event of the first two tracks reads its aim,
/// nothing on the Off track is leveled, the stage's compensation equals what it takes away, the
/// reel's insides are leveled once and the two placements once, and the program stage lands last.
#[test]
fn t4542_turning_it_on_reaches_everywhere() {
    let mut p = project(vec![
        clip(1, 0, 0, 6 * S, 1, 0.0),
        clip(2, 1, 0, 6 * S, 2, 0.0),
        clip(3, 2, 0, 6 * S, 1, 0.0),
    ]);
    let mut reel = Sequence::new(MediaId(100), "Reel");
    reel.ensure_tracks(LaneKind::Audio, 1);
    reel.clips.push(clip(100_001, 0, 0, 4 * S, 1, 0.0));
    p.sequences.push(reel);
    // two placements of the reel, equal sound, no overrides
    p.clips.push(clip(10, 0, 0, 4 * S, 100, 0.0));
    p.clips.push(clip(11, 0, 8 * S, 4 * S, 100, 0.0));
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    p.program = Some(ProgramStage::default());
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    let t1 = m.doc().track_at(LaneKind::Audio, 1).unwrap().id;
    set_aims(&mut m, vec![
        Level { target: LevelTarget::Track(t1), off: false, aim_lu: -8.0, computed: None },
    ]);
    // the stage of the second track: a gain of −4 dB
    let t2 = t1;
    m.apply(Command::SetTrackFx { id: t2, fx: vec![FxInstance::plugin_with("gain", &[-4.0]).unwrap()], bypass: vec![] }).unwrap();
    let t_off = m.doc().track_at(LaneKind::Audio, 2).unwrap().id;
    set_aims(&mut m, vec![Level { target: LevelTarget::Track(t_off), off: true, aim_lu: 0.0, computed: None }]);
    let rev = switch_on(&mut m);
    let job = run_level(&mut m);
    // the materials: the reel's event, the three root events except the Off one, the two
    // placements measured once, the staged track, the program stage last
    assert_eq!(job.passes, 6, "the reel's event, two root events, the placements once, the stage, the program stage");
    land(&mut m, rev, &job);
    let lv = m.doc().levels.clone();
    // every event of the first two tracks reads its aim, measured alone
    assert!((heard_alone(m.doc(), ClipId(1)) + 14.0).abs() <= 0.3, "track 0's event at the target");
    assert!((heard_alone(m.doc(), ClipId(2)) + 22.0).abs() <= 0.3, "track 1's event at −14 − 8");
    // nothing on the Off track has a computed part
    assert!(entry(&lv, &LevelTarget::Clip(ClipId(3))).and_then(|l| l.computed.as_ref()).is_none(), "the Off track's event");
    assert!((resolved(m.doc(), ClipId(3)) - 0.0).abs() < 1e-4, "the Off track's event plays his part alone");
    // the staged track's compensation equals what its stage takes away
    let tc = entry(&lv, &LevelTarget::Track(t2)).unwrap().computed.unwrap();
    assert!((tc.db - 4.0).abs() <= 0.3, "a −4 dB stage is compensated by +4: {}", tc.db);
    // the reel's insides are leveled once, the placements once
    let rl = &job.reels.iter().find(|(id, _)| *id == MediaId(100)).unwrap().1;
    let _inner = entry(rl, &LevelTarget::Clip(ClipId(100_001))).unwrap().computed.unwrap();
    assert!((heard_alone_reel(&m, MediaId(100), ClipId(100_001)) + 14.0).abs() <= 0.3, "the reel's event at its aim inside");
    let p10 = entry(&lv, &LevelTarget::Clip(ClipId(10))).unwrap().computed.unwrap();
    let p11 = entry(&lv, &LevelTarget::Clip(ClipId(11))).unwrap().computed.unwrap();
    assert_eq!(p10.db, p11.db, "the placements of an equal sound are measured once");
    assert!((heard_alone(m.doc(), ClipId(10)) + 14.0).abs() <= 0.3, "a placement reads its aim over its leveled insides");
    // the program stage lands last: it measured the fully leveled mix
    let st = m.doc().program.unwrap().measured.unwrap();
    let (_, plain) = render(m.doc(), false, None);
    assert!((lufs(&plain) - st.lufs).abs() < 1e-6, "the stage measured the mix every level below had landed in");
    let (_, out) = render(m.doc(), true, None);
    assert!((lufs(&out) - st.reached).abs() < 0.1, "the stage brings the mix to what it reached");
}

/// The reel's event heard alone inside its own document.
fn heard_alone_reel(m: &TimelineModel, seq: MediaId, id: ClipId) -> f64 {
    let q = m.doc().reel_as_root(seq).unwrap();
    heard_alone(&q, id)
}

/// t4543 (5.2, D17): a second press with nothing changed measures nothing and writes nothing; one
/// changed event is the only one measured (and the stage, whose mix moved under it).
#[test]
fn t4543_a_second_request_measures_only_what_changed() {
    let mut p = project(vec![clip(1, 0, 0, 6 * S, 1, 0.0), clip(2, 0, 8 * S, 6 * S, 2, 0.0)]);
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    p.program = Some(ProgramStage::default());
    let mut m = TimelineModel::new(p);
    let rev = switch_on(&mut m);
    let job = run_level(&mut m);
    assert_eq!(job.passes, 3, "two events and the program stage");
    land(&mut m, rev, &job);
    let rev_after = m.revision();
    // the second press: nothing stale — no passes, no undo step
    let job = run_level(&mut m);
    assert_eq!(job.passes, 0, "nothing changed since leveled");
    land(&mut m, rev_after, &job);
    assert_eq!(m.revision(), rev_after, "an equal landing is no edit");
    // one event's effect changes: it and the program stage are the only ones measured
    m.apply(Command::SetFx { id: ClipId(1), fx: vec![FxInstance::plugin_with("gain", &[-6.0]).unwrap()] }).unwrap();
    let job = run_level(&mut m);
    assert_eq!(job.passes, 2, "the changed event and the stage, whose mix moved under it");
    land(&mut m, rev_after, &job);
    let lv = m.doc().levels.clone();
    let c1 = entry(&lv, &LevelTarget::Clip(ClipId(1))).unwrap().computed.unwrap();
    let c2 = entry(&lv, &LevelTarget::Clip(ClipId(2))).unwrap().computed.unwrap();
    assert!((heard_alone(m.doc(), ClipId(1)) + 14.0).abs() <= 0.3, "the changed event is at its aim again");
    assert!((heard_alone(m.doc(), ClipId(2)) + 14.0).abs() <= 0.3, "the untouched event still reads its aim");
    let _ = (c1, c2);
}

/// t4544 (5.2, D17): what makes a computed part stale — the person's correction does not; an
/// effect edit, a trim and a move to a track of another aim do.
#[test]
fn t4544_what_makes_it_stale() {
    let mut p = project(vec![
        clip(1, 0, 0, 6 * S, 1, 0.0),
        clip(2, 0, 8 * S, 6 * S, 1, 0.0),
        clip(3, 0, 16 * S, 6 * S, 1, 0.0),
        clip(4, 0, 24 * S, 6 * S, 1, 0.0),
    ]);
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    let mut m = TimelineModel::new(p);
    let t1 = m.doc().track_at(LaneKind::Audio, 1).unwrap().id;
    set_aims(&mut m, vec![Level { target: LevelTarget::Track(t1), off: false, aim_lu: -8.0, computed: None }]);
    let rev = switch_on(&mut m);
    let job = run_level(&mut m);
    assert_eq!(job.passes, 1, "four events of an equal sound at one aim are measured once");
    land(&mut m, rev, &job);
    let lv0 = m.doc().levels.clone();
    // a) the person corrects one; b) an effect edit; c) a trim; d) a move to the −8 track
    m.apply(Command::SetGain { id: ClipId(1), gain_db: 2.0 }).unwrap();
    m.apply(Command::SetFx { id: ClipId(2), fx: vec![FxInstance::plugin_with("gain", &[-6.0]).unwrap()] }).unwrap();
    m.apply(Command::TrimEnd { id: ClipId(3), new_end: Tick(16 * S + 3 * S) }).unwrap();
    m.apply(Command::MoveClip { id: ClipId(4), new_start: Tick(32 * S), new_lane: 1 }).unwrap();
    let job = run_level(&mut m);
    assert_eq!(job.passes, 3, "the correction is not stale; the edit, the trim and the move are");
    land(&mut m, rev, &job);
    let lv = m.doc().levels.clone();
    assert_eq!(
        entry(&lv, &LevelTarget::Clip(ClipId(1))).unwrap().computed,
        entry(&lv0, &LevelTarget::Clip(ClipId(1))).unwrap().computed,
        "the corrected event's computed part stands untouched",
    );
    for id in [2u64, 3, 4] {
        let aim = if id == 4 { -22.0 } else { -14.0 };
        assert!((heard_alone(m.doc(), ClipId(id)) - aim).abs() <= 0.3, "event {id} re-leveled to its aim");
    }
}

/// t4546 (5.2, D17): the program stage's trim survives "Level again" and "Use this play", and only
/// the computed part moves.
#[test]
fn t4546_the_program_stage_keeps_its_trim() {
    let mut p = project(vec![clip(1, 0, 0, 6 * S, 1, 0.0)]);
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    p.program = Some(ProgramStage::default());
    let mut m = TimelineModel::new(p);
    let rev = switch_on(&mut m);
    let job = run_level(&mut m);
    assert_eq!(job.passes, 2, "the event and the program stage");
    land(&mut m, rev, &job);
    // the person trims the stage +0.5 dB over its computed part (D13)
    let st0 = m.doc().program.unwrap();
    m.apply(Command::SetProgram { stage: Some(ProgramStage { trim_db: 0.5, measured: st0.measured }) }).unwrap();
    // the person's fader on the event moves the heard mix: the stage is stale and "Level again"
    // re-measures it; the event itself is not stale — his part is not part of its sound (D15)
    m.apply(Command::SetGain { id: ClipId(1), gain_db: -6.0 }).unwrap();
    let job = run_level(&mut m);
    assert_eq!(job.passes, 1, "only the stage, whose mix moved under it");
    let st = job.program.as_ref().unwrap();
    assert_eq!(st.trim_db, 0.5, "the trim survives the job");
    assert!(st.measured.as_ref().unwrap().gain_db != st0.measured.unwrap().gain_db, "only the computed part moved");
    land(&mut m, rev, &job);
    assert_eq!(m.doc().program.unwrap().trim_db, 0.5);
    // "Use this play" lands the computed part only
    let (_, plain) = render(m.doc(), false, None);
    let from = program::stage_from(m.doc(), lufs(&plain), plain.loudness.unwrap().dbtp).unwrap();
    assert_eq!(from.trim_db, 0.5, "the trim survives the play's measurement");
    assert!(from.measured.unwrap().gain_db != st0.measured.unwrap().gain_db);
}

/// t4550 (5.2, D17): the switch — a fresh project is off; on levels everything in one undo step and
/// Undo removes both; off stops the computed parts being heard and keeps the list and the
/// corrections; on again is heard at once and measures nothing unchanged; no edit levels by itself.
#[test]
fn t4550_the_switch_on_and_off() {
    let mut p = project(vec![clip(1, 0, 0, 6 * S, 1, 0.0), clip(2, 0, 8 * S, 6 * S, 2, 0.0)]);
    p.loudness = LoudnessTarget::of(LoudnessStandard::Streaming);
    // a fresh project: the switch off, nothing computed heard
    assert!(!p.auto_level);
    let mut m = TimelineModel::new(p);
    assert!((resolved(m.doc(), ClipId(1)) - 0.0).abs() < 1e-4, "his part alone is heard");
    // on: one explicit action, the job's list joined to it — one undo step
    let rev = switch_on(&mut m);
    let job = run_level(&mut m);
    assert_eq!(job.passes, 2);
    land(&mut m, rev, &job);
    assert!((resolved(m.doc(), ClipId(1)) - entry(&m.doc().levels.clone(), &LevelTarget::Clip(ClipId(1))).unwrap().computed.unwrap().db as f32).abs() < 1e-4, "the computed part is heard");
    // Undo turns it off WITH its levels
    m.undo().unwrap();
    assert!(!m.doc().auto_level && m.doc().levels.is_empty(), "one undo: the switch and the levels together");
    assert!((resolved(m.doc(), ClipId(1)) - 0.0).abs() < 1e-4);
    // redo hears it at once
    m.redo().unwrap();
    assert!(m.doc().auto_level && !m.doc().levels.is_empty());
    // the person corrects; off: the heard levels are his parts alone, the list and the corrections kept
    m.apply(Command::SetGain { id: ClipId(1), gain_db: 2.0 }).unwrap();
    let kept = m.doc().levels.clone();
    switch_off(&mut m);
    assert!((resolved(m.doc(), ClipId(1)) - 2.0).abs() < 1e-4, "his part alone is heard while off");
    assert_eq!(m.doc().levels, kept, "the computed parts stay stored");
    // on again is heard at once and measures nothing unchanged
    let (levels, reels) = {
        let doc = m.doc();
        (doc.levels.clone(), doc.sequences.iter().map(|s| (s.id, s.levels.clone())).collect())
    };
    m.apply(Command::SetLevels { auto_level: true, levels, reels }).unwrap();
    assert!((resolved(m.doc(), ClipId(1)) - (2.0 + entry(&m.doc().levels.clone(), &LevelTarget::Clip(ClipId(1))).unwrap().computed.unwrap().db as f32)).abs() < 1e-4, "heard at once, his correction on top");
    let job = run_level(&mut m);
    assert_eq!(job.passes, 0, "the correction made nothing stale; nothing is re-measured");
    // no edit while on levels anything by itself
    m.apply(Command::SetFx { id: ClipId(2), fx: vec![FxInstance::plugin_with("gain", &[-6.0]).unwrap()] }).unwrap();
    assert_eq!(m.doc().levels, kept, "the edit leveled nothing by itself");
}
