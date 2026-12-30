//! The mixdown's "stands still" runs (kernel-specialization; capability `audio-render`).
//!
//! t2173 — the mixdown splits a block into runs of constant weight (one multiply per sample) and
//! ramp runs (the per-sample formula). An edit with every kind of weight — gains, crossfades with
//! handles in all four curves, a fade from nothing and to nothing, two and three overlapping events,
//! an overlaid transition, a reversed event, events with effects and a ringing tail — renders in
//! bursts and in odd slices the same bytes, on the specialized path, inside `cpu::with_general` and on
//! the baseline path (a constant run multiplies at the CPU's level, `fast!`): each path repeats its
//! bytes, the paths are within `CLOSE` of each other and of the stored mix (determinism-relaxed D5;
//! stored from the tree whose digests were printed before the runs, d5d5b6b9).

use kt_engine::{AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_CHANNELS, Tick};

const CH: usize = AUDIO_CHANNELS;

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
    p.overlap_layers = true;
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
        fx: vec![],
        fx_bypass: vec![],
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn reverb(mix: f32) -> FxInstance {
    FxInstance::plugin_with("slowed_reverb", &[1.0, mix as f64, 60.0, 0.4, 0.7, 1.0, 0.0, 0.0, 1.0]).unwrap()
}

fn transition(id: u64, a: Option<u64>, b: Option<u64>, i: i64, o: i64, curve: AudioCurve) -> TransitionEvent {
    TransitionEvent {
        id: TransitionId(id),
        a: a.map(ClipId),
        b: b.map(ClipId),
        in_offset: Tick::from_audio_frames(i),
        out_offset: Tick::from_audio_frames(o),
        kind: TransitionKind::Crossfade,
        audio: curve,
        auto: vec![],
        invert: false,
    }
}

/// (name, the edit). `fx` puts an effect on the events that otherwise play plain.
fn edits() -> Vec<(&'static str, Project)> {
    let mut out = Vec::new();
    for fx in [false, true] {
        let mut p = base_project();
        let curves = [AudioCurve::EqualPower, AudioCurve::Linear, AudioCurve::SCurve, AudioCurve::Exponential];
        // lane 0: four joints, one per curve, with handles; a fade from nothing at the start and to
        // nothing at the end; gains that are not 1
        let mut start = 4_000i64;
        for k in 0..5u64 {
            let mut c = clip(1 + k, 1 + k % 2, 0, start, 20_000, 3_000 + 500 * k as i64);
            c.gain_db = -2.0 * k as f32;
            if fx && k % 2 == 1 {
                c.fx = vec![reverb(0.3)];
            }
            p.clips.push(c);
            start += 20_000;
        }
        for k in 0..4u64 {
            p.transitions.push(transition(1 + k, Some(1 + k), Some(2 + k), 1_500, 2_500, curves[k as usize]));
        }
        p.transitions.push(transition(10, None, Some(1), 0, 3_000, AudioCurve::SCurve));
        p.transitions.push(transition(11, Some(5), None, 4_000, 0, AudioCurve::Linear));
        // lane 1: two overlapping (equal power), then three at one point (1/N), a reversed one
        let mut a = clip(20, 2, 1, 0, 30_000, 0);
        a.gain_db = 3.0;
        let b = clip(21, 1, 1, 18_000, 30_000, 1_000);
        let c = clip(22, 2, 1, 40_000, 30_000, 2_000);
        let mut d = clip(23, 1, 1, 44_000, 10_000, 5_000);
        d.reversed = true;
        if fx {
            a.fx = vec![reverb(0.5)];
        }
        p.clips.extend([a, b, c, d]);
        // lane 2: an overlaid transition (its curve instead of the built-in overlap)
        let e = clip(30, 1, 2, 10_000, 30_000, 0);
        let mut f = clip(31, 2, 2, 30_000, 30_000, 0);
        if fx {
            f.fx = vec![reverb(0.2)];
        }
        p.clips.extend([e, f]);
        p.transitions.push(transition(30, Some(30), Some(31), 0, 0, AudioCurve::Linear));
        p.normalize();
        p.validate().unwrap();
        out.push((if fx { "with effects" } else { "plain" }, p));
    }
    out
}

fn fetcher() -> DirectFetcher {
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp)));
    f.add_source(MediaId(2), Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Sine { hz: 220.0 })));
    f
}

/// The whole edit rendered in slices of `step` frames from frame 0.
fn render(p: &Project, step: usize) -> Vec<f32> {
    let r = AudioRenderer::new(p);
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);
    let mut f = fetcher();
    let total = 110_000usize;
    let mut out = vec![0f32; total * CH];
    let mut pos = 0usize;
    while pos < total {
        let n = step.min(total - pos);
        r.render_frames_with(&mut f, &mut store, pos as i64, &mut out[pos * CH..(pos + n) * CH]);
        pos += n;
    }
    out
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// (edit, the mix in bursts) on the path the thread runs; the mix in slices of 777 frames is the same bytes.
fn mixes() -> Vec<(&'static str, Vec<f32>)> {
    let mut v = Vec::new();
    for (name, p) in edits() {
        let bursts = render(&p, 1024);
        assert!(bits(&bursts) == bits(&render(&p, 777)), "{name}: slices of 777 frames give other bytes than bursts");
        v.push((name, bursts));
    }
    v
}

#[test]
fn t2173_mixdown_runs_keep_the_bytes() {
    use kt_engine::testkit::{AudioTol, assert_audio_close};
    kt_plugins_builtin::install();
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let spec = mixes();
    let general = kt_plugin_api::cpu::with_general(mixes);
    let baseline = kt_plugin_api::cpu::with_baseline(mixes);
    for ((name, a), (_, b)) in spec.iter().zip(mixes()) {
        assert!(bits(a) == bits(&b), "{name}: the specialized path does not repeat its bytes");
    }
    for (((name, s), (_, g)), (_, b)) in spec.iter().zip(&general).zip(&baseline) {
        let stored = format!("t2173_{}", name.replace(' ', "_"));
        let want = kt_time::testing::bytes_f32(&kt_time::testing::reference(&refs, &stored, || kt_time::testing::f32_bytes(s)));
        // the scene's worst kind is the Slowed+Reverb of the events with effects: CLOSE
        assert_audio_close(s, &want, AudioTol::CLOSE, &format!("{name}: specialized"));
        assert_audio_close(g, s, AudioTol::CLOSE, &format!("{name}: general against specialized"));
        assert_audio_close(b, s, AudioTol::CLOSE, &format!("{name}: baseline against specialized"));
    }
}

// ---- t2171: every audio kind, at rest and moving ------------------------------------------------

use kt_fx::audio::cost;
use kt_plugin_api::{ParamKind, ParamType};

/// Every smooth number of the kind moved to the middle between its default and an end: a person
/// turning every knob at once, which the smoothers glide through and then rest at.
fn moved(f: &FxInstance) -> Option<FxInstance> {
    let mut m = f.clone();
    let mut any = false;
    for s in f.param_specs() {
        if s.kind != ParamKind::Smooth || s.ty != ParamType::Num {
            continue;
        }
        let to = if s.max > s.default { (s.default + s.max) * 0.5 } else { (s.default + s.min) * 0.5 };
        any |= m.set_param(&s.name, to);
    }
    any.then_some(m)
}

/// The stimulus with every other quarter second silent: envelopes rise and fall through the
/// thresholds, smoothers and detectors settle in silence.
fn gapped(input: &[f32]) -> Vec<f32> {
    input.iter().enumerate().map(|(i, s)| if (i / 2 / 12_000) % 2 == 1 { 0.0 } else { *s }).collect()
}

/// (kind, scenario, output) for every audio kind.
fn kind_outputs() -> Vec<(String, &'static str, Vec<f32>)> {
    kt_plugins_builtin::install();
    // two seconds: a one-pole smoother reaches its fixed point (`still`) about ten time constants after a move, 0.2 s at
    // 20 ms and 1 s for the delay's 100 ms, so the paths are compared where the moved knobs stand still again
    let input = cost::stimulus(2 * 48_000);
    let quiet: Vec<f32> = input.iter().map(|s| s * 0.01).collect();
    let gaps = gapped(&input);
    let mut v = Vec::new();
    for f in FxInstance::all().iter().filter(|f| f.is_audio()) {
        let tag = f.tag().to_string();
        let one = std::slice::from_ref(f);
        v.push((tag.clone(), "quiet", cost::chain_output(one, &quiet)));
        v.push((tag.clone(), "gaps", cost::chain_output(one, &gaps)));
        if let Some(m) = moved(f) {
            v.push((tag.clone(), "moved", cost::switched_output(f, &m, &input)));
            v.push((tag.clone(), "back", cost::switched_output(&m, f, &gaps)));
        }
        if let Some(h) = cost::heavy(f) {
            v.push((tag.clone(), "to heavy", cost::switched_output(f, &h, &gaps)));
        }
        // the camera's decimating codecs (the resampler's histories run only there)
        for (codec, name) in [(1.0, "codec 1"), (2.0, "codec 2")] {
            let mut c = f.clone();
            if c.set_param("mic_codec", codec) {
                v.push((tag.clone(), name, cost::chain_output(std::slice::from_ref(&c), &gaps)));
            }
        }
    }
    v
}

/// Samples of a case's tail kept in its reference: half a second.
const STORED: usize = 48_000;

/// Every kind's outputs: each path repeats its bytes (level 2), the general path (the form before the "stands
/// still" variants, d5d5b6b9) and the baseline path are within the kind's class of the specialized one, and the
/// specialized one within the class of its stored reference `t2171_<kind>` (every scenario's last half second, in order):
/// a change of the shared smoothers, re-tunes or rings moves both paths alike, and only the reference sees it
/// (determinism-relaxed D5; spec-engine's reading of 4ab9dda2, M1).
#[test]
fn t2171_every_kind_keeps_its_bytes_at_rest_and_moving() {
    use kt_engine::testkit::{assert_audio_close, audio_class};
    use kt_time::testing::{bytes_f32, f32_bytes, reference};
    let spec = kind_outputs();
    for ((k, s, a), (_, _, b)) in spec.iter().zip(kind_outputs()) {
        assert!(a.iter().map(|x| x.to_bits()).eq(b.iter().map(|x| x.to_bits())), "{k} {s}: the specialized path does not repeat its bytes");
    }
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let mut kinds: Vec<&str> = spec.iter().map(|(k, _, _)| k.as_str()).collect();
    kinds.dedup();
    for k in kinds {
        // each case's last half second: where the moved knobs stand still again (the reference's size, D5)
        let got: Vec<f32> = spec.iter().filter(|(c, _, _)| c == k).flat_map(|(_, _, o)| o[o.len() - STORED..].iter().copied()).collect();
        let want = bytes_f32(&reference(&refs, &format!("t2171_{k}"), || f32_bytes(&got)));
        let tol = audio_class(k).unwrap_or_else(|| panic!("{k} has no class (t4180)"));
        assert_audio_close(&got, &want, tol, &format!("t2171 {k}: specialized against its reference"));
    }
    for (path, other) in
        [("general", kt_plugin_api::cpu::with_general(kind_outputs)), ("baseline", kt_plugin_api::cpu::with_baseline(kind_outputs))]
    {
        assert_eq!(other.len(), spec.len(), "{path}: another set of cases");
        for ((k, s, a), (_, _, b)) in spec.iter().zip(&other) {
            let tol = audio_class(k).unwrap_or_else(|| panic!("{k} has no class (t4180)"));
            assert_audio_close(b, a, tol, &format!("{k} {s}: {path} against specialized"));
        }
    }
}

// ---- t2176: the specialized paths pay -------------------------------------------------------

/// (kind, scenario, its sets, the stimulus' scale, the most the specialized path may cost as a share
/// of the general one in the same run). The test profile measured 40 %, 54 % and 44 %; a bound
/// past them by a margin still says "the variant is taken and it pays".
#[rustfmt::skip]
const PAYS: &[(&str, &str, &[(&str, f64)], f32, f64)] = &[
    ("compressor", "quiet", &[], 0.01, 0.7),
    ("filter", "rest", &[], 1.0, 0.8),
    ("eq", "heavy at rest", &[("low_gain_db", 12.0), ("mid_gain_db", 12.0), ("high_gain_db", 12.0)], 1.0, 0.75),
];

#[test]
fn t2176_the_specialized_paths_pay() {
    kt_plugins_builtin::install();
    let input = cost::stimulus(48_000);
    let print = std::env::var("KT_PRINT_COST").is_ok();
    let mut bad = Vec::new();
    for &(tag, what, sets, scale, most) in PAYS {
        let mut f = FxInstance::all().iter().find(|f| f.tag() == tag).expect(tag).clone();
        for (k, v) in sets {
            assert!(f.set_param(k, *v), "{tag} has no row {k}");
        }
        let stim: Vec<f32> = input.iter().map(|s| s * scale).collect();
        let one = std::slice::from_ref(&f);
        // alternately, the minimum of three: each run times the kind against the reference block by block
        let (mut spec, mut general) = (f64::MAX, f64::MAX);
        for _ in 0..3 {
            spec = spec.min(cost::chain_cost(one, &stim, 5).ratio());
            general = general.min(kt_plugin_api::cpu::with_general(|| cost::chain_cost(one, &stim, 5)).ratio());
        }
        let share = spec / general.max(1e-9);
        if print {
            println!("{tag:<18} {what:<14} general {general:>7.2} ref, specialized {spec:>7.2} ref ({:.0} %)", share * 100.0);
        } else if share > most {
            bad.push(format!("{tag} {what}: the specialized path costs {:.0} % of the general one, bound {:.0} %", share * 100.0, most * 100.0));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
