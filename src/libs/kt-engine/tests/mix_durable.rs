//! durable-history-and-mix, the mix tier: the kept final mix of an earlier run comes back from the project's
//! cache folder, under a key nothing stale can meet. t4145, t3346–t3352, t3648, t4527, t4529.

// t4529 asks the process's rest of the `mix-disk` actor: under `cargo test` it runs in a process of its own
#[path = "../../../apps/kt-app/src/alone.rs"]
mod alone;

use kt_media::MediaSource;
use kt_media::synthetic::{AudioPattern, CheckerSource, SyntheticSource};
use kt_time::{Tick, TickRange};

/// Test t4145 (D5's salt): `AUDIO_PATH_VERSION` is the hash of the files `audio-path.txt` names, the list
/// names what makes the final mix, and a source whose picture is read from a copy keeps its original's
/// sound identity — a kept mix stays when the copy comes or goes.
#[test]
fn t4145_the_mix_salt_follows_its_code_and_the_sound_is_the_originals() {
    let libs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let list = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("audio-path.txt")).unwrap();
    let all_named: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let named: Vec<&str> = all_named.iter().copied().filter(|l| !l.starts_with("crate:")).collect();
    let crates: Vec<&str> = all_named.iter().filter_map(|l| l.strip_prefix("crate:")).collect();
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    fn all(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        v.sort();
        for p in v {
            if p.is_dir() {
                all(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs" || x == "wgsl") {
                out.push(p);
            }
        }
    }
    for n in &named {
        let p = libs.join(n);
        assert!(p.exists(), "audio-path.txt names {n}, which is not there");
        if p.is_dir() { all(&p, &mut files) } else { files.push(p) }
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for f in &files {
        for line in std::fs::read_to_string(f).unwrap().lines() {
            let l = line.trim();
            if !l.is_empty() && !l.starts_with("//") {
                for b in l.bytes().chain(*b"\n") {
                    h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
    }
    let lock = std::fs::read_to_string(libs.join("../Cargo.lock")).unwrap();
    for c in &crates {
        let head = format!("name = \"{c}\"");
        let all: Vec<String> = lock
            .split("[[package]]")
            .filter(|b| b.lines().any(|l| l.trim() == head))
            .map(|b| b.lines().filter(|l| l.starts_with("name") || l.starts_with("version") || l.starts_with("checksum")).collect::<Vec<_>>().join("\n"))
            .collect();
        assert!(!all.is_empty(), "audio-path.txt names crate {c}, which Cargo.lock does not have");
        let e = all.join("\n");
        for b in e.bytes().chain(*b"\n") {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    assert_eq!(h, kt_engine::mix::AUDIO_PATH_VERSION, "the version is not the hash of the files and crates: {all_named:?}");
    for c in ["rubato", "realfft", "rustfft"] {
        assert!(crates.contains(&c), "the crate {c} makes samples and is not in audio-path.txt");
    }
    let has = |f: &str| named.iter().any(|n| f == *n || f.starts_with(&format!("{n}/")));
    for f in [
        "kt-engine/src/audio.rs",
        "kt-engine/src/fxstore.rs",
        "kt-engine/src/mix.rs",
        "kt-fx/src/audio/mod.rs",
        "kt-fx/src/audio/warp.rs",
        "kt-fx/src/audio/sinc.rs",
        "kt-ffmpeg/src/source_impl.rs",
        "kt-plugin-api/src/math.rs",
        "kt-plugin-api/src/dsp.rs",
        "kt-plugin-api/src/generator.rs",
    ] {
        assert!(has(f), "{f} makes the final mix and is not in audio-path.txt");
    }

    // the sound of a copy is the original's; its picture is not
    let original = || Box::new(SyntheticSource::new(Tick(90_000 * 10), AudioPattern::Sine { hz: 220.0 })) as Box<dyn MediaSource>;
    let copy = Box::new(CheckerSource::new(Tick(90_000 * 10), 320, 180)) as Box<dyn MediaSource>;
    let via = kt_media::copy::CopySource::new(original(), copy, None);
    let alone = original();
    assert_eq!(via.sound_identity(), alone.identity(), "a copy's sound is its original's");
    assert_ne!(via.identity(), alone.identity(), "scene guard: its picture is the copy's");
    assert_eq!(alone.sound_identity(), alone.identity(), "a plain source's sound is its identity");
}

// ---------------------------------------------------------------------------
// the tier itself: write at rest, a restart, the restore
// ---------------------------------------------------------------------------

use kt_engine::mix::MixCtx;
use kt_engine::mix_disk::{MixDisk, Whole};
use kt_engine::{AudioRenderer, DirectFetcher, FxStateStore};
use kt_media::cache_folder::{Folder, Tenant};
use kt_model::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const U: i64 = kt_time::AUDIO_BURST_FRAMES as i64;
const CH: usize = kt_time::AUDIO_CHANNELS;

fn reverb() -> FxInstance {
    kt_plugins_builtin::install();
    FxInstance::plugin_with("slowed_reverb", &[0.8, 0.5, 60.0, 0.4, 0.7, 1.0, 0.0, 0.0, 1.0]).unwrap()
}

fn project(fx: Vec<FxInstance>) -> Project {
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
    p.media.push(MediaRef::new(MediaId(1), "synth:sine"));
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
        start: Tick::ZERO,
        duration: Tick(90_000 * 4),
        source_in: Tick::ZERO,
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx,
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    p.ensure_tracks(LaneKind::Audio, 1);
    p.validate().unwrap();
    p
}

/// The whole bursts `ks` of `ctx` as the render thread keeps them: a continuous render from 0.
fn kept(r: &AudioRenderer, ctx: MixCtx, ks: std::ops::Range<i64>) -> Vec<Whole> {
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 })));
    let mut fx = FxStateStore::default();
    r.sync_fx(&mut fx);
    let mut out = Vec::new();
    let mut buf = vec![0f32; U as usize * CH];
    for k in 0..ks.end {
        r.render_frames_with(&mut f, &mut fx, k * U, &mut buf);
        if ks.contains(&k) {
            out.push(Whole { ctx, k, scene: r.scene_hash(k * U..(k + 1) * U), data: buf.clone().into() });
        }
    }
    out
}

fn tier(folder: &Arc<Folder>, decoder: u32, ident: u64) -> Arc<MixDisk> {
    let d = Arc::new(MixDisk::default());
    d.set_folder(folder.clone(), decoder);
    d.set_ident(Arc::new(move |m| (m == MediaId(1)).then_some(ident)));
    d
}

fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = kt_time::test_deadline();
    while !f() {
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::yield_now();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Write `units` through a tier and wait for the lane.
fn write(d: &Arc<MixDisk>, r: &AudioRenderer, units: Vec<Whole>) {
    let n = units.len() as u64;
    let before = d.written.load(Ordering::Relaxed);
    d.hand(units.into_iter());
    d.write_pending(r);
    wait("the writes landed", || d.written.load(Ordering::Relaxed) >= before + n);
}

/// What a restart's tier restores of `ks` ahead of a playhead at `ks.start`: (burst, samples).
fn restore(d: &Arc<MixDisk>, r: &AudioRenderer, ks: std::ops::Range<i64>, region: Option<(i64, i64)>) -> Vec<Whole> {
    d.plan(r, 1, ks.start * U, region, &Default::default(), || {});
    let mut got: Vec<Whole> = Vec::new();
    // a miss puts nothing in: wait for the reads' end, draining as they put bursts in
    wait("the reads ended", || {
        d.drain(1024, |w| got.push(w));
        d.reads_done.load(Ordering::Acquire) >= d.reads_posted.load(Ordering::Acquire)
    });
    d.drain(1024, |w| got.push(w));
    got.retain(|w| ks.contains(&w.k));
    got.sort_by_key(|w| (w.ctx, w.k));
    got
}

/// Test t3346 (D5): a covered range comes back from the project's cache folder after a restart — a new
/// tier over the same folder restores the bursts ahead of the playhead, with the samples the first run kept,
/// into the ring the render thread drains (it opens no file).
#[test]
fn t3346_a_kept_range_comes_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::open(&dir.path().join("cache")).unwrap();
    let r = AudioRenderer::new(&project(vec![reverb()]));
    let ks = 40..100;
    let first = kept(&r, MixCtx::Linear, ks.clone());
    write(&tier(&folder, 60, 7), &r, first.clone());
    assert!(folder.counts(Tenant::Mix).2 > 0 || dir.path().join("cache/mix").exists(), "nothing reached the folder");
    // a restart: a new tier, the same folder and build
    let again = restore(&tier(&folder, 60, 7), &r, ks.clone(), None);
    assert_eq!(again.len(), first.len(), "every kept burst ahead of the playhead came back");
    for (a, b) in again.iter().zip(&first) {
        assert_eq!((a.ctx, a.k, a.scene), (b.ctx, b.k, b.scene));
        assert!(a.data[..] == b.data[..], "burst {}: the samples are not the first run's", a.k);
    }
}

/// Test t3347 (D5): nothing stale is restored. After an effect value changes only the bursts it is heard in
/// miss; a source replaced under the same name (another identity) misses all of them; another decoder major
/// misses all of them.
#[test]
fn t3347_a_stale_run_is_not_restored() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::open(&dir.path().join("cache")).unwrap();
    let r = AudioRenderer::new(&project(vec![reverb()]));
    let ks = 10..60;
    write(&tier(&folder, 60, 7), &r, kept(&r, MixCtx::Linear, ks.clone()));
    assert_eq!(restore(&tier(&folder, 60, 7), &r, ks.clone(), None).len(), (ks.end - ks.start) as usize, "scene guard: all of it restores");
    // the effect's value: the event is heard in every burst here, so every one is another scene
    let mut fx = reverb();
    fx.set_param("mix", 0.7);
    let r2 = AudioRenderer::new(&project(vec![fx]));
    assert!(restore(&tier(&folder, 60, 7), &r2, ks.clone(), None).is_empty(), "an edited effect restored its old mix");
    // the source file replaced: another identity
    assert!(restore(&tier(&folder, 60, 8), &r, ks.clone(), None).is_empty(), "a replaced source restored the old mix");
    // another decoder major
    assert!(restore(&tier(&folder, 61, 7), &r, ks.clone(), None).is_empty(), "another decoder restored the old mix");
    // a medium with no identity is never written
    let none = Arc::new(MixDisk::default());
    none.set_folder(folder.clone(), 60);
    none.set_ident(Arc::new(|_| None));
    none.hand(kept(&r, MixCtx::Linear, 70..80).into_iter());
    assert_eq!(none.write_pending(&r), 0, "a burst of a medium with no identity was written");
}

/// Test t3348 (D5): laps and linear play stay apart on disk — each context restores only its own bursts,
/// with the samples it was recorded with.
#[test]
fn t3348_laps_and_linear_play_stay_apart() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::open(&dir.path().join("cache")).unwrap();
    let r = AudioRenderer::new(&project(vec![reverb()]));
    let (rs, re) = (20 * U, 30 * U);
    let lap: Vec<Whole> = kept(&r, MixCtx::Linear, 20..30)
        .into_iter()
        .map(|mut w| {
            w.ctx = MixCtx::Lap(rs, re);
            // a lap's recording carries the lap before: other samples than linear play's
            w.data = w.data.iter().map(|v| v * 0.5).collect::<Vec<f32>>().into();
            w
        })
        .collect();
    let d = tier(&folder, 60, 7);
    write(&d, &r, lap.clone());
    let got = restore(&tier(&folder, 60, 7), &r, 20..30, Some((rs, re)));
    assert!(got.iter().all(|w| w.ctx == MixCtx::Lap(rs, re)), "linear play restored a lap's recording");
    assert_eq!(got.len(), 10);
    for (a, b) in got.iter().zip(&lap) {
        assert!(a.data[..] == b.data[..], "the lap's samples");
    }
    write(&d, &r, kept(&r, MixCtx::Linear, 20..30));
    let both = restore(&tier(&folder, 60, 7), &r, 20..30, Some((rs, re)));
    assert_eq!(both.iter().filter(|w| w.ctx == MixCtx::Linear).count(), 10, "the linear recording beside the lap's");
    assert_eq!(both.iter().filter(|w| w.ctx == MixCtx::Lap(rs, re)).count(), 10);
}

/// Test t3350 (D5, review B2): the hand-off never blocks the render thread, and nothing read is thrown away —
/// with the ring full the loader waits for the render thread's drain, which takes at most what it asks;
/// every burst the disk holds comes through, more than the ring holds at once.
#[test]
fn t3350_the_handoff_never_blocks() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::open(&dir.path().join("cache")).unwrap();
    let r = AudioRenderer::new(&project(vec![]));
    let ks = 0..330;
    write(&tier(&folder, 60, 7), &r, kept(&r, MixCtx::Linear, ks.clone()));
    let d = tier(&folder, 60, 7);
    d.plan(&r, 1, 0, Some((0, 330 * U)), &Default::default(), || {});
    let mut got = std::collections::BTreeSet::new();
    wait("every burst came through the ring", || {
        let mut n = 0;
        d.drain(10, |w| {
            n += 1;
            got.insert(w.k);
        });
        assert!(n <= 10, "the drain took {n} past what it asked");
        got.len() == 330
    });
    assert!(got.len() > 256, "scene guard: more than the ring holds");
    wait("the reads ended", || d.reads_done.load(Ordering::Acquire) >= d.reads_posted.load(Ordering::Acquire));
}

/// Test t3352 (D5): the audio export never reads the tier — over a filled folder its samples are the same
/// and the folder's mix reads do not move.
#[test]
fn t3352_the_audio_export_does_not_read_the_tier() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::open(&dir.path().join("cache")).unwrap();
    let p = project(vec![reverb()]);
    let r = AudioRenderer::new(&p);
    write(&tier(&folder, 60, 7), &r, kept(&r, MixCtx::Linear, 0..100));
    let reads = folder.counts(Tenant::Mix);
    let export = || {
        let off = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let src: Box<dyn MediaSource> = Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 }));
        let mut out = Vec::new();
        kt_engine::export::render_raw_audio_range(&p, vec![(MediaId(1), src)], None, None, &off, |_| {}, |c| {
            out.extend_from_slice(c);
            Ok(())
        })
        .unwrap();
        out
    };
    let a = export();
    assert_eq!(folder.counts(Tenant::Mix), reads, "the export read the mix tier");
    assert!(a == export(), "the export's samples moved");
}

// ---------------------------------------------------------------------------
// the player: written at rest, restored by a restart's player
// ---------------------------------------------------------------------------

fn rc_player(p: &Project, root: &std::path::Path) -> (kt_engine::Player, rtrb::Consumer<f32>) {
    let (player, ring) = kt_engine::Player::new(
        p.clone(),
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 })) as _)],
    );
    player.render_cache().set_quiet_for_tests(Some(std::time::Duration::from_millis(50)));
    player.set_render_cache(Some(kt_engine::render_cache::Config {
        codec: Arc::new(kt_engine::render_cache::RawSegments),
        root: root.to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    (player, ring)
}

/// Test t3351 (D5, D6): a range played until kept is written at rest; a restart's player over the same
/// folder restores it before it plays — the kept band shows it — and plays it with no live render.
#[test]
fn t3351_a_restart_shows_and_plays_the_kept_range_from_disk() {
    // it counts the process's audio renders: a neighbour rendering at the same time (t4520's mix) is counted with them
    alone::own_process!();
    use kt_engine::preview_bench::{BenchOptions, play_range};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    let p = project(vec![reverb()]);
    let (from, to) = (Tick(90_000), Tick(90_000 * 2));
    let (a, ring) = rc_player(&p, &root);
    play_range(&a, ring, BenchOptions { from, to, settle: std::time::Duration::from_millis(300), ..Default::default() });
    let covers = |pl: &kt_engine::Player| pl.final_audio_runs().iter().any(|r| r.start <= from.0 + 9000 && r.end >= to.0 - 9000);
    wait("the first run kept the range", || covers(&a));
    wait("the kept range was written at rest", || a.mix_coverage.disk.written.load(Ordering::Relaxed) > 30);
    drop(a);
    // the restart
    let (b, ring) = rc_player(&p, &root);
    b.seek(from);
    wait("the restart's bars show the range restored", || covers(&b));
    let live0 = kt_time::work::count(kt_time::work::Work::AudioRender);
    let kept0 = kt_time::work::count(kt_time::work::Work::MixReplay);
    // the render head leads the playhead by the ring and the look-ahead (~0.5 s): the play ends that far
    // inside the kept range
    let s = from.0 + 18_000;
    play_range(&b, ring, BenchOptions { from: Tick(s), to: Tick(s + 27_000), settle: std::time::Duration::ZERO, ..Default::default() });
    let live = kt_time::work::count(kt_time::work::Work::AudioRender) - live0;
    let kept = kt_time::work::count(kt_time::work::Work::MixReplay) - kept0;
    assert!(kept > 0, "nothing came from the kept mix ({live} live)");
    assert_eq!(live, 0, "the restored range rendered live: {live} live, {kept} kept");
}

/// Test t3648 (found-defects 1153, the owner's H11): a kept loop longer than one drain of the restore ring (64 bursts)
/// shows whole after a restart while the player stays paused: the render thread drained one pass and parked, and the
/// rest of the restored bursts waited for Play.
#[test]
fn t3648_a_long_kept_loop_shows_whole_after_a_restart_while_paused() {
    use kt_engine::preview_bench::{BenchOptions, play_range};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    let p = project(vec![reverb()]);
    let (from, to) = (Tick(90_000), Tick(90_000 * 4));
    let region = Some(TickRange::new(from, to));
    let (a, ring) = rc_player(&p, &root);
    a.set_loop_region(region);
    play_range(&a, ring, BenchOptions {
        from,
        to,
        loop_for: Some(std::time::Duration::from_secs(8)),
        settle: std::time::Duration::from_millis(300),
        ..Default::default()
    });
    let covered = |pl: &kt_engine::Player| pl.final_audio_runs().iter().map(|r| r.end.min(to.0) - r.start.max(from.0)).filter(|n| *n > 0).sum::<i64>();
    let whole = to.0 - from.0 - 9000;
    wait("the first run kept the loop", || covered(&a) >= whole);
    // more than one drain's worth on disk, and every block landed: the writes go block by block on their lane, and a
    // drop cancels the rest
    let disk = &a.mix_coverage.disk;
    wait("the kept loop was written at rest", || disk.written.load(Ordering::Relaxed) > 100);
    let mut last = (disk.written.load(Ordering::Relaxed), std::time::Instant::now());
    wait("the writes stopped landing", || {
        let n = disk.written.load(Ordering::Relaxed);
        if n != last.0 || !disk.drained() {
            last = (n, std::time::Instant::now());
        }
        last.1.elapsed() > std::time::Duration::from_secs(2)
    });
    drop(a);
    let (b, _ring) = rc_player(&p, &root);
    b.set_loop_region(region);
    b.seek(from);
    wait("the restart's bars show the whole loop, paused", || covered(&b) >= whole);
}

/// Test t3349 (D5, kept-mix-settle): a restored burst is a kept one — play from inside a restored range out
/// into an unkept one brings the effects back before the edge, and the samples after it are a continuous
/// play's (within the reverb's tolerance: its decay never reaches exact zero).
#[test]
fn t3349_leaving_a_restored_range_settles_the_effects() {
    use kt_engine::mix::{MixPlay, MixStore};
    let r = AudioRenderer::new(&project(vec![reverb()]));
    let (a, edge, end) = (40i64, 120i64, 150i64);
    let cont: Vec<Whole> = kept(&r, MixCtx::Linear, 0..end);
    let mut mix = MixPlay::with_store(MixStore::new(64 << 20));
    for w in cont[a as usize..edge as usize].iter().cloned() {
        assert!(mix.store.restore(w), "a restored burst was refused");
    }
    let mut fx = FxStateStore::default();
    r.sync_fx(&mut fx);
    let mut f = DirectFetcher::new(None);
    f.add_source(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 })));
    fx.reset_all();
    mix.fx_reset(a * U);
    let mut buf = vec![0f32; U as usize * CH];
    let mut replayed = 0;
    for k in a..end {
        let o = mix.render(&r, &mut f, &mut fx, None, k * U, &mut buf);
        replayed += usize::from(o.replayed);
        if k >= edge {
            let want = &cont[k as usize].data;
            let err = buf.iter().zip(want.iter()).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
            assert!(err < 1e-3, "burst {k} past the edge is not the continuous play's: {err}");
        }
    }
    assert_eq!(replayed, (edge - a) as usize, "the restored range played from the store");
}

/// Test t3347b (review B1): a generator's sound is its plugin's code, not only its values — its key carries
/// its kind's kernel version, so an update of the tone's code makes its kept mix a miss; a file's key is
/// its sound identity alone.
#[test]
fn t3347b_a_generators_sound_key_names_its_plugin() {
    kt_plugins_builtin::install();
    let mut kind = GeneratorKind::all().into_iter().find(|k| k.tag() == "tone").expect("the tone kind");
    if let GeneratorKind::Plugin(pl) = &mut kind {
        assert!(pl.set("freq", 1000.0));
    }
    let mut p = project(vec![]);
    p.media.push(MediaRef::new(MediaId(2), gen_kind_path(&kind)));
    p.ensure_tracks(LaneKind::Audio, 2);
    let mut c = p.clips[0].clone();
    c.id = ClipId(2);
    c.lane = 1;
    c.media = MediaId(2);
    c.r#gen = Some(kind);
    p.clips.push(c);
    p.validate().expect("a legal project");
    let (player, _ring) = kt_engine::Player::new(
        p.clone(),
        vec![(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 })) as _)],
    );
    let (addr, state) = kt_engine::gen_sources(&p).into_iter().next().expect("the tone's source");
    let raw = kt_media::factory::open_gen(&state).sound_identity().expect("a generator names its sound");
    let key = player.sound_key(addr).expect("the tone keeps its mix on disk");
    assert_ne!(key, raw.key, "the tone's key does not carry its plugin's version");
    let file = SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 }).sound_identity().unwrap();
    assert_eq!(player.sound_key(MediaId(1)), Some(file.key), "a file's key is its sound identity");
}

/// Test t3346b (spec-engine R1): a block written over again keeps the folder's count honest — after two
/// rewrites of one block the bytes the folder counts for the mix tier are the bytes its files hold on disk.
#[test]
fn t3346b_a_rewritten_block_keeps_the_folders_count() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    let folder = Folder::open(&root).unwrap();
    let r = AudioRenderer::new(&project(vec![reverb()]));
    let d = tier(&folder, 60, 7);
    // the same block three times, each with another scene for half its bursts (another salt for them)
    write(&d, &r, kept(&r, MixCtx::Linear, 0..64));
    for ident in [8u64, 9] {
        let again = tier(&folder, 60, ident);
        write(&again, &r, kept(&r, MixCtx::Linear, 0..32));
    }
    let mut on_disk = 0u64;
    for e in walkdir(&root.join("mix")) {
        on_disk += std::fs::metadata(e).unwrap().len();
    }
    let counted = folder.known_sizes().get(&Tenant::Mix).map_or(0, |s| s.0);
    assert!(on_disk > 500_000, "scene guard: the block is on disk ({on_disk} bytes)");
    assert_eq!(counted, on_disk, "the folder counts {counted} bytes of the mix, the disk holds {on_disk}");
}

fn walkdir(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walkdir(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// A project of one audio event `secs` long, no effect.
fn long_project(secs: i64) -> Project {
    let mut p = project(vec![]);
    p.clips.edit_all().next().unwrap().duration = Tick(90_000 * secs);
    p.validate().unwrap();
    p
}

/// Test t4527 (disk-cache-during-play D3, the owner's kkt-26.12.06 I2): a five-minute play's kept mix reaches the disk
/// whole WHILE it plays — the bursts are handed as the render thread hands them (a block as soon as the writer took
/// the one before, faster than real time) and the `mix-disk` thread writes them with the play running; before, the background lane a play
/// paused wrote nothing until the stop, and a play longer than the pending bound (2.9 min) lost its start.
#[test]
fn t4527_a_five_minute_play_reaches_the_disk_while_it_plays() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    let secs = 300;
    let p = long_project(secs);
    let (a, _ring) = rc_player(&p, &root);
    let disk = a.mix_coverage.disk.clone();
    wait("the tier's folder is set", || disk.has_folder());
    a.play();
    let r = AudioRenderer::new(&p);
    let all = kept(&r, MixCtx::Linear, 0..secs * 48_000 / U);
    let total = all.len() as u64;
    for chunk in all.chunks(64) {
        disk.hand(chunk.iter().cloned());
        // the next block when the writer took this one: faster than real time (a block is 1.37 s of sound) as long as
        // the lowered writer keeps up, which a loaded machine slows — the pending bound is not what this test measures
        wait("the writer took the handed block", || !disk.has_pending());
    }
    // every block of the range on disk, each slot named: what the disk holds, not a counter
    let folder = Folder::open(&root).unwrap();
    let whole = |b: i64| {
        let want = (total as i64 - b * 64).min(64) as usize;
        kt_engine::mix_disk::read_manifest(&folder, MixCtx::Linear, b).is_some_and(|m| m.iter().filter(|d| **d != 0).count() >= want)
    };
    wait("the five minutes were not written while playing", || (0..=(total as i64 - 1) / 64).all(whole));
    assert!(a.transport.is_playing(), "scene guard: the play ran all along");
    a.pause();
}

/// Test t4529 (disk-cache-during-play D3, rest-costs-nothing): the `mix-disk` writer rests when drained — after the
/// last write it parks, and nothing wakes it while nothing is handed.
#[test]
fn t4529_the_mix_writer_rests_when_drained() {
    alone::own_process!();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    let p = long_project(10);
    let (a, _ring) = rc_player(&p, &root);
    let disk = a.mix_coverage.disk.clone();
    wait("the tier's folder is set", || disk.has_folder());
    let r = AudioRenderer::new(&p);
    let units = kept(&r, MixCtx::Linear, 0..200);
    disk.hand(units.into_iter());
    wait("the handed bursts were written", || disk.written.load(Ordering::Relaxed) >= 200);
    let rest = kt_time::rest::reached_by(kt_time::test_deadline(), |n| n == "mix-disk").expect("the writer did not rest");
    std::thread::sleep(std::time::Duration::from_millis(500));
    rest.still().expect("the writer woke with nothing handed");
    drop(a);
}

/// Test t3652 (found-defects 1155): a restart's restored mix survives a source arriving after it — the render thread
/// clears its store when a source comes (what was rendered without it is not its sound), and the restore is asked of
/// the disk again; before, each block was remembered as asked and the bars stayed empty.
#[test]
fn t3652_a_restored_mix_comes_back_after_a_source_arrives() {
    use kt_engine::preview_bench::{BenchOptions, play_range};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    let p = project(vec![reverb()]);
    let (from, to) = (Tick(90_000), Tick(90_000 * 2));
    let region = Some(TickRange::new(from, to));
    let (a, ring) = rc_player(&p, &root);
    a.set_loop_region(region);
    play_range(&a, ring, BenchOptions { from, to, loop_for: Some(std::time::Duration::from_secs(3)), settle: std::time::Duration::from_millis(300), ..Default::default() });
    let covered = |pl: &kt_engine::Player| pl.final_audio_runs().iter().map(|r| r.end.min(to.0) - r.start.max(from.0)).filter(|n| *n > 0).sum::<i64>();
    let whole = to.0 - from.0 - 9000;
    wait("the first run kept the loop", || covered(&a) >= whole);
    let disk = &a.mix_coverage.disk;
    wait("the kept loop was written", || disk.written.load(Ordering::Relaxed) > 40);
    let mut last = (disk.written.load(Ordering::Relaxed), std::time::Instant::now());
    wait("the writes stopped landing", || {
        let n = disk.written.load(Ordering::Relaxed);
        if n != last.0 || !disk.drained() {
            last = (n, std::time::Instant::now());
        }
        last.1.elapsed() > std::time::Duration::from_secs(2)
    });
    drop(a);
    // the restart as the editor opens a project: the player first, its source opened after (the deferred opening). The
    // restore reads as soon as the source names its sound, and the render thread clears its store when it sees the
    // source's facts — in that order when it was parked until the restore woke it
    let (b, _ring) = kt_engine::Player::new(p.clone(), vec![]);
    b.render_cache().set_quiet_for_tests(Some(std::time::Duration::from_millis(50)));
    b.set_render_cache(Some(kt_engine::render_cache::Config {
        codec: Arc::new(kt_engine::render_cache::RawSegments),
        root: root.to_path_buf(),
        made: kt_engine::render_cache::Made::of(60),
        cap: None,
    }));
    b.set_loop_region(region);
    b.seek(from);
    wait("the tier's folder is set", || b.mix_coverage.disk.has_folder());
    b.replace_media(MediaId(1), Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 220.0 })));
    wait("the restart's bars do not show the restored loop", || covered(&b) >= whole);
}

/// Test t4520 (cache-graphs D2), the mix's part: writing a range adds the bytes written; a restart's restore adds the
/// bursts restored and the bytes read; blocks asked ahead that were never written add misses.
#[test]
fn t4520_the_mix_tiers_counters_move_with_the_work() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::open(&dir.path().join("cache")).unwrap();
    let r = AudioRenderer::new(&project(vec![reverb()]));
    let ks = 40..100;
    let a = tier(&folder, 60, 7);
    write(&a, &r, kept(&r, MixCtx::Linear, ks.clone()));
    let l = |x: &std::sync::atomic::AtomicU64| x.load(Ordering::Relaxed);
    assert!(l(&a.write_bytes) >= ((ks.end - ks.start) as usize * U as usize * CH * 4) as u64, "the bytes written: {}", l(&a.write_bytes));
    assert_eq!((l(&a.read_bytes), l(&a.restored), l(&a.missed)), (0, 0, 0), "a write reads nothing back");
    // a restart restores the range: hits and bytes read
    let b = tier(&folder, 60, 7);
    let got = restore(&b, &r, ks.clone(), None);
    assert!(!got.is_empty());
    assert!(l(&b.restored) >= got.len() as u64, "the restored bursts are counted");
    assert!(l(&b.read_bytes) >= (got.len() * U as usize * CH * 4) as u64, "the bytes read: {}", l(&b.read_bytes));
    // ahead of a playhead past the written range nothing is on disk: each block asked is a miss
    let c = tier(&folder, 60, 7);
    assert!(restore(&c, &r, 2000..2100, None).is_empty());
    let missed = l(&c.missed);
    assert!(missed >= 1, "blocks asked and not on disk are misses");
    assert_eq!((l(&c.restored), l(&c.read_bytes)), (0, 0), "a miss reads no samples");
    // planned again under another build: the same blocks are not counted twice (spec-engine's F1)
    c.plan(&r, 2, 2000 * U, None, &Default::default(), || {});
    wait("the reads ended", || c.reads_done.load(Ordering::Acquire) >= c.reads_posted.load(Ordering::Acquire));
    assert_eq!(l(&c.missed), missed, "a block missed again counted again");
}
