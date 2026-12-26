//! The built-in plugin set (plugin-api-stage1, D6, D8): ONE closed, ordered list of ids, and the
//! registry assembled from the family crates. The references (goldens, parity cycles) iterate this
//! list and nothing else: a plugin registered through another door never appears in them.

use std::sync::Arc;

use kt_plugin_api::Registry;

/// The channel split and join kinds (fx-graph-outputs D11): routing, not a picture of their own; the registry-wide
/// cycles held to stored frames leave them to t4307b and t4307d.
pub const CHANNEL_ROUTING: &[&str] = &["channels", "channels_merge", "channels_ycc", "channels_ycc_merge"];

/// The built-in plugin ids, in a fixed order. It grows by one stage at a time (the pilot first).
pub const BUILTIN_IDS: &[&str] =
    &[
    "color_grade", "duotone", "posterize", "vignette", "greenscreen", "matte_view", "channels", "channels_merge", "channels_ycc", "channels_ycc_merge", "color_curves", "filter", "eq", "distortion", "bitcrusher", "stereo_width", "band_split", "gain", "gate", "limiter", "compressor",
    "tremolo", "auto_pan", "vibrato", "chorus", "flanger", "phaser", "pitch_shift", "delay", "slowed_reverb", "slowed",
    "lens_distort", "twirl", "ripple", "kaleidoscope", "cylinder3d", "corner_pin", "mirror", "event_grid", "pan3d",
    "pixelate", "edges", "halftone", "chromatic_aberration", "vhs", "noise",
    "blur", "glow", "sharpen", "radial_blur", "drop_shadow", "datamosh", "datamosh_sound",
    "camera_isp", "camera_isp_sound",
    "vhs_tape", "vhs_tape_sound",
    "wipe", "iris", "clock", "barn", "luma", "push", "slide", "zoom", "spin", "flash", "dip", "blinds", "checker",
    "blocks", "spiral", "split", "squeeze", "stretch",
    "whip", "blur_dissolve", "pixelate", "glitch", "shake", "film_burn", "light_leaks", "zoom_blur",
    "swap", "flip", "cube", "door", "page_peel", "page_roll",
    "solid", "gradient", "corners", "checker", "noise", "transparent", "rect", "ellipse", "line",
    "polygon", "star", "arrow", "frame", "plate", "progress",
    "meshgrad", "plasma", "particles", "pattern",
    "smpte", "timecode", "leader", "table", "window", "syncflash", "safearea",
    "tone", "audio_noise", "sweep", "beep", "silence",
    "waveform", "spectrum", "levelrings",
];

// the source hash of each family crate and the stored references (build.rs): `SOURCES`, `REFS`, `GPU_REFS`
include!(concat!(env!("OUT_DIR"), "/sources.rs"));

/// The source version of a family crate (`kt_time::refver::source_version` of its `src`).
pub fn source_of(family: &str) -> u64 {
    SOURCES.iter().find(|(n, _)| *n == family).map(|(_, h)| *h).expect("a family crate build.rs does not know")
}

/// The stored references that hold a kind (determinism-relaxed D4): its own (an audio kind's t973c, t1981 and t2171, a
/// generator's t1048, a transition's t1019) and, for what draws on the device, the device's stored frames. It is the SECOND
/// half of a kind's version, beside its crate's source: a re-store moves the version too, never instead of an edit.
pub fn reference_version(media: kt_plugin_api::Media, id: &str) -> u64 {
    use kt_plugin_api::Media;
    use kt_time::refver::{AUDIO_KIND_TESTS, GENERATOR_KIND_TESTS, TRANSITION_KIND_TESTS, is_kinds, set_version};
    let (tests, device): (&[&str], bool) = match media {
        Media::AudioFx => (AUDIO_KIND_TESTS, false),
        Media::VideoFx => (&[], true),
        Media::Transition => (TRANSITION_KIND_TESTS, true),
        Media::Generator => (GENERATOR_KIND_TESTS, false),
    };
    let own = set_version(REFS.iter().filter(|(_, n, _)| is_kinds(n, tests, id)).map(|(_, n, v)| (*n, *v)));
    if device { own.rotate_left(1) ^ GPU_REFS } else { own }
}

/// A kind's version in the durable salts: its crate's source and its references.
pub fn kind_version(crate_name: &str, media: kt_plugin_api::Media, id: &str) -> u64 {
    source_of(crate_name) ^ reference_version(media, id).rotate_left(7)
}

/// The registry of the built-in set; panics on a refusal or when the families do not give exactly
/// `BUILTIN_IDS` in that order (a built-in is never silently missing).
pub fn builtin() -> Registry {
    let mut reg = Registry::new();
    let families = [
        ("fx-video-color", fx_video_color::plugins()),
        ("fx-audio-tone", fx_audio_tone::plugins()),
        ("fx-audio-dynamics", fx_audio_dynamics::plugins()),
        ("fx-audio-modulation", fx_audio_modulation::plugins()),
        ("fx-video-distort", fx_video_distort::plugins()),
        ("fx-video-stylize", fx_video_stylize::plugins()),
        ("fx-video-blur", fx_video_blur::plugins()),
        ("fx-video-codec", fx_video_codec::plugins()),
        ("fx-video-camera", fx_video_camera::plugins()),
        ("fx-video-tape", fx_video_tape::plugins()),
        ("transitions-basic", transitions_basic::plugins()),
        ("transitions-styled", transitions_styled::plugins()),
        ("transitions-volume", transitions_volume::plugins()),
        ("generators-basic", generators_basic::plugins()),
        ("generators-test", generators_test::plugins()),
        ("generators-audio", generators_audio::plugins()),
        ("generators-reactive", generators_reactive::plugins()),
    ];
    for (crate_name, plugins) in families {
        for p in plugins {
            let (id, media) = (p.manifest().id.to_string(), p.manifest().media);
            if let Err(e) = reg.register(p) {
                panic!("built-in plugin {id}: {e}");
            }
            reg.set_source(media.family(), &id, kind_version(crate_name, media, &id));
        }
    }
    let ids: Vec<String> = reg.ids().iter().map(|s| s.to_string()).collect();
    assert_eq!(ids, BUILTIN_IDS, "the families give another set than BUILTIN_IDS");
    // a simulated device's sound is never silently missing (sim-audio-pairs)
    assert!(reg.unpaired().is_empty(), "a declared pair is not registered: {:?}", reg.unpaired());
    reg
}

/// Assemble and install the built-in set for this process (kt-app, kt-cli and tests call it once
/// at start; a repeated call is a no-op).
pub fn install() -> &'static Arc<Registry> {
    install_with(|_| {})
}

/// The built-in set plus what `extra` registers (an app's test door, D8), installed once.
pub fn install_with(extra: impl FnOnce(&mut Registry)) -> &'static Arc<Registry> {
    if kt_plugin_api::installed().is_none() {
        let mut reg = builtin();
        extra(&mut reg);
        kt_plugin_api::install(Arc::new(reg));
    }
    kt_plugin_api::installed().expect("installed")
}
