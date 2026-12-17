//! The audio effects' cost and bytes (audio-fx-cost; capabilities `audio-fx`, `plugins`).
//!
//! t1980 — every audio kind's node chain costs no more than its bound in units of the reference
//! kernel (`kt_fx::audio::cost`): a RATIO measured in the same run, block by block alternately, each block the minimum of nine rounds,
//! never a wall-clock limit. The bounds are about twice what the test profile measured when they
//! were set; a kind past its bound has grown a per-sample cost (a library call per sample, an
//! allocation, a walk) and is a finding, not noise.
//!
//! t1981 — the outputs the optimisations of audio-fx-cost had to keep: every kind at its defaults
//! and at its heavy settings, and three VHS Tape output switches mid-stream, on the CPU's path AND
//! on the baseline path (`kt_plugin_api::cpu`). Each path repeats its bytes (level 2); the two are
//! within the kind's `AudioTol` class of each other and of the stored reference (determinism-relaxed
//! D5; the references were stored from the tree whose digests were printed at db6df6eb).

use kt_fx::audio::cost;
use kt_model::FxInstance;

fn audio_kinds() -> Vec<&'static FxInstance> {
    kt_plugins_builtin::install();
    FxInstance::all().iter().filter(|f| f.is_audio()).collect()
}

/// Half a second: the length of t973c's references, long enough for every kind's envelopes and modulators.
const SECS_FRAMES: usize = 24_000;

/// (reference name, class tag, output) on the path the thread runs: per kind its defaults then its heavy
/// settings, then VHS Tape's three switches.
fn outputs() -> Vec<(String, String, Vec<f32>)> {
    let input = cost::stimulus(SECS_FRAMES);
    let mut v = Vec::new();
    for f in audio_kinds() {
        let mut out = cost::chain_output(std::slice::from_ref(f), &input);
        if let Some(h) = cost::heavy(f) {
            out.extend(cost::chain_output(&[h], &input));
        }
        v.push((format!("t1981_{}", f.tag()), f.tag().to_string(), out));
    }
    let mut sw = Vec::new();
    for (_, a, b) in cost::switches() {
        sw.extend(cost::switched_output(&a, &b, &input));
    }
    v.push(("t1981_vhs_switches".into(), "vhs_tape_sound".into(), sw));
    v
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn t1981_the_optimised_kernels_keep_their_bytes_on_both_paths() {
    use kt_engine::testkit::{assert_audio_close, audio_class};
    use kt_time::testing::{bytes_f32, f32_bytes, reference};
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let fast = outputs();
    let base = kt_plugin_api::cpu::with_baseline(outputs);
    for (path, run, again) in [("CPU's", &fast, outputs()), ("baseline", &base, kt_plugin_api::cpu::with_baseline(outputs))] {
        for ((name, _, a), (_, _, b)) in run.iter().zip(&again) {
            assert!(bits(a) == bits(b), "{name}: the {path} path does not repeat its bytes");
        }
    }
    for ((name, tag, f), (_, _, b)) in fast.iter().zip(&base) {
        let tol = audio_class(tag).unwrap_or_else(|| panic!("{tag} has no class (t4180)"));
        let want = bytes_f32(&reference(&refs, name, || f32_bytes(f)));
        assert_audio_close(f, &want, tol, &format!("{name} on the CPU's path"));
        assert_audio_close(b, &want, tol, &format!("{name} on the baseline path"));
        assert_audio_close(b, f, tol, &format!("{name}: the baseline path against the CPU's"));
    }
}

/// (kind, its bound at the defaults, at the heavy settings) in units of the reference kernel: twice
/// what the test profile measured at audio-fx-cost (release measures within a third of it), at
/// least one reference — a kind that costs nothing measures noise. For scale: before audio-fx-cost
/// VHS Tape's sound cost 55 at its defaults and 77 heavy (release), after it 22 and 31.
#[rustfmt::skip]
const BOUNDS: &[(&str, f64, f64)] = &[
    ("gain", 1.0, 0.0),
    ("slowed_reverb", 4.0, 4.0),
    // the warp alone: its kernel passes the sound through (edge-rate-stretch D4)
    ("slowed", 1.0, 0.0),
    ("filter", 1.0, 0.0),
    ("eq", 1.0, 2.0),
    ("distortion", 1.0, 0.0),
    ("bitcrusher", 1.0, 0.0),
    ("stereo_width", 1.0, 0.0),
    ("band_split", 4.0, 7.0),
    ("tremolo", 2.0, 0.0),
    ("auto_pan", 2.0, 0.0),
    ("vibrato", 6.0, 0.0),
    ("chorus", 11.0, 16.0),
    ("flanger", 7.0, 7.0),
    ("phaser", 11.0, 13.0),
    ("delay", 3.0, 3.0),
    ("compressor", 7.0, 8.0),
    ("gate", 1.0, 0.0),
    ("limiter", 3.0, 3.0),
    ("pitch_shift", 1.0, 28.0),
    ("vhs_tape_sound", 54.0, 71.0),
    ("datamosh_sound", 39.0, 39.0),
    ("camera_isp_sound", 62.0, 71.0),
];

/// Rounds per kind: each block's time is the minimum over them (`cost::chain_cost`).
const ROUNDS: usize = 9;

#[test]
fn t1980_every_audio_kind_costs_within_its_bound() {
    let input = cost::stimulus(48_000);
    let print = std::env::var("KT_PRINT_COST").is_ok();
    // The ratio is to a kernel of plain arithmetic. The kinds with an oscillator call the platform's libm a sample, and
    // under wine that call is into wine's own C: tremolo 2.92 and auto_pan 2.94 against a bound of 2, chorus 11.82 and
    // 17.31 against 11 and 16 (found-defects 1192). Wine is the test stand, not a system the program runs on: there every
    // kind is printed and none is judged, and the bound is judged where the kernels' own cost is what is measured.
    let wine = kt_time::testing::under_wine();
    let mut bad = Vec::new();
    for f in audio_kinds() {
        let Some(&(_, bd, bh)) = BOUNDS.iter().find(|(t, _, _)| *t == f.tag()) else {
            bad.push(format!("{}: no bound (a new kind measures itself with KT_PRINT_COST=1)", f.tag()));
            continue;
        };
        let cases = [(f.clone(), bd, "default")].into_iter().chain(cost::heavy(f).map(|h| (h, bh, "heavy")));
        for (fx, b, what) in cases {
            let c = cost::chain_cost(&[fx], &input, ROUNDS);
            if print || wine {
                println!("{:<18} {what:<8} {:>8.2} ref  ({:.3}% of real time)", f.tag(), c.ratio(), c.share * 100.0);
            } else if c.ratio() > b {
                bad.push(format!("{} {what}: {:.2} reference kernels, bound {b}", f.tag(), c.ratio()));
            }
        }
    }
    if wine {
        eprintln!("skipped under wine: the libm calls are the stand's and not a platform's; every kind's ratio is printed");
        return;
    }
    assert!(bad.is_empty(), "an audio kind costs past its bound: {bad:#?}");
}
