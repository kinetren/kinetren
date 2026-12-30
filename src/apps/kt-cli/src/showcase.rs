//! `kt-cli showcase` (readme-showcase): a dense, valid project cut from a
//! directory of real footage — the timeline the README screenshots show.
//!
//! Everything is a pure function of the sorted file names and the probed
//! media facts: no clock, no randomness. The same directory gives the same
//! bytes (t824). Media are referenced by absolute path, never copied.
//!
//! Layout (design D2 of the change): lane 0 of the video tracks is the TOP
//! layer, so titles and inserts live there, the montage on lane 1 and the
//! blurred backdrop for non-16:9 sources on lane 2, under the montage.

use std::path::PathBuf;

use kt_media::MediaSource;
use kt_model::*;
use kt_time::Tick;

/// A probed source file.
pub struct Source {
    pub path: String,
    pub dur: f64,
    /// a picture (not a still); `false` = an audio-only file — music
    pub video: bool,
    pub audio: bool,
    pub aspect: f64,
}

/// Regular files directly in `dir` that open as video (not stills) or as
/// audio only (music for the beds), by name.
pub fn scan(dir: &str) -> Result<Vec<Source>, String> {
    let root = std::fs::canonicalize(dir).map_err(|e| format!("{dir}: {e}"))?;
    if !root.is_dir() {
        return Err(format!("{dir}: not a directory"));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .map_err(|e| format!("{dir}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        // the sidecar of a former build may lie next to media; it is never footage
        .filter(|p| !p.to_string_lossy().contains(".ktindex.db"))
        // text next to the footage (credits, checksums, projects): FFmpeg's
        // text demuxer would happily open a .txt as a "video"
        .filter(|p| {
            let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase());
            !matches!(
                ext.as_deref(),
                Some("txt" | "md" | "json" | "sha1" | "kt" | "ktproj" | "otio" | "log" | "part")
            )
        })
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let path = f.to_string_lossy().into_owned();
        let Ok(src) = kt_media::ffmpeg::FfmpegSource::open(&path) else { continue };
        let info = src.info();
        let video = info.has_video && !info.still;
        if !(video || info.has_audio) || info.duration.0 <= 0 {
            continue;
        }
        let (w, h) = info.view_size();
        out.push(Source {
            path,
            dur: info.duration.0 as f64 / 90_000.0,
            video,
            audio: info.has_audio,
            aspect: if h > 0.0 { w / h } else { 16.0 / 9.0 },
        });
    }
    if !out.iter().any(|s| s.video) {
        return Err(format!("{dir}: no readable video file"));
    }
    if !out.iter().any(|s| s.audio) {
        return Err(format!("{dir}: no file with an audio stream (the music bed needs one)"));
    }
    Ok(out)
}

/// Free-layout positions of the bin cards: three columns per group, groups
/// one under another with room for their frame titles.
fn free_grid(groups: &[&Vec<MediaId>]) -> Vec<(MediaId, f32, f32)> {
    const COLS: usize = 3;
    let (cell_w, cell_h, gap) = (142.0, 100.0, 34.0);
    let mut out = Vec::new();
    let mut y = 18.0;
    for g in groups.iter().filter(|g| !g.is_empty()) {
        for (i, m) in g.iter().enumerate() {
            out.push((*m, (i % COLS) as f32 * cell_w, y + (i / COLS) as f32 * cell_h));
        }
        y += g.len().div_ceil(COLS) as f32 * cell_h + gap;
    }
    out
}

/// The id of the nested reel (media and reels share one id space; the
/// sources and generators stay far below it).
const REEL: MediaId = MediaId(1000);

fn t(s: f64) -> Tick {
    Tick((s * 90_000.0).round() as i64)
}

/// Golden-ratio sequence in [0, 1): a deterministic spread of in-points.
fn spread(i: usize) -> f64 {
    (i as f64 * 0.618_033_988_75).fract()
}

/// The chain of the idle-load guard (idle-cpu): the owner's report names exactly these three
/// over a composition.
fn heavy_chain() -> Vec<FxInstance> {
    vec![slowed(), look("vhs_tape", "fxreg.var.dirty_heads"), look("camera_isp", "fxreg.var.phone_night")]
}

#[allow(clippy::too_many_arguments)]
fn clip(
    id: u64,
    kind: ClipKind,
    lane: u32,
    st: f64,
    du: f64,
    si: f64,
    m: u64,
    gain: f32,
) -> ClipEvent {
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
        kind,
        lane,
        start: t(st),
        duration: t(du),
        source_in: t(si),
        media: MediaId(m),
        gain_db: gain,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

fn title(text: &str, size: f64, pos_y: f64) -> GeneratorKind {
    let mut k = GeneratorKind::default_text();
    if let GeneratorKind::Text { text: tx, size: sz, pos_y: py, bold, shadow_a, .. } = &mut k {
        *tx = text.to_string();
        *sz = size;
        *py = pos_y;
        *bold = true;
        *shadow_a = 160;
    }
    k
}

/// The four transition kinds the montage cycles through (≥ 3 distinct).
fn transition_kind(i: usize) -> TransitionKind {
    let pick = |tag: &str| TransitionKind::all().iter().find(|k| k.tag() == tag).cloned().unwrap_or_default();
    match i % 4 {
        0 => TransitionKind::Crossfade,
        1 => pick("push"),
        2 => pick("iris"),
        _ => pick("whip"),
    }
}

/// A plugin effect as the gallery's cell gives it: the template, then the named variant's values
/// (`variant` is the cell's caption key, `""` — the template alone). The README shows what a
/// person picks, so the looks come from the plugins' own presets, not from numbers made up here.
fn look(id: &str, variant: &str) -> FxInstance {
    let mut fx = FxInstance::plugin(id).unwrap_or_else(|| panic!("{id} is not registered"));
    let ui = match &fx {
        FxInstance::Plugin(slot) => &slot.manifest().ui,
        _ => unreachable!(),
    };
    let sets: Vec<(&str, f64)> = ui
        .template
        .iter()
        .chain(if variant.is_empty() {
            [].iter()
        } else {
            ui.variants
                .iter()
                .find(|v| v.name_key == variant)
                .unwrap_or_else(|| panic!("{id} has no variant {variant}"))
                .sets
                .iter()
        })
        .copied()
        .collect();
    for (name, v) in sets {
        fx.set_param(name, v);
    }
    fx
}

/// Montage FX cycle (every fifth cut is styled): looks a reader notices at a glance
/// (readme-shots-showcase, the owner: "the effects used are dullish") — no plain blur or noise.
fn montage_fx(i: usize) -> Vec<FxInstance> {
    match i % 8 {
        0 => vec![look("duotone", "fxreg.var.neon"), look("glow", "fxreg.var.soft")],
        1 => vec![look("halftone", "fxreg.var.print")],
        2 => vec![look("kaleidoscope", "fxreg.var.mandala")],
        3 => vec![look("chromatic_aberration", "fxreg.var.strong"), look("glow", "fxreg.var.dream")],
        4 => vec![look("posterize", "fxreg.var.comic"), look("vignette", "fxreg.var.strong")],
        5 => vec![look("vhs_tape", "fxreg.var.worn_tape")],
        6 => vec![look("glow", "fxreg.var.golden"), look("vignette", "fxreg.var.strong")],
        _ => vec![look("lens_distort", "fxreg.var.fisheye"), look("chromatic_aberration", "fxreg.var.subtle")],
    }
}

fn slowed() -> FxInstance {
    kt_model::FxInstance::plugin_with("slowed_reverb", &[0.86, 0.34, 150.0, 0.28, 0.86, 1.1, 0.0, 0.0, 1.0]).unwrap()
}

/// `rate` and `mix` curves of the music bed, keys in MATERIAL ticks
/// (`source_in .. source_in + dur`); `mix` carries several segment shapes
/// so the graph reads as curves, not a polyline.
fn slowed_curves(si: f64, dur: f64) -> Vec<Vec<ParamCurve>> {
    let at = |u: f64| t(si + u * dur);
    // `rate` stays a polyline here so the README picture of the speed is the classic one;
    // the shaped segments live on `mix` (speed takes every shape since
    // slowed-reverb-is-an-event)
    let rate = AutoKey::linear(vec![
        AutoKey::at(at(0.0), 1.0),
        AutoKey::at(at(0.22), 0.86),
        AutoKey::at(at(0.45), 0.72),
        AutoKey::at(at(0.62), 0.9),
        AutoKey::at(at(0.8), 0.66),
        AutoKey::at(at(1.0), 0.8),
    ]);
    let mix = vec![
        AutoKey::shaped(at(0.0), 0.12, SegShape::EaseOut { tension: 1.0 }),
        AutoKey::at(at(0.22), 0.34),
        AutoKey::shaped(
            at(0.45),
            0.55,
            SegShape::Zigzag { periods: 4.0, amplitude: 0.06, profile: ZigProfile::Sine },
        ),
        AutoKey::shaped(at(0.62), 0.3, SegShape::Hold),
        AutoKey::shaped(at(0.8), 0.62, SegShape::EaseIn { tension: 1.0 }),
        AutoKey::at(at(1.0), 0.4),
    ];
    vec![vec![
        ParamCurve { param: "rate".into(), keys: rate, source: Default::default() },
        ParamCurve { param: "mix".into(), keys: mix, source: Default::default() },
    ]]
}

/// Build the showcase project from probed sources (already sorted by name).
pub fn build(src: &[Source], heavy: bool) -> Project {
    let mut p = Project::new(ProjectSettings {
        fps: 25,
        width: 1920,
        height: 1080,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: true, precision: Default::default(),
    });
    let n = src.len();
    // the montage, the picture-in-picture and the inserts take pictures;
    // audio-only files (music) only feed the beds
    let vids: Vec<usize> = (0..n).filter(|&i| src[i].video).collect();
    let nv = vids.len();
    for (i, s) in src.iter().enumerate() {
        p.media.push(MediaRef::with_duration(MediaId(i as u64 + 1), s.path.clone(), t(s.dur)));
    }
    let mut next_id = 1u64;
    let mut id = || {
        let v = next_id;
        next_id += 1;
        v
    };
    let mut clips: Vec<ClipEvent> = Vec::new();
    let mut transitions: Vec<TransitionEvent> = Vec::new();
    let mut add_transition = |a: u64, b: u64, off: f64, kind: TransitionKind| {
        transitions.push(TransitionEvent {
            id: TransitionId(transitions.len() as u64 + 1),
            a: Some(ClipId(a)),
            b: Some(ClipId(b)),
            in_offset: t(off),
            out_offset: t(off),
            kind,
            audio: Default::default(),
            auto: vec![],
            invert: false,
        });
    };

    // ---- V lane 1 "MAIN": the montage, with linked audio on A lane 0 ----
    const CUTS: usize = 40;
    const PATTERN: [f64; 8] = [2.4, 3.2, 1.6, 4.0, 2.0, 2.8, 3.6, 1.2];
    let mut cursor = 0.0;
    // (video id, audio id, handle) of the previous cut, for transitions
    let mut prev: Option<(u64, Option<u64>, f64)> = None;
    let mut wide_cuts = Vec::new(); // main cuts of non-16:9 sources → backdrop
    let mut main_ids = Vec::new();
    for i in 0..CUTS {
        let si = vids[(i + i / nv) % nv];
        let s = &src[si];
        let handle = (s.dur * 0.1).min(0.5);
        let len = PATTERN[i % PATTERN.len()].min(s.dur * 0.4);
        let lo = handle;
        let hi = (s.dur - len - handle).max(lo);
        // inside 10 %–85 % of the file: intros and credits stay out
        let want = s.dur * (0.10 + 0.75 * spread(i + 1));
        let src_in = want.clamp(lo, hi);
        let start = cursor;
        cursor += len;
        let vid = id();
        let mut v = clip(vid, ClipKind::Video, 1, start, len, src_in, si as u64 + 1, 0.0);
        if i % 5 == 4 {
            v.fx = montage_fx(i / 5);
        }
        let aid = if s.audio {
            let aid = id();
            let g = GroupId(vid);
            v.link_group = Some(g);
            let mut a = clip(aid, ClipKind::Audio, 0, start, len, src_in, si as u64 + 1, -16.0);
            a.link_group = Some(g);
            clips.push(a);
            Some(aid)
        } else {
            None
        };
        if (s.aspect - 16.0 / 9.0).abs() > 0.05 {
            wide_cuts.push((start, len, src_in, si));
        }
        main_ids.push((vid, start, len));
        clips.push(v);
        if let Some((pv, pa, ph)) = prev
            && i % 4 == 0
        {
            let off = ph.min(handle).min(len / 3.0);
            add_transition(pv, vid, off, transition_kind(i / 4));
            if let (Some(pa), Some(aid)) = (pa, aid) {
                add_transition(pa, aid, off, TransitionKind::Crossfade);
            }
        }
        prev = Some((vid, aid, handle));
    }
    let total = cursor;

    // ---- V lane 2 "BACKDROP": blurred fill behind non-16:9 cuts ----
    for (start, len, src_in, si) in &wide_cuts {
        let mut b = clip(id(), ClipKind::Video, 2, *start, *len, *src_in, *si as u64 + 1, 0.0);
        b.geometry.rule = Conform::Fill;
        b.fx = vec![FxInstance::blur(28)];
        b.opacity = 0.85;
        clips.push(b);
    }

    // ---- V lane 0 "TITLES": titles and inserts over the montage ----
    let gen_media = |p: &mut Project, k: &GeneratorKind| -> u64 {
        let mid = p.media.len() as u64 + 1;
        p.media.push(MediaRef::new(MediaId(mid), gen_kind_path(k)));
        mid
    };
    // a nested reel "STINGER" — the title over a tilted picture-in-picture —
    // used twice (intro and outro), so the timeline shows the ×2 badge and
    // the screenshot can expand one instance in place
    let pip_src = vids
        .iter()
        .copied()
        .min_by(|&a, &b| {
            let d = |i: usize| (src[i].aspect - 1.0).abs();
            d(a).total_cmp(&d(b)).then(a.cmp(&b))
        })
        .unwrap_or(0);
    // The reel's content is twice as long as an instance: each instance
    // plays the middle of it, so an expanded instance shows veiled tails on
    // both sides. Three parameters are published, and each instance sets
    // its own: the title text, the glow and the picture.
    let reel_len = (total * 0.06).min(5.0);
    let content = reel_len * 2.0;
    let t1 = title("KINETREN", 0.16, 0.45);
    let m1 = gen_media(&mut p, &t1);
    let mut reel = Sequence::new(REEL, "STINGER");
    reel.ensure_tracks(LaneKind::Video, 2);
    let title_id = id();
    let mut c = clip(title_id, ClipKind::Video, 0, 0.0, content, 0.0, m1, 0.0);
    c.r#gen = Some(t1);
    reel.clips.push(c);
    let s_in = src[pip_src].dur * 0.35;
    let pic_id = id();
    let mut c = clip(pic_id, ClipKind::Video, 1, 0.0, content.min(src[pip_src].dur * 0.3), s_in, pip_src as u64 + 1, 0.0);
    c.geometry.zoom = 0.42;
    c.geometry.pos_x = -0.28;
    c.geometry.pos_y = 0.2;
    c.geometry.rot = 6.0;
    c.fx = vec![FxInstance::glow(0.5)];
    reel.clips.push(c);
    let (p_title, p_glow, p_pic) = (PubId(1), PubId(2), PubId(3));
    reel.published = vec![
        PublishedParam {
            id: p_title,
            name: "Title".into(),
            target: ParamAddr::new(ClipId(title_id), ParamOwner::Generator, "text"),
            ty: ParamType::Text { multiline: false },
            range: PubRange::default(),
        },
        PublishedParam {
            id: p_glow,
            name: "Glow".into(),
            target: ParamAddr::new(ClipId(pic_id), ParamOwner::FxSlot { slot: 0 }, "strength"),
            ty: ParamType::Num,
            range: PubRange::default(),
        },
        PublishedParam {
            id: p_pic,
            name: "Picture".into(),
            target: ParamAddr::new(ClipId(pic_id), ParamOwner::ClipAttr, "media"),
            ty: ParamType::Media,
            range: PubRange::default(),
        },
    ];
    p.sequences.push(reel);
    // intro: the reel as authored; middle of the edit: its own title,
    // a stronger glow and another picture
    let mut intro = clip(id(), ClipKind::Video, 0, 0.0, reel_len, reel_len * 0.5, REEL.0, 0.0);
    if heavy {
        intro.fx = heavy_chain();
    }
    clips.push(intro);
    let other_pic = vids[(vids.iter().position(|&v| v == pip_src).unwrap_or(0) + 3) % nv];
    // a little before the middle: the plain 16:9 cut after it stays alone on screen for the
    // README's effect shots, and the hero catches this instance over a styled cut
    let reel_at = total * 0.47;
    let mut c = clip(id(), ClipKind::Video, 0, reel_at, reel_len, reel_len * 0.5, REEL.0, 0.0);
    c.overrides = vec![
        Override::value(p_title, ParamValue::Text("REELS".into())),
        Override::value(p_glow, ParamValue::Num(0.9)),
        Override::value(p_pic, ParamValue::Media(MediaId(other_pic as u64 + 1))),
    ];
    if heavy {
        c.fx = heavy_chain();
    }
    clips.push(c);
    if heavy {
        // eight more releases of the reel, each with its own title: more live previews than the
        // service's old cap, which then evicted and rendered them in a circle at rest
        for i in 0..8 {
            let at = reel_at + reel_len * (2.0 + i as f64) * 1.1;
            let mut c = clip(id(), ClipKind::Video, 0, at, reel_len, reel_len * 0.5, REEL.0, 0.0);
            c.overrides = vec![Override::value(p_title, ParamValue::Text(format!("RELEASE {i}")))];
            c.fx = heavy_chain();
            clips.push(c);
        }
    }
    let t2 = title("nonlinear video editor", 0.06, 0.82);
    let m2 = gen_media(&mut p, &t2);
    let at2 = total * 0.4;
    let mut c = clip(id(), ClipKind::Video, 0, at2, (total * 0.05).min(4.0), 0.0, m2, 0.0);
    c.r#gen = Some(t2);
    clips.push(c);
    // picture-in-picture: the source closest to square, scaled into a corner
    let pip = vids
        .iter()
        .copied()
        .min_by(|&a, &b| {
            let d = |i: usize| (src[i].aspect - 1.0).abs();
            d(a).total_cmp(&d(b)).then(a.cmp(&b))
        })
        .unwrap_or(0);
    let pip_at = total * 0.6;
    let pip_len = (total * 0.08).min(8.0).min(src[pip].dur * 0.6);
    let mut c =
        clip(id(), ClipKind::Video, 0, pip_at, pip_len, src[pip].dur * 0.2, pip as u64 + 1, 0.0);
    c.geometry.zoom = 0.34;
    c.geometry.pos_x = 0.3;
    c.geometry.pos_y = -0.26;
    c.geometry.rot = -4.0;
    // the frame floats over the montage: a shadow under its transparent margins, a soft glow
    c.fx = vec![look("glow", "fxreg.var.soft"), look("drop_shadow", "fxreg.var.far")];
    clips.push(c);
    // an insert filmed again by a cheap webcam (the camera simulation)
    let ins = vids[(vids.iter().position(|&v| v == pip).unwrap_or(0) + 1) % nv];
    let ins_at = total * 0.78;
    let ins_len = (total * 0.03).min(2.4).min(src[ins].dur * 0.4);
    let mut c =
        clip(id(), ClipKind::Video, 0, ins_at, ins_len, src[ins].dur * 0.5, ins as u64 + 1, 0.0);
    c.fx = vec![look("camera_isp", "fxreg.var.cheap_webcam")];
    clips.push(c);

    // ---- A lane 1 "MUSIC": beds from the longest music files (audio-only
    // sources), or from the longest videos with sound when there is none ----
    let music: Vec<usize> = (0..n).filter(|&i| !src[i].video).collect();
    let mut beds: Vec<usize> =
        if music.is_empty() { (0..n).filter(|&i| src[i].audio).collect() } else { music.clone() };
    beds.sort_by(|&a, &b| src[b].dur.total_cmp(&src[a].dur).then(a.cmp(&b)));
    let split = total * 0.55;
    let mut at = 0.0;
    let mut k = 0usize;
    let mut prev_bed: Option<(u64, f64)> = None;
    let mut first_bed = true;
    while at < total - 1e-6 {
        let bi = beds[k % beds.len()];
        let s = &src[bi];
        let src_in = if first_bed { s.dur * 0.08 } else { s.dur * 0.3 }.min(s.dur * 0.5);
        let end_goal = if first_bed { split } else { total };
        let len = (end_goal - at).min(s.dur - src_in).max(0.04);
        let bid = id();
        let mut b = clip(bid, ClipKind::Audio, 1, at, len, src_in, bi as u64 + 1, -6.0);
        if first_bed {
            b.fx = vec![slowed()];
            b.fx_auto = slowed_curves(src_in, len);
        }
        clips.push(b);
        if let Some((pb, plen)) = prev_bed {
            // a quarter of the SHORTER neighbour: two crossfades around a
            // short bed must not meet (TransitionWindowsOverlap)
            let off = (len.min(plen) / 4.0).min(2.0).min(src_in);
            add_transition(pb, bid, off, TransitionKind::Crossfade);
        }
        prev_bed = Some((bid, len));
        if at + len >= split - 1e-6 {
            first_bed = false;
        }
        at += len;
        k += 1;
    }

    // ---- A lane 2 "AMBIENCE": a quiet bed from the shortest audio source ----
    // the shortest video with sound (its own soundtrack under the music),
    // else the shortest bed
    let amb = vids
        .iter()
        .copied()
        .filter(|&i| src[i].audio)
        .min_by(|&a, &b| src[a].dur.total_cmp(&src[b].dur).then(a.cmp(&b)))
        .unwrap_or_else(|| *beds.last().unwrap_or(&0));
    let amb_len = (total * 0.5).min(src[amb].dur * 0.8);
    clips.push(clip(
        id(),
        ClipKind::Audio,
        2,
        total * 0.25,
        amb_len,
        src[amb].dur * 0.1,
        amb as u64 + 1,
        -22.0,
    ));

    if heavy {
        // a dense edit under the montage: what a per-frame walk over the events would scale with
        const DENSE_LANES: u32 = 6;
        const DENSE_LEN: f64 = 0.5;
        p.ensure_tracks(LaneKind::Video, 3 + DENSE_LANES);
        for lane in 0..DENSE_LANES {
            for i in 0..(total / DENSE_LEN) as usize {
                let v = vids[(i + lane as usize) % nv];
                let si = spread(i) * (src[v].dur - DENSE_LEN).max(0.0);
                let mut c = clip(id(), ClipKind::Video, 3 + lane, i as f64 * DENSE_LEN, DENSE_LEN, si, v as u64 + 1, 0.0);
                if i % 4 == 0 {
                    c.fx = heavy_chain();
                }
                clips.push(c);
            }
        }
    }
    p.clips = clips.into();
    p.transitions = transitions.into();

    // ---- morpher over the "BREAK" section: a glow batch on the montage ----
    let (m0, m1) = (total * 0.66, total * 0.8);
    let targets: Vec<ClipId> = main_ids
        .iter()
        .filter(|(_, s, l)| *s < m1 && s + l > m0)
        .map(|(v, _, _)| ClipId(*v))
        .collect();
    // the morpher swaps in the brightest-looking choice: the third video
    let swap = vids[2 % nv];
    p.ensure_tracks(LaneKind::Video, 3);
    p.ensure_tracks(LaneKind::Audio, 3);
    p.ensure_tracks(LaneKind::Morph, 1);
    p.morphers = vec![MorpherEvent {
        id: MorphId(1),
        lane: 0,
        start: t(m0),
        duration: t(m1 - m0),
        targets: MorphTargets::Clips { ids: targets },
        // what the batch does: another source in place of the targets, played back from a worn
        // rental tape (the VHS Tape simulation)
        patch: MorphPatch {
            media: Some(MediaId(swap as u64 + 1)),
            absolute_source_in: Some(t(src[swap].dur * 0.3)),
            video_fx: vec![look("vhs_tape", "fxreg.var.worn_tape")],
            ..Default::default()
        },
        timed: false,
        strength: 1.0,
        fade_in: Tick::ZERO,
        fade_out: Tick::ZERO,
        enabled: true,
    }].into();

    for (u, name) in
        [(0.0, "INTRO"), (0.25, "CHASE"), (0.5, "DROP"), (0.66, "BREAK"), (0.88, "OUTRO")]
    {
        p.markers.push(Marker::named(t(total * u), name));
    }
    // from CHASE to a little past DROP: the mid-edit reel instance plays inside the loop, so the
    // README's hero can wait for it without the loop cutting it off
    p.region = Some(Region { start: t(total * 0.25), end: t(total * 0.55) });
    p.loop_enabled = true;

    for (kind, lane, name) in [
        (LaneKind::Video, 0, "TITLES"),
        (LaneKind::Video, 1, "MAIN"),
        (LaneKind::Video, 2, "BACKDROP"),
        (LaneKind::Audio, 0, "CAMERA"),
        (LaneKind::Audio, 1, "MUSIC"),
        (LaneKind::Audio, 2, "AMBIENCE"),
        (LaneKind::Morph, 0, "BATCH"),
    ] {
        if let Some(tr) = p.track_at_mut(kind, lane) {
            tr.name = name.to_string();
        }
    }
    // compact rows: with the reel expanded in place every track, its own
    // included, fits the timeline panel of a 1080p window
    for tr in p.tracks.iter_mut().chain(p.sequences.iter_mut().flat_map(|s| s.tracks.iter_mut())) {
        if tr.kind != LaneKind::Morph {
            tr.height = 24.0;
        }
    }

    let media_ids: Vec<MediaId> = p.media.iter().map(|m| m.id).collect();
    let footage: Vec<MediaId> = vids.iter().map(|&i| media_ids[i]).collect();
    let tracks: Vec<MediaId> = music.iter().map(|&i| media_ids[i]).collect();
    let generated: Vec<MediaId> = media_ids[n..].to_vec();
    p.ui = Some(UiState {
        view_start: 0.0,
        // the whole edit in ≈ 1500 px of timeline
        ticks_per_px: (t(total).0 as f64 / 1500.0).max(1.0),
        // inside the looped region, a moment before the mid-edit reel instance: the README's
        // hero presses Space here and is shot ~3 s later, with the stinger over a styled cut
        cursor: t(if heavy { reel_at + 0.5 } else { reel_at - 2.6 }).0,
        bin_free: true,
        bin_layout: free_grid(&[&footage, &tracks, &generated]),
        bin_groups: [("FOOTAGE", footage), ("MUSIC", tracks), ("GENERATED", generated)]
            .into_iter()
            .filter(|(_, m)| !m.is_empty())
            .map(|(name, members)| BinGroup { name: name.into(), members, locked: false })
            .collect(),
        ..Default::default()
    });
    p.normalize();
    p
}

/// Datamosh at the head of every styled montage cut on a file (gpu-arbiter's bench): a stream
/// history the look-ahead and the frame on screen both ask of the compute host. `behind` — after the
/// cut's first look instead (stream-input-order: the owner's camera_isp → datamosh), so every
/// history position runs that look first.
fn add_mosh(p: &mut Project, behind: bool, lines: Option<f64>) {
    let files: std::collections::HashSet<MediaId> = p.media.iter().filter(|m| !m.path.contains("://")).map(|m| m.id).collect();
    for c in p.clips.edit_all().filter(|c| c.kind == ClipKind::Video && !c.fx.is_empty() && files.contains(&c.media) && c.r#gen.is_none() && c.fx.iter().all(|f| f.tag() != "blur")) {
        let mut fx = look("datamosh", "fxreg.var.mosh_cut");
        if let Some(i) = lines {
            fx.set_param("lines", i);
        }
        c.fx.insert(usize::from(behind), fx);
    }
}

/// The `lines` choice of Datamosh whose key is `v` ("1080"), from its passport's file form.
fn mosh_lines(v: &str) -> f64 {
    let FxInstance::Plugin(slot) = look("datamosh", "") else { unreachable!() };
    let m = slot.manifest();
    let row = m.passport.iter().position(|s| &*s.name == "lines").expect("datamosh has lines");
    let kt_plugin_api::Store::Choice(keys) = m.rows[row].store else { panic!("lines is a choice") };
    keys.iter().position(|k| *k == v).unwrap_or_else(|| panic!("--mosh-lines takes one of {keys:?}")) as f64
}

/// `kt-cli showcase <out.ktren> --sources <dir> [--heavy] [--mosh|--mosh-behind] [--mosh-lines N] [--program] [--track-wand]
/// [--wands] [--force]`. `--heavy` lays Slowed, VHS
/// Tape and Camera ISP over both instances of the reel: the project of the idle-load guard (idle-cpu).
/// `--wands` puts the three wands of the idle check of the wand's pass (wand-follow 3.2, the live scenario `idle_wands`):
/// a following wand on an event, one on a composition's instance and a static wand on a track ([`wands`]).
/// `--mosh` puts Datamosh at the head of every styled montage cut (gpu-arbiter), `--mosh-behind` after
/// its first look (stream-input-order), `--mosh-lines` codes its stream at N lines (stream-round-trips:
/// the 1080-line Datamosh of found-defects 145), `--program` puts a +6 dB program stage on the master
/// (loudness-norms), `--track-wand` a magic wand on the first video track (magic-wand-mask: the idle check of a wand whose
/// picture is read back from the device).
pub fn run(args: &[String], force: bool) -> i32 {
    let out = args.get(1).filter(|a| !a.starts_with("--"));
    let dir = args.iter().position(|a| a == "--sources").and_then(|i| args.get(i + 1));
    let (Some(out), Some(dir)) = (out, dir) else {
        eprintln!("usage: kt-cli showcase <out.ktren> --sources <dir> [--heavy] [--mosh|--mosh-behind] [--mosh-lines N] [--program] [--track-wand|--wands] [--force]");
        return 2;
    };
    let src = match scan(dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let mut p = build(&src, args.iter().any(|a| a == "--heavy"));
    let behind = args.iter().any(|a| a == "--mosh-behind");
    if behind || args.iter().any(|a| a == "--mosh") {
        let lines = args.iter().position(|a| a == "--mosh-lines").and_then(|i| args.get(i + 1)).map(|v| mosh_lines(v));
        add_mosh(&mut p, behind, lines);
    }
    if args.iter().any(|a| a == "--program") {
        p.program = Some(kt_model::ProgramStage {
            trim_db: 0.0,
            measured: Some(kt_model::ProgramMeasured {
                lufs: -20.0, dbtp: 1.0, reached: -14.0, target: -14.0, ceiling: -1.0, gain_db: 6.0, sound: 31,
            }),
        });
    }
    if args.iter().any(|a| a == "--track-wand")
        && let Some(t) = p.tracks.iter_mut().find(|t| t.kind == kt_model::LaneKind::Video)
    {
        t.masks.push(kt_model::Mask::new(
            1,
            "Wand 1",
            kt_model::MaskShape::Wand {
                seeds: vec![kt_model::Seed { id: 0, x: 0.5, y: 0.5, sub: false, follow: true }],
                tol: 30.0,
                range: false,
                space: kt_model::WandSpace::Rgb,
                fill: false,
            },
        ));
    }
    if args.iter().any(|a| a == "--wands") {
        wands(&mut p);
    }
    if let Err(e) = p.validate() {
        eprintln!("showcase project is invalid: {e:?}");
        return 1;
    }
    let text = crate::project_text(&p, &kt_otio::Retained::default());
    if let Err(c) = crate::write_project(out, &text, force) {
        return c;
    }
    println!(
        "{out}: {} sources, {} events, {} transitions, {:.1} s",
        src.len(),
        p.clips.len(),
        p.transitions.len(),
        p.clips.iter().map(|c| (c.start + c.duration).0).max().unwrap_or(0) as f64 / 90_000.0
    );
    0
}

/// The three wands of the idle check (wand-follow 3.2): a following wand on an event of a file, a following wand on a
/// composition's instance — the case that can ask work at rest (D9.4) — and a static wand on the first video track
/// (D8.2). Each seed sits at the picture's centre; the two that follow are keyed where the gesture that puts a seed keys
/// it, in the middle of the owner's own time (`Mask::key_new_seed`).
pub fn wands(p: &mut Project) {
    let wand = |keyed: bool, at: Tick| {
        let mut m = kt_model::Mask::new(
            1,
            "Wand 1",
            kt_model::MaskShape::Wand {
                seeds: vec![kt_model::Seed { id: 0, x: 0.5, y: 0.5, sub: false, follow: true }],
                tol: 30.0,
                range: false,
                space: kt_model::WandSpace::Rgb,
                fill: false,
            },
        );
        if keyed {
            m.key_new_seed(0, at, kt_model::SegShape::Linear);
        }
        m
    };
    let mid = |c: &ClipEvent| Tick(c.source_in.0 + c.duration.0 / 2);
    // an event of a file: the longest plain cut on the root
    let event = p
        .clips
        .iter()
        .filter(|c| c.kind == ClipKind::Video && c.r#gen.is_none() && matches!(p.source(c.media), Some(kt_model::Source::File(_))))
        .max_by_key(|c| c.duration.0)
        .map(|c| (c.id, mid(c)));
    // an instance of the reel: the one under the playhead when the project opens — the heavy showcase's cursor stands
    // in the mid-edit instance, and the live check opens ITS row; where no instance stands under the cursor (the first
    // live run of 2026-12-22 found the wand on the intro at 0 s and the cursor 20 s further), the first on the root
    let is_instance = |c: &ClipEvent| matches!(p.source(c.media), Some(kt_model::Source::Seq(_)));
    let cursor = p.ui.as_ref().map_or(0, |u| u.cursor);
    let instance = p
        .clips
        .iter()
        .find(|c| is_instance(c) && c.start.0 <= cursor && cursor < c.start.0 + c.duration.0)
        .or_else(|| p.clips.iter().find(|c| is_instance(c)))
        .map(|c| (c.id, mid(c)));
    for (id, at) in [event, instance].into_iter().flatten() {
        if let Some(c) = p.clips.edit_where(|c| c.id == id) {
            c.masks.picture.push(wand(true, at));
        }
    }
    // a track's wand: static — its masks have no time (D8.2), so its seed is keyed nowhere
    if let Some(t) = p.tracks.iter_mut().find(|t| t.kind == kt_model::LaneKind::Video) {
        t.masks.push(wand(false, Tick(0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test t4811 (wand-follow 3.2): the three wands of the idle check stand where `--wands` puts them — a following wand
    /// on an event of a file, keyed in the middle of the event's own time; a following wand on the instance of the reel
    /// that stands under the playhead when the project opens (the live check opens that instance's row), keyed too; a
    /// wand on the first video track, unkeyed (a track's masks stand still, D8.2) — and the project stays valid.
    /// Without the flag no wand is anywhere.
    #[test]
    fn t4811_the_showcase_takes_the_three_wands() {
        kt_plugins_builtin::install();
        let src: Vec<Source> = (0..8)
            .map(|i| Source { path: format!("s{i}.mp4"), dur: 20.0, video: i < 6, audio: i >= 4, aspect: 16.0 / 9.0 })
            .collect();
        let plain = build(&src, true);
        assert!(!plain.has_masks(), "the showcase has a wand without --wands");
        let mut p = build(&src, true);
        wands(&mut p);
        p.validate().expect("the three wands keep the project valid");
        let follows = |m: &kt_model::Mask| matches!(&m.shape, kt_model::MaskShape::Wand { seeds, .. } if seeds.len() == 1 && seeds[0].follow);
        let with: Vec<_> = p.clips.iter().filter(|c| c.masks.picture.iter().any(follows)).collect();
        assert_eq!(with.len(), 2, "a wand on an event and one on an instance: {:?}", with.iter().map(|c| c.id).collect::<Vec<_>>());
        let (file, inst) = (
            with.iter().find(|c| matches!(p.source(c.media), Some(kt_model::Source::File(_)))).expect("a wand on an event of a file"),
            with.iter().find(|c| matches!(p.source(c.media), Some(kt_model::Source::Seq(_)))).expect("a wand on an instance"),
        );
        let mid = |c: &ClipEvent| kt_time::Tick(c.source_in.0 + c.duration.0 / 2);
        assert_eq!(file.masks.picture[0].auto.len(), 2, "the event's seed is keyed where it was put");
        assert!(file.masks.picture[0].auto.iter().all(|c| c.keys.len() == 1 && c.keys[0].t == mid(file)), "the event's key is not in the middle of its own time");
        assert!(inst.masks.picture[0].auto.iter().all(|c| c.keys.len() == 1 && c.keys[0].t == mid(inst)), "the instance's key is not in the middle of its own time");
        // under the playhead at open — where the first live run of the idle check found no row (the wand stood on the intro)
        let cursor = p.ui.as_ref().map_or(0, |u| u.cursor);
        assert!(
            inst.start.0 <= cursor && cursor < inst.start.0 + inst.duration.0,
            "the instance with the wand (clip {:?}) is not under the playhead at open ({cursor}); the live check opens the row of the instance there",
            inst.id
        );
        let track = p.tracks.iter().find(|t| t.kind == kt_model::LaneKind::Video && !t.masks.is_empty()).expect("a wand on a track");
        assert!(track.masks[0].auto.is_empty(), "a track's wand has no key: its masks stand still");
    }
}
