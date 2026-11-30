//! preview-throughput D2: the preview's display target. t1525–t1527 hold it to the bytes the
//! readback path shows: the picture must not change when the readback goes.

use kt_cache::{BurstCache, CacheConfig};
use kt_engine::{FramePlan, PresentOptions, VideoGpuExec, VideoRenderer};
use kt_media::{MediaSource, Quality};
use kt_model::demo::{DemoSources, demo_project};
use kt_time::Tick;

const Q: Quality = Quality { width: 320, height: 180 };

fn warmed(p: &kt_model::Project, ts: &[Tick]) -> (VideoRenderer, BurstCache) {
    warmed_at(p, ts, Q)
}

fn warmed_at(p: &kt_model::Project, ts: &[Tick], q: Quality) -> (VideoRenderer, BurstCache) {
    let cache = BurstCache::new(CacheConfig { max_audio_bytes: 1, max_video_bytes: 256 << 20 });
    let video = VideoRenderer::new(p);
    let mut sources: std::collections::HashMap<_, Box<dyn MediaSource>> = p
        .media
        .iter()
        .map(|m| (m.id, kt_media::factory::open_pseudo(&m.path).unwrap().unwrap()))
        .collect();
    for (a, st) in kt_engine::gen_sources(p) {
        sources.insert(a, kt_media::factory::open_gen(&st));
    }
    for (media, pts, dq) in ts.iter().flat_map(|t| video.layers_at(*t, q)) {
        if let Some(s) = sources.get_mut(&media) {
            let f = s.read_video_frame(pts, Some(dq)).unwrap();
            cache.insert_video(
                kt_engine::source_id(media),
                Some(dq),
                kt_engine::video_cache_idx(pts),
                f.into(),
            );
        }
    }
    (video, cache)
}

/// What `Color32::from_rgba_unmultiplied` makes of the readback's straight bytes.
fn premultiplied(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4)
        .flat_map(|p| {
            let pm = |v: u8| ((v as f32 * p[3] as f32 / 255.0) + 0.5).floor() as u8;
            [pm(p[0]), pm(p[1]), pm(p[2]), p[3]]
        })
        .collect()
}

fn plan_at<'a>(v: &'a VideoRenderer, c: &'a BurstCache, t: Tick) -> FramePlan<'a> {
    v.frame_plan(c, t, Q)
}

/// t1525: the display target holds exactly what the readback path uploads, moment by moment,
/// across a transition and over the demo's effects.
#[test]
fn t1525_the_display_shows_the_readback_picture() {
    kt_plugins_builtin::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let mut p = demo_project(DemoSources::Synth);
    // half-transparent events: an opaque frame cannot see the premultiplication
    for c in p.clips.edit_all() {
        c.opacity = 0.5;
    }
    let ts: Vec<Tick> = (0..8).map(|i| Tick(90_000 * 3 + i * 40_000)).collect();
    let (video, cache) = warmed(&p, &ts);
    let mut translucent = 0usize;
    for t in &ts {
        let mut rgba = Vec::new();
        let complete = gpu.execute_into(&plan_at(&video, &cache, *t), &mut rgba).unwrap();
        assert!(complete, "scene guard: the frame at {t:?} is warmed");
        let shown = gpu.present(&plan_at(&video, &cache, *t), PresentOptions::default()).unwrap();
        assert!(shown);
        assert_eq!(gpu.read_display().unwrap(), premultiplied(&rgba), "the picture at {t:?}");
        translucent += rgba.chunks_exact(4).filter(|p| p[3] != 255 && p[3] != 0).count();
    }
    assert!(translucent > 0, "scene guard: opaque frames cannot see the premultiplication");
}

/// t1526 (rewritten by no-partial-picture, kkt-26.11.14 M1): an incomplete frame leaves the picture
/// as it is, whatever was shown before: the preview holds the last full frame (the flicker "black
/// frame ↔ Loading", item 14/15), and with none shown the place stays empty under Loading. The
/// exception "unless nothing has been shown yet" is gone.
#[test]
fn t1526_an_incomplete_frame_does_not_touch_the_picture() {
    kt_plugins_builtin::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let p = demo_project(DemoSources::Synth);
    let t = Tick(90_000 * 3);
    let (video, cache) = warmed(&p, &[t]);
    assert!(gpu.present(&plan_at(&video, &cache, t), PresentOptions::default()).unwrap());
    let held = gpu.read_display().unwrap();

    let cold = BurstCache::new(CacheConfig { max_audio_bytes: 1, max_video_bytes: 1 << 20 });
    let hole = plan_at(&video, &cold, t);
    assert!(hole.starved(), "scene guard: starved");
    for glow in [false, true] {
        assert!(!gpu.present(&hole, PresentOptions { glow }).unwrap());
        assert_eq!(gpu.read_display().unwrap(), held, "the last full frame stays (glow {glow})");
    }
}

/// t2530 (no-partial-picture): an incomplete frame costs no drawing work. A starved plan is known
/// before anything reaches the device: `present` and `execute_into` upload nothing, run no pass
/// and read nothing back, and `execute_into` leaves no bytes; an export's `execute_once` still
/// gets the frame's bytes (its last resort, named in its report).
#[test]
fn t2530_an_incomplete_frame_costs_no_drawing() {
    kt_plugins_builtin::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let p = demo_project(DemoSources::Synth);
    let t = Tick(90_000 * 3);
    let (video, _) = warmed(&p, &[t]);
    let cold = BurstCache::new(CacheConfig { max_audio_bytes: 1, max_video_bytes: 1 << 20 });
    let hole = plan_at(&video, &cold, t);
    assert!(hole.starved(), "scene guard: starved");
    assert!(!gpu.present(&hole, PresentOptions { glow: true }).unwrap());
    let s = gpu.last_stages();
    assert_eq!((s.upload_bytes, s.submit_ns), (0, 0), "a starved present reached the device: {s:?}");
    assert_eq!(gpu.last_cost(), Default::default(), "a starved present ran passes");
    let mut out = vec![1u8; 16];
    assert!(!gpu.execute_into(&hole, &mut out).unwrap());
    assert!(out.is_empty(), "an incomplete frame's bytes were made: {} bytes", out.len());
    let s = gpu.last_stages();
    assert_eq!((s.upload_bytes, s.wait_ns, s.copy_ns), (0, 0, 0), "a starved readback ran: {s:?}");
    assert_eq!(gpu.last_cost(), Default::default(), "a starved readback ran passes");
    let mut last = Vec::new();
    assert!(!gpu.execute_once(&hole, &mut last).unwrap());
    assert_eq!(last.len(), (Q.width * Q.height * 4) as usize, "the export's last resort keeps its bytes");
}

/// t1527: the ambient glow picks the pixels the CPU loop picked, and a change of preview size is
/// a new texture the UI must register.
#[test]
fn t1527_glow_and_a_new_size() {
    kt_plugins_builtin::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let p = demo_project(DemoSources::Synth);
    let t = Tick(90_000 * 3);
    let (video, cache) = warmed(&p, &[t]);
    let plan = plan_at(&video, &cache, t);
    let mut rgba = Vec::new();
    gpu.execute_into(&plan, &mut rgba).unwrap();
    gpu.present(&plan, PresentOptions { glow: true }).unwrap();
    let (gw, gh, sw, sh) = (32usize, 18usize, Q.width as usize, Q.height as usize);
    let mut want = vec![0u8; gw * gh * 4];
    for gy in 0..gh {
        for gx in 0..gw {
            let si = (gy * sh / gh * sw + gx * sw / gw) * 4;
            want[(gy * gw + gx) * 4..][..4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    assert_eq!(gpu.read_glow().unwrap(), premultiplied(&want));

    let before = gpu.display_target().unwrap();
    assert_eq!(before.size, (Q.width, Q.height));
    gpu.present(&plan, PresentOptions::default()).unwrap();
    assert_eq!(gpu.display_target().unwrap().generation, before.generation, "the same size");
    // the new size is a complete frame of that size: an incomplete one draws nothing at all
    let half = Quality { width: 160, height: 90 };
    let (video_h, cache_h) = warmed_at(&p, &[t], half);
    assert!(gpu.present(&video_h.frame_plan(&cache_h, t, half), PresentOptions::default()).unwrap());
    let after = gpu.display_target().unwrap();
    assert_eq!(after.size, (160, 90));
    assert_ne!(after.generation, before.generation, "a new size is a new texture");
}

/// t1934 (cached-range-plays): a presented composite is kept by its plan key — presenting the
/// moment again runs the display pass alone and shows the same picture — and an edit of one event
/// composes again exactly the moments that event is in.
#[test]
fn t1934_a_presented_composite_is_kept_by_its_plan() {
    kt_plugins_builtin::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let mut p = demo_project(DemoSources::Synth);
    // a level no other test presents: the engine is shared by the tests of this process
    for c in p.clips.edit_all() {
        c.opacity = 0.37;
    }
    let ts: Vec<Tick> = (0..10).map(|i| Tick(90_000 + i * 60_000)).collect();
    let (video, cache) = warmed(&p, &ts);
    let mut first = Vec::new();
    for t in &ts {
        let plan = plan_at(&video, &cache, *t);
        assert!(gpu.present(&plan, PresentOptions::default()).unwrap());
        assert!(!gpu.last_stages().replayed, "the first present of {t:?} composes");
        assert!(gpu.holds(gpu.present_key(&plan).unwrap()));
        first.push(gpu.read_display().unwrap());
    }
    for (t, pic) in ts.iter().zip(&first) {
        assert!(gpu.present(&plan_at(&video, &cache, *t), PresentOptions::default()).unwrap());
        assert!(gpu.last_stages().replayed, "the second present of {t:?} is the kept composite");
        assert_eq!(gpu.last_cost(), Default::default(), "nothing was composed at {t:?}");
        assert_eq!(&gpu.read_display().unwrap(), pic, "the kept picture at {t:?}");
    }
    // one video event changes its level: only its moments compose again
    let edited = p
        .clips
        .iter()
        .find(|c| {
            c.kind == kt_model::ClipKind::Video
                && ts.iter().any(|t| c.start <= *t && *t < c.start + c.duration)
                && !ts.iter().all(|t| c.start <= *t && *t < c.start + c.duration)
        })
        .map(|c| c.id)
        .expect("scene guard: an event in some moments and not in others");
    let mut p2 = p.clone();
    let c = p2.clips.edit_where(|c| c.id == edited).unwrap();
    c.opacity = 0.41;
    let span = (c.start, c.start + c.duration);
    let video2 = VideoRenderer::new(&p2);
    let (mut again, mut kept) = (0, 0);
    for t in &ts {
        assert!(gpu.present(&plan_at(&video2, &cache, *t), PresentOptions::default()).unwrap());
        let inside = span.0 <= *t && *t < span.1;
        assert_eq!(gpu.last_stages().replayed, !inside, "at {t:?} (inside the edited event: {inside})");
        if inside { again += 1 } else { kept += 1 }
    }
    assert!(again > 0 && kept > 0, "scene guard: {again} composed again, {kept} kept");
}

/// t1845 (ui-never-waits): the UI's paint asks for the display target and the glow while the
/// preview's thread holds the engine for a whole composite; it gets the last presented target and
/// never waits for the engine. A call that waited could never return: the hold ends only after it.
#[test]
fn t1845_the_display_target_never_waits_for_a_composite() {
    kt_plugins_builtin::install();
    let Some(gpu) = kt_gpu::test_engine() else { return };
    let p = demo_project(DemoSources::Synth);
    let t = Tick(90_000);
    let (video, cache) = warmed(&p, &[t]);
    let plan = plan_at(&video, &cache, t);
    gpu.present(&plan, PresentOptions { glow: true }).unwrap();
    let presented = gpu.display_target().expect("a presented frame has a target").generation;
    let held = gpu.hold();
    let target = gpu.display_target().expect("the target is there while the engine is held");
    assert_eq!(target.generation, presented);
    assert!(gpu.glow_view().is_some(), "the glow is there while the engine is held");
    drop(held);
}

// ---- memory-ledger: the present memo's bound, its loop rule, a device's refusal ----

/// The memo tests change the process's memory ledger: one at a time.
static LEDGER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// One composite at `Q`.
const ONE: u64 = Q.width as u64 * Q.height as u64 * 4;

/// `n` moments, a frame apart, and their warmed renderer.
fn loop_scene(n: i64) -> (VideoRenderer, BurstCache, Vec<Tick>) {
    let mut p = demo_project(DemoSources::Synth);
    for c in p.clips.edit_all() {
        c.opacity = 0.53;
    }
    let ts: Vec<Tick> = (0..n).map(|i| Tick(90_000 + i * 3_600)).collect();
    let (video, cache) = warmed(&p, &ts);
    (video, cache, ts)
}

/// Present every moment once: (composed, replayed), the pictures.
fn lap(gpu: &kt_gpu::GpuFxEngine, video: &VideoRenderer, cache: &BurstCache, ts: &[Tick]) -> (usize, usize, Vec<Vec<u8>>) {
    let (mut made, mut kept, mut pics) = (0, 0, Vec::new());
    for t in ts {
        assert!(gpu.present(&plan_at(video, cache, *t), PresentOptions::default()).unwrap(), "complete at {t:?}");
        if gpu.last_stages().replayed { kept += 1 } else { made += 1 }
        pics.push(gpu.read_display().unwrap());
    }
    (made, kept, pics)
}

/// t2292: told of a loop and granted it, the memo keeps every moment past its base: the next laps
/// compose nothing and show the same pictures.
#[test]
fn t2292_a_granted_loop_is_kept_whole_past_the_base() {
    kt_plugins_builtin::install();
    let _one = LEDGER.lock().unwrap_or_else(|p| p.into_inner());
    let Some(gpu) = kt_gpu::test_engine() else { return };
    kt_time::mem::set_probe(|| Some(64 << 30));
    gpu.set_present_base_for_tests(10 * ONE);
    let (video, cache, ts) = loop_scene(30);
    let keys: std::collections::HashSet<u64> = ts.iter().map(|t| gpu.present_key(&plan_at(&video, &cache, *t)).unwrap()).collect();
    assert_eq!(keys.len(), 30, "scene guard: thirty different composites");
    gpu.keep_loop(Some(30));
    let (made, _, first) = lap(&gpu, &video, &cache, &ts);
    assert_eq!(made, 30);
    let (len, bytes, cap) = gpu.present_memo_stats();
    assert_eq!(len, 30, "all thirty kept");
    assert!(bytes > 10 * ONE && cap >= 30 * ONE, "past the base: {bytes} of {cap}");
    for _ in 0..2 {
        let (made, kept, pics) = lap(&gpu, &video, &cache, &ts);
        assert_eq!((made, kept), (0, 30), "the lap composes nothing");
        assert_eq!(pics, first, "the same pictures");
    }
    // the loop cleared: back to the base at once
    gpu.keep_loop(None);
    let (len, bytes, cap) = gpu.present_memo_stats();
    assert_eq!((len, cap), (10, 10 * ONE), "the base at once: {bytes}");
    kt_time::mem::set_probe(|| None);
}

/// t2293: a loop three times the memo with no grant keeps a third, lap after lap; without the loop
/// told, the LRU keeps nothing the next lap reads.
#[test]
fn t2293_a_loop_longer_than_the_memo_keeps_a_part() {
    kt_plugins_builtin::install();
    let _one = LEDGER.lock().unwrap_or_else(|p| p.into_inner());
    let Some(gpu) = kt_gpu::test_engine() else { return };
    kt_time::mem::set_probe(|| None);
    kt_time::mem::ledger().size(None);
    let (video, cache, ts) = loop_scene(30);
    // not told: the plain LRU
    gpu.set_present_base_for_tests(10 * ONE);
    lap(&gpu, &video, &cache, &ts);
    let (_, kept, _) = lap(&gpu, &video, &cache, &ts);
    assert_eq!(kept, 0, "an LRU over a longer cycle keeps nothing the next lap reads");
    // told, no grant
    gpu.set_present_base_for_tests(10 * ONE);
    gpu.keep_loop(Some(30));
    assert_eq!(gpu.present_memo_stats().2, 10 * ONE, "no grant: the base");
    let (made, _, first) = lap(&gpu, &video, &cache, &ts);
    assert_eq!(made, 30);
    for _ in 0..2 {
        let (made, kept, pics) = lap(&gpu, &video, &cache, &ts);
        assert_eq!((made, kept), (20, 10), "a third kept, the rest composed");
        assert_eq!(pics, first, "the same pictures");
    }
    gpu.keep_loop(None);
}

/// t2295: a device's refusal of the memo's growth keeps that composite unkept, bounds the growth at
/// three quarters of what it held past the base, and leaves the picture and the device working.
#[test]
fn t2295_a_refused_growth_is_learned() {
    kt_plugins_builtin::install();
    let _one = LEDGER.lock().unwrap_or_else(|p| p.into_inner());
    let Some(gpu) = kt_gpu::test_engine() else { return };
    kt_time::mem::set_probe(|| Some(64 << 30));
    gpu.set_present_base_for_tests(10 * ONE);
    let (video, cache, ts) = loop_scene(40);
    gpu.keep_loop(Some(40));
    lap(&gpu, &video, &cache, &ts[..30]);
    assert_eq!(gpu.present_memo_stats().0, 30, "twenty past the base");
    gpu.refuse_next_growth_for_tests();
    let items = kt_time::trace::testing::capture(|| {
        assert!(gpu.present(&plan_at(&video, &cache, ts[30]), PresentOptions::default()).unwrap(), "the picture is complete");
    });
    assert!(!gpu.last_stages().stored, "the refused composite is not kept");
    assert!(
        kt_time::trace::testing::recs(&items).iter().any(|r| r.kind() == Some(kt_time::trace::Ev::MemGrant) && r.id == 1),
        "the refusal is a record"
    );
    let (len, _, cap) = gpu.present_memo_stats();
    assert_eq!((len, cap), (25, 25 * ONE), "fifteen past the base");
    lap(&gpu, &video, &cache, &ts[31..]);
    assert!(gpu.present_memo_stats().0 <= 25, "later keeps never pass the bound");
    assert!(gpu.present(&plan_at(&video, &cache, ts[0]), PresentOptions::default()).is_ok(), "the device works");
    gpu.keep_loop(None);
    kt_time::mem::set_probe(|| None);
}
