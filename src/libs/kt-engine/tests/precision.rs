//! t3877 (hdr-sources-to-sdr D8, kkt-26.11.20 A25): the picture precision follows the
//! setting — a plan is built for ONE precision, the plans' keys follow it, a composition
//! keeps its own against the project's, and undo returns 8-bit with the FORMER keys.
//! (The textures' form and the ledger's count are the GPU half of the same scenario:
//! t3884, `kt-gpu/tests/precision.rs`.) No device is needed here.

use kt_engine::{VideoRenderer, moment_key::moment_key};
use kt_media::Quality;
use kt_model::*;
use kt_time::Tick;

const Q: Quality = Quality::new(320, 180);

fn settings() -> ProjectSettings {
    ProjectSettings {
        fps: 30,
        width: 320,
        height: 180,
        sample_rate: 48000,
        pitch_engine: Default::default(),
        default_shape: Default::default(),
        conform: Default::default(),
        settings_explicit: false,
        precision: Precision::Eight,
    }
}

fn clip(id: u64, lane: u32, media: u64) -> ClipEvent {
    ClipEvent { holds: Vec::new(),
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
        kind: ClipKind::Video,
        lane,
        start: Tick(0),
        duration: Tick(90_000),
        source_in: Tick(0),
        media: MediaId(media),
        gain_db: 0.0,
        reversed: false,
        fx: Vec::new(),
        fx_bypass: Vec::new(),
        fx_auto: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    }
}

#[test]
fn t3877_the_precision_follows_the_setting_and_undo_returns_the_former_keys() {
    let mut p = Project::new(settings());
    p.media.push(MediaRef::new(MediaId(1), "media/a.mp4"));
    p.clips.push(clip(1, 0, 1));
    p.validate().expect("the scene validates");

    // 8-bit: the plan says so, the order does too
    let vr8 = VideoRenderer::new(&p);
    let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig::default());
    let plan8 = vr8.frame_plan(&cache, Tick(0), Q);
    assert!(!plan8.deep, "an 8-bit project builds an 8-bit plan");
    let key8 = moment_key(&plan8);
    let rows8 = vr8.layers_at(Tick(0), Q);
    assert!(rows8.iter().all(|(_, _, q)| !q.deep), "the 8-bit order is 8-bit");

    // 16-bit: another precision, another key, another order
    let mut deep = p.clone();
    deep.settings.precision = Precision::Deep;
    let vrd = VideoRenderer::new(&deep);
    let pland = vrd.frame_plan(&cache, Tick(0), Q);
    assert!(pland.deep, "a 16-bit project builds a deep plan");
    assert_ne!(moment_key(&pland), key8, "the moment key follows the precision");
    assert!(
        vrd.layers_at(Tick(0), Q).iter().all(|(_, _, q)| q.deep),
        "the deep order asks deep frames: the order is the read (invariant 4)"
    );
    assert_eq!(pland.out_w, plan8.out_w, "the precision is not a size");

    // the FORM is in the leaf's name (D8): an unnamed source keeps its serial, so the
    // constructor itself is what tells the two forms apart
    use kt_engine::video_plan::Leaf;
    let ident = Some(kt_cache::SourceIdent::of("a"));
    assert_ne!(
        Leaf::frame(ident, 64, 64, false, true).key,
        Leaf::frame(ident, 64, 64, false, false).key,
        "a deep leaf is not the 8-bit leaf's frame"
    );
    assert_eq!(
        Leaf::frame(ident, 64, 64, false, false).key,
        Leaf::frame(ident, 64, 64, false, false).key,
        "an 8-bit leaf's name is exactly the former one"
    );

    // A composition of its OWN precision inside the deep project (D8): the root's plan is
    // deep, the reel's sub-plan is its own (8-bit), and the order descends the same way
    let mut mixed = deep.clone();
    let mut reel = Sequence::new(MediaId(100), "Reel");
    reel.clips.push(clip(11, 0, 1));
    reel.precision = Some(Precision::Eight);
    mixed.sequences.push(reel);
    let mut inst = clip(2, 0, 100);
    inst.start = Tick(90_000);
    mixed.clips.push(inst);
    mixed.validate().expect("the mixed scene validates");
    let vrm = VideoRenderer::new(&mixed);
    let planm = vrm.frame_plan(&cache, Tick(90_000), Q);
    assert!(planm.deep, "the root's plan keeps the project's precision");
    let sub_deep = planm.layers.iter().find_map(|l| match l {
        kt_engine::PlanLayer::One { src, .. } => match src.input.base() {
            kt_engine::video_plan::LayerInput::Nest(n) => Some(n.plan.deep),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(sub_deep, Some(false), "the reel pinned 8-bit composes 8-bit");
    assert!(
        vrm.nest_plan_at(ClipId(2), &cache, Tick(0), Q, None)
            .is_some_and(|sp| !sp.deep),
        "the reel's own order asks 8-bit frames"
    );

    // The setting is an EDIT (undo): the model returns 8-bit, and the renderer built of it
    // keys the moments as the former 8-bit one did — the other precision's frames simply
    // stay until evicted (D8).
    let mut m = TimelineModel::new(p.clone());
    let mut set = p.settings.clone();
    set.precision = Precision::Deep;
    m.apply(Command::SetSettings { settings: set }).expect("the setting applies");
    let vrd2 = VideoRenderer::new(m.project());
    let pland2 = vrd2.frame_plan(&cache, Tick(0), Q);
    assert_eq!(moment_key(&pland2), moment_key(&pland), "the same precision — the same keys");
    m.undo().expect("the setting is one edit");
    let vr8b = VideoRenderer::new(m.project());
    let plan8b = vr8b.frame_plan(&cache, Tick(0), Q);
    assert_eq!(moment_key(&plan8b), key8, "undo returns the FORMER keys");
}
