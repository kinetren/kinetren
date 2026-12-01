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
        settings_explicit: false,
    }
}

fn event(fx: Vec<FxInstance>, fx_in: Vec<SlotInputs>) -> ClipEvent {
    ClipEvent {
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
    let ms = tail.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / tail.len() as f64;
    10.0 * ms.log10()
}

fn sum() -> FxInstance {
    FxInstance::Merge { mode: MergeMode::Sum, mix: 1.0 }
}

fn merged(main: FxIn, second: FxIn) -> SlotInputs {
    SlotInputs { main, second: Some(second), matte: None, source: None }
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
        let dry = level_db(&render(hz, vec![], vec![]));
        let wet = level_db(&back(hz));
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
