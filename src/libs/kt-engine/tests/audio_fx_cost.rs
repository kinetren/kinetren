//! The audio effects' cost and bytes (audio-fx-cost; capabilities `audio-fx`, `plugins`).
//!
//! t1980 — every audio kind's node chain costs no more than its bound in units of the reference
//! kernel (`kt_fx::audio::cost`): a RATIO measured in the same run, block by block alternately, each block the minimum of nine rounds,
//! never a wall-clock limit. The bounds are about twice what the test profile measured when they
//! were set; a kind past its bound has grown a per-sample cost (a library call per sample, an
//! allocation, a walk) and is a finding, not noise. On Windows the kinds with a call of the platform's
//! libm in them have bounds of their own, judged on the runner and under wine alike (found-defects 1351).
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

/// Windows' own bounds for the kinds whose cost has the platform's libm in it (found-defects 1351): the wine stand's
/// measurement of 2026-12-17 (orch `6071a6ad`) times one and a half, rounded up to the half — for the four kinds where
/// that is above the common bound. The margin is NAMED: 1.5, not the common bounds' 2. The bound is there to tell one
/// libm call a sample from two, and in these kinds the call is most of the cost (tremolo 0.80 on Linux, where the call
/// is cheap, 2.97 under wine), so a second call adds most of the ratio again and stands over the bound. The real runner
/// measures 3–17 % UNDER the stand (tremolo 2.60 against 2.92–2.98, auto_pan 2.54 against 2.94–2.98, chorus 11.50
/// against 11.82–11.95 and 16.55 against 17.31–17.48 — the red of run 51145633501, and the stand's prints), so a bound
/// here is about 1.6–1.8 times the runner's number. The margin's arithmetic is the stand's: on the runner a second call
/// is r + (r − l), and three of the four bounds stand UNDER it — tremolo 4.40 against 4.5, auto_pan 4.34 against 4.5,
/// chorus heavy 26.01 against 26.5 (chorus 18.06 against 18.0, 0.3 % over) — the reviewer's A2 of
/// `docs/reviews/ci-runner-1351-1352.md`. Bounds from the runner's numbers — tremolo 4.0, auto_pan 3.9, chorus 16,
/// chorus heavy 23 — would keep the property and clear both platforms; they are that review's proposal, NOT taken: the
/// runner's first measurement with these bounds judges them (the orchestrator's word of 2026-12-23 — the push is ahead). Every other kind keeps its common bound: one and a half its
/// measurement under wine lies under it already (vibrato 3.61 against 6, flanger 3.95 against 7, phaser 6.71 and 7.22
/// against 11 and 13, pitch_shift's heavy 12.31 against 28, vhs_tape_sound 44.30 against 71, camera_isp_sound 37.13
/// against 71, datamosh_sound 20.20 against 39). A heavy bound of 0.0 — the kind has no heavy settings (`cost::heavy`
/// gives none).
#[rustfmt::skip]
const BOUNDS_WINDOWS: &[(&str, f64, f64)] = &[
    ("tremolo", 4.5, 0.0),
    ("auto_pan", 4.5, 0.0),
    ("chorus", 18.0, 26.5),
    ("compressor", 9.0, 8.5),
];

/// A kind's bound at its defaults (`heavy` off) or its heavy settings: Windows' own where it has one, else the common
/// one; `None` — the kind is in neither table. `cfg!(windows)` is true in a Windows binary — under wine it is the same
/// binary — and false on Linux and every other system: the one line of the file that asks the platform.
fn bound(tag: &str, heavy: bool) -> Option<f64> {
    if cfg!(windows) && let Some(&(_, d, h)) = BOUNDS_WINDOWS.iter().find(|(t, _, _)| *t == tag) {
        return Some(if heavy { h } else { d });
    }
    BOUNDS.iter().find(|(t, _, _)| *t == tag).map(|&(_, d, h)| if heavy { h } else { d })
}

#[test]
fn t1980_every_audio_kind_costs_within_its_bound() {
    let input = cost::stimulus(48_000);
    let print = std::env::var("KT_PRINT_COST").is_ok();
    // The ratio is to a kernel of plain arithmetic — the same unit on every platform, and so it stays: a reference
    // that paid the same libm call would make the unit the platform's, and the Linux bounds with it. The kinds with a
    // call of the platform's libm in them cost on Windows what Windows' libm costs — about what the wine stand's does
    // (found-defects 1192 took the call for the stand's own; the real runner's UCRT costs as much — 1351) — so there
    // they have bounds of their own (`BOUNDS_WINDOWS`), and the test judges on the runner and under wine alike. Until
    // 2026-12-23 the stand printed every ratio and judged none; it prints them still, for the record.
    let wine = kt_time::testing::under_wine();
    let mut bad = Vec::new();
    for f in audio_kinds() {
        let Some(bd) = bound(f.tag(), false) else {
            bad.push(format!("{}: no bound (a new kind measures itself with KT_PRINT_COST=1)", f.tag()));
            continue;
        };
        let cases = [(f.clone(), bd, "default")]
            .into_iter()
            .chain(cost::heavy(f).map(|h| (h, bound(f.tag(), true).expect("a kind with heavy settings has a heavy bound"), "heavy")));
        for (fx, b, what) in cases {
            let c = cost::chain_cost(&[fx], &input, ROUNDS);
            if print || wine {
                println!("{:<18} {what:<8} {:>8.2} ref  ({:.3}% of real time)", f.tag(), c.ratio(), c.share * 100.0);
            }
            if c.ratio() > b {
                bad.push(format!("{} {what}: {:.2} reference kernels, bound {b}", f.tag(), c.ratio()));
            }
        }
    }
    assert!(bad.is_empty(), "an audio kind costs past its bound: {bad:#?}");
}
