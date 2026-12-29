//! t973 (plugin-api-stage1, D3; capability `plugins`): moving a kind into a plugin does not change a
//! byte of the project file, and an effect this build does not register is kept and written back.
//!
//! The FROZEN ORACLE below is a verbatim copy of the derive of every kind moved so far (the t643
//! technique): the build after the move must write exactly the text the build before wrote.

use kt_model::project_file::{from_text, to_text};
use kt_model::*;
use kt_time::Tick;
use serde::Serialize;

/// Today's derive output of the moved kinds — copied from `FxInstance` before each move, never
/// edited afterwards. Stage 2.4 adds `posterize`; each later stage adds its kinds.
/// `FxInstance::CornerPin`'s fields before 4.1c (f64 corners, each skipped at its default) — a
/// struct, so a case can change one corner.
#[derive(Serialize, Clone, Copy)]
struct Pin {
    #[serde(skip_serializing_if = "is_zero_f64")]
    x0: f64,
    #[serde(skip_serializing_if = "is_zero_f64")]
    y0: f64,
    #[serde(skip_serializing_if = "is_one_f64")]
    x1: f64,
    #[serde(skip_serializing_if = "is_zero_f64")]
    y1: f64,
    #[serde(skip_serializing_if = "is_zero_f64")]
    x2: f64,
    #[serde(skip_serializing_if = "is_one_f64")]
    y2: f64,
    #[serde(skip_serializing_if = "is_one_f64")]
    x3: f64,
    #[serde(skip_serializing_if = "is_one_f64")]
    y3: f64,
}

const PIN: Pin = Pin { x0: 0.0, y0: 0.0, x1: 1.0, y1: 0.0, x2: 0.0, y2: 1.0, x3: 1.0, y3: 1.0 };

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Frozen {
    /// `FxInstance::Posterize` before 2.4 (`#[serde(default = "default_levels")] levels: u32`).
    Posterize { levels: u32 },
    /// `FxInstance::StereoWidth` before stage 3 (`#[serde(default = "default_one_f32")] width: f32`).
    StereoWidth { width: f32 },
    /// The three below before stage 3, field for field (`skip_serializing_if` copied as is).
    Eq {
        #[serde(skip_serializing_if = "is_zero")]
        low_gain_db: f32,
        low_freq_hz: f32,
        #[serde(skip_serializing_if = "is_zero")]
        mid_gain_db: f32,
        mid_freq_hz: f32,
        #[serde(skip_serializing_if = "is_one")]
        mid_q: f32,
        #[serde(skip_serializing_if = "is_zero")]
        high_gain_db: f32,
        high_freq_hz: f32,
    },
    Distortion {
        drive_db: f32,
        tone: f32,
        #[serde(skip_serializing_if = "is_one")]
        mix: f32,
    },
    Bitcrusher {
        bits: f32,
        rate_hz: f32,
        #[serde(skip_serializing_if = "is_one")]
        mix: f32,
    },
    /// The dynamics family before stage 3 (`Gain.db` had no serde default: a file always wrote it).
    Gain {
        db: f32,
        #[serde(skip_serializing_if = "is_zero")]
        pan: f32,
    },
    Gate { threshold_db: f32, attack_ms: f32, hold_ms: f32, release_ms: f32 },
    Limiter { threshold_db: f32, ceiling_db: f32, lookahead_ms: f32, release_ms: f32 },
    /// The modulation family before stage 3 (every field always written).
    Tremolo { rate_hz: f32, depth: f32 },
    AutoPan { rate_hz: f32, depth: f32 },
    Vibrato { rate_hz: f32, depth_ms: f32 },
    Chorus { rate_hz: f32, depth_ms: f32, mix: f32, voices: u32 },
    Flanger { rate_hz: f32, depth_ms: f32, feedback: f32, mix: f32 },
    Phaser { rate_hz: f32, depth: f32, feedback: f32, stages: u32, mix: f32 },
    /// `PitchShift` before stage 3 (both fields `skip_serializing_if = "is_zero"`).
    PitchShift {
        #[serde(skip_serializing_if = "is_zero")]
        semitones: f32,
        #[serde(skip_serializing_if = "is_zero")]
        cents: f32,
    },
    /// `Vignette` before stage 4 (no field was skipped).
    Vignette { strength: f32, radius: f32, softness: f32 },
    /// The five warps before 4.1c (`skip_serializing_if` copied as is).
    LensDistort {
        k1: f32,
        #[serde(skip_serializing_if = "is_zero")]
        k2: f32,
    },
    Twirl { angle: f32, radius: f32 },
    Ripple {
        amount: f32,
        freq: f32,
        #[serde(skip_serializing_if = "is_zero")]
        phase: f32,
    },
    Kaleidoscope {
        segments: u32,
        #[serde(skip_serializing_if = "is_zero")]
        angle: f32,
    },
    Cylinder3d { curvature: f32 },
    CornerPin(Pin),
    /// `Mirror` and `EventGrid` before 4.1c (every field always written).
    Mirror { horizontal: bool, vertical: bool },
    /// `Pan3d` before 4.1c-4: nine f64 rows always written, the pinned camera a bare id, omitted at none.
    Pan3d {
        pos_x: f64,
        pos_y: f64,
        pos_z: f64,
        rot_x: f64,
        rot_y: f64,
        rot_z: f64,
        anchor_x: f64,
        anchor_y: f64,
        scale: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        camera: Option<u64>,
    },
    /// `SlowedReverb` before 3b.2 (its legacy `automation` is empty in every file we write).
    SlowedReverb {
        rate: f64,
        mix: f32,
        reverb_delay_ms: f32,
        damp: f32,
        decay: f32,
        wet_gain: f32,
        #[serde(skip_serializing_if = "is_zero")]
        predelay_ms: f32,
        #[serde(skip_serializing_if = "Option::is_none")]
        frames: Option<&'static str>,
        #[serde(skip_serializing_if = "is_one")]
        width: f32,
    },
    /// `Compressor` before 3b.1: the key is a `TrackId` (a bare number), omitted when none.
    Compressor {
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        #[serde(skip_serializing_if = "is_zero")]
        makeup_db: f32,
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<u64>,
    },
    EventGrid { cols: u32, rows: u32, center: bool },
    /// `ColorGrade` and `Duotone` before stage 4.
    ColorGrade {
        #[serde(skip_serializing_if = "is_zero")]
        brightness: f32,
        #[serde(skip_serializing_if = "is_zero")]
        contrast: f32,
        #[serde(skip_serializing_if = "is_one")]
        saturation: f32,
        #[serde(skip_serializing_if = "is_zero")]
        hue: f32,
    },
    Duotone { shadow_r: u8, shadow_g: u8, shadow_b: u8, high_r: u8, high_g: u8, high_b: u8, amount: f32 },
    /// `Filter` before stage 3: its `mode` was the enum `FilterMode` (snake_case keys), always written.
    Filter { mode: FrozenFilterMode, cutoff_hz: f32, resonance: f32 },
    /// `Delay` before stage 3: `pingpong` was `skip_serializing_if = "Not::not"`.
    Delay {
        time_ms: f32,
        feedback: f32,
        mix: f32,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        pingpong: bool,
    },
}

/// `kt_model::FilterMode` before stage 3, verbatim.
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
enum FrozenFilterMode {
    Lowpass,
    Highpass,
    Bandpass,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

fn is_one_f64(v: &f64) -> bool {
    *v == 1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// A file that leaves every field out read the variant's serde defaults; the plugin reads the same.
fn empty_reads() -> Vec<(&'static str, String)> {
    vec![
        (r#"{"kind":"eq"}"#, frozen(Frozen::Eq {
            low_gain_db: 0.0, low_freq_hz: 200.0, mid_gain_db: 0.0, mid_freq_hz: 1000.0,
            mid_q: 1.0, high_gain_db: 0.0, high_freq_hz: 4000.0,
        })),
        (r#"{"kind":"distortion"}"#, frozen(Frozen::Distortion { drive_db: 12.0, tone: 0.5, mix: 1.0 })),
        (r#"{"kind":"bitcrusher"}"#, frozen(Frozen::Bitcrusher { bits: 8.0, rate_hz: 12000.0, mix: 1.0 })),
        (r#"{"kind":"stereo_width"}"#, frozen(Frozen::StereoWidth { width: 1.0 })),
        (r#"{"kind":"gate"}"#, frozen(Frozen::Gate { threshold_db: -40.0, attack_ms: 1.0, hold_ms: 40.0, release_ms: 100.0 })),
        (r#"{"kind":"limiter"}"#, frozen(Frozen::Limiter { threshold_db: -6.0, ceiling_db: -0.3, lookahead_ms: 5.0, release_ms: 80.0 })),
        // a file without `pan` read 0 (`#[serde(default)]`)
        (r#"{"kind":"gain","db":-3.0}"#, frozen(Frozen::Gain { db: -3.0, pan: 0.0 })),
        (r#"{"kind":"vignette"}"#, frozen(Frozen::Vignette { strength: 0.5, radius: 0.7, softness: 0.45 })),
        (r#"{"kind":"lens_distort"}"#, frozen(Frozen::LensDistort { k1: 0.35, k2: 0.0 })),
        (r#"{"kind":"twirl"}"#, frozen(Frozen::Twirl { angle: 120.0, radius: 0.8 })),
        (r#"{"kind":"ripple"}"#, frozen(Frozen::Ripple { amount: 0.08, freq: 10.0, phase: 0.0 })),
        (r#"{"kind":"kaleidoscope"}"#, frozen(Frozen::Kaleidoscope { segments: 6, angle: 0.0 })),
        (r#"{"kind":"cylinder3d"}"#, frozen(Frozen::Cylinder3d { curvature: 0.5 })),
        (r#"{"kind":"corner_pin"}"#, frozen(Frozen::CornerPin(PIN))),
        (r#"{"kind":"mirror"}"#, frozen(Frozen::Mirror { horizontal: true, vertical: false })),
        (
            r#"{"kind":"slowed_reverb","rate":0.82,"mix":0.1,"reverb_delay_ms":85.0}"#,
            frozen(Frozen::SlowedReverb { rate: 0.82, mix: 0.1, reverb_delay_ms: 85.0, damp: 0.2, decay: 0.84, wet_gain: 1.0, predelay_ms: 0.0, frames: None, width: 1.0 }),
        ),
        (r#"{"kind":"pan3d"}"#, frozen(pan3d_default(None))),
        (r#"{"kind":"pan3d","camera":3}"#, frozen(pan3d_default(Some(3)))),
        (
            r#"{"kind":"compressor"}"#,
            frozen(Frozen::Compressor { threshold_db: -18.0, ratio: 4.0, attack_ms: 10.0, release_ms: 150.0, makeup_db: 0.0, key: None }),
        ),
        (
            r#"{"kind":"compressor","key":7}"#,
            frozen(Frozen::Compressor { threshold_db: -18.0, ratio: 4.0, attack_ms: 10.0, release_ms: 150.0, makeup_db: 0.0, key: Some(7) }),
        ),
        (r#"{"kind":"mirror","vertical":true}"#, frozen(Frozen::Mirror { horizontal: true, vertical: true })),
        (r#"{"kind":"event_grid"}"#, frozen(Frozen::EventGrid { cols: 1, rows: 1, center: true })),
        (r#"{"kind":"event_grid","cols":3,"center":false}"#, frozen(Frozen::EventGrid { cols: 3, rows: 1, center: false })),
        (r#"{"kind":"corner_pin","x0":0.25,"y3":1.5}"#, frozen(Frozen::CornerPin(Pin { x0: 0.25, y3: 1.5, ..PIN }))),
        (r#"{"kind":"color_grade"}"#, frozen(Frozen::ColorGrade { brightness: 0.0, contrast: 0.0, saturation: 1.0, hue: 0.0 })),
        (r#"{"kind":"duotone"}"#, frozen(Frozen::Duotone { shadow_r: 24, shadow_g: 18, shadow_b: 64, high_r: 255, high_g: 236, high_b: 190, amount: 1.0 })),
        (r#"{"kind":"filter"}"#, frozen(Frozen::Filter { mode: FrozenFilterMode::Lowpass, cutoff_hz: 800.0, resonance: 0.707 })),
        (r#"{"kind":"delay"}"#, frozen(Frozen::Delay { time_ms: 350.0, feedback: 0.35, mix: 0.35, pingpong: false })),
        // an unknown mode key reads as the default, as `#[serde(default)]` would not (it refused):
        // the plugin is the more lenient reader, never a stricter one
        (r#"{"kind":"filter","mode":"bandpass","cutoff_hz":1200.0}"#, frozen(Frozen::Filter { mode: FrozenFilterMode::Bandpass, cutoff_hz: 1200.0, resonance: 0.707 })),
        (r#"{"kind":"delay","pingpong":true}"#, frozen(Frozen::Delay { time_ms: 350.0, feedback: 0.35, mix: 0.35, pingpong: true })),
        (r#"{"kind":"pitch_shift"}"#, frozen(Frozen::PitchShift { semitones: 0.0, cents: 0.0 })),
        (r#"{"kind":"tremolo"}"#, frozen(Frozen::Tremolo { rate_hz: 5.0, depth: 0.6 })),
        (r#"{"kind":"auto_pan"}"#, frozen(Frozen::AutoPan { rate_hz: 1.0, depth: 0.8 })),
        (r#"{"kind":"vibrato"}"#, frozen(Frozen::Vibrato { rate_hz: 5.0, depth_ms: 0.5 })),
        (r#"{"kind":"chorus"}"#, frozen(Frozen::Chorus { rate_hz: 0.8, depth_ms: 3.5, mix: 0.5, voices: 2 })),
        (r#"{"kind":"flanger"}"#, frozen(Frozen::Flanger { rate_hz: 0.25, depth_ms: 2.0, feedback: 0.5, mix: 0.5 })),
        (r#"{"kind":"phaser"}"#, frozen(Frozen::Phaser { rate_hz: 0.4, depth: 0.7, feedback: 0.3, stages: 4, mix: 0.5 })),
    ]
}

fn pan3d_default(camera: Option<u64>) -> Frozen {
    Frozen::Pan3d {
        pos_x: 0.0,
        pos_y: 0.0,
        pos_z: 0.0,
        rot_x: 0.0,
        rot_y: 0.0,
        rot_z: 0.0,
        anchor_x: 0.5,
        anchor_y: 0.5,
        scale: 1.0,
        camera,
    }
}

fn frozen(f: Frozen) -> String {
    serde_json::to_string(&f).unwrap()
}

/// The moved kinds, each with its default and a non-default value: (the slot, its frozen form).
// values with more digits than an f32 holds are the point: the file must keep the f32's form
#[allow(clippy::excessive_precision)]
fn moved_kinds() -> Vec<(FxInstance, String)> {
    kt_plugins_builtin::install();
    vec![
        (FxInstance::builtin("posterize"), frozen(Frozen::Posterize { levels: 6 })),
        (FxInstance::plugin_with("posterize", &[4.0]).unwrap(), frozen(Frozen::Posterize { levels: 4 })),
        (FxInstance::plugin_with("posterize", &[32.0]).unwrap(), frozen(Frozen::Posterize { levels: 32 })),
        (FxInstance::builtin("stereo_width"), frozen(Frozen::StereoWidth { width: 1.0 })),
        (FxInstance::builtin("eq"), frozen(Frozen::Eq {
            low_gain_db: 0.0, low_freq_hz: 200.0, mid_gain_db: 0.0, mid_freq_hz: 1000.0,
            mid_q: 1.0, high_gain_db: 0.0, high_freq_hz: 4000.0,
        })),
        (
            FxInstance::plugin_with("eq", &[-6.5, 120.0, 3.25, 2500.0, 0.7, 0.123456789, 8000.0]).unwrap(),
            frozen(Frozen::Eq {
                low_gain_db: -6.5, low_freq_hz: 120.0, mid_gain_db: 3.25, mid_freq_hz: 2500.0,
                mid_q: 0.7, high_gain_db: 0.123456789, high_freq_hz: 8000.0,
            }),
        ),
        (FxInstance::builtin("distortion"), frozen(Frozen::Distortion { drive_db: 12.0, tone: 0.5, mix: 1.0 })),
        (
            FxInstance::plugin_with("distortion", &[30.0, 0.25, 0.6]).unwrap(),
            frozen(Frozen::Distortion { drive_db: 30.0, tone: 0.25, mix: 0.6 }),
        ),
        (FxInstance::builtin("bitcrusher"), frozen(Frozen::Bitcrusher { bits: 8.0, rate_hz: 12000.0, mix: 1.0 })),
        (FxInstance::gain(0.0), frozen(Frozen::Gain { db: 0.0, pan: 0.0 })),
        (FxInstance::gain(-7.25), frozen(Frozen::Gain { db: -7.25, pan: 0.0 })),
        (
            FxInstance::plugin_with("gain", &[2.0, -0.123456789]).unwrap(),
            frozen(Frozen::Gain { db: 2.0, pan: -0.123456789 }),
        ),
        (FxInstance::builtin("gate"), frozen(Frozen::Gate { threshold_db: -40.0, attack_ms: 1.0, hold_ms: 40.0, release_ms: 100.0 })),
        (
            FxInstance::plugin_with("gate", &[-30.0, 0.5, 120.0, 250.0]).unwrap(),
            frozen(Frozen::Gate { threshold_db: -30.0, attack_ms: 0.5, hold_ms: 120.0, release_ms: 250.0 }),
        ),
        (FxInstance::builtin("vignette"), frozen(Frozen::Vignette { strength: 0.5, radius: 0.7, softness: 0.45 })),
        (FxInstance::builtin("lens_distort"), frozen(Frozen::LensDistort { k1: 0.35, k2: 0.0 })),
        (
            FxInstance::plugin_with("lens_distort", &[-0.5, 0.123456789]).unwrap(),
            frozen(Frozen::LensDistort { k1: -0.5, k2: 0.123456789 }),
        ),
        (FxInstance::builtin("twirl"), frozen(Frozen::Twirl { angle: 120.0, radius: 0.8 })),
        (FxInstance::plugin_with("twirl", &[-240.0, 1.2]).unwrap(), frozen(Frozen::Twirl { angle: -240.0, radius: 1.2 })),
        (FxInstance::builtin("ripple"), frozen(Frozen::Ripple { amount: 0.08, freq: 10.0, phase: 0.0 })),
        (
            FxInstance::plugin_with("ripple", &[0.15, 6.0, 137.5]).unwrap(),
            frozen(Frozen::Ripple { amount: 0.15, freq: 6.0, phase: 137.5 }),
        ),
        (FxInstance::builtin("kaleidoscope"), frozen(Frozen::Kaleidoscope { segments: 6, angle: 0.0 })),
        (
            FxInstance::plugin_with("kaleidoscope", &[20.0, 15.0]).unwrap(),
            frozen(Frozen::Kaleidoscope { segments: 20, angle: 15.0 }),
        ),
        (FxInstance::builtin("cylinder3d"), frozen(Frozen::Cylinder3d { curvature: 0.5 })),
        (FxInstance::plugin_with("cylinder3d", &[0.85]).unwrap(), frozen(Frozen::Cylinder3d { curvature: 0.85 })),
        (FxInstance::builtin("corner_pin"), frozen(Frozen::CornerPin(PIN))),
        (FxInstance::builtin("mirror"), frozen(Frozen::Mirror { horizontal: true, vertical: false })),
        (FxInstance::slowed_reverb(0.82, 0.1, 85.0), frozen(Frozen::SlowedReverb { rate: 0.82, mix: 0.1, reverb_delay_ms: 85.0, damp: 0.2, decay: 0.84, wet_gain: 1.0, predelay_ms: 0.0, frames: None, width: 1.0 })),
        (
            FxInstance::plugin_with("slowed_reverb", &[-0.5, 0.35, 120.0, 0.3, 0.9, 1.2, 15.0, 1.0, 0.123456789]).unwrap(),
            frozen(Frozen::SlowedReverb {
                rate: -0.5,
                mix: 0.35,
                reverb_delay_ms: 120.0,
                damp: 0.3,
                decay: 0.9,
                wet_gain: 1.2,
                predelay_ms: 15.0,
                frames: Some("blend"),
                width: 0.123456789,
            }),
        ),
        (FxInstance::builtin("pan3d"), frozen(pan3d_default(None))),
        (
            {
                let mut p = FxInstance::plugin_with("pan3d", &[10.5, -4.0, 120.0, 0.123456789, 25.0, -3.0, 0.25, 0.75, 1.1, 0.0])
                    .unwrap();
                assert!(p.set_pinned_camera(Some(kt_model::CameraId(9))), "pan3d has no camera row");
                p
            },
            frozen(Frozen::Pan3d {
                pos_x: 10.5,
                pos_y: -4.0,
                pos_z: 120.0,
                rot_x: 0.123456789,
                rot_y: 25.0,
                rot_z: -3.0,
                anchor_x: 0.25,
                anchor_y: 0.75,
                scale: 1.1,
                camera: Some(9),
            }),
        ),
        (
            FxInstance::builtin("compressor"),
            frozen(Frozen::Compressor { threshold_db: -18.0, ratio: 4.0, attack_ms: 10.0, release_ms: 150.0, makeup_db: 0.0, key: None }),
        ),
        // the key is no row of the device since second-source-input (the slot's source); a set key's
        // former text is the import door's (t4396)
        (
            FxInstance::plugin_with("compressor", &[-30.0, 12.0, 3.0, 10.0, 0.123456789]).unwrap(),
            frozen(Frozen::Compressor { threshold_db: -30.0, ratio: 12.0, attack_ms: 3.0, release_ms: 10.0, makeup_db: 0.123456789, key: None }),
        ),
        (FxInstance::plugin_with("mirror", &[0.0, 1.0]).unwrap(), frozen(Frozen::Mirror { horizontal: false, vertical: true })),
        (FxInstance::event_grid(), frozen(Frozen::EventGrid { cols: 2, rows: 2, center: true })),
        (
            FxInstance::plugin_with("event_grid", &[12.0, 30.0, 0.0]).unwrap(),
            frozen(Frozen::EventGrid { cols: 12, rows: 30, center: false }),
        ),
        (
            FxInstance::plugin_with("corner_pin", &[0.1, 0.0, 1.0, 0.123456789, 0.0, 1.0, 0.9, 1.0]).unwrap(),
            frozen(Frozen::CornerPin(Pin { x0: 0.1, y1: 0.123456789, x3: 0.9, ..PIN })),
        ),
        (
            FxInstance::plugin_with("vignette", &[0.9, 0.3, 0.123456789]).unwrap(),
            frozen(Frozen::Vignette { strength: 0.9, radius: 0.3, softness: 0.123456789 }),
        ),
        (FxInstance::builtin("color_grade"), frozen(Frozen::ColorGrade { brightness: 0.0, contrast: 0.0, saturation: 1.0, hue: 0.0 })),
        (
            FxInstance::plugin_with("color_grade", &[0.05, -0.3, 1.4, 0.123456789 * 100.0]).unwrap(),
            frozen(Frozen::ColorGrade { brightness: 0.05, contrast: -0.3, saturation: 1.4, hue: 12.345679 }),
        ),
        (FxInstance::builtin("duotone"), frozen(Frozen::Duotone { shadow_r: 24, shadow_g: 18, shadow_b: 64, high_r: 255, high_g: 236, high_b: 190, amount: 1.0 })),
        (
            FxInstance::plugin_with("duotone", &[40.0, 0.0, 80.4, 255.0, 220.6, 160.0, 0.7]).unwrap(),
            frozen(Frozen::Duotone { shadow_r: 40, shadow_g: 0, shadow_b: 80, high_r: 255, high_g: 221, high_b: 160, amount: 0.7 }),
        ),
        (FxInstance::builtin("filter"), frozen(Frozen::Filter { mode: FrozenFilterMode::Lowpass, cutoff_hz: 800.0, resonance: 0.707 })),
        (
            FxInstance::plugin_with("filter", &[1.0, 2500.0, 4.5]).unwrap(),
            frozen(Frozen::Filter { mode: FrozenFilterMode::Highpass, cutoff_hz: 2500.0, resonance: 4.5 }),
        ),
        (
            FxInstance::plugin_with("filter", &[2.0, 0.123456789 * 1000.0, 0.5]).unwrap(),
            frozen(Frozen::Filter { mode: FrozenFilterMode::Bandpass, cutoff_hz: 123.456789, resonance: 0.5 }),
        ),
        (FxInstance::builtin("delay"), frozen(Frozen::Delay { time_ms: 350.0, feedback: 0.35, mix: 0.35, pingpong: false })),
        (
            FxInstance::plugin_with("delay", &[120.0, 0.8, 0.5, 1.0]).unwrap(),
            frozen(Frozen::Delay { time_ms: 120.0, feedback: 0.8, mix: 0.5, pingpong: true }),
        ),
        (FxInstance::builtin("pitch_shift"), frozen(Frozen::PitchShift { semitones: 0.0, cents: 0.0 })),
        (FxInstance::plugin_with("pitch_shift", &[7.0, 0.0]).unwrap(), frozen(Frozen::PitchShift { semitones: 7.0, cents: 0.0 })),
        (FxInstance::plugin_with("pitch_shift", &[-12.0, 33.5]).unwrap(), frozen(Frozen::PitchShift { semitones: -12.0, cents: 33.5 })),
        (FxInstance::builtin("tremolo"), frozen(Frozen::Tremolo { rate_hz: 5.0, depth: 0.6 })),
        (FxInstance::plugin_with("tremolo", &[12.5, 0.95]).unwrap(), frozen(Frozen::Tremolo { rate_hz: 12.5, depth: 0.95 })),
        (FxInstance::builtin("auto_pan"), frozen(Frozen::AutoPan { rate_hz: 1.0, depth: 0.8 })),
        (FxInstance::plugin_with("auto_pan", &[0.123456789, 0.1]).unwrap(), frozen(Frozen::AutoPan { rate_hz: 0.123456789, depth: 0.1 })),
        (FxInstance::builtin("vibrato"), frozen(Frozen::Vibrato { rate_hz: 5.0, depth_ms: 0.5 })),
        (FxInstance::plugin_with("vibrato", &[7.0, 4.25]).unwrap(), frozen(Frozen::Vibrato { rate_hz: 7.0, depth_ms: 4.25 })),
        (FxInstance::builtin("chorus"), frozen(Frozen::Chorus { rate_hz: 0.8, depth_ms: 3.5, mix: 0.5, voices: 2 })),
        (
            FxInstance::plugin_with("chorus", &[2.0, 9.5, 0.75, 3.0]).unwrap(),
            frozen(Frozen::Chorus { rate_hz: 2.0, depth_ms: 9.5, mix: 0.75, voices: 3 }),
        ),
        (FxInstance::builtin("flanger"), frozen(Frozen::Flanger { rate_hz: 0.25, depth_ms: 2.0, feedback: 0.5, mix: 0.5 })),
        (
            FxInstance::plugin_with("flanger", &[1.5, 6.0, -0.75, 0.9]).unwrap(),
            frozen(Frozen::Flanger { rate_hz: 1.5, depth_ms: 6.0, feedback: -0.75, mix: 0.9 }),
        ),
        (FxInstance::builtin("phaser"), frozen(Frozen::Phaser { rate_hz: 0.4, depth: 0.7, feedback: 0.3, stages: 4, mix: 0.5 })),
        (
            FxInstance::plugin_with("phaser", &[3.0, 0.2, 0.85, 7.0, 1.0]).unwrap(),
            frozen(Frozen::Phaser { rate_hz: 3.0, depth: 0.2, feedback: 0.85, stages: 7, mix: 1.0 }),
        ),
        (FxInstance::builtin("limiter"), frozen(Frozen::Limiter { threshold_db: -6.0, ceiling_db: -0.3, lookahead_ms: 5.0, release_ms: 80.0 })),
        (
            FxInstance::plugin_with("limiter", &[-12.0, -1.0, 12.5, 200.0]).unwrap(),
            frozen(Frozen::Limiter { threshold_db: -12.0, ceiling_db: -1.0, lookahead_ms: 12.5, release_ms: 200.0 }),
        ),
        (
            FxInstance::plugin_with("bitcrusher", &[3.5, 4410.0, 0.5]).unwrap(),
            frozen(Frozen::Bitcrusher { bits: 3.5, rate_hz: 4410.0, mix: 0.5 }),
        ),
        (FxInstance::plugin_with("stereo_width", &[0.0]).unwrap(), frozen(Frozen::StereoWidth { width: 0.0 })),
        // more digits than an f32 holds (a dragged or automated value): the variant's f32 field
        // wrote "0.12345679"; an f64 row would write "0.123456789" (red proof of the row's Store)
        (
            FxInstance::plugin_with("stereo_width", &[0.123456789]).unwrap(),
            frozen(Frozen::StereoWidth { width: 0.123456789 }),
        ),
    ]
}

/// The frozen variant also READ files that left out a defaulted field: the plugin reads them the same.
#[test]
fn t973_a_moved_kind_reads_the_old_defaults() {
    kt_plugins_builtin::install();
    for (file, want) in empty_reads() {
        let read: FxInstance = serde_json::from_str(file).unwrap();
        assert_eq!(serde_json::to_string(&read).unwrap(), want, "{file} does not read the variant's defaults");
    }
    let read: FxInstance = serde_json::from_str(r#"{"kind":"posterize"}"#).unwrap();
    // against the FROZEN default (6), not `posterize()`: a moved default would agree with itself
    assert_eq!(serde_json::to_string(&read).unwrap(), frozen(Frozen::Posterize { levels: 6 }), "a posterize without `levels` reads as the default 6");
    let clamped: FxInstance = serde_json::from_str(r#"{"kind":"posterize","levels":99}"#).unwrap();
    assert_eq!(
        serde_json::to_string(&clamped).unwrap(),
        r#"{"kind":"posterize","levels":99}"#,
        "an out-of-range value in a file is kept as read, as the variant kept it"
    );
}

fn project_with(fx: Vec<FxInstance>) -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 30,
        width: 1280,
        height: 720,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    let n = fx.len();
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
        kind: ClipKind::Video,
        lane: 0,
        start: Tick(0),
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx,
        fx_bypass: Vec::new(),
        fx_auto: vec![Vec::new(); n],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p
}

#[test]
fn t973_moving_a_kind_does_not_change_a_byte() {
    kt_plugins_builtin::install();
    for (slot, frozen) in moved_kinds() {
        let ours = serde_json::to_string(&slot).unwrap();
        assert_eq!(ours, frozen, "{}: the plugin slot writes other text than the variant did", slot.tag());
        // and it reads back into the same slot
        let back: FxInstance = serde_json::from_str(&frozen).unwrap();
        assert_eq!(back, slot, "{}: the variant's text reads into another slot", slot.tag());
    }
    // the whole file: written, read and written again — byte-identical
    let fx: Vec<FxInstance> = moved_kinds().into_iter().map(|(s, _)| s).collect();
    let text = to_text(&project_with(fx), None);
    let again = to_text(&from_text(&text).expect("reads").project, None);
    assert_eq!(text, again, "the second write differs from the first");
}

/// A chain `[blur, wobble_x, glow]` where `wobble_x` is not registered: the file opens, the slot
/// is `Missing` with its raw content, and the save writes the same bytes.
#[test]
fn t973_a_missing_plugin_keeps_its_bytes() {
    kt_plugins_builtin::install();
    let wobble = r#"{"kind":"wobble_x","amp":0.25,"freq":3,"mode":"sine"}"#;
    let fx = vec![
        FxInstance::blur(4),
        serde_json::from_str(wobble).expect("an unknown kind still reads"),
        FxInstance::glow(0.5),
    ];
    assert!(matches!(&fx[1], FxInstance::Missing(m) if m.id() == "wobble_x"), "{:?}", fx[1]);
    let text = to_text(&project_with(fx), None);
    assert!(text.contains("\"kind\": \"wobble_x\""), "the missing slot was not written: {text}");
    let read = from_text(&text).expect("a file with a missing plugin opens");
    let FxInstance::Missing(m) = &read.project.clips[0].fx[1] else { panic!("not kept as missing") };
    assert_eq!(serde_json::to_string(&m.raw).unwrap(), wobble, "the raw content changed");
    assert_eq!(to_text(&read.project, None), text, "the save changed the bytes");
}

/// `TransitionKind`'s moved kinds before stage 5 — copied from the derive, never edited afterwards
/// (`Dir` and `IrisShape` are written by their snake_case keys; the centre is skipped at 0.5).
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum FrozenTrans {
    Wipe { dir: &'static str, angle: f64, softness: f64 },
    Iris {
        shape: &'static str,
        #[serde(skip_serializing_if = "is_center")]
        cx: f64,
        #[serde(skip_serializing_if = "is_center")]
        cy: f64,
        softness: f64,
    },
    Clock {
        reverse: bool,
        #[serde(skip_serializing_if = "is_center")]
        cx: f64,
        #[serde(skip_serializing_if = "is_center")]
        cy: f64,
        softness: f64,
    },
    Barn { vertical: bool, softness: f64 },
    Push { dir: &'static str },
    Zoom {
        amount: f64,
        #[serde(skip_serializing_if = "is_center")]
        cx: f64,
        #[serde(skip_serializing_if = "is_center")]
        cy: f64,
    },
    Flash { color_r: u8, color_g: u8, color_b: u8, strength: f64 },
    Blinds { count: u32, angle: f64, softness: f64 },
    Split { vertical: bool },
    Whip { dir: &'static str, blur: f64 },
    BlurDissolve { amount: f64 },
    Shake { amount: f64, steps: u32 },
    FilmBurn { scale: f64, softness: f64, tint_r: u8, tint_g: u8, tint_b: u8 },
    ZoomBlur {
        amount: f64,
        #[serde(skip_serializing_if = "is_center")]
        cx: f64,
        #[serde(skip_serializing_if = "is_center")]
        cy: f64,
    },
    Swap { vertical: bool, depth: f64 },
    Flip { vertical: bool, persp: f64, shade: f64 },
    Cube { dir: &'static str, persp: f64, shade: f64 },
    PagePeel { dir: &'static str, curl: f64, shadow: f64 },
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_center(v: &f64) -> bool {
    *v == 0.5
}

/// t973 for transitions (plugin-api-stage1, D12): a moved transition kind writes the text its
/// variant wrote, reads the variant's text (defaults for missing fields), and a kind this build
/// lacks is kept and written back.
#[test]
fn t973_a_moved_transition_kind_keeps_its_text() {
    kt_plugins_builtin::install();
    let frozen = |f: FrozenTrans| serde_json::to_string(&f).unwrap();
    let cases = [
        (TransitionKind::builtin("wipe"), frozen(FrozenTrans::Wipe { dir: "left", angle: 0.0, softness: 0.15 })),
        (
            TransitionKind::plugin_with("wipe", &[2.0, 12.0, 0.123456789]).unwrap(),
            frozen(FrozenTrans::Wipe { dir: "up", angle: 12.0, softness: 0.123456789 }),
        ),
        (
            TransitionKind::builtin("iris"),
            frozen(FrozenTrans::Iris { shape: "circle", cx: 0.5, cy: 0.5, softness: 0.15 }),
        ),
        (
            TransitionKind::plugin_with("iris", &[2.0, 0.25, 0.5, 0.4]).unwrap(),
            frozen(FrozenTrans::Iris { shape: "box", cx: 0.25, cy: 0.5, softness: 0.4 }),
        ),
        (
            TransitionKind::plugin_with("clock", &[1.0, 0.7, 0.3, 0.0]).unwrap(),
            frozen(FrozenTrans::Clock { reverse: true, cx: 0.7, cy: 0.3, softness: 0.0 }),
        ),
        (
            TransitionKind::plugin_with("barn", &[1.0, 0.2]).unwrap(),
            frozen(FrozenTrans::Barn { vertical: true, softness: 0.2 }),
        ),
        (TransitionKind::plugin_with("push", &[3.0]).unwrap(), frozen(FrozenTrans::Push { dir: "down" })),
        (TransitionKind::builtin("zoom"), frozen(FrozenTrans::Zoom { amount: 0.4, cx: 0.5, cy: 0.5 })),
        (
            TransitionKind::plugin_with("flash", &[255.0, 200.0, 40.0, 1.0]).unwrap(),
            frozen(FrozenTrans::Flash { color_r: 255, color_g: 200, color_b: 40, strength: 1.0 }),
        ),
        (
            TransitionKind::plugin_with("blinds", &[5.0, 30.0, 0.0]).unwrap(),
            frozen(FrozenTrans::Blinds { count: 5, angle: 30.0, softness: 0.0 }),
        ),
        (TransitionKind::builtin("split"), frozen(FrozenTrans::Split { vertical: false })),
        (
            TransitionKind::plugin_with("whip", &[3.0, 1.0]).unwrap(),
            frozen(FrozenTrans::Whip { dir: "down", blur: 1.0 }),
        ),
        (TransitionKind::builtin("blur_dissolve"), frozen(FrozenTrans::BlurDissolve { amount: 24.0 })),
        (
            TransitionKind::plugin_with("shake", &[1.0, 3.0]).unwrap(),
            frozen(FrozenTrans::Shake { amount: 1.0, steps: 3 }),
        ),
        (
            TransitionKind::builtin("film_burn"),
            frozen(FrozenTrans::FilmBurn { scale: 6.0, softness: 0.2, tint_r: 255, tint_g: 120, tint_b: 0 }),
        ),
        (
            TransitionKind::plugin_with("zoom_blur", &[1.0, 0.2, 0.8]).unwrap(),
            frozen(FrozenTrans::ZoomBlur { amount: 1.0, cx: 0.2, cy: 0.8 }),
        ),
        (
            TransitionKind::plugin_with("swap", &[1.0, 0.7]).unwrap(),
            frozen(FrozenTrans::Swap { vertical: true, depth: 0.7 }),
        ),
        (
            TransitionKind::builtin("flip"),
            frozen(FrozenTrans::Flip { vertical: false, persp: 0.5, shade: 0.5 }),
        ),
        (
            TransitionKind::plugin_with("cube", &[2.0, 0.8, 0.3]).unwrap(),
            frozen(FrozenTrans::Cube { dir: "up", persp: 0.8, shade: 0.3 }),
        ),
        (
            TransitionKind::plugin_with("page_peel", &[3.0, 0.35, 1.0]).unwrap(),
            frozen(FrozenTrans::PagePeel { dir: "down", curl: 0.35, shadow: 1.0 }),
        ),
    ];
    for (kind, want) in &cases {
        assert_eq!(&serde_json::to_string(kind).unwrap(), want, "the moved kind's text changed");
        let back: TransitionKind = serde_json::from_str(want).unwrap();
        assert_eq!(&back, kind, "the variant's text reads otherwise");
    }
    // the variant's defaults: a file without the fields
    for id in [
        "wipe", "iris", "clock", "barn", "luma", "push", "slide", "zoom", "spin", "flash", "dip", "blinds",
        "checker", "blocks", "spiral", "split", "squeeze", "stretch", "whip", "blur_dissolve", "pixelate",
        "glitch", "shake", "film_burn", "light_leaks", "zoom_blur", "swap", "flip", "cube", "door", "page_peel",
        "page_roll",
    ] {
        let bare: TransitionKind = serde_json::from_str(&format!(r#"{{"kind":"{id}"}}"#)).unwrap();
        assert_eq!(bare, TransitionKind::builtin(id), "{id}: the variant's serde defaults");
    }
    // a kind this build lacks stays as it was
    let raw = r#"{"kind":"warp_tunnel","depth":0.5}"#;
    let missing: TransitionKind = serde_json::from_str(raw).unwrap();
    assert!(matches!(&missing, TransitionKind::Missing(m) if m.id() == "warp_tunnel"), "{missing:?}");
    assert_eq!(serde_json::to_string(&missing).unwrap(), raw, "the missing kind's text changed");
}

/// Test 1049 (plugin-api-stage1, D13): an id is unique WITHIN its family, not across. The generator
/// `checker` and the transition `checker` are both the file's tag of their kind; a reader looks the
/// id up in ITS family, so an effect slot that names a transition's id is kept as a missing effect,
/// never read as the transition (before, the registry held one id for every media and the first
/// registered won).
#[test]
fn t1049_a_plugin_id_is_unique_within_its_family_only() {
    use kt_plugin_api::{Decl, Family, Manifest, Media, Plugin, Registry, UiDecl};
    struct Bare(Manifest);
    impl Plugin for Bare {
        fn manifest(&self) -> &Manifest {
            &self.0
        }
    }
    let bare = |media| {
        std::sync::Arc::new(Bare(Manifest {
            id: "same_id".into(),
            media,
            passport: Vec::new(),
            rows: Vec::new(),
            decl: Decl::default(),
            ui: UiDecl::default(),
        })) as std::sync::Arc<dyn Plugin>
    };
    // video and audio effects are ONE family (a chain holds both)
    let mut reg = Registry::new();
    reg.register(bare(Media::AudioFx)).expect("the first audio effect `same_id` is registered");
    let twice = reg.register(bare(Media::VideoFx)).expect_err("a video effect of the same family and id");
    assert!(twice.reason.contains("twice"), "{twice:?}");
    assert!(reg.get(Family::Fx, "same_id").is_some() && reg.get(Family::Transition, "same_id").is_none());

    kt_plugins_builtin::install();
    let wipe = serde_json::json!({ "kind": "wipe" });
    let as_fx: FxInstance = serde_json::from_value(wipe.clone()).expect("an unknown effect is kept");
    assert!(matches!(as_fx, FxInstance::Missing(_)), "an effect slot read a transition's id: {as_fx:?}");
    let as_trans: TransitionKind = serde_json::from_value(wipe).expect("the wipe transition");
    assert!(matches!(&as_trans, TransitionKind::Plugin(p) if p.family == Family::Transition), "{as_trans:?}");
}

/// The barrier-position kinds' file text, frozen BEFORE `plugin-api-barriers` moves them (its
/// 1.2). Each line is read from a file and written again, and must give the frozen text. The lines
/// cover a kind left at its defaults (the empty form reads the variant's `serde(default)`s) and
/// forms that move every row (a `skip_serializing_if` row is written only when not at its
/// default). The pairs were printed by the core variants with `KT_PRINT_GOLDEN=1`; a moved kind
/// must write them byte for byte, whether it is a variant or a plugin slot.
const BARRIER_FORMS: &[(&str, &str)] = &[
    (r#"{"kind":"blur"}"#, r#"{"kind":"blur","radius":8}"#),
    (r#"{"kind":"blur","radius":3,"radius_y":7}"#, r#"{"kind":"blur","radius":3,"radius_y":7}"#),
    (r#"{"kind":"glow"}"#, r#"{"kind":"glow","strength":0.65}"#),
    (r#"{"kind":"glow","strength":1.2,"radius":5,"threshold":100,"tint_r":255,"tint_g":180,"tint_b":40}"#, r#"{"kind":"glow","strength":1.2,"radius":5,"threshold":100,"tint_g":180,"tint_b":40}"#),
    (r#"{"kind":"edges"}"#, r#"{"kind":"edges","threshold":48}"#),
    (r#"{"kind":"edges","threshold":20,"thickness":2,"color_r":255,"color_g":0,"color_b":0}"#, r#"{"kind":"edges","threshold":20,"thickness":2,"color_g":0,"color_b":0}"#),
    (r#"{"kind":"vhs"}"#, r#"{"kind":"vhs","rgb_shift":4,"bleed":0.4}"#),
    (r#"{"kind":"vhs","rgb_shift":7,"bleed":0.8,"scan_step":3,"jitter":0.5}"#, r#"{"kind":"vhs","rgb_shift":7,"bleed":0.8,"scan_step":3,"jitter":0.5}"#),
    (r#"{"kind":"noise"}"#, r#"{"kind":"noise","amount":0.08}"#),
    (r#"{"kind":"noise","amount":0.6,"size":3,"color":true}"#, r#"{"kind":"noise","amount":0.6,"size":3,"color":true}"#),
    (r#"{"kind":"greenscreen"}"#, r#"{"kind":"greenscreen","key_r":0,"key_g":255,"key_b":0,"tolerance":70,"softness":25}"#),
    (r#"{"kind":"greenscreen","key_r":200,"key_g":40,"key_b":20,"tolerance":90,"softness":10,"spill":0.123456789}"#, r#"{"kind":"greenscreen","key_r":200,"key_g":40,"key_b":20,"tolerance":90,"softness":10,"spill":0.123456789}"#),
    (r#"{"kind":"sharpen"}"#, r#"{"kind":"sharpen","amount":1.0,"radius":2}"#),
    (r#"{"kind":"sharpen","amount":2.5,"radius":4}"#, r#"{"kind":"sharpen","amount":2.5,"radius":4}"#),
    (r#"{"kind":"pixelate"}"#, r#"{"kind":"pixelate","size":12}"#),
    (r#"{"kind":"pixelate","size":5}"#, r#"{"kind":"pixelate","size":5}"#),
    (r#"{"kind":"chromatic_aberration"}"#, r#"{"kind":"chromatic_aberration","amount":0.012}"#),
    (r#"{"kind":"chromatic_aberration","amount":0.123456789}"#, r#"{"kind":"chromatic_aberration","amount":0.12345679}"#),
    (r#"{"kind":"radial_blur"}"#, r#"{"kind":"radial_blur","amount":0.25}"#),
    (r#"{"kind":"radial_blur","amount":0.6,"center_x":0.3,"center_y":0.6,"spin":true}"#, r#"{"kind":"radial_blur","amount":0.6,"center_x":0.3,"center_y":0.6,"spin":true}"#),
    (r#"{"kind":"drop_shadow"}"#, r#"{"kind":"drop_shadow","offset_x":8,"offset_y":8,"radius":4,"opacity":0.6}"#),
    (r#"{"kind":"drop_shadow","offset_x":-5,"offset_y":3,"radius":6,"opacity":0.8,"tint_r":30,"tint_g":0,"tint_b":90}"#, r#"{"kind":"drop_shadow","offset_x":-5,"offset_y":3,"radius":6,"opacity":0.8,"tint_r":30,"tint_b":90}"#),
    (r#"{"kind":"halftone"}"#, r#"{"kind":"halftone","size":8,"angle":45.0}"#),
    (r#"{"kind":"halftone","size":5,"angle":30.5}"#, r#"{"kind":"halftone","size":5,"angle":30.5}"#),
];

const BARRIER_INPUTS: &[&str] = &[
    r#"{"kind":"blur"}"#,
    r#"{"kind":"blur","radius":3,"radius_y":7}"#,
    r#"{"kind":"glow"}"#,
    r#"{"kind":"glow","strength":1.2,"radius":5,"threshold":100,"tint_r":255,"tint_g":180,"tint_b":40}"#,
    r#"{"kind":"edges"}"#,
    r#"{"kind":"edges","threshold":20,"thickness":2,"color_r":255,"color_g":0,"color_b":0}"#,
    r#"{"kind":"vhs"}"#,
    r#"{"kind":"vhs","rgb_shift":7,"bleed":0.8,"scan_step":3,"jitter":0.5}"#,
    r#"{"kind":"noise"}"#,
    r#"{"kind":"noise","amount":0.6,"size":3,"color":true}"#,
    r#"{"kind":"greenscreen"}"#,
    r#"{"kind":"greenscreen","key_r":200,"key_g":40,"key_b":20,"tolerance":90,"softness":10,"spill":0.123456789}"#,
    r#"{"kind":"sharpen"}"#,
    r#"{"kind":"sharpen","amount":2.5,"radius":4}"#,
    r#"{"kind":"pixelate"}"#,
    r#"{"kind":"pixelate","size":5}"#,
    r#"{"kind":"chromatic_aberration"}"#,
    r#"{"kind":"chromatic_aberration","amount":0.123456789}"#,
    r#"{"kind":"radial_blur"}"#,
    r#"{"kind":"radial_blur","amount":0.6,"center_x":0.3,"center_y":0.6,"spin":true}"#,
    r#"{"kind":"drop_shadow"}"#,
    r#"{"kind":"drop_shadow","offset_x":-5,"offset_y":3,"radius":6,"opacity":0.8,"tint_r":30,"tint_g":0,"tint_b":90}"#,
    r#"{"kind":"halftone"}"#,
    r#"{"kind":"halftone","size":5,"angle":30.5}"#,
];

#[test]
fn t973_barrier_kinds_keep_their_text() {
    kt_plugins_builtin::install();
    let got: Vec<(&str, String)> = BARRIER_INPUTS
        .iter()
        .map(|i| {
            let f: FxInstance = serde_json::from_str(i).unwrap_or_else(|e| panic!("{i}: {e}"));
            (*i, serde_json::to_string(&f).unwrap())
        })
        .collect();
    if std::env::var_os("KT_PRINT_GOLDEN").is_some() {
        for (i, o) in &got {
            println!("    (r#\"{i}\"#, r#\"{o}\"#),");
        }
    }
    assert_eq!(got.len(), BARRIER_FORMS.len(), "an input without a frozen text or the reverse");
    for ((i, o), (fi, fo)) in got.iter().zip(BARRIER_FORMS) {
        assert_eq!(i, fi, "the inputs and the frozen table are out of order");
        assert_eq!(o, fo, "{i}: the kind writes other text than it did before the move");
        // and the written text reads back to itself
        let again: FxInstance = serde_json::from_str(o).unwrap();
        assert_eq!(&serde_json::to_string(&again).unwrap(), o, "{o} does not survive a second write");
    }
}

/// The core's kind of an effect, or `None` for a plugin slot — an EXHAUSTIVE match: a variant added
/// to `FxInstance` does not compile until it is named here, and t1056 then asks why it is core.
fn core_kind(f: &FxInstance) -> Option<&'static str> {
    match f {
        FxInstance::LayerMix { .. } => Some("layer_mix"),
        FxInstance::Geometry { .. } => Some("geometry"),
        FxInstance::CamMotion { .. } => Some("cam_motion"),
        // routing, not an effect: two inputs, which the plugin contract does not have (fx-graph-dag D1)
        FxInstance::Merge { .. } => Some("merge"),
        FxInstance::Plugin(_) | FxInstance::Missing(_) => None,
    }
}

/// t1056 (plugin-api-barriers 5.1; capability `plugins`): the core keeps no effect a person picks —
/// the enum holds the Geometry lead node, the read-only CamMotion form, the LayerMix strength marker
/// and the plugin and missing slots; every registry kind but those three is a plugin; and the
/// barrier position names no effect kind.
#[test]
fn t1056_the_core_keeps_no_barrier() {
    kt_plugins_builtin::install();
    let core: std::collections::BTreeSet<&str> = FxInstance::all().iter().filter_map(core_kind).collect();
    assert_eq!(core, ["cam_motion", "geometry", "layer_mix", "merge"].into_iter().collect(), "a picked effect is still a core variant");
    for id in [
        "blur", "glow", "edges", "vhs", "noise", "greenscreen", "sharpen", "pixelate", "halftone", "chromatic_aberration",
        "radial_blur", "drop_shadow",
    ] {
        let f = FxInstance::all().iter().find(|f| f.tag() == id).unwrap_or_else(|| panic!("{id} left the registry"));
        assert!(matches!(f, FxInstance::Plugin(_)), "{id} is not a plugin slot");
    }
    // the barrier position: the barrier arm of `chain_ops`
    let src = |rel: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).expect(rel);
    let between = |text: &str, from: &str, to: &str| -> String {
        let i = text.find(from).unwrap_or_else(|| panic!("{from} is gone"));
        let j = i + text[i..].find(to).unwrap_or_else(|| panic!("{to} is gone after {from}"));
        text[i..j].to_string()
    };
    let gpu = between(
        &src("../kt-gpu/src/engine.rs"),
        "kt_fx::plan::PlanOp::Barrier { idx, res_scale } => match",
        "_ => debug_assert!(false, \"barrier op on non-barrier fx\")",
    );
    for line in gpu.lines().filter(|l| l.contains("FxInstance::")) {
        assert!(line.contains("FxInstance::Plugin("), "kt-gpu chain_ops names an effect kind: {}", line.trim());
    }
}

/// t1247 (datamosh-codec-path): the datamosh slot's file text. Every row is omitted at its default,
/// a choice row writes its KEY, the flag a bool, the structural integer rows integers, the rows that
/// take curves (the quantiser, the gates, the vector ops, the residual, the loss) f64 — and the text
/// reads back to itself. Frozen literally: a moved default or store changes files. The tops of the
/// ranges are in the full form (GOP 0 = only at the cut and the resets, 64 px search, 300 frames
/// before, 1080 lines, ±16 vector scale — the owner: "GOP is limited to 60 for some reason").
#[test]
fn t1247_the_datamosh_keeps_its_text() {
    kt_plugins_builtin::install();
    let full = r#"{"kind":"datamosh","gop":0,"qp":30.5,"lines":"1080","block":"8","search":64,"before":300,"mosh":1.0,"reset":1.0,"bloom":1.0,"freeze":1.0,"mv_scale":-12.5,"mv_rotate":30.0,"mv_swap":true,"residual":0.25,"loss":0.1,"seed":42}"#;
    let cases = [
        (r#"{"kind":"datamosh"}"#, r#"{"kind":"datamosh"}"#),
        (full, full),
        // the defaults written out read as the empty form
        (
            r#"{"kind":"datamosh","gop":24,"qp":24.0,"lines":"360","block":"16","mosh":0.0,"mv_scale":1.0,"residual":1.0}"#,
            r#"{"kind":"datamosh"}"#,
        ),
    ];
    for (input, want) in cases {
        let f: FxInstance = serde_json::from_str(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        let out = serde_json::to_string(&f).unwrap();
        assert_eq!(out, want, "{input}");
        let again: FxInstance = serde_json::from_str(&out).unwrap();
        assert_eq!(serde_json::to_string(&again).unwrap(), out);
    }
    assert!(FxInstance::all().iter().any(|f| f.tag() == "datamosh" && f.is_stream()), "the registry lists it as a stream stage");
}

/// t2977 (mosh-sharp-default, kkt-26.11.18b U7): a Datamosh ADDED now is sharp, while a slot saved
/// before — without the row — reads off and writes back the same text: the reader does not change an
/// old project's look.
#[test]
fn t2977_a_new_datamosh_is_sharp_an_old_one_keeps_its_look() {
    kt_plugins_builtin::install();
    let old = r#"{"kind":"datamosh","lines":"144","before":12,"mosh":1.0}"#;
    let read: FxInstance = serde_json::from_str(old).unwrap();
    let FxInstance::Plugin(p) = &read else { panic!("a plugin slot") };
    assert_eq!(p.get("sharp"), Some(0.0), "a saved Datamosh without the row stays soft");
    assert_eq!(serde_json::to_string(&read).unwrap(), old, "an old slot writes back its own text");
    let fresh = FxInstance::builtin("datamosh");
    let FxInstance::Plugin(p) = &fresh else { panic!("a plugin slot") };
    assert_eq!(p.get("sharp"), Some(1.0), "a new Datamosh is sharp");
    assert!(serde_json::to_string(&fresh).unwrap().contains(r#""sharp":true"#), "the file names it");
    // its sound half is created with the same values (one device)
    let FxInstance::Plugin(s) = FxInstance::builtin("datamosh_sound") else { panic!("a plugin slot") };
    assert_eq!(s.get("sharp"), Some(1.0));
}

/// t4297 (found-defects 49): what this build does not read of a slot it knows is kept and written back — a
/// row a newer build added, to an effect, a transition and a generator; a choice it does not have, which
/// reads as the default until the row is set, and then is the value set. A slot this build reads whole
/// keeps nothing and prints as before; a project with such rows opens, saves and opens again the same.
#[test]
fn t4297_unknown_rows_and_choices_are_written_back() {
    kt_plugins_builtin::install();
    let fx = r#"{"kind":"posterize","levels":5,"dither":0.75,"palette":{"colours":[1,2,3]}}"#;
    let f: FxInstance = serde_json::from_str(fx).unwrap();
    assert!(matches!(&f, FxInstance::Plugin(_)), "the kind is this build's: {f:?}");
    assert_eq!(serde_json::to_string(&f).unwrap(), fx, "an effect's unknown rows");
    let mut set = f.clone();
    assert!(set.set_param("levels", 9.0));
    assert_eq!(serde_json::to_string(&set).unwrap(), fx.replace(":5", ":9"), "a known row's edit keeps them");

    let choice = r#"{"kind":"filter","mode":"notch_of_tomorrow","cutoff_hz":500.0}"#;
    let mut f: FxInstance = serde_json::from_str(choice).unwrap();
    let text = serde_json::to_string(&f).unwrap();
    assert!(text.contains("notch_of_tomorrow"), "the choice is lost: {text}");
    assert_eq!(f.get_param("mode"), FxInstance::builtin("filter").get_param("mode"), "it reads as the default");
    assert!(f.set_param("mode", 1.0));
    let text = serde_json::to_string(&f).unwrap();
    assert!(!text.contains("notch_of_tomorrow") && text.matches("\"mode\"").count() == 1, "the value set is the row's: {text}");

    let t = r#"{"kind":"wipe","sparkle":0.5}"#;
    let k: TransitionKind = serde_json::from_str(t).unwrap();
    assert!(serde_json::to_string(&k).unwrap().contains(r#""sparkle":0.5"#), "a transition's unknown row");
    let g: GeneratorKind = serde_json::from_str(r#"{"kind":"checker","cols":4,"glitter":true}"#).unwrap();
    assert!(serde_json::to_string(&g).unwrap().contains(r#""glitter":true"#), "a generator's unknown row");

    let FxInstance::Plugin(whole) = FxInstance::builtin("posterize") else { panic!("a plugin slot") };
    assert!(whole.extra.is_empty() && !format!("{whole:?}").contains("extra"));

    let mut p = project_with(vec![serde_json::from_str(fx).unwrap()]);
    p.tracks.iter_mut().filter(|t| t.kind == LaneKind::Video).for_each(|t| t.fx = vec![serde_json::from_str(fx).unwrap()]);
    let once = to_text(&p, None);
    let again = to_text(&from_text(&once).expect("the project opens").project, None);
    assert_eq!(once, again, "a second save is another text");
    assert_eq!(again.matches("dither").count(), 2, "the rows of an event and of a track");
}

/// t3746 (review of found-defects 49): a setting of a newer build and a plugin this build lacks are named
/// wherever a plugin sits — an event's chain, its generator, a transition, both chains of a morpher layer
/// and a track, in the root and in a nested reel — each place once. A whole slot is not named.
#[test]
fn t3746_newer_settings_and_missing_plugins_are_named_at_every_place() {
    kt_plugins_builtin::install();
    let fx = |kind: &str| -> FxInstance { serde_json::from_str(&format!(r#"{{"kind":"{kind}","row_of_tomorrow":1}}"#)).unwrap() };
    let project = |kind: &str, trans: &str, r#gen: &str| {
        let mut p = project_with(vec![FxInstance::builtin("glow"), fx(kind), fx(kind)]);
        p.clips[0].r#gen = Some(serde_json::from_str(&format!(r#"{{"kind":"{gen}","row_of_tomorrow":1}}"#)).unwrap());
        p.transitions.push(TransitionEvent {
            id: TransitionId(3),
            a: Some(ClipId(1)),
            b: None,
            in_offset: Tick(3_000),
            out_offset: Tick(0),
            kind: serde_json::from_str(&format!(r#"{{"kind":"{trans}","row_of_tomorrow":1}}"#)).unwrap(),
            audio: Default::default(),
            auto: vec![],
            invert: false,
        });
        let layer = r#"{"id":4,"lane":0,"start":0,"duration":90000}"#;
        let mut layer: MorpherEvent = serde_json::from_str(layer).unwrap();
        layer.patch.video_fx = vec![fx(kind)];
        p.morphers.push(layer.clone());
        layer.id = MorphId(5);
        layer.patch = MorphPatch { audio_fx: vec![fx(kind)], ..Default::default() };
        p.morphers.push(layer);
        p.tracks = vec![Track { kind: LaneKind::Audio, fx: vec![fx(kind)], ..Default::default() }];
        p.tracks.push(Track { kind: LaneKind::Audio, fx: vec![fx(kind)], ..Default::default() });
        let mut inner = p.clips[0].clone();
        (inner.id, inner.r#gen, inner.fx) = (ClipId(20), None, vec![fx(kind)]);
        let mut reel = Sequence::new(MediaId(9), "Reel");
        reel.clips.push(inner);
        p.sequences.push(reel);
        p
    };
    let places = |fx: &str, generator: &str, transition: &str| -> Vec<(String, PluginPlace)> {
        use PluginPlace::*;
        let at = |id: &str, p: PluginPlace| (id.to_string(), p);
        vec![
            at(fx, Event(ClipId(1))),
            at(generator, Event(ClipId(1))),
            at(transition, Transition(TransitionId(3))),
            at(fx, Layer(MorphId(4))),
            at(fx, Layer(MorphId(5))),
            at(fx, Track(LaneKind::Audio, 0)),
            at(fx, Track(LaneKind::Audio, 1)),
            at(fx, Event(ClipId(20))),
        ]
    };
    let newer = project("posterize", "wipe", "checker");
    let found: Vec<_> = newer.newer_settings().into_iter().map(|((_, id), p)| (id, p)).collect();
    assert_eq!(found, places("posterize", "checker", "wipe"));
    assert!(newer.missing_plugins().is_empty());
    let missing = project("wobble_x", "wobble_t", "wobble_g");
    assert_eq!(missing.missing_plugins(), places("wobble_x", "wobble_g", "wobble_t"));
    assert!(missing.newer_settings().is_empty());
}

/// A one-second video event with `fx`.
fn one_clip(fx: Vec<FxInstance>) -> ClipEvent {
    let v = serde_json::json!({
        "id": 1, "kind": "video", "lane": 0, "start": 0, "duration": 90_000, "source_in": 0, "media": 1, "gain_db": 0.0,
        "fx": []
    });
    let mut c: ClipEvent = serde_json::from_value(v).expect("an event");
    c.fx = fx;
    c
}

/// t3561 (chroma-key-upgrade): an old key keeps its text and its format, a curve on `tolerance` still drives
/// it; a row of the new model or a number past the former range raises the file to
/// format 10, which a reader of less refuses by its number.
#[test]
fn t3561_the_key_model_is_written_by_content() {
    use kt_model::*;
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
    p.ensure_tracks(LaneKind::Video, 1);
    let key = FxInstance::plugin_with("greenscreen", &[0.0, 255.0, 0.0, 70.0, 25.0, 0.5]).unwrap();
    p.track_at_mut(LaneKind::Video, 0).unwrap().fx = vec![key];
    p.normalize();
    p.validate().unwrap();
    let text = |p: &Project| project_file::to_text(p, None);
    assert_eq!(project_file::version_for(&p), 1, "an old key keeps format 1");
    let old = text(&p);
    for row in ["balance", "choke", "soften", "despill", "repl_"] {
        assert!(!old.contains(row), "a default row is written: {old}");
    }
    assert_eq!(text(&project_file::from_text(&old).unwrap().project), old);
    let with = |name: &str, v: f64| {
        let mut q = p.clone();
        assert!(q.track_at_mut(LaneKind::Video, 0).unwrap().fx[0].set_param(name, v), "{name}");
        q
    };
    for (name, v) in [("choke", 2.0), ("soften", 3.0), ("balance_auto", 0.0), ("despill", 2.0), ("repl_r", 9.0), ("tolerance", 220.0)] {
        let q = with(name, v);
        assert_eq!(project_file::version_for(&q), project_file::PROJECT_FILE_VERSION_KEY, "{name}");
        let back = project_file::from_text(&text(&q)).unwrap().project;
        assert_eq!(back.tracks, q.tracks, "{name}: the round trip");
    }
    for (name, v) in [("tolerance", 200.0), ("softness", 100.0)] {
        assert_eq!(project_file::version_for(&with(name, v)), 1, "{name} {v} is a number the older build has");
    }
    // a curve on an event's key: within the older build's numbers the file keeps its format and the curve,
    // past them, or where the number is not known, it is the new one
    let drive = |vals: [f64; 2], source: CurveSource| {
        let mut q = p.clone();
        q.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
        let mut c = one_clip(q.track_at(LaneKind::Video, 0).unwrap().fx.clone());
        c.media = MediaId(1);
        let keys = AutoKey::linear(vec![AutoKey::at(Tick(0), vals[0]), AutoKey::at(Tick(45_000), vals[1])]);
        c.fx_auto = vec![vec![ParamCurve { param: "tolerance".into(), keys, source }]];
        q.clips = vec![c].into();
        q
    };
    for (vals, want) in [([40.0, 200.0], 1), ([40.0, 201.0], project_file::PROJECT_FILE_VERSION_KEY)] {
        let q = drive(vals, CurveSource::Keys);
        assert_eq!(project_file::version_for(&q), want, "a curve over {vals:?}");
        assert_eq!(project_file::from_text(&text(&q)).unwrap().project.clips, q.clips, "the curve is kept");
    }
    let f = drive([1.0, 2.0], CurveSource::Formula { expr: "k * 300".into() });
    assert_eq!(project_file::version_for(&f), 1, "a formula of an older file is no new row");
    assert_eq!(project_file::from_text(&text(&f)).unwrap().project.clips, f.clips);
    // a published row of a key inside a reel, and what its instance sets it to
    let reel = |param: &str, over: Option<f64>| {
        let mut q = p.clone();
        let mut s = Sequence::new(MediaId(9), "reel");
        let inner = one_clip(q.track_at(LaneKind::Video, 0).unwrap().fx.clone());
        let target = ParamAddr::new(inner.id, ParamOwner::FxSlot { slot: 0 }, param);
        s.clips = vec![inner].into();
        s.published = vec![PublishedParam { id: PubId(1), name: "p".into(), target, ty: ParamType::Num, range: Default::default() }];
        q.sequences = vec![s];
        let mut c = one_clip(Vec::new());
        (c.id, c.media) = (ClipId(2), MediaId(9));
        c.overrides = over.map(|v| Override::value(PubId(1), ParamValue::Num(v))).into_iter().collect();
        q.clips = vec![c].into();
        project_file::version_for(&q)
    };
    assert_eq!(reel("choke", None), project_file::PROJECT_FILE_VERSION_KEY, "a published new row");
    assert_eq!(reel("tolerance", Some(250.0)), project_file::PROJECT_FILE_VERSION_KEY, "an instance past the old range");
    assert_eq!((reel("tolerance", Some(150.0)), reel("tolerance", None)), (1, 1), "an instance within it");
    let above = project_file::PROJECT_FILE_READS + 1;
    let t = text(&with("choke", 2.0)).replacen("\": 10", &format!("\": {above}"), 1);
    let refused = format!("{:?}", project_file::from_text(&t).expect_err("a newer format is refused"));
    assert!(refused.contains(&above.to_string()), "{refused}");
}

// ---- t4915 (color-curves, capability `plugins` and `project-format`): a curve row -----------------

/// The test door of the curve row: a video plugin whose passport is nine curve rows (the shape of
/// `color_curves`, the change's D4) and no numeric rows. A row's place in `values` is unused, so
/// every store is the reference one.
mod curve_door {
    use kt_plugin_api::*;

    pub const ID: &str = "curve_format_test";

    pub struct Curves(Manifest);

    impl Curves {
        pub fn new() -> Curves {
            let rows: &[(&str, bool)] = &[
                ("luma", false),
                ("red", false),
                ("green", false),
                ("blue", false),
                ("hue_hue", true),
                ("hue_sat", false),
                ("hue_lum", false),
                ("lum_sat", false),
                ("sat_sat", false),
            ];
            let passport: Vec<ParamSpec> = rows.iter().map(|(n, c)| ParamSpec::curve_row(n, *c)).collect();
            let decls =
                passport.iter().map(|_| RowDecl { store: Store::Ref(RowRole::Curve), omit_default: true }).collect();
            Curves(Manifest {
                id: ID.into(),
                media: Media::VideoFx,
                passport,
                rows: decls,
                decl: Decl {
                    video_class: Some(VideoClass::PointWise),
                    gpu: Gpu::Wgsl(
                        "fn tap_curve_format_test(v: vec4<f32>, a: vec4<f32>, b: vec4<f32>, c: vec2<f32>) -> vec4<f32> { return v; }",
                    ),
                    ..Decl::default()
                },
                ui: UiDecl { name: "Curve Format Test", category_key: "", keywords_key: "", ..UiDecl::default() },
            })
        }
    }

    impl Plugin for Curves {
        fn manifest(&self) -> &Manifest {
            &self.0
        }
        fn video(&self) -> Option<&dyn VideoKernel> {
            Some(self)
        }
    }

    impl VideoKernel for Curves {}
}

fn curve_slot() -> PluginSlot {
    let reg = kt_plugins_builtin::install_with(|reg| {
        reg.register_for_test(std::sync::Arc::new(curve_door::Curves::new())).expect("the curve door registers")
    });
    assert!(reg.is_test_only(curve_door::ID), "the curve door is test-only");
    PluginSlot::new(kt_plugin_api::Family::Fx, curve_door::ID).expect("the curve door is registered")
}

/// t4915 (color-curves): a curve row's points live in `extra` under the row's name, one flat array
/// on one line; a slot without curves prints and writes as before the type existed; `set_idx`
/// never touches a curve row's field; `set_curve` sorts, deduplicates and clamps.
#[test]
fn t4915_curve_row_stored_under_its_name_on_one_line() {
    // curve_slot() installs the builtins WITH the test door (install-once: a plain install()
    // here would run first and leave the door out)
    let mut slot = curve_slot();

    // a slot without curves: the Debug text of the former derive, no `extra` field, a file of the kind alone
    let debug = format!("{slot:?}");
    assert_eq!(debug, r#"PluginSlot { id: "curve_format_test", values: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] }"#, "{debug}");
    let plain = serde_json::to_string(&slot).unwrap();
    assert_eq!(plain, r#"{"kind":"curve_format_test"}"#, "{plain}");

    // the points go under the row's name; the row's place in `values` stays unused
    let s_curve = [[0.0, 0.0], [0.25, 0.2], [0.75, 0.8], [1.0, 1.0]];
    assert!(slot.set_curve("luma", &s_curve), "the first set is a change");
    assert_eq!(slot.get_curve("luma").as_deref(), Some(&s_curve[..]), "{:?}", slot.get_curve("luma"));
    assert!(slot.values.iter().all(|&v| v == 0.0), "a curve row's value place is unused: {:?}", slot.values);

    // the file form: one field of the row's name, a flat array, on the slot's one line
    let text = serde_json::to_string(&slot).unwrap();
    assert_eq!(text, r#"{"kind":"curve_format_test","luma":[0.0,0.0,0.25,0.2,0.75,0.8,1.0,1.0]}"#, "{text}");

    // the round trip: read, and the same text again
    let back = PluginSlot::from_value(&serde_json::from_str::<serde_json::Value>(&text).unwrap(), kt_plugin_api::Family::Fx).unwrap();
    assert_eq!(back.get_curve("luma").as_deref(), Some(&s_curve[..]));
    assert_eq!(serde_json::to_string(&back).unwrap(), text);

    // a build without the curve type reads the field as one it cannot read, and writes it back:
    // the raw slot text is kept byte for byte through a read it does not understand
    let raw = r#"{"kind":"curve_format_test","luma":[0,0,0.5,0.6,1,1]}"#;
    let kept = PluginSlot::from_value(&serde_json::from_str::<serde_json::Value>(raw).unwrap(), kt_plugin_api::Family::Fx).unwrap();
    assert_eq!(kept.get_curve("luma").as_deref(), Some(&[[0.0, 0.0], [0.5, 0.6], [1.0, 1.0]][..]));
    assert_eq!(serde_json::to_string(&kept).unwrap(), raw);

    // set_idx never touches a curve row's field
    assert!(!slot.set_idx(0, 0.5), "a curve row is not settable as a number");
    assert!(slot.get_curve("luma").is_some(), "set_idx wiped the curve");

    // set_curve sorts, deduplicates by x (the later wins) and clamps to the square
    assert!(slot.set_curve("red", &[[0.5, 1.0], [0.0, 0.0], [2.0, -1.0], [0.25, 0.5], [0.25, 0.4]]));
    assert_eq!(slot.get_curve("red").as_deref(), Some(&[[0.0, 0.0], [0.25, 0.4], [0.5, 1.0], [1.0, 0.0]][..]));

    // the same points again are no change; one point cannot define a curve; empty clears
    assert!(!slot.set_curve("red", &[[0.0, 0.0], [0.25, 0.4], [0.5, 1.0], [1.0, 0.0]]), "the same curve is no change");
    assert!(!slot.set_curve("blue", &[[0.5, 0.5]]), "one point is refused");
    assert!(slot.get_curve("blue").is_none());
    assert!(slot.set_curve("red", &[]), "an empty list clears the field");
    assert!(!slot.set_curve("red", &[]), "clearing twice is no change");
    assert_eq!(serde_json::to_string(&slot).unwrap(), r#"{"kind":"curve_format_test","luma":[0.0,0.0,0.25,0.2,0.75,0.8,1.0,1.0]}"#);

    // more than the passport's worth of points is thinned, the ends kept
    let many: Vec<[f64; 2]> = (0..40).map(|i| [i as f64 / 39.0, (i as f64 / 39.0) * 0.5]).collect();
    assert!(slot.set_curve("green", &many));
    let got = slot.get_curve("green").unwrap();
    assert_eq!(got.len(), kt_plugin_api::MAX_CURVE_POINTS, "{} points", got.len());
    assert_eq!(got[0], [0.0, 0.0], "the first end is kept");
    assert_eq!(got[got.len() - 1], [1.0, 0.5], "the last end is kept");
}
