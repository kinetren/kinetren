//! Test 1048 (plugin-api-stage1, stage 6; capability `plugins`): the generator kinds keep their
//! frames, sound, paths and file text when they move into plugins.
//!
//! Every row of `GeneratorKind::all()` — the frames at three sizes and four material ticks, the first sound bursts, the
//! canonical `gen:` path, the media address (`gen_kind_path`), the parse of its own path and the serde text — at the
//! defaults and "tuned" (every number row at 70 % of its range, every flag flipped, so the tone and the beep sound) is held
//! to its stored reference (`references/t1048_<row>.bin`; determinism-relaxed D5): the text exactly (level 1), the frames
//! within `FrameTol::GEOM`, the bursts within `AudioTol::CLOSE`. The references were stored from the tree whose digests
//! were the former table (git log of this file).

use kt_media::generator::GeneratorSource;
use kt_media::{MediaSource, Quality};
use kt_model::{GeneratorKind, HasParams, ParamType};
use kt_time::Tick;

/// The kind with every NUMBER row at 70 % of its range and every flag flipped.
fn tuned(kind: &GeneratorKind) -> GeneratorKind {
    let mut k = kind.clone();
    let specs: Vec<_> = k.param_specs().to_vec();
    for s in specs.iter().filter(|s| s.ty == ParamType::Num) {
        k.set_param(&s.name, s.min + 0.7 * (s.max - s.min));
    }
    let flags: Vec<_> = k.flag_specs().iter().map(|f| f.name.to_string()).collect();
    for f in flags {
        let v = k.get_flag(&f).unwrap_or(false);
        k.set_flag(&f, !v);
    }
    k
}

/// A row's name in the table: the tag, and the table's sort (five rows share one tag).
fn row_name(kind: &GeneratorKind) -> String {
    kt_model::gen_kind_path(kind).trim_start_matches("gen:").replace(":tb=", ".")
}

/// The sizes and ticks the frames are read at, and the bursts.
const SIZES: [(u32, u32); 3] = [(64, 36), (33, 17), (16, 16)];
const TICKS: [i64; 4] = [0, 45_000, 181_234, 90_000 * 8 - 1_500];
const BURSTS: [i64; 4] = [0, 46, 47, 375];

/// A row's result: its text (exact), its frames in order, its bursts' samples.
struct Made {
    text: String,
    frames: Vec<Vec<u8>>,
    bursts: Vec<f32>,
}

fn made(kind: &GeneratorKind) -> Made {
    let mut m = Made { text: String::new(), frames: Vec::new(), bursts: Vec::new() };
    for (case, k) in [("default", kind.clone()), ("tuned", tuned(kind))] {
        let path = kt_model::format_gen_path(&k);
        let back = kt_model::parse_gen_path(&path).map(|p| kt_model::format_gen_path(&p));
        m.text.push_str(&format!(
            "{case} path={path} addr={} back={back:?} serde={}\n",
            kt_model::gen_kind_path(&k),
            serde_json::to_string(&k).expect("a kind serializes")
        ));
        let mut src = GeneratorSource::new(k.clone());
        let info = src.info().clone();
        m.text.push_str(&format!("  info audio={} {}x{}\n", info.has_audio, info.width, info.height));
        for (w, h) in SIZES {
            for t in TICKS {
                let f = src.read_video_frame(Tick(t), Some(Quality::new(w, h))).expect("a frame");
                m.text.push_str(&format!("  frame {w}x{h}@{t} {}x{} alpha={}\n", f.width, f.height, f.has_alpha));
                m.frames.push(f.rgba.to_vec());
            }
        }
        for idx in BURSTS {
            m.bursts.extend_from_slice(&src.read_audio_burst(idx).expect("a burst").data[..]);
        }
    }
    m
}

/// The stored form: the text's length and bytes, every frame's length and bytes, then the bursts' samples.
fn stored(m: &Made) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&(m.text.len() as u32).to_le_bytes());
    b.extend_from_slice(m.text.as_bytes());
    for f in &m.frames {
        b.extend_from_slice(&(f.len() as u32).to_le_bytes());
        b.extend_from_slice(f);
    }
    b.extend_from_slice(&kt_time::testing::f32_bytes(&m.bursts));
    b
}

fn read(b: &[u8], frames: usize) -> Made {
    let take = |at: &mut usize| {
        let n = u32::from_le_bytes(b[*at..*at + 4].try_into().unwrap()) as usize;
        let v = b[*at + 4..*at + 4 + n].to_vec();
        *at += 4 + n;
        v
    };
    let mut at = 0;
    let text = String::from_utf8(take(&mut at)).expect("a stored text");
    let frames = (0..frames).map(|_| take(&mut at)).collect();
    Made { text, frames, bursts: kt_time::testing::bytes_f32(&b[at..]) }
}

fn refs() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references")
}

#[test]
fn t1048_a_moved_generator_kind_keeps_its_frames_sound_and_text() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    let mut problems = Vec::new();
    for k in &GeneratorKind::all() {
        let name = row_name(k);
        let got = made(k);
        let want = read(&kt_time::testing::reference(&refs(), &format!("t1048_{name}"), || stored(&got)), got.frames.len());
        if got.text != want.text {
            problems.push(format!("{name}: the text moved:\n{}\nagainst\n{}", got.text, want.text));
            continue;
        }
        let sizes = SIZES.iter().flat_map(|&s| TICKS.iter().map(move |_| s)).collect::<Vec<_>>();
        let sizes: Vec<(u32, u32)> = sizes.iter().chain(sizes.iter()).copied().collect();
        let r = std::panic::catch_unwind(|| {
            for (i, ((g, w), (fw, fh))) in got.frames.iter().zip(&want.frames).zip(&sizes).enumerate() {
                // a frame of another size than asked is in the text; this compares the bytes it has
                let (fw, fh) = if g.len() as u32 == fw * fh * 4 { (*fw, *fh) } else { ((g.len() / 4) as u32, 1) };
                kt_gpu::assert_frames_close(w, g, fw, fh, kt_gpu::FrameTol::GEOM, &format!("{name} frame {i}"));
            }
            kt_engine::testkit::assert_audio_close(&got.bursts, &want.bursts, kt_engine::testkit::AudioTol::CLOSE, &name);
        });
        if let Err(e) = r {
            problems.push(e.downcast_ref::<String>().cloned().unwrap_or(name));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Test 1050 (plugin-api-stage1, D13): a generator kind whose plugin this build lacks. A file from a
/// build with more plugins opens: the event's kind reads as `Missing`, the save writes its bytes
/// back unchanged, and the source is a NAMED placeholder — an opaque frame that says what is absent,
/// not a black or transparent slab.
#[test]
fn t1050_a_missing_generator_kind_is_kept_and_named() {
    use kt_model::project_file::{from_text, to_text};
    use kt_model::*;
    kt_plugins_builtin::install();
    let raw = r#"{"kind":"wobble_gen","amp":0.25,"mode":"sine"}"#;
    let missing: GeneratorKind = serde_json::from_str(raw).expect("an unknown generator kind still reads");
    assert!(matches!(&missing, GeneratorKind::Missing(m) if m.id() == "wobble_gen"), "{missing:?}");
    assert_eq!(gen_kind_path(&missing), "gen:wobble_gen", "the media address of a missing kind is its id");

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
    p.media.push(MediaRef::new(MediaId(1), "gen:wobble_gen"));
    p.clips.push(ClipEvent {
        role: None, holds: Vec::new(),
        trackers: Vec::new(),
        r#gen: Some(missing.clone()),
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
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: Vec::new(),
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    let text = to_text(&p, None);
    let read = from_text(&text).expect("a file with a missing generator kind opens");
    let kind = read.project.clips[0].r#gen.clone().expect("the event keeps its kind");
    let GeneratorKind::Missing(m) = &kind else { panic!("not kept as missing: {kind:?}") };
    assert_eq!(serde_json::to_string(&m.raw).unwrap(), raw, "the raw content changed");
    assert_eq!(to_text(&read.project, None), text, "the save changed the bytes");

    let mut src = kt_media::factory::open_gen(&GenState::new(kind));
    let f = src.read_video_frame(Tick(0), Some(Quality::new(160, 90))).expect("a frame");
    assert!(f.rgba.chunks_exact(4).all(|px| px[3] == 255), "the placeholder frame is opaque");
    assert!(f.rgba.chunks_exact(4).any(|px| px[..3] != f.rgba[..3]), "the placeholder frame carries its label");
    assert!(!src.info().has_audio, "a missing kind is silent");
}
