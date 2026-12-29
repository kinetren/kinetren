//! t973c (plugin-api-stage1, stage 3; capability `plugins`; determinism-relaxed D5): every audio kind keeps its SOUND.
//!
//! Every audio kind of `FxInstance::all()` renders four cases — the default, every numeric row at 70 % of its range, a
//! curve on its first Smooth row, and the default reversed (pitch also on the vocoder engine) — and each output is held to
//! the kind's stored reference (`references/t973c_<tag>.bin`) through the kind's `AudioTol` class (`audio_class`). The
//! references were stored from the hashes' last tree; a kind moves or speeds up within its class and nothing is re-stored.
//! Completeness lock: an audio kind without a reference or a class fails (t4180).

use kt_engine::testkit::{AudioTol, assert_audio_close, audio_class};
use kt_engine::{AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_model::*;
use kt_time::{AUDIO_CHANNELS, Tick};

const CH: usize = AUDIO_CHANNELS;
/// Half a second: the four cases of 21 kinds stay a few MB of references.
const DUR: i64 = 24_000;
const CASES: [&str; 4] = ["default", "at 70 %", "a curve", "reversed"];

fn refs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references")
}

fn project(fx: Vec<FxInstance>, auto: Vec<Vec<ParamCurve>>, reversed: bool, engine: PitchEngine) -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 64,
        height: 36,
        sample_rate: 48000,
        pitch_engine: engine,
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:clicks"));
    p.clips.push(ClipEvent {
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
        start: Tick(0),
        duration: Tick::from_audio_frames(DUR),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed,
        fx,
        fx_bypass: vec![],
        fx_auto: auto,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.validate().unwrap();
    p
}

fn render(fx: Vec<FxInstance>, auto: Vec<Vec<ParamCurve>>, reversed: bool, engine: PitchEngine) -> Vec<f32> {
    let p = project(fx, auto, reversed, engine);
    let r = AudioRenderer::new(&p);
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Clicks)));
    let mut store = FxStateStore::new();
    r.sync_fx(&mut store);
    let mut out = vec![0f32; DUR as usize * CH];
    let stats = r.render_frames_with(&mut f, &mut store, 0, &mut out);
    assert_eq!(stats.underruns, 0, "underrun on a fully available source");
    out
}

fn cases(f: &FxInstance) -> [Vec<f32>; 4] {
    let engine = if f.tag() == "pitch_shift" { PitchEngine::Vocoder } else { PitchEngine::Wsola };
    let mut at70 = f.clone();
    // the number rows only: an enum variant's passport had no others (a plugin's choice and flag
    // rows — filter's mode, delay's pingpong — were fields outside it), so the table compares alike
    for spec in f.param_specs().iter().filter(|s| s.ty == ParamType::Num) {
        at70.set_param(&spec.name, spec.min + 0.7 * (spec.max - spec.min));
    }
    // the first Smooth row this kind reads (a paired kind shares rows only its other half reads)
    let foreign: &[&str] = match f {
        FxInstance::Plugin(p) => p.manifest().decl.foreign_rows,
        _ => &[],
    };
    let curve = f.param_specs().iter().find(|s| s.kind == ParamKind::Smooth && !foreign.contains(&&*s.name)).map(|spec| {
        let to = spec.min + 0.3 * (spec.max - spec.min);
        vec![vec![ParamCurve {
            param: spec.name.to_string(),
            keys: AutoKey::linear(vec![
                AutoKey::at(Tick(0), spec.default),
                AutoKey::at(Tick::from_audio_frames(DUR), to),
            ]),
            source: Default::default(),
        }]]
    });
    [
        render(vec![f.clone()], vec![], false, PitchEngine::Wsola),
        render(vec![at70], vec![], false, engine),
        render(vec![f.clone()], curve.unwrap_or_default(), false, PitchEngine::Wsola),
        render(vec![f.clone()], vec![], true, PitchEngine::Wsola),
    ]
}

#[test]
fn t973c_a_moved_audio_kind_keeps_its_sound() {
    install();
    let audio: Vec<&FxInstance> = FxInstance::all().iter().filter(|f| f.is_audio()).collect();
    let mut problems = Vec::new();
    for f in &audio {
        let Some(tol) = audio_class(f.tag()) else {
            problems.push(format!("{}: no AudioTol class (t4180)", f.tag()));
            continue;
        };
        let got = cases(f);
        let name = format!("t973c_{}", f.tag());
        let stored = kt_time::testing::bytes_f32(&kt_time::testing::reference(&refs(), &name, || {
            got.iter().flat_map(|c| kt_time::testing::f32_bytes(c)).collect()
        }));
        let n = DUR as usize * CH;
        if stored.len() != 4 * n {
            problems.push(format!("{}: the reference holds {} samples, the cases {}", f.tag(), stored.len(), 4 * n));
            continue;
        }
        for (i, case) in CASES.iter().enumerate() {
            let label = format!("{} ({case})", f.tag());
            let r = std::panic::catch_unwind(|| assert_audio_close(&got[i], &stored[i * n..(i + 1) * n], tol, &label));
            if let Err(e) = r {
                problems.push(e.downcast_ref::<String>().cloned().unwrap_or(label));
            }
        }
    }
    assert!(problems.is_empty(), "an audio kind left its reference's class: {problems:#?}");
}

/// Test t4180 (determinism-relaxed D2): every audio kind has its `AudioTol` row, the audio twin of t329's completeness; a
/// new kind without one fails until its processing names its class.
#[test]
fn t4180_every_audio_kind_has_its_class() {
    install();
    let missing: Vec<&str> =
        FxInstance::all().iter().filter(|f| f.is_audio() && audio_class(f.tag()).is_none()).map(|f| f.tag()).collect();
    assert!(missing.is_empty(), "audio kinds with no AudioTol class: {missing:?}");
    assert_eq!(audio_class("gain"), Some(AudioTol::CLOSE));
}

/// The time-warp machinery of one curved, signed Slowed+Reverb, as numbers: the source windows
/// and the mirror axis (kt-fx), the frame map and its span (kt-model `clip_warp`), the A/V pair's
/// sync (`sync_warp_to_link_group` through `SetFx`/`SetFxAuto`) and `clip_slice`'s anchor and keys.
/// Every number is read through names (`get_param`, curves), never through the slot's type, so
/// the same text measures the variant and the plugin.
fn warp_digest() -> Vec<String> {
    const SEC: i64 = 90_000;
    let slowed = FxInstance::slowed_reverb(0.7, 0.3, 80.0);
    // a signed curve: slow, backward, fast (R.57) — on the material axis from source_in
    let src_in = Tick(SEC);
    let rate = ParamCurve {
        param: "rate".into(),
        keys: AutoKey::linear(vec![
            AutoKey::at(src_in, 0.5),
            AutoKey::at(Tick(src_in.0 + 2 * SEC), -0.4),
            AutoKey::at(Tick(src_in.0 + 4 * SEC), 1.2),
        ]),
        source: Default::default(),
    };
    let mut out = Vec::new();
    for reversed in [false, true] {
        let mut p = project(vec![slowed.clone()], vec![vec![rate.clone()]], reversed, PitchEngine::Wsola);
        let c = &mut p.clips[0];
        c.source_in = src_in;
        c.duration = Tick(4 * SEC);
        let c = c.clone();
        // the frame map (kt-model) — the video side of the warp
        let w = kt_model::clip_warp(&c).expect("a warped clip has a map");
        out.push(format!("rev={reversed} map used={} span={:?} len={}", w.used(), w.span(), w.span_len()));
        for i in 0..=8 {
            let tl = c.duration.0 * i / 8;
            out.push(format!("  off({tl})={}", w.material_off(c.duration, reversed, tl)));
        }
        // the source windows and the mirror axis (kt-fx) — the audio side
        let len = c.duration.to_audio_frames();
        let auto = kt_model::AutoProfiles::from_curves_rev(&c.fx_auto, c.source_in.to_audio_frames(), len, reversed);
        out.push(format!("  used={} avg={:.12}", kt_fx::chain_source_used(&c.fx, &auto, len), kt_model::chain_avg_rate(&c.fx, &auto)));
        for (a, b) in [(0, 4800), (48_000, 60_000), (96_000, 120_000), (len - 4800, len)] {
            out.push(format!("  win({a}..{b})={:?}", kt_fx::chain_source_window_ext(&c.fx, &auto, len, 0..len, a..b)));
        }
        // clip_slice's anchor and the keys it moves (a cut at 1.5 s)
        let piece = kt_model::clip_slice(&c, kt_time::TickRange::new(Tick(c.start.0 + SEC * 3 / 2), Tick(c.start.0 + c.duration.0)), ClipId(9));
        let keys: Vec<(i64, f64)> = piece.fx_auto[0].iter().find(|cu| cu.param == "rate").unwrap().keys.iter().map(|k| (k.t.0, k.v)).collect();
        out.push(format!("  slice src_in={} keys={keys:?}", piece.source_in.0));
    }
    // the A/V pair: a warp set on the audio half reaches the video half (speed and its curve only)
    let mut p = project(vec![], vec![], false, PitchEngine::Wsola);
    let mut v = p.clips[0].clone();
    v.id = ClipId(2);
    v.kind = ClipKind::Video;
    p.clips.push(v);
    p.validate().unwrap();
    let mut m = TimelineModel::new(p);
    m.apply(Command::LinkClips { ids: vec![ClipId(1), ClipId(2)], group: GroupId(1) }).unwrap();
    m.apply(Command::SetFx { id: ClipId(1), fx: vec![FxInstance::slowed_reverb(0.6, 0.4, 70.0)] }).unwrap();
    m.apply(Command::SetFxAuto { id: ClipId(1), auto: vec![vec![rate.clone()]] }).unwrap();
    let video = m.project().clips.iter().find(|c| c.id == ClipId(2)).unwrap();
    let keys: Vec<(i64, f64)> = video.fx_auto.first().and_then(|cs| cs.iter().find(|cu| cu.param == "rate")).map(|cu| cu.keys.iter().map(|k| (k.t.0, k.v)).collect()).unwrap_or_default();
    out.push(format!(
        "pair: video slots={} rate={:?} mix={:?} keys={keys:?}",
        video.fx.len(),
        video.fx.first().and_then(|f| f.get_param("rate")),
        video.fx.first().and_then(|f| f.get_param("mix")),
    ));
    out
}

/// xxh3 of `warp_digest` — printed on the variant (before 3b.2) with `KT_PRINT_GOLDEN=1`.
const WARP_GOLDEN: u64 = 0x2258eee3ce5a93f0;

/// t996 (plugin-api-stage1, D11.5; capability `plugins`): a declared time warp drives the source
/// the way the variant did — the source windows, the mirror axis, the frame map, the A/V pair's
/// sync and `clip_slice`'s anchor equal the variant's numbers (`WARP_GOLDEN`, printed before the
/// move); the sound is t973c's slowed_reverb row and GOLDEN_AUDIO (t11).
#[test]
fn t996_a_declared_time_warp_drives_the_source_like_the_variant() {
    install();
    let d = warp_digest();
    let h = xxhash_rust::xxh3::xxh3_64(d.join("\n").as_bytes());
    if std::env::var("KT_PRINT_GOLDEN").is_ok() {
        println!("{}\nconst WARP_GOLDEN: u64 = 0x{h:016x};", d.join("\n"));
        return;
    }
    assert_eq!(h, WARP_GOLDEN, "the warp machinery moved:\n{}", d.join("\n"));

    // the DECLARATION is the door (D11.5): a time effect the host has never heard of — a rate row
    // and nothing else — consumes the source exactly as Slowed+Reverb at the same rate does
    let rate = ParamCurve {
        param: "rate".into(),
        keys: AutoKey::linear(vec![AutoKey::at(Tick(0), 0.5), AutoKey::at(Tick(180_000), -0.4)]),
        source: Default::default(),
    };
    let map = |f: FxInstance| {
        let mut p = project(vec![f], vec![vec![rate.clone()]], false, PitchEngine::Wsola);
        p.clips[0].duration = Tick(360_000);
        let c = p.clips[0].clone();
        let w = kt_model::clip_warp(&c).expect("a declared warp has a map");
        let len = c.duration.to_audio_frames();
        let auto = kt_model::AutoProfiles::from_curves_rev(&c.fx_auto, 0, len, false);
        let offs: Vec<i64> = (0..=8).map(|i| w.material_off(c.duration, false, c.duration.0 * i / 8)).collect();
        (w.used(), w.span(), offs, kt_fx::chain_source_used(&c.fx, &auto, len), kt_model::chain_avg_rate(&c.fx, &auto))
    };
    let mut echo = FxInstance::plugin("warp_echo").expect("the test plugin is installed");
    assert!(echo.set_warp_rate(0.7), "warp_echo has no rate row");
    assert_eq!(map(echo), map(FxInstance::slowed_reverb(0.7, 0.0, 60.0)), "the declared warp is not the variant's machinery");

    // ONE warp slot per chain: a second is refused by the command, named
    let mut m = TimelineModel::new(project(vec![], vec![], false, PitchEngine::Wsola));
    let two = vec![FxInstance::slowed_reverb(0.7, 0.0, 60.0), FxInstance::plugin("warp_echo").unwrap()];
    assert!(
        matches!(m.apply(Command::SetFx { id: ClipId(1), fx: two }), Err(CommandError::TwoTimeWarps(ClipId(1), _))),
        "a second warp slot in one chain was accepted"
    );
}

/// The plugin set of this binary: the built-ins plus `warp_echo` (t996), installed once.
fn install() {
    kt_plugins_builtin::install_with(|reg| {
        reg.register_for_test(std::sync::Arc::new(WarpEcho::new())).expect("warp_echo registers");
    });
}

/// A test time effect: a rate row and a time-warp declaration, its audio a pass-through. The warp
/// machinery has no line naming it.
struct WarpEcho {
    m: kt_plugin_api::Manifest,
}

impl WarpEcho {
    fn new() -> WarpEcho {
        use kt_plugin_api::*;
        WarpEcho {
            m: Manifest {
                id: "warp_echo".into(),
                media: Media::AudioFx,
                passport: vec![ParamSpec::num("rate", -32.0, 32.0, 1.0, 0.01, ParamUnit::Ratio, ParamKind::Smooth)],
                rows: vec![RowDecl { store: Store::F64, omit_default: false }],
                decl: Decl { time_warp: Some(TimeWarp { rate_row: 0, frames_row: None }), ..Decl::default() },
                ui: UiDecl { name: "Warp echo", category_key: "fxreg.cat.timestretch", keywords_key: "fxreg.kw.slowedreverb", ..UiDecl::default() },
            },
        }
    }
}

impl kt_plugin_api::Plugin for WarpEcho {
    fn manifest(&self) -> &kt_plugin_api::Manifest {
        &self.m
    }
    fn audio(&self) -> Option<&dyn kt_plugin_api::AudioKernel> {
        Some(self)
    }
}

impl kt_plugin_api::AudioKernel for WarpEcho {
    fn build(&self, _opts: &kt_plugin_api::HostOpts) -> Box<dyn kt_plugin_api::AudioState> {
        Box::new(Pass)
    }
}

struct Pass;

impl kt_plugin_api::AudioState for Pass {
    fn apply(&mut self, _k: &[f64], _structural: bool) {}
    fn process(&mut self, _buf: &mut [f32], _pos: i64, _key: Option<&[f32]>) {}
    fn reset(&mut self) {}
}
