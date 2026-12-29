//! t4306 (fx-graph-outputs D3; capability `plugins`): the crossover `band_split` gives its bands to the graph — the
//! low band on its line output, the others on its extra outputs — and merged by Sum they give the input back in
//! magnitude; a compressor on the low band before the merge changes only the lows.

use kt_engine::{AudioFetcher, AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::fx_graph::{FxIn, SlotInputs};
use kt_model::*;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS, Tick};

const CH: usize = AUDIO_CHANNELS;
const D: i64 = AUDIO_BURST_FRAMES as i64;
const BURSTS: i64 = 40;

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    }
}

fn event(fx: Vec<FxInstance>, fx_in: Vec<SlotInputs>) -> ClipEvent {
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
        id: ClipId(1),
        link_group: None,
        kind: ClipKind::Audio,
        lane: 0,
        start: Tick::ZERO,
        duration: Tick::from_audio_frames(BURSTS * D),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![false; fx.len()],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in,
    }
}

/// The sound of a sine at `hz` through `fx` wired by `fx_in`.
fn render(hz: f64, fx: Vec<FxInstance>, fx_in: Vec<SlotInputs>) -> Vec<f32> {
    kt_plugins_builtin::install();
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "synth:1"));
    p.clips.push(event(fx, fx_in));
    p.normalize();
    p.validate().expect("the chain is valid");
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz })));
    let r = AudioRenderer::new(&p);
    let mut store = FxStateStore::default();
    r.sync_fx(&mut store);
    let mut all = Vec::new();
    let mut buf = vec![0f32; D as usize * CH];
    for i in 0..BURSTS {
        r.render_frames_with(&mut f as &mut dyn AudioFetcher, &mut store, i * D, &mut buf);
        all.extend_from_slice(&buf);
    }
    all
}

/// The level of the second half (the filters settled), in dB.
fn level_db(v: &[f32]) -> f64 {
    let tail = &v[v.len() / 2..];
    rms_db(tail)
}

/// The level of the second half over a whole number of periods of `hz`: a window of a part period weighs a
/// phase-shifted sine otherwise (the bands' all-passes shift it), 0.03 dB at 80 Hz over 34 periods.
fn level_db_at(v: &[f32], hz: f64) -> f64 {
    let frames = v.len() / 2 / CH;
    let periods = (frames as f64 * hz / 48_000.0).floor();
    let n = (periods * 48_000.0 / hz).round() as usize;
    rms_db(&v[v.len() - n * CH..])
}

fn rms_db(tail: &[f32]) -> f64 {
    let ms = tail.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / tail.len() as f64;
    10.0 * ms.log10()
}

fn sum() -> FxInstance {
    FxInstance::Merge { mode: MergeMode::Sum, mix: 1.0 }
}

fn merged(main: FxIn, second: FxIn) -> SlotInputs {
    SlotInputs { main, second: Some(second), matte: None, ..Default::default() }
}

#[test]
fn t4306_three_bands_sum_back_and_one_is_processed_alone() {
    let split = || FxInstance::plugin("band_split").expect("band_split is a built-in");
    // the three bands merged back: low (slot 0's line output) + mid (its output 1) + high (its output 2)
    let back = |hz| {
        render(
            hz,
            vec![split(), sum(), sum()],
            vec![SlotInputs::default(), merged(FxIn::Slot(0), FxIn::Out(0, 1)), merged(FxIn::Prev, FxIn::Out(0, 2))],
        )
    };
    for hz in [80.0, 200.0, 700.0, 2_000.0, 5_000.0, 12_000.0] {
        let dry = level_db_at(&render(hz, vec![], vec![]), hz);
        let wet = level_db_at(&back(hz), hz);
        assert!((wet - dry).abs() < 0.01, "{hz} Hz: the bands do not sum back ({wet:.4} dB against {dry:.4} dB)");
    }
    // the split alone gives the low band: a high sine is gone from its line output
    let low_only = level_db(&render(12_000.0, vec![split()], vec![]));
    assert!(low_only < level_db(&render(12_000.0, vec![], vec![])) - 40.0, "the line output is not the low band ({low_only:.1} dB)");
    // a strong compressor on the low band before the merge: the lows drop, the highs keep their level
    let squeeze = || FxInstance::plugin_with("compressor", &[-40.0, 20.0, 1.0, 50.0, 0.0]).expect("the compressor");
    let pressed = |hz| {
        render(
            hz,
            vec![split(), squeeze(), sum(), sum()],
            vec![
                SlotInputs::default(),
                SlotInputs { main: FxIn::Slot(0), ..Default::default() },
                merged(FxIn::Prev, FxIn::Out(0, 1)),
                merged(FxIn::Prev, FxIn::Out(0, 2)),
            ],
        )
    };
    let (low_dry, high_dry) = (level_db(&render(80.0, vec![], vec![])), level_db(&render(12_000.0, vec![], vec![])));
    assert!(level_db(&pressed(80.0)) < low_dry - 6.0, "the compressed low band did not drop");
    assert!((level_db(&pressed(12_000.0)) - high_dry).abs() < 0.05, "the highs changed under the lows' compressor");
}

/// The largest difference of two renders, sample by sample.
fn max_diff(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

/// t4306b (fx-graph-outputs D4, the class walk's sound rows): the parts a kind gives sum back. The filter's line and its
/// "reject" are the input; stereo width's mid and side, an echo's and a reverb's dry and wet are the line output; and
/// reading the parts leaves the line output as it was.
#[test]
fn t4306b_the_parts_of_a_kind_sum_back() {
    kt_plugins_builtin::install();
    let kind = |id: &str, v: &[f64]| FxInstance::plugin_with(id, v).unwrap_or_else(|| panic!("{id} is a built-in"));
    let hz = 700.0;
    // the filter: pass + reject = the input
    let filter = || kind("filter", &[0.0, 800.0, 2.0]);
    let dry = render(hz, vec![], vec![]);
    let back = render(hz, vec![filter(), sum()], vec![SlotInputs::default(), merged(FxIn::Slot(0), FxIn::Out(0, 1))]);
    assert!(max_diff(&back, &dry) < 1e-5, "filter: pass + reject is not the input ({})", max_diff(&back, &dry));
    // the two extra outputs of each of these sum to its line output
    let kinds: [(&str, Vec<f64>); 3] =
        [("stereo_width", vec![1.5]), ("delay", vec![120.0, 0.5, 0.5, 0.0]), ("slowed_reverb", vec![1.0, 0.5])];
    for (id, v) in kinds {
        let line = render(hz, vec![kind(id, &v)], vec![]);
        let parts = render(hz, vec![kind(id, &v), sum()], vec![SlotInputs::default(), merged(FxIn::Out(0, 1), FxIn::Out(0, 2))]);
        assert!(max_diff(&parts, &line) < 1e-5, "{id}: its parts do not sum to its line output ({})", max_diff(&parts, &line));
        // reading one part leaves the line output as it was
        let read = render(
            hz,
            vec![kind(id, &v), kind("gain", &[-60.0]), sum()],
            vec![SlotInputs::default(), SlotInputs { main: FxIn::Out(0, 2), ..Default::default() }, merged(FxIn::Slot(0), FxIn::Prev)],
        );
        let quiet = 10f32.powf(-3.0);
        assert!(max_diff(&read, &line) < 2.0 * quiet, "{id}: reading a part moved the line output");
        assert!(level_db(&parts) > level_db(&dry) - 20.0, "{id}: silent parts");
    }
}

/// t4306c (fx-graph-outputs D4): a dynamics node's "gain" output is the gain it puts on each frame — 0..1, below 1 on
/// a loud input, the makeup left out.
#[test]
fn t4306c_dynamics_give_their_gain() {
    kt_plugins_builtin::install();
    let kind = |id: &str, v: &[f64]| FxInstance::plugin_with(id, v).unwrap_or_else(|| panic!("{id} is a built-in"));
    for (id, v) in [
        ("compressor", vec![-40.0, 20.0, 1.0, 50.0, 6.0]),
        ("limiter", vec![-20.0, -12.0, 5.0, 80.0]),
        ("gate", vec![-80.0, 1.0, 40.0, 100.0]),
    ] {
        let g = render(200.0, vec![kind(id, &v), kind("gain", &[0.0])], vec![SlotInputs::default(), SlotInputs { main: FxIn::Out(0, 1), ..Default::default() }]);
        let tail = &g[g.len() / 2..];
        assert!(tail.iter().all(|x| (0.0..=1.0 + 1e-6).contains(x)), "{id}: a gain out of 0..1");
        let mean = tail.iter().sum::<f32>() / tail.len() as f32;
        if id == "gate" {
            assert!(mean > 0.99, "{id}: an open gate's gain is not 1 ({mean})");
        } else {
            assert!(mean < 0.9 && mean > 0.0, "{id}: a loud sine's gain is not reduced ({mean})");
        }
    }
}

/// t4306d (fx-graph-outputs D9): one Sum takes the four bands of a crossover — its Background, its Foreground and two
/// further inputs — and gives what a cascade of three Sums gives, sample for sample, with a look-ahead node (the
/// limiter) on a further input: every input is aligned to the latest, as a second input is.
#[test]
fn t4306d_one_sum_of_four_bands_is_the_cascade() {
    kt_plugins_builtin::install();
    let split = || FxInstance::plugin_with("band_split", &[4.0, 150.0, 1_500.0, 6_000.0]).expect("band_split is a built-in");
    let limit = || FxInstance::plugin_with("limiter", &[-20.0, -12.0, 5.0, 80.0]).expect("the limiter");
    for hz in [80.0, 700.0, 3_000.0, 12_000.0] {
        // the cascade: ((low + b1) + b2) + limited b3
        let cascade = render(
            hz,
            vec![split(), limit(), sum(), sum(), sum()],
            vec![
                SlotInputs::default(),
                SlotInputs { main: FxIn::Out(0, 3), ..Default::default() },
                merged(FxIn::Slot(0), FxIn::Out(0, 1)),
                merged(FxIn::Prev, FxIn::Out(0, 2)),
                merged(FxIn::Prev, FxIn::Slot(1)),
            ],
        );
        let one = render(
            hz,
            vec![split(), limit(), sum()],
            vec![
                SlotInputs::default(),
                SlotInputs { main: FxIn::Out(0, 3), ..Default::default() },
                SlotInputs {
                    main: FxIn::Slot(0),
                    second: Some(FxIn::Out(0, 1)),
                    more: More::of(&[FxIn::Out(0, 2), FxIn::Prev]),
                    ..Default::default()
                },
            ],
        );
        assert!(max_diff(&one, &cascade) < 1e-6, "{hz} Hz: one Sum of four is not the cascade ({})", max_diff(&one, &cascade));
        assert!(level_db(&one) > level_db(&render(hz, vec![], vec![])) - 20.0, "{hz} Hz: silent");
    }
}

/// t4306e (fx-graph-outputs D10): the linear-phase crossover — its bands joined by one Sum are the input, sample for
/// sample within the audio tolerance (the host aligns the reported delay, `LIN_LATENCY`, as any look-ahead); its line
/// output alone is the low band; a band processed apart changes only its band. At every tested frequency, three and
/// four bands.
#[test]
fn t4306e_linear_phase_bands_sum_to_the_input() {
    kt_plugins_builtin::install();
    let split = |bands: f64| FxInstance::plugin_with("band_split", &[bands, 150.0, 1_500.0, 6_000.0, 1.0]).expect("band_split");
    let joined = |bands: usize| SlotInputs {
        main: FxIn::Slot(0),
        second: Some(FxIn::Out(0, 1)),
        more: More::of(&[FxIn::Out(0, 2), FxIn::Out(0, 3)][..bands - 2]),
        ..Default::default()
    };
    for hz in [60.0, 150.0, 700.0, 1_500.0, 3_000.0, 12_000.0] {
        let dry = render(hz, vec![], vec![]);
        for bands in [3usize, 4] {
            let back = render(hz, vec![split(bands as f64), sum()], vec![SlotInputs::default(), joined(bands)]);
            // the first block: the host's pre-roll covers the delay, so the whole render is compared
            let d = max_diff(&back, &dry);
            assert!(d < 1e-4, "{hz} Hz, {bands} bands: the linear-phase bands do not sum to the input ({d})");
        }
    }
    // the line output alone is the low band: a high sine is gone, a low one stays
    let low = |hz| level_db(&render(hz, vec![split(3.0)], vec![]));
    assert!(low(12_000.0) < level_db(&render(12_000.0, vec![], vec![])) - 50.0, "the line output is not the low band");
    assert!((low(60.0) - level_db(&render(60.0, vec![], vec![]))).abs() < 0.05, "the low band lost a low sine");
    // a gain of −60 dB on the top band before the merge: the highs drop, the lows stay
    let quiet_top = |hz| {
        render(
            hz,
            vec![split(3.0), FxInstance::plugin_with("gain", &[-60.0]).unwrap(), sum()],
            vec![
                SlotInputs::default(),
                SlotInputs { main: FxIn::Out(0, 2), ..Default::default() },
                SlotInputs { main: FxIn::Slot(0), second: Some(FxIn::Out(0, 1)), more: More::of(&[FxIn::Slot(1)]), ..Default::default() },
            ],
        )
    };
    assert!(level_db(&quiet_top(12_000.0)) < level_db(&render(12_000.0, vec![], vec![])) - 40.0, "the top band did not drop");
    // the top band's leak at 60 Hz is the lowpass's passband ripple (Kaiser β 6.5, about −65 dB): the lows keep their level
    let (kept, dry) = (level_db_at(&quiet_top(60.0), 60.0), level_db_at(&render(60.0, vec![], vec![]), 60.0));
    assert!((kept - dry).abs() < 0.01, "the lows moved under the top band's gain ({kept:.4} dB against {dry:.4} dB)");
}
