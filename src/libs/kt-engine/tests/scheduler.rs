//! Test 9: the MediaWorker scheduler.
//! - playback preempts prefetch;
//! - generation cancel drops stale requests;
//! - no key is decoded twice;
//! - prefetch is idempotent (a second pass over the warm cache submits nothing).

use kt_cache::{BurstCache, BurstKind, CacheConfig};
use kt_engine::{
    AudioRenderer, DecodeRequest, MediaWorker, Priority, RequestKind, prefetch_audio_pass,
    source_id,
};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_media::{AudioBurst, MediaError, MediaInfo, MediaSource, Quality, VideoFrame};
use kt_model::*;
use kt_time::Tick;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// A slow source: each read sleeps and keeps a log of the served idx.
struct SlowSource {
    inner: SyntheticSource,
    delay: Duration,
    served: Arc<ServeLog>,
    gate: Arc<Gate>,
}

/// Holds the decoder inside its first read until the test has set the queue up. A sleep "long
/// enough for the worker to be busy" was the scene of three tests here: on a loaded machine the
/// worker had not started, the queue took another order, and t9 went red on correct code.
#[derive(Default)]
struct Gate {
    open: std::sync::Mutex<bool>,
    opened: std::sync::Condvar,
    entered: AtomicU64,
}

impl Gate {
    fn pass(&self) {
        self.entered.fetch_add(1, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
    }
    fn wait_busy(&self) {
        let deadline = kt_time::test_deadline();
        while self.entered.load(Ordering::SeqCst) == 0 {
            assert!(std::time::Instant::now() < deadline, "the worker took no request");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn open(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }
}

#[derive(Default)]
struct ServeLog {
    order: std::sync::Mutex<Vec<i64>>,
    total: AtomicU64,
}

impl MediaSource for SlowSource {
    fn info(&self) -> &MediaInfo {
        self.inner.info()
    }
    fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
        self.gate.pass();
        std::thread::sleep(self.delay);
        self.served.order.lock().unwrap().push(idx);
        self.served.total.fetch_add(1, Ordering::SeqCst);
        self.inner.read_audio_burst(idx)
    }
    fn read_video_frame(&mut self, p: Tick, q: Option<Quality>) -> Result<VideoFrame, MediaError> {
        self.inner.read_video_frame(p, q)
    }
    fn keyframe_before(&self, p: Tick) -> Option<Tick> {
        self.inner.keyframe_before(p)
    }
}

fn slow_worker(media: u64, delay_ms: u64, cache: &Arc<BurstCache>) -> (MediaWorker, Arc<ServeLog>) {
    let (worker, served, gate) = gated_worker(media, delay_ms, cache);
    gate.open();
    (worker, served)
}

/// The same, with the first read held until `Gate::open`.
fn gated_worker(media: u64, delay_ms: u64, cache: &Arc<BurstCache>) -> (MediaWorker, Arc<ServeLog>, Arc<Gate>) {
    let served = Arc::new(ServeLog::default());
    let gate = Arc::new(Gate::default());
    let source = SlowSource {
        inner: SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp),
        delay: Duration::from_millis(delay_ms),
        served: served.clone(),
        gate: gate.clone(),
    };
    (MediaWorker::spawn(MediaId(media), Box::new(source), cache.clone()), served, gate)
}

fn wait_idle(w: &MediaWorker) {
    let deadline = kt_time::test_deadline();
    while !w.is_idle() {
        assert!(std::time::Instant::now() < deadline, "worker did not drain in time");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn t9_playback_preempts_prefetch() {
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let (worker, served, gate) = gated_worker(1, 5, &cache);

    // We fill the queue with a far prefetch...
    for idx in 100..120 {
        worker.submit(DecodeRequest {
            kind: RequestKind::Audio { idx },
            prio: Priority::FarPrefetch,
            generation: 0,
        });
    }
    // ...and when the worker is already busy, playback arrives.
    gate.wait_busy();
    worker.submit(DecodeRequest {
        kind: RequestKind::Audio { idx: 7 },
        prio: Priority::Playback,
        generation: 0,
    });
    gate.open();
    wait_idle(&worker);
    let order = served.order.lock().unwrap().clone();
    let pos_playback = order.iter().position(|&i| i == 7).expect("playback served");
    assert!(
        pos_playback <= 2,
        "playback must displace the prefetch queue, yet it was served {pos_playback}th: {order:?}"
    );
    worker.shutdown();
}

#[test]
fn t9_generation_cancellation_drops_stale_work() {
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let (worker, served, gate) = gated_worker(1, 5, &cache);

    for idx in 0..30 {
        worker.submit(DecodeRequest {
            kind: RequestKind::Audio { idx },
            prio: Priority::NearPrefetch,
            generation: 0,
        });
    }
    gate.wait_busy(); // the first request is on the decoder
    worker.cancel_generations_below(1); // seek: the whole generation 0 is stale
    for idx in 500..503 {
        worker.submit(DecodeRequest {
            kind: RequestKind::Audio { idx },
            prio: Priority::NearPrefetch,
            generation: 1,
        });
    }
    gate.open();
    wait_idle(&worker);
    let order = served.order.lock().unwrap().clone();
    let old_served = order.iter().filter(|&&i| i < 30).count();
    assert!(
        old_served <= 4,
        "after cancelling a generation the tail of old requests must not be served: {order:?}"
    );
    assert!(order.ends_with(&[500, 501, 502]), "the new generation was served: {order:?}");
    worker.shutdown();
}

#[test]
fn t9_no_key_is_served_twice() {
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let (worker, served) = slow_worker(1, 1, &cache);

    // Duplicates in the queue + a repeated submit after warm-up.
    for _round in 0..3 {
        for idx in 0..10 {
            worker.submit(DecodeRequest {
                kind: RequestKind::Audio { idx },
                prio: Priority::NearPrefetch,
                generation: 0,
            });
        }
    }
    wait_idle(&worker);
    for idx in 0..10 {
        worker.submit(DecodeRequest {
            kind: RequestKind::Audio { idx },
            prio: Priority::Playback,
            generation: 0,
        });
    }
    wait_idle(&worker);
    assert_eq!(
        served.total.load(Ordering::SeqCst),
        10,
        "each key is decoded exactly once (queue dedup + cache check)"
    );
    worker.shutdown();
}

#[test]
fn t9_equal_priority_prefers_forward_of_cursor() {
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let (worker, served, gate) = gated_worker(1, 3, &cache);

    // The first request puts the cursor at 50; then we add behind and ahead.
    worker.submit(DecodeRequest {
        kind: RequestKind::Audio { idx: 50 },
        prio: Priority::NearPrefetch,
        generation: 0,
    });
    gate.wait_busy();
    for idx in [10, 51, 11, 52, 12, 53] {
        worker.submit(DecodeRequest {
            kind: RequestKind::Audio { idx },
            prio: Priority::NearPrefetch,
            generation: 0,
        });
    }
    gate.open();
    wait_idle(&worker);
    let order = served.order.lock().unwrap().clone();
    let fwd: Vec<i64> = order.iter().copied().filter(|&i| i > 50).collect();
    let back: Vec<i64> = order.iter().copied().filter(|&i| i <= 12).collect();
    let last_fwd = order.iter().rposition(|&i| i > 50).unwrap();
    let first_back = order.iter().position(|&i| i <= 12).unwrap();
    assert!(
        last_fwd < first_back,
        "forward from the cursor before the backward ones: {order:?} (fwd {fwd:?}, back {back:?})"
    );
    worker.shutdown();
}

#[test]
fn t9_prefetch_pass_is_idempotent() {
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let (worker, _served) = slow_worker(1, 0, &cache);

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
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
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
        start: Tick(0),
        duration: Tick(90_000 * 4),
        source_in: Tick(0),
        media: MediaId(1),
        gain_db: 0.0,
        reversed: false,
        fx_bypass: vec![],
        fx_auto: vec![],
        fx: vec![],
        opacity: 1.0,
        fx_off: false,
        fx_in: Vec::new(),
    });
    let renderer = AudioRenderer::new(&p);
    let mut workers = HashMap::new();
    let range = 0i64..(48_000 * 4);

    let n1 = {
        workers.insert(MediaId(1), worker);
        prefetch_audio_pass(
            &renderer,
            &cache,
            &workers,
            range.clone(),
            Priority::FarPrefetch,
            0,
            false,
        )
    };
    assert!(n1 > 0);
    wait_idle(&workers[&MediaId(1)]);

    let n2 = prefetch_audio_pass(
        &renderer,
        &cache,
        &workers,
        range.clone(),
        Priority::FarPrefetch,
        0,
        false,
    );
    assert_eq!(n2, 0, "on a warm cache prefetch must submit nothing");

    // coverage matches wanted
    let cov = cache.coverage(source_id(MediaId(1)), BurstKind::Audio, 0..1000);
    let (_, want) = &renderer.wanted_audio_bursts(range)[0];
    assert_eq!(cov, vec![want.clone()]);

    workers.remove(&MediaId(1)).unwrap().shutdown();
}

/// Test 287 (R.43 item 297): hundreds of micro-events do not turn into hundreds
/// of identical prefetch requests.
///
/// The user builds a freeze-frame out of micro-events and confirmed that this is a
/// deliberate technique: in his project 885 audio events, 90 ticks long each
/// (4.8 samples), stand back to back over 0.88 s and read ONE AND THE SAME source
/// frame. Each put its own pair into `wanted`, and 885 `coverage` requests were made
/// on them under the cache mutex — even though the burst there is exactly
/// one.
#[test]
fn t287_stutter_of_micro_clips_asks_for_one_burst() {
    let mut p = Project::new(ProjectSettings {
        fps: 60,
        width: 640,
        height: 360,
        sample_rate: 48000,
        pitch_engine: Default::default(),

        default_shape: Default::default(),

        conform: Default::default(),

        settings_explicit: false, precision: Default::default(),
    });
    p.media.push(MediaRef::new(MediaId(1), "synth:ramp"));
    // 400 events of 90 ticks back to back, all from one point of the material
    let step = kt_time::Tick(90);
    for i in 0..400u64 {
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
            id: ClipId(i + 1),
            link_group: None,
            kind: ClipKind::Audio,
            lane: 0,
            start: kt_time::Tick(step.0 * i as i64),
            duration: step,
            source_in: kt_time::Tick(4_500_000),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx: vec![],
            fx_bypass: vec![],
            fx_auto: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        });
    }
    p.validate().unwrap();
    let r = AudioRenderer::new(&p);
    let span = kt_time::Tick(step.0 * 400).to_audio_frames();
    let wanted = r.wanted_audio_bursts(0..span);
    assert_eq!(
        wanted.len(),
        1,
        "400 micro-events on one source frame — one order, not 400: {wanted:?}"
    );
}

/// Test 501 (R.53, item 411): reconfiguring a source is NOT a request.
///
/// (a) It is not subject to generation cancel: a seek in the middle of the session
/// (a color-picker drag) has no right to drop it from the queue — otherwise the source would
/// stay with the old parameters forever while the model moved ahead. This is exactly why
/// `Queue.retune` lives in a separate field.
///
/// (b) After the reconfiguration NOT A SINGLE frame of the OLD
/// parameters remains in the cache: the worker itself cleans them — the same thread that inserts them.
#[test]
fn t501_retune_is_not_cancelled_and_not_raced() {
    kt_plugins_builtin::install();
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let media = MediaId(1);
    let sid = source_id(media);
    let q = Quality::new(32, 18);
    let src = match kt_media::factory::open_pseudo("gen:solid") {
        Some(Ok(s)) => s,
        _ => unreachable!("gen: the path must open"),
    };
    let w = MediaWorker::spawn(media, src, cache.clone());

    // we request a batch of frames of the black generator and wait for warm-up
    let step = 3000i64;
    for i in 0..64 {
        w.submit(DecodeRequest {
            kind: RequestKind::video_on_grid(Tick(i * step), Some(q), step),
            prio: Priority::NearPrefetch,
            generation: 1,
        });
    }
    let deadline = kt_time::test_deadline();
    while !w.is_idle() {
        assert!(std::time::Instant::now() < deadline, "the warm-up did not finish");
        std::thread::sleep(Duration::from_millis(10));
    }
    let warmed = (0..64).filter(|i| cache.get_video(sid, Some(q), i * step).is_some()).count();
    assert!(warmed > 8, "the cache did not warm up: {warmed} frames");

    // (a) reconfiguration + an IMMEDIATE seek with a huge generation
    w.retune("gen:solid:c=ff8800");
    w.cancel_generations_below(u64::MAX / 2);

    // we wait until the reconfiguration arrives: frames of the new parameters come
    let deadline = kt_time::test_deadline();
    loop {
        w.submit(DecodeRequest {
            kind: RequestKind::video_on_grid(Tick(0), Some(q), step),
            prio: Priority::Playback,
            generation: u64::MAX / 2,
        });
        if let Some(f) = cache.get_video(sid, Some(q), 0)
            && f.rgba[..3] == [255, 136, 0]
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "a seek cancelled the reconfiguration — the source stayed with the old parameters"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // (b) not a single frame of the OLD parameters is left
    for i in 0..64 {
        if let Some(f) = cache.get_video(sid, Some(q), i * step) {
            assert_eq!(
                &f.rgba[..3],
                &[255, 136, 0],
                "frame {i} stayed with the old parameters: the cleanup diverged from the worker"
            );
        }
    }
    w.shutdown();
}

/// Test t3625 (device-decode-sources D4): a worker whose source rests is woken when surfaces are wanted and has it
/// give back what it holds; one that has just read, or never did, is left alone.
#[test]
fn t3625_a_resting_source_is_asked_to_give_back() {
    struct Rested(SyntheticSource, Arc<AtomicU64>);
    impl MediaSource for Rested {
        fn info(&self) -> &MediaInfo {
            self.0.info()
        }
        fn read_audio_burst(&mut self, idx: i64) -> Result<AudioBurst, MediaError> {
            self.0.read_audio_burst(idx)
        }
        fn read_video_frame(&mut self, p: Tick, q: Option<Quality>) -> Result<VideoFrame, MediaError> {
            self.0.read_video_frame(p, q)
        }
        fn keyframe_before(&self, p: Tick) -> Option<Tick> {
            self.0.keyframe_before(p)
        }
        fn rest(&mut self) {
            self.1.fetch_add(1, Ordering::SeqCst);
        }
    }
    let cache = Arc::new(BurstCache::new(CacheConfig::default()));
    let worker = |id: u64| {
        let n = Arc::new(AtomicU64::new(0));
        let src = Rested(SyntheticSource::new(Tick(90_000 * 600), AudioPattern::Ramp), n.clone());
        (MediaWorker::spawn(MediaId(id), Box::new(src), cache.clone()), n)
    };
    let (read, rested) = worker(901);
    let (unread, never) = worker(902);
    read.submit(DecodeRequest {
        kind: RequestKind::video(Tick(0), Some(Quality::new(16, 16))),
        prio: Priority::Playback,
        generation: 0,
    });
    let deadline = kt_time::test_deadline();
    while !cache.contains_video(kt_engine::source_id(MediaId(901)), Some(Quality::new(16, 16)), 0) {
        assert!(std::time::Instant::now() < deadline, "the picture was not read");
        std::thread::sleep(Duration::from_millis(1));
    }
    // asked again and again: it rests only once it has not read for a while
    let began = std::time::Instant::now();
    while rested.load(Ordering::SeqCst) == 0 {
        assert!(std::time::Instant::now() < deadline, "never asked");
        kt_time::mem::want_surfaces();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(began.elapsed() > Duration::from_millis(1500), "a source that had just read was asked");
    for _ in 0..10 {
        kt_time::mem::want_surfaces();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((rested.load(Ordering::SeqCst), never.load(Ordering::SeqCst)), (1, 0));
    read.shutdown();
    unread.shutdown();
}
