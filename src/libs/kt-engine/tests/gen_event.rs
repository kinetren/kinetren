//! R.59, stage 2: the generator's parameters live ON THE EVENT.
//!
//! Tests t658, t659, t663 and t670. All four are about one thing: the values have moved from
//! the media to the event, so each event has its OWN source address —
//! and everything that sits on “order == read” (invariant 4) must ask
//! this address identically: the plan, prefetch, composite, export and bars.

use kt_engine::{VideoRenderer, };
use kt_media::{MediaSource, Quality};
use kt_model::*;
use kt_time::Tick;

type Sources = Vec<(MediaId, Box<dyn MediaSource>)>;

const Q: Quality = Quality { width: 96, height: 54 };

fn base() -> Project {
    Project::new(ProjectSettings {
        fps: 30,
        width: 96,
        height: 54,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false,
    })
}

fn title(text: &str) -> GeneratorKind {
    let mut k = GeneratorKind::default_text();
    if let GeneratorKind::Text { text: t, size, .. } = &mut k {
        *t = text.into();
        *size = 0.4;
    }
    k
}

fn clip(id: u64, lane: u32, start: i64, dur: i64, media: u64) -> ClipEvent {
    ClipEvent {
        r#gen: None,
        gen_auto: Vec::new(),
        overrides: Vec::new(),
        geometry: Default::default(),
        geometry_pos: 0,
        geometry_auto: Vec::new(),
        masks: Default::default(),
        id: ClipId(id),
        link_group: None,
        kind: ClipKind::Video,
        lane,
        start: Tick(start),
        duration: Tick(dur),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

/// Two titles of ONE kind (one media) with different text.
fn two_titles() -> Project {
    let mut p = base();
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&title(""))));
    let mut a = clip(1, 1, 0, 90_000, 1);
    a.r#gen = Some(title("AAAA"));
    let mut b = clip(2, 0, 0, 90_000, 1);
    b.r#gen = Some(title("BB"));
    // the upper layer is shifted down so that the letters do not overlap each other
    if let Some(GeneratorKind::Text { pos_y, .. }) = &mut b.r#gen {
        *pos_y = 0.8;
    }
    p.clips = vec![a, b].into();
    p.normalize(); // tracks fitted to the content (R.62)
    p.validate().expect("two titles on one view are legal");
    p
}

fn gen_srcs(p: &Project) -> std::collections::HashMap<MediaId, Box<dyn MediaSource>> {
    kt_engine::gen_sources(p)
        .into_iter()
        .map(|(addr, st)| (addr, kt_media::factory::open_gen(&st)))
        .collect()
}

/// The composite of the moment `t`, warmed EXACTLY by what `layers_at` ordered.
fn compose(p: &Project, t: Tick) -> (Vec<u8>, bool) {
    let video = VideoRenderer::new(p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let mut srcs = gen_srcs(p);
    for (addr, pts, dq) in video.layers_at(t, Q) {
        let f = srcs
            .get_mut(&addr)
            .unwrap_or_else(|| panic!("address {addr:?} was requested, but there is no source under it"))
            .read_video_frame(pts, Some(dq))
            .unwrap();
        cache.insert_video(
            kt_engine::source_id(addr),
            Some(dq),
            kt_engine::video::video_cache_idx(pts),
            f.into(),
        );
    }
    kt_gpu::testkit::compose(&video, &cache, t, Q)
}

/// Test 658 (R.59, stage 2): ORDER == READ for two titles of ONE kind
/// with different text.
///
/// Before this round such a scene did not exist: the text was part of the media path,
/// and two titles with different text were two DIFFERENT media. Now the media is one,
/// while the sources are two — one per event — and the whole cache
/// arithmetic must hold this: the addresses differ, the composite is complete,
/// the pictures are different.
#[test]
fn t658_order_equals_read_for_two_titles_of_one_kind() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let p = two_titles();
    let video = VideoRenderer::new(&p);
    let order = video.layers_at(Tick(0), Q);
    assert_eq!(order.len(), 2, "both layers were requested");
    assert_ne!(order[0].0, order[1].0, "two events must have DIFFERENT source addresses");
    assert_eq!(
        order[0].0,
        kt_engine::gen_source_addr(ClipId(1)),
        "the address is computed from the event, not from the media (order — background first)"
    );

    // the order key contains exactly what the source can give
    let (frame, complete) = compose(&p, Tick(0));
    assert!(complete, "composite incomplete: the order and the read diverged by address");
    assert!(frame.iter().any(|&x| x != 0), "frame is empty — nothing to compare");

    // and the texts are DIFFERENT: one media no longer means one picture
    let mut srcs = gen_srcs(&p);
    let ink = |f: &kt_media::VideoFrame| f.rgba.chunks_exact(4).map(|px| px[3] as u64).sum::<u64>();
    let a = srcs
        .get_mut(&kt_engine::gen_source_addr(ClipId(1)))
        .unwrap()
        .read_video_frame(Tick(0), Some(Q))
        .unwrap();
    let b = srcs
        .get_mut(&kt_engine::gen_source_addr(ClipId(2)))
        .unwrap()
        .read_video_frame(Tick(0), Some(Q))
        .unwrap();
    assert_ne!(a.rgba, b.rgba, "two events on one media gave one picture");
    assert!(ink(&a) > ink(&b), "“AAAA” must take up more ink than “BB”");
}

/// Test 659 (R.59, stage 2): a curve on a generator parameter changes the
/// BYTES, and does so deterministically.
///
/// Curves are resolved by the SOURCE from its own `pts` — the plan does not know
/// about them at all. So here we check the pair “the frame as a function of tick” and
/// “a second run equals the first to the bit” (invariant 11).
#[test]
fn t659_a_curve_on_a_generator_parameter_moves_the_bytes() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let mut p = base();
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&title(""))));
    let mut c = clip(1, 0, 0, 180_000, 1);
    let mut k = title("ANIMATED");
    // a “typewriter” preset — the same formulas as the migration
    text_anim_values(&mut k, TextAnim::Typewriter);
    c.r#gen = Some(k);
    c.gen_auto = text_anim_curves(TextAnim::Typewriter, 1.0, 2.0);
    p.clips = vec![c].into();
    p.validate().expect("generator curve is legal");

    let shot = |t: Tick| compose(&p, t).0;
    let ink = |f: &[u8]| f.chunks_exact(4).map(|px| px[3] as u64).sum::<u64>();
    let t0 = shot(Tick(0));
    let t_mid = shot(Tick(45_000));
    let t_end = shot(Tick(90_000));
    assert!(ink(&t_mid) > ink(&t0), "by the middle the curve must reveal part of the text");
    assert!(ink(&t_end) > ink(&t_mid), "by the end — all of it");

    // determinism: the same tick — the same bytes, and this does not depend on
    // how many frames were computed up to it
    assert_eq!(t_mid, shot(Tick(45_000)), "a frame with a curve must be a function of the TICK");

    // without curves the picture does not depend on time at all (zero cost)
    let mut flat = p.clone();
    flat.clips[0].gen_auto.clear();
    let a = compose(&flat, Tick(0)).0;
    let b = compose(&flat, Tick(45_000)).0;
    assert_eq!(a, b, "a non-animated title must not depend on the tick in its frame");
}

/// Test 663 (R.59, stage 2): a REEL does not return a stale frame after a retuning of the
/// generator INSIDE it.
///
/// A hidden defect this closes: an edit of values goes through the retune band and the model
/// does not move, while the sub-composite memoization key is the reel's `content_hash`,
/// computed from the model. So it does not change, and the reel keeps returning the picture
/// with the old text until the first edit of the plan. The answer is invalidation of the
/// ancestors by the same code (`reel_chain_of_clip`).
#[test]
fn t663_a_reel_does_not_serve_a_stale_frame_after_a_retune() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    use kt_engine::Player;

    let mut p = base();
    let dark = GeneratorKind::solid(16, 16, 16);
    let bright = GeneratorKind::solid(220, 220, 220);
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&dark)));
    let mut s = Sequence::new(MediaId(100), "reel");
    let mut inner = clip(1, 0, 0, 90_000, 1);
    inner.r#gen = Some(dark);
    s.clips = vec![inner].into();
    p.sequences.push(s);
    p.clips = vec![clip(10, 0, 0, 90_000, 100)].into();
    p.validate().expect("a generator inside a reel is legal");

    let (player, _consumer) = Player::new(p, vec![]);
    player.set_preview_quality(Q);
    player.set_video_gpu(Some(kt_gpu::testkit::engine()));

    // warm: the reel's composite moves to memo by its revision
    let mut buf = Vec::new();
    let deadline = kt_time::test_deadline();
    loop {
        let _ = player.compose_preview_into(Tick(0), &mut buf);
        if buf.first().is_some_and(|&x| x == 16) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the dark frame of the reel did not arrive");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(player.update_gen(ClipId(1), bright, Vec::new()), "reconfiguration must be applied");

    let deadline = kt_time::test_deadline();
    loop {
        let _ = player.compose_preview_into(Tick(0), &mut buf);
        if buf.first().is_some_and(|&x| x == 220) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "REEL serves a stale result: the sub-composite is memoized by the model revision, and \
             editing its values does not move it — ancestors must be invalidated explicitly"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Test t3272 (found-defects 921; capability `generators`): a generator that left the project and came back
/// with the same values has its source again — a delete and its undo, a way into a composition and
/// out of it (the player's project is the composition meanwhile). Its address was known as raised, no worker
/// stood behind it, and the preview stayed in Loading.
#[test]
fn t3272_a_generator_that_comes_back_has_its_source() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    use kt_engine::Player;
    let kind = GeneratorKind::solid(220, 220, 220);
    let mut with = base();
    with.media.push(MediaRef::new(MediaId(1), gen_kind_path(&kind)));
    let mut c = clip(1, 0, 0, 90_000, 1);
    c.r#gen = Some(kind);
    with.clips = vec![c].into();
    let mut without = with.clone();
    without.clips = kt_model::shared::Events::new();
    let (player, _consumer) = Player::new(with.clone(), vec![]);
    player.set_preview_quality(Q);
    player.set_video_gpu(Some(kt_gpu::testkit::engine()));
    let mut buf = Vec::new();
    let mut until = |what: &str, want: u8, at: i64| {
        let deadline = kt_time::test_deadline();
        loop {
            let _ = player.compose_preview_into(Tick(at), &mut buf);
            if buf.first() == Some(&want) {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{what}: the picture never came");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    until("the opening", 220, 0);
    for lap in 0..2 {
        player.set_project(std::sync::Arc::new(without.clone()));
        until("the generator is gone", 0, 0);
        player.set_project(std::sync::Arc::new(with.clone()));
        // a moment nobody asked before: the cache holds nothing of it
        until("the generator is back", 220, 30_000 * (lap + 1));
    }
}

/// Test t3274 (found-defects 838; capability `generators`): a value edit of a generator whose curve has a formula never
/// shows the picture of the keys alone. The edit set them into the source at once, and the formula came back
/// with the builder's resync: one frame a keystroke flashed.
#[test]
fn t3274_a_value_edit_does_not_drop_the_formula() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    use kt_engine::Player;
    let kind = GeneratorKind::solid(220, 220, 220);
    let mut p = base();
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&kind)));
    let mut c = clip(1, 0, 0, 90_000, 1);
    c.r#gen = Some(kind.clone());
    let mut cur = ParamCurve::constant("color_r", Tick(0), Tick(90_000), 10.0, SegShape::Linear);
    cur.source = CurveSource::Formula { expr: "k * 20".into() };
    c.gen_auto = vec![cur.clone()];
    p.clips = vec![c].into();
    let (player, _consumer) = Player::new(p.clone(), vec![]);
    player.set_preview_quality(Q);
    player.set_video_gpu(Some(kt_gpu::testkit::engine()));
    let mut buf = Vec::new();
    let mut shown = |until: &dyn Fn(&[u8]) -> bool, what: &str| {
        let deadline = kt_time::test_deadline();
        loop {
            if player.compose_preview_into(Tick(0), &mut buf).1 && !buf.is_empty() {
                assert_ne!(buf[0], 10, "{what}: the keys without their formula");
                if until(&buf) {
                    break;
                }
            }
            assert!(std::time::Instant::now() < deadline, "{what}: the picture never came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    shown(&|b| b[0] == 200 && b[1] == 220, "the opening");
    // the builder is busy for a while: the resync comes behind it
    kt_engine::hold_builds_for_tests(700);
    let mut q = p.clone();
    q.clips.edit_all().for_each(|c| c.opacity = 0.999);
    player.set_project(std::sync::Arc::new(q));
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(player.update_gen(ClipId(1), GeneratorKind::solid(220, 40, 220), vec![cur]));
    shown(&|b| b[0] == 200 && b[1] == 40, "the edit");
    kt_engine::hold_builds_for_tests(0);
}

/// Test 670 (R.59, stage 2, sibling of t11/t479): export opens the
/// generators ITSELF, and the preview equals the export byte for byte (invariant 7).
///
/// The source address is derived from the event — the caller has nowhere to get it,
/// so the list of sources is computed by `gen_sources`, and it is computed by ONE
/// code for the player, export and kt-cli.
#[test]
fn t670_export_opens_its_own_generators_and_equals_preview() {
    if kt_gpu::testkit::no_gpu(kt_plugins_builtin::install) {
        return;
    }
    kt_plugins_builtin::install();
    let p = two_titles();
    let target = 7usize;
    let run = || {
        let mut captured: Option<Vec<u8>> = None;
        let mut all = Vec::new();
        let mut n = 0usize;
        // NOT ONE source from outside: the generators are raised by export itself
        let sources: Sources = vec![];
        kt_gpu::testkit::render(&p, sources, Q, |rgba| {
            if n == target {
                captured = Some(rgba.to_vec());
            }
            all.extend_from_slice(rgba);
            n += 1;
            Ok(())
        })
        .unwrap();
        (captured.expect("frame captured"), all)
    };
    let (frame_a, all_a) = run();
    let (_, all_b) = run();
    assert_eq!(all_a, all_b, "export with generators on events must be deterministic");
    assert!(frame_a.iter().any(|&x| x != 0), "export gave black — nothing to compare");

    let (preview, complete) = compose(&p, Tick(target as i64 * 3000));
    assert!(complete, "the preview composite is incomplete");
    assert_eq!(preview, frame_a, "preview and export must match byte for byte");
}

/// t2669 (frame-work-by-edit, found-defects 190): a value edit of a generator (a title keystroke)
/// resolves no reel and builds nothing on the calling thread — the other addresses of the event are
/// the builder thread's to find — and the stored project is not copied when it already holds the
/// values (the app hands the model's snapshot first).
#[test]
fn t2669_a_value_edit_resolves_nothing_on_the_ui_thread() {
    kt_plugins_builtin::install();
    use kt_engine::Player;
    let mut p = base();
    let dark = GeneratorKind::solid(16, 16, 16);
    let bright = GeneratorKind::solid(220, 220, 220);
    p.media.push(MediaRef::new(MediaId(1), gen_kind_path(&dark)));
    let mut s = Sequence::new(MediaId(100), "reel");
    let mut inner = clip(1, 0, 0, 90_000, 1);
    inner.r#gen = Some(dark);
    s.clips = vec![inner].into();
    p.sequences.push(s);
    p.clips = (0..8).map(|i| clip(10 + i, 0, i as i64 * 90_000, 90_000, 100)).collect();
    p.validate().expect("a generator inside a reel is legal");
    let (player, _consumer) = Player::new(p, vec![]);
    // the generator's source is raised by the first build
    let deadline = kt_time::test_deadline();
    while !player.update_gen(ClipId(1), GeneratorKind::solid(16, 16, 16), Vec::new()) {
        assert!(std::time::Instant::now() < deadline, "the generator's source was never raised");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let before = player.project();
    let (ok, c) = kt_time::cost::meter(|| player.update_gen(ClipId(1), bright.clone(), Vec::new()));
    assert!(ok);
    assert_eq!(c[kt_time::cost::Cost::ReelResolve as usize], 0, "the keystroke resolved reels");
    assert_eq!(c[kt_time::cost::Cost::RendererBuild as usize], 0, "the keystroke built a renderer");
    // the stored project carries the values (export and diagnostics read it)
    let p = player.project();
    assert_eq!(p.sequences[0].clips[0].r#gen.as_ref(), Some(&bright));
    // a project already holding the values is kept as it is, not copied
    drop(before);
    let held = player.project();
    assert!(player.update_gen(ClipId(1), bright, Vec::new()));
    assert!(std::sync::Arc::ptr_eq(&held, &player.project()), "the stored project was copied for values it held");
}
