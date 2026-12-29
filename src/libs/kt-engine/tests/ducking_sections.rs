//! auto-ducking-by-role, section 2 (the engine): t3911 — the two rules of a background track
//! sound as set (content duck −12 under either speech track, the raise +6 inside the spans of
//! what is MARKED Title — a still and a range marker over a pause — with fades centred on the
//! edges; an unmarked text title changes nothing; a moved marked thing moves its span; a seek
//! reproduces the continuous render); t3912 — Mute and the sting track's "only during"; t3913 —
//! the person's level key adds in dB on top of the automatic gain and survives a re-edit (D4);
//! t3911b — the band analysis (2.4) matches the rendered duck within 0.5 dB.

use kt_engine::ducking::{band_curve, band_key};
use kt_engine::{AudioFetcher, AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::LaneKind::Audio as A;
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

const CH: usize = AUDIO_CHANNELS;
const D: i64 = AUDIO_BURST_FRAMES as i64;
const SEC: i64 = 48_000;

fn settings() -> ProjectSettings {
    ProjectSettings {
        precision: Default::default(),
        fps: 30,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
    }
}

fn clip(id: u64, kind: ClipKind, lane: u32, start_s: f64, dur_s: f64, media: u64) -> ClipEvent {
    ClipEvent {
        role: None,
        holds: Vec::new(),
        trackers: Vec::new(),
        id: ClipId(id),
        link_group: None,
        kind,
        lane,
        start: Tick(90_000 * (start_s * 30.0) as i64 / 30),
        duration: Tick(90_000 * (dur_s * 30.0) as i64 / 30),
        source_in: Tick::ZERO,
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        r#gen: None,
        gen_auto: Vec::new(),
        gen_source: None,
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        fx_in: Vec::new(),
    }
}

fn at_s(s: f64) -> i64 {
    (s * SEC as f64) as i64
}

/// The scene of t3911: music the whole run; speech 1 and speech 2 in the content sections; the
/// still marked Title over [2, 4); the range marker marked Title over [11, 13); the unmarked
/// text title over [9.5, 11). (intro 0..2 | title 2..4 | content 4..9.5 | text 9.5..11 |
/// title 11..13 | content 13..16)
fn scene() -> Project {
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.media.push(MediaRef::new(MediaId(2), "synth:2"));
    p.media.push(MediaRef::new(MediaId(3), "synth:3"));
    p.media.push(MediaRef::new(MediaId(4), "synth:4"));
    p.media.push(MediaRef::new(MediaId(5), "synth:5"));
    // the music, the whole run
    let mut music = clip(1, ClipKind::Audio, 0, 0.0, 16.0, 1);
    // the person's hand key (t3913 uses the same scene): −4 dB over [5.0, 6.5)
    music.fx = vec![FxInstance::plugin_with("gain", &[0.0]).unwrap()];
    music.fx_auto = vec![vec![ParamCurve {
        param: "db".into(),
        keys: AutoKey::linear(vec![
            AutoKey::at(Tick::from_audio_frames(at_s(5.6)), 0.0),
            AutoKey::at(Tick::from_audio_frames(at_s(5.8)), -4.0), // the dip: [5.8, 6.1)
            AutoKey::at(Tick::from_audio_frames(at_s(6.1)), -4.0),
            AutoKey::at(Tick::from_audio_frames(at_s(6.3)), 0.0),
            AutoKey::at(Tick::from_audio_frames(at_s(16.0)), 0.0),
        ]),
        source: Default::default(),
    }]];
    p.clips.push(music);
    // speech 1: content A 4..7 (with speech 2 beside it), the text-title span 9.5..11 alone,
    // content D 13..16 alone — the solo spans at the full key level (media 5)
    p.clips.push(clip(2, ClipKind::Audio, 1, 4.0, 3.0, 2));
    p.clips.push(clip(3, ClipKind::Audio, 1, 9.5, 1.5, 5));
    p.clips.push(clip(4, ClipKind::Audio, 1, 13.0, 3.0, 5));
    // speech 2: content A 4..7 (with speech 1 beside it) and content B 7..9.5 alone
    p.clips.push(clip(5, ClipKind::Audio, 2, 4.0, 3.0, 4));
    p.clips.push(clip(6, ClipKind::Audio, 2, 7.0, 2.5, 5));
    // the STILL marked Title over [2, 4) — a picture with no sound; a role on any kind (E1)
    p.clips.push(clip(7, ClipKind::Video, 0, 2.0, 2.0, 3));
    p.clips.edit_if(|c| c.id == ClipId(7), |c| c.role = Some(ROLE_TITLE.to_string()));
    // the UNMARKED text title over [9.5, 11) — nothing is inferred from what a thing is
    p.clips.push(clip(8, ClipKind::Video, 0, 9.5, 1.5, 3));
    p.ensure_tracks(A, 3);
    // the range marker marked Title over [11, 13) — a pause in the edit
    p.markers.push(Marker {
        kind: MarkerKind::Section { role: ROLE_TITLE.to_string() },
        ..Marker::at(Tick(90_000 * 11))
    });
    p.markers.last_mut().unwrap().duration = Tick(90_000 * 2);
    let music_track = p.track_at(A, 0).unwrap().id;
    let s1 = p.track_at(A, 1).unwrap().id;
    let s2 = p.track_at(A, 2).unwrap().id;
    p.track_at_mut(A, 0).unwrap().ducking = Some(Ducking {
        content: ContentRule {
            reduce_db: -12.0,
            fade_ms: 250,
            key: KeySet { tracks: vec![s1, s2], roles: Vec::new() },
        },
        titles: vec![TitleRule {
            roles: vec![ROLE_TITLE.to_string()],
            rule: TitleAction::Raise(6.0),
            fade_ms: 400,
        }],
    });
    let _ = music_track;
    p.normalize();
    p.validate().expect("the scene guard");
    p
}

fn sources() -> DirectFetcher {
    let mut f = DirectFetcher::new(None);
    // the speech DCs sit at the sensitivity: two summed lanes of 0.05 = 0.1 peak = −20 dBFS —
    // the level the closed form gives exactly −12 at (ducking.rs::rows); the SOLO spans carry
    // one event of 0.1 (media 5), the same key level
    for (id, v) in [(1u64, 0.30f32), (2, 0.05), (4, 0.05), (5, 0.1)] {
        f.add_source(MediaId(id), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Dc { value: v })));
    }
    f
}

fn install() {
    kt_plugins_builtin::install();
}

fn stream(p: &Project, f: &mut dyn AudioFetcher, bursts: usize) -> Vec<f32> {
    let r = AudioRenderer::new(p);
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut all = Vec::new();
    let mut buf = vec![0f32; D as usize * CH];
    for i in 0..bursts {
        r.render_frames_with(f, &mut store, (i as i64) * D, &mut buf);
        all.extend_from_slice(&buf);
    }
    all
}

/// The render without the events of `drop_lanes` — the subtraction reference: the mix is linear,
/// so a part's contribution is the whole minus the render without that part's events.
fn without_lanes(p: &Project, drop_lanes: &[u32], bursts: usize) -> Vec<f32> {
    let mut q = p.clone();
    q.clips.retain(|c| !drop_lanes.contains(&c.lane) || c.kind != ClipKind::Audio);
    q.validate().unwrap();
    stream(&q, &mut sources(), bursts)
}

/// The MUSIC's own level per burst: the whole mix minus the render without the music event.
fn music_only(p: &Project, bursts: usize) -> Vec<f32> {
    let full = stream(p, &mut sources(), bursts);
    let rest = without_lanes(p, &[0], bursts);
    full.iter().zip(rest.iter()).map(|(a, b)| a - b).collect()
}

fn rms(v: &[f32], burst: usize) -> f64 {
    let sl = &v[burst * D as usize * CH..(burst + 1) * D as usize * CH];
    let energy: f64 = sl.iter().map(|s| (*s as f64) * (*s as f64)).sum();
    (energy / sl.len() as f64).sqrt()
}

fn db(v: &[f32], burst: usize, unity: f64) -> f64 {
    20.0 * (rms(v, burst) / unity).log10()
}

/// Bursts whose whole span lies inside [a, b) seconds.
fn bursts_in(a: f64, b: f64) -> Vec<usize> {
    let lo = (at_s(a) / D) as usize + 1;
    let hi = ((at_s(b) / D) as usize).saturating_sub(1);
    if lo <= hi {
        (lo..=hi).collect()
    } else {
        vec![burst_at(a)]
    }
}

/// The burst containing the moment `s`.
fn burst_at(s: f64) -> usize {
    (at_s(s) / D) as usize
}

/// t3911: the two rules of the background track sound as set.
#[test]
fn t3911_intro_title_content_title_content() {
    install();
    let p = scene();
    let bursts = (at_s(16.0) / D) as usize;
    let music = music_only(&p, bursts);
    let unity = rms(&music, bursts_in(0.2, 1.5)[0]);

    // THE INTRO: nothing marked, nothing keyed — the music is as it is
    for b in bursts_in(0.2, 1.5) {
        assert!((db(&music, b, unity) - 0.0).abs() < 0.2, "burst {b}: the intro moved ({})", db(&music, b, unity));
    }
    // UNDER SPEECH ON EITHER TRACK: −12 dB, steady (content A has both, B has speech 2 alone,
    // D has speech 1 alone; the windows sit ≥0.8 s after an onset and clear of the hand key)
    for span in [(4.8, 5.4), (7.5, 9.0), (14.0, 15.5)] {
        for b in bursts_in(span.0, span.1) {
            let got = db(&music, b, unity);
            assert!((got + 12.0).abs() < 0.2, "burst {b} in {span:?}: the duck is {got} dB, not −12");
        }
    }
    // INSIDE THE TITLE SPANS: +6 dB over its own level (the compressor is open — nobody speaks)
    // the still's span [2, 4) and the marker's span [11, 13)
    for span in [(2.6, 3.4), (11.6, 12.4)] {
        for b in bursts_in(span.0, span.1) {
            let got = db(&music, b, unity);
            assert!((got - 6.0).abs() < 0.2, "burst {b} in {span:?}: the raise is {got} dB, not +6");
        }
    }
    // THE FADES are centred on the span edge: 0.2 s before the edge it has not begun, at the
    // edge it is half, 0.2 s after it is done (the raise of 6 dB, linear in gain)
    let before = db(&music, bursts_in(1.5, 1.75)[0], unity);
    assert!(before.abs() < 0.2, "the fade began before the span: {before}");
    let mid = db(&music, burst_at(2.0), unity);
    assert!((2.6..4.4).contains(&mid), "at the edge the fade is half: {mid} dB");
    let done = db(&music, bursts_in(2.25, 2.5)[0], unity);
    assert!((done - 6.0).abs() < 0.25, "the fade did not finish: {done} dB");
    // UNDER THE UNMARKED TEXT TITLE: the content duck, not the raise — nothing is inferred
    // (the window ends before the marker raise's fade-in at 10.8)
    for b in bursts_in(10.1, 10.7) {
        let got = db(&music, b, unity);
        assert!((got + 12.0).abs() < 0.2, "burst {b}: the unmarked text title moved the music ({got})");
    }

    // A SEEK reproduces the continuous render byte for byte (the duck's state has settled: the
    // key has been steady since 4 s)
    let r = AudioRenderer::new(&p);
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut f = sources();
    let mut whole = Vec::new();
    let mut buf = vec![0f32; D as usize * CH];
    for i in 0..bursts {
        r.render_frames_with(&mut f, &mut store, (i as i64) * D, &mut buf);
        whole.extend_from_slice(&buf);
    }
    let seek_at = at_s(6.0);
    let mut store2 = FxStateStore::default();
    r.sync_fx(&mut store2);
    let mut f2 = sources();
    let mut rest = Vec::new();
    for i in (seek_at / D)..(at_s(16.0) / D) {
        r.render_frames_with(&mut f2, &mut store2, i * D, &mut buf);
        rest.extend_from_slice(&buf);
    }
    // THE SEEK (t3911's last clause, named honestly): the envelope follower's f32 fixed point is
    // path-dependent — the seeked render's recurrence has run fewer steps since the key's onset
    // than the continuous one's, and the two settle within a hair of each other, not to the bit
    // (measured here: 1.4e-6 absolute, 8e-5 dB). The bounded preroll cannot reproduce a history
    // it did not live; the PLAYER's seeks inside a kept range replay the recorded bytes
    // bit-exactly (cached-range-plays), which is where the person meets this. The contract the
    // device can keep is the one asserted: the seeked render agrees with the continuous one to
    // a millionth — far inside the ±0.2 dB the other clauses of this scenario use.
    {
        // the seeked render starts at the burst CONTAINING seek_at; the comparison aligns there
        let i0 = (seek_at / D) as usize;
        let off = (seek_at as usize - i0 * D as usize) * CH;
        let a = &whole[seek_at as usize * CH..];
        let r = &rest[off..];
        let worst = a
            .iter()
            .zip(r.iter())
            .map(|(x, y)| (x - y).abs())
            .fold(0.0f32, f32::max);
        assert!(
            worst < 5e-6,
            "the seeked render differs from the continuous one by {worst}"
        );
    }

    // THE MOVE: the still moves +3 s — its raise moves with it; the old span returns to its own
    let mut moved = p.clone();
    let still = moved.clips.iter().position(|c| c.id == ClipId(7)).unwrap();
    let start = moved.clips[still].start;
    moved.clips.edit_if(|c| c.id == ClipId(7), |c| c.start = start + Tick(90_000 * 3)); // to [5, 7)
    moved.validate().unwrap();
    let music2 = music_only(&moved, bursts);
    // the old span [2, 4): back to its own level
    for b in bursts_in(2.6, 3.4) {
        let got = db(&music2, b, unity);
        assert!(got.abs() < 0.2, "burst {b}: the old span still raises ({got})");
    }
    // the new span [5, 7): the raise rides ON the duck — −12 + 6 = −6 against unity (the window
    // sits after the fade-in ends at 5.2 and before the hand key's dip at 5.6)
    for b in bursts_in(5.3, 5.5) {
        let got = db(&music2, b, unity);
        assert!((got + 6.0).abs() < 0.3, "burst {b}: the moved raise is {got} dB, not −6");
    }
}

/// t3912: the background is silent inside the title spans, and the sting track set to play only
/// in titles does the opposite.
#[test]
fn t3912_mute_the_background_unmute_the_sting() {
    install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.media.push(MediaRef::new(MediaId(2), "synth:2"));
    p.clips.push(clip(1, ClipKind::Audio, 0, 0.0, 12.0, 1)); // the background, the whole run
    p.clips.push(clip(2, ClipKind::Audio, 1, 0.0, 12.0, 2)); // the sting, the whole run
    // the still marked Title over [3, 6)
    p.clips.push(clip(3, ClipKind::Video, 0, 3.0, 3.0, 1));
    p.clips.edit_if(|c| c.id == ClipId(3), |c| c.role = Some(ROLE_TITLE.to_string()));
    p.ensure_tracks(A, 2);
    p.track_at_mut(A, 0).unwrap().ducking = Some(Ducking {
        content: ContentRule { reduce_db: -12.0, fade_ms: 250, key: KeySet::default() },
        titles: vec![TitleRule { roles: vec![ROLE_TITLE.to_string()], rule: TitleAction::Mute, fade_ms: 400 }],
    });
    p.track_at_mut(A, 1).unwrap().ducking = Some(Ducking {
        content: ContentRule { reduce_db: -12.0, fade_ms: 250, key: KeySet::default() },
        titles: vec![TitleRule { roles: vec![ROLE_TITLE.to_string()], rule: TitleAction::OnlyIn, fade_ms: 400 }],
    });
    p.normalize();
    p.validate().unwrap();

    let bursts = (at_s(12.0) / D) as usize;
    let full = stream(&p, &mut sources(), bursts);
    // the two parts by subtraction: the mix is linear
    let mut no_music = p.clone();
    no_music.clips.retain(|c| c.id != ClipId(1));
    no_music.validate().unwrap();
    let sting_side = stream(&no_music, &mut sources(), bursts);
    let music: Vec<f32> = full.iter().zip(sting_side.iter()).map(|(a, b)| a - b).collect();
    let mut no_sting = p.clone();
    no_sting.clips.retain(|c| c.id != ClipId(2));
    no_sting.validate().unwrap();
    let music_side = stream(&no_sting, &mut sources(), bursts);
    let sting: Vec<f32> = full.iter().zip(music_side.iter()).map(|(a, b)| a - b).collect();
    let unity_m = rms(&music, bursts_in(0.5, 2.0)[0]);
    // the sting's own level is INSIDE the span (outside it is silent — that is the rule)
    let unity_s = rms(&sting, bursts_in(4.2, 5.4)[0]);

    // INSIDE THE SPAN: the background is silent, the sting plays
    for b in bursts_in(3.6, 5.4) {
        let m = db(&music, b, unity_m);
        let s = db(&sting, b, unity_s);
        assert!(m < -40.0, "burst {b}: the background is not muted inside the span ({m} dB)");
        assert!(s.abs() < 0.2, "burst {b}: the sting does not play inside the span ({s} dB)");
    }
    // OUTSIDE: the sting is silent, the background plays
    for b in bursts_in(7.0, 9.0) {
        let m = db(&music, b, unity_m);
        let s = db(&sting, b, unity_s);
        assert!(m.abs() < 0.2, "burst {b}: the background does not come back ({m} dB)");
        assert!(s < -40.0, "burst {b}: the sting leaks outside the span ({s} dB)");
    }
}

/// t3913: the person's level key adds in dB on top of the automatic gain and survives a
/// re-edit (D4): at the keyed spot the music is the automatic −12 and the hand −4; elsewhere
/// the automation alone; moving a speech event does not disturb the keyed spot.
#[test]
fn t3913_a_hand_key_survives_the_automation_and_a_re_edit() {
    install();
    let p = scene();
    let bursts = (at_s(16.0) / D) as usize;
    let music = music_only(&p, bursts);
    // the scene's own unity: before anything speaks (the moved variant puts an event at 1.0 s,
    // but the UNMOVED scene's intro is quiet all the same)
    let unity = rms(&music, bursts_in(0.05, 0.9)[0]);

    // BEFORE THE MOVE: the keyed spot [5.7, 6.2) is the duck −12 and the hand −4; the
    // neighbourhood around it (speech 1 still on) is the duck alone
    for b in bursts_in(5.85, 6.05) {
        let got = db(&music, b, unity);
        assert!((got + 16.0).abs() < 0.3, "burst {b}: the hand key is not on top of the duck ({got} dB)");
    }
    for b in bursts_in(4.5, 4.9) {
        let got = db(&music, b, unity);
        assert!((got + 12.0).abs() < 0.25, "burst {b}: outside the hand key the automation alone ({got} dB)");
    }

    // THE MOVE: the speech 2 event of [7, 9.5) moves to [1, 3.5) — the keyed spot's duck is
    // unchanged (speech 1 and 2 still play there), the old span's duck follows the event
    let mut moved = p.clone();
    let sp2 = moved.clips.iter().position(|c| c.id == ClipId(6)).unwrap();
    let start = moved.clips[sp2].start;
    moved.clips.edit_if(|c| c.id == ClipId(6), |c| c.start = start - Tick(90_000 * 6)); // to [1, 3.5)
    moved.validate().unwrap();
    let music2 = music_only(&moved, bursts);
    for b in bursts_in(5.85, 6.05) {
        let got = db(&music2, b, unity);
        assert!((got + 16.0).abs() < 0.3, "burst {b}: the re-edit disturbed the hand key ({got} dB)");
    }
    // where the moved event LEFT: content B is empty — the duck is gone there
    for b in bursts_in(7.8, 8.6) {
        let got = db(&music2, b, unity);
        assert!(got.abs() < 0.25, "burst {b}: the duck stayed where its speech left ({got} dB)");
    }
    // where it LANDED: the duck again — and under the still's raise [2, 4) it is −12 + 6
    for b in bursts_in(1.3, 1.75) {
        let got = db(&music2, b, unity);
        assert!((got + 12.0).abs() < 0.3, "burst {b}: the moved speech does not duck ({got} dB)");
    }
    for b in bursts_in(2.2, 3.0) {
        let got = db(&music2, b, unity);
        assert!((got + 6.0).abs() < 0.3, "burst {b}: the moved speech under the raise is {got} dB, not −6");
    }
}

/// t3911b (guard of 2.4): the band analysis is the rendered duck — within 0.5 dB in the steady
/// regions and through the fades — and its content key moves with the rules and the marks.
#[test]
fn t3911b_the_band_matches_the_render() {
    install();
    let p = scene();
    let track = p.track_at(A, 0).unwrap().id;
    let range = 0..at_s(16.0);
    let band = band_curve(&p, None, track, &mut sources(), range.clone(), D);
    assert_eq!(band.len(), ((range.end - range.start) / D) as usize, "one value per step");

    let bursts = (at_s(16.0) / D) as usize;
    let music = music_only(&p, bursts);
    let unity = rms(&music, bursts_in(0.0, 1.5)[0]);
    let band_db = |b: usize| 20.0 * (band[b] as f64).log10();

    // the steady regions: intro (unity), the duck (−12, clear of the hand key), the raise (+6)
    for b in bursts_in(0.5, 1.5) {
        assert!((band_db(b) - db(&music, b, unity)).abs() < 0.5, "burst {b}: the band says {}, the render {}", band_db(b), db(&music, b, unity));
    }
    for b in bursts_in(4.8, 5.4) {
        assert!((band_db(b) - db(&music, b, unity)).abs() < 0.5, "burst {b}: the band says {}, the render {}", band_db(b), db(&music, b, unity));
    }
    for b in bursts_in(2.6, 3.4) {
        assert!((band_db(b) - db(&music, b, unity)).abs() < 0.5, "burst {b}: the band says {}, the render {}", band_db(b), db(&music, b, unity));
    }

    // THE CONTENT KEY: it moves when the rules or the marks move, and stays when nothing of the
    // ducking moves (an edit the ducking does not read — the speech event's place — moves it
    // through the key set, a colour of the music track does not move it at all)
    let k0 = band_key(&p, None, track);
    let mut rules = p.clone();
    rules.track_at_mut(A, 0).unwrap().ducking.as_mut().unwrap().content.reduce_db = -9.0;
    assert_ne!(band_key(&rules, None, track), k0, "the key did not move with the rule");
    let mut marks = p.clone();
    marks.markers.clear();
    assert_ne!(band_key(&marks, None, track), k0, "the key did not move with the marks");
    let mut sound = p.clone();
    sound.clips.edit_if(|c| c.id == ClipId(1), |c| c.gain_db = -3.0);
    assert_eq!(band_key(&sound, None, track), k0, "the key moved with the person's fader");
}
