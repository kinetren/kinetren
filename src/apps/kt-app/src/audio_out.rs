//! cpal output. Invariant No. 6: the callback is the master clock. In the callback there are no allocations,
//! no locks: only reading the SPSC ring, an atomic counter of consumed
//! frames (the audio-render thread advances the playhead by it) and a flush flag
//! (after a seek we discard the tail of the old position).
//!
//! The OUTPUT EDGE (windows-build, transport): the engine gives f32 48 kHz/2ch (invariant 1).
//! A device that cannot run at 48 kHz stereo — WASAPI shared mode reports only its mix
//! format: 44.1 kHz, or 5.1/7.1 — is served HERE and only here: a band-limited fixed-ratio
//! resampler after the varispeed kernel, and a channel map (L→front left, R→front right,
//! silence elsewhere, mono = (L+R)/2). The playhead still counts ENGINE frames consumed.
//! Before, a 44.1 kHz device got the varispeed kernel's linear interpolation (audible
//! aliasing) and a 5.1 device the right channel in centre, LFE and every surround.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use kt_engine::{AudioShared, Transport};
use kt_time::{AUDIO_CHANNELS, AUDIO_SAMPLE_RATE};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// How long the device keeps playing after the transport stopped (kept-mix-settle D5): the device's
/// own buffer has played out long before, and a Space released and pressed again within it changes
/// nothing. Past it the stream is PAUSED and kept for the next Play (play-start-and-prefetch D6: a resume
/// returns in microseconds, an open took up to seconds); it is closed only when the pause fails or the
/// paused stream keeps calling back. Nothing of the sound wakes on a pause.
pub const CLOSE_AFTER_REST: std::time::Duration = std::time::Duration::from_secs(1);

/// The sound output: a thread of its own (`audio-output`) owns the device's stream, opens it at the
/// first Play, pauses it once the transport has stood for [`CLOSE_AFTER_REST`] and resumes it on the
/// next Play; the stream is closed only when a pause fails or a paused stream keeps calling back
/// (kept-mix-settle, found-defects 274: open, cpal's ALSA worker and PipeWire's data loop woke 24 and
/// 48 times a second on a pause handing out silence; play-start-and-prefetch D6). `cpal::Stream` is
/// not `Send` and its open blocks: the UI thread never opens it.
pub struct AudioOutput {
    ctl: Arc<OutputCtl>,
    wake: Arc<kt_engine::Wake>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// What the output thread tells the rest of the program.
#[derive(Default)]
pub struct OutputCtl {
    stop: AtomicBool,
    /// A stream is open and calling back now.
    pub open: AtomicBool,
    /// A stream is kept paused for the next Play, its callbacks seen to stand (play-start-and-prefetch
    /// D5): set once the pause's check is over.
    pub paused: AtomicBool,
    /// Streams opened so far.
    pub opens: AtomicU64,
    /// Paused streams resumed on Play so far.
    pub resumes: AtomicU64,
    /// Streams dropped so far (at rest on a device that cannot pause, or after a failed resume).
    pub closes: AtomicU64,
    /// Callbacks so far (one relaxed add per callback): a pause that keeps them coming is a close.
    pub callbacks: AtomicU64,
    /// The thread's passes: a pause parks it, so on a settled pause this stands.
    pub passes: AtomicU64,
    /// The last open: µs it took, µs from its start to the first callback (0 — none came within a
    /// second after the open returned).
    pub open_us: AtomicU64,
    pub first_callback_us: AtomicU64,
    /// An error the UI has not shown yet (an open at Play, or the stream's own while open).
    has_error: AtomicBool,
    error: Mutex<Option<String>>,
    /// The output thread's address, for a test that asks whether THIS output rests (the review's finding 3: every
    /// player's output thread is named "audio-output", and a binary's tests share the process).
    pub(crate) thread: Mutex<Option<kt_time::rest::Hand>>,
    /// The thread of the device's callback, stored by its first callback after an open (a syscall: no lock, no
    /// allocation); 0 — none yet. The output thread asks real time for it (deadline-thread-priority D2).
    pub callback_tid: std::sync::atomic::AtomicI64,
    /// What the system granted the callback's thread, said for a person (the performance panel).
    pub device_priority: Mutex<String>,
}

impl OutputCtl {
    fn report(&self, e: String) {
        eprintln!("audio output: {e}");
        kt_time::trace::ev(kt_time::trace::Ev::Play).aux(kt_time::trace::play::DEVICE_ERROR).emit();
        *self.error.lock().unwrap() = Some(e);
        self.has_error.store(true, Ordering::Release);
    }
}

impl AudioOutput {
    /// A device error not yet shown (the UI asks once a frame: an atomic until there is one).
    pub fn take_error(&self) -> Option<String> {
        if !self.ctl.has_error.swap(false, Ordering::AcqRel) {
            return None;
        }
        self.ctl.error.lock().unwrap().take()
    }

    pub fn ctl(&self) -> &OutputCtl {
        &self.ctl
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        self.ctl.stop.store(true, Ordering::Release);
        self.wake.notify();
        // bounded (close-while-busy): an open or a close of the device may stand in the sound
        // server; the thread ends by itself after it
        if let Some(t) = self.thread.take() {
            kt_time::shutdown::join("audio-output", t, kt_time::shutdown::deadline());
        }
    }
}

/// What the callback owns while a stream is open: the ring's consumer. It comes back to the output
/// thread when the stream drops the callback ([`Sink`]'s drop sends it), so a closed device keeps the
/// ring for the next open; nothing in the callback locks.
pub struct Feed {
    ring: rtrb::Consumer<f32>,
}

/// The callback's state for one open stream (kept-mix-settle D5).
pub struct Sink {
    feed: Option<Feed>,
    back: std::sync::mpsc::Sender<Feed>,
    shared: Arc<AudioShared>,
    transport: Arc<Transport>,
    /// When the first callback after the last open or resume came, ns after it (0 — not yet).
    first: Arc<AtomicU64>,
    /// When the last open or resume started, ns after `epoch` (the output thread sets it).
    started_ns: Arc<AtomicU64>,
    epoch: std::time::Instant,
    ctl: Arc<OutputCtl>,
}

impl Drop for Sink {
    fn drop(&mut self) {
        if let Some(f) = self.feed.take() {
            let _ = self.back.send(f);
        }
    }
}

impl Sink {
    /// One device callback through `edge` (`device_channels` interleaved). Invariant 6: no
    /// allocations, no locks; the playhead advances by the engine frames handed out.
    pub fn fill(&mut self, edge: &mut OutputEdge, data: &mut [f32], device_channels: usize) {
        self.ctl.callbacks.fetch_add(1, Ordering::Relaxed);
        // its thread, once per open: the output thread asks real time for it, not this callback (invariant 6)
        if self.ctl.callback_tid.load(Ordering::Relaxed) == 0 {
            // Release: the output thread that reads it (Acquire) after `first` sees it whole on every processor
            self.ctl.callback_tid.store(kt_prio::current_tid(), Ordering::Release);
        }
        if self.first.load(Ordering::Relaxed) == 0 {
            let now = self.epoch.elapsed().as_nanos() as u64;
            self.first.store(now.saturating_sub(self.started_ns.load(Ordering::Relaxed)).max(1), Ordering::Relaxed);
            // the Play's wait for its device ends HERE, at the first callback, not when the open returns: a server that
            // answered the open and called back seconds later still held the time (spec-engine's N1 on P1); one store
            self.shared.device_waiting.store(false, Ordering::Release);
        }
        let shared = &self.shared;
        let Some(feed) = self.feed.as_mut() else {
            data.fill(0.0);
            return;
        };
        let ring = &mut feed.ring;
        shared.callback_frames.store((data.len() / device_channels.max(1)) as i64, Ordering::Relaxed);
        // THE CONSUMER'S COMPARE OF GENERATIONS (found-defects 1264): between the swap and the drain
        // the render thread may commit a start's ring — the drain of it loses the new place's first
        // bursts (up to a ring: 341 ms of silence after a seek). The drain announces itself (a start's
        // hold defers to it, D3), the generation is read before it and behind it: a seek that landed
        // inside the drain asks for the flush once more — the start's pass re-commits behind the
        // consumer's next drain, whole.
        shared.draining.store(true, Ordering::Release);
        let before = self.transport.generation();
        if shared.flush.swap(false, Ordering::AcqRel) {
            while ring.pop().is_ok() {}
            edge.reset();
        }
        shared.draining.store(false, Ordering::Release);
        if self.transport.generation() != before {
            shared.flush.store(true, Ordering::Release);
        }
        if !self.transport.is_playing() {
            data.fill(0.0);
            return;
        }
        // A single varispeed path (item 4): step = device_step × |rate|,
        // linear interpolation (the kt_engine::varispeed_fill kernel,
        // test 32). The callback does NOT know the direction (J4): on reverse
        // the material in the ring is already reversed by the render thread, the sign
        // is applied when the playhead advances. rate≈0 → silence,
        // zero consumption (the playhead stands still). Test 45.
        let rate = f32::from_bits(shared.playback_rate.load(Ordering::Acquire));
        let Some(eff_step) = kt_engine::callback_step(1.0, rate) else {
            data.fill(0.0);
            return;
        };
        // Nothing has played yet and the render is waiting for the start's audio: the
        // clock stands by design (invariant 6), and an empty pass here is no underrun.
        if !edge.started() && ring.slots() < 2 {
            data.fill(0.0);
            return;
        }
        // the L/R pair atomically: we do not take half a frame from the ring — otherwise
        // a permanent channel swap (a latent defect of the former code,
        // test 45); the underrun is counted honestly
        let mut next = || -> Option<(f32, f32)> {
            if ring.slots() < 2 {
                shared.callback_underruns.fetch_add(1, Ordering::Relaxed);
                return None;
            }
            match (ring.pop(), ring.pop()) {
                (Ok(l), Ok(r)) => Some((l, r)),
                _ => None,
            }
        };
        let consumed = edge.fill(data, eff_step, &mut next);
        shared.consumed_frames.fetch_add(consumed, Ordering::AcqRel);
    }
}

/// A device the output thread opens: cpal's default output, or a test's double.
pub trait Device: Send + 'static {
    /// Open and start a stream whose callback calls [`Sink::fill`]; the stream returned keeps it
    /// open and closes it when dropped (it may not be `Send`: it lives on the output thread). On an
    /// error the sink must have been dropped, so its feed came back.
    fn open(&mut self, sink: Sink, ctl: &Arc<OutputCtl>) -> Result<Box<dyn Stream>, String>;
}

/// An open stream (play-start-and-prefetch D6): at rest it is paused, not dropped, so the next Play
/// starts its callbacks again instead of opening the device.
pub trait Stream {
    /// Stop the callbacks and keep the stream; an error, or callbacks that keep coming, close it.
    fn pause(&self) -> Result<(), String>;
    /// Start the callbacks again.
    fn resume(&self) -> Result<(), String>;
}

struct CpalStream(cpal::Stream);

impl Stream for CpalStream {
    fn pause(&self) -> Result<(), String> {
        self.0.pause().map_err(|e| e.to_string())
    }

    fn resume(&self) -> Result<(), String> {
        self.0.play().map_err(|e| e.to_string())
    }
}

/// The system's default output through cpal.
pub struct CpalDevice;

impl Device for CpalDevice {
    fn open(&mut self, mut sink: Sink, ctl: &Arc<OutputCtl>) -> Result<Box<dyn Stream>, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("no audio output device")?;
        // we prefer 48k stereo f32 — then the callback needs no conversions at all; then 48k with
        // any channel count (only a channel map); then the device's own format (resampled)
        let mut chosen: Option<cpal::SupportedStreamConfig> = None;
        if let Ok(configs) = device.supported_output_configs() {
            let configs: Vec<_> = configs
                .filter(|c| {
                    c.sample_format() == cpal::SampleFormat::F32
                        && c.min_sample_rate().0 <= AUDIO_SAMPLE_RATE
                        && c.max_sample_rate().0 >= AUDIO_SAMPLE_RATE
                })
                .collect();
            let best = configs
                .iter()
                .find(|c| c.channels() == AUDIO_CHANNELS as u16)
                .or_else(|| configs.first());
            chosen = best.map(|c| c.with_sample_rate(cpal::SampleRate(AUDIO_SAMPLE_RATE)));
        }
        let config = match chosen {
            Some(c) => c,
            None => device.default_output_config().map_err(|e| e.to_string())?,
        };
        let device_rate = config.sample_rate().0;
        let device_channels = config.channels() as usize;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("sample format {:?} is not supported (need f32)", config.sample_format()));
        }
        // The edge is built BEFORE the stream, for the device this open found: every buffer is
        // allocated here, none in the callback (invariant 6). The varispeed kernel always runs at
        // the engine rate (step = |rate|); the device rate is the edge's business.
        let mut edge = OutputEdge::new(device_rate, device_channels, MAX_CALLBACK_FRAMES)?;
        let edge_latency = edge.latency_frames();
        let shared = sink.shared.clone();
        let errs = ctl.clone();
        let stream = device
            .build_output_stream(
                &config.config(),
                move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    // output latency: when what we take now will sound
                    let ts = info.timestamp();
                    if let Some(d) = ts.playback.duration_since(&ts.callback) {
                        let frames = (d.as_secs_f64() * 48_000.0) as i64 + edge_latency;
                        shared.output_latency_frames.store(frames, Ordering::Relaxed);
                    }
                    sink.fill(&mut edge, data, device_channels);
                },
                move |e| errs.report(format!("the sound device: {e}")),
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Box::new(CpalStream(stream)))
    }
}

/// A device paced by the wall clock, with no sound server behind it (found-defects 1176): the live stand's own, so a
/// scenario's Play does not wait on the one sound server every parallel run shares (it answered an open after 49 s
/// under a full live run). A quantum is taken every quantum of wall time and dropped; pause and resume are the
/// stream's, as cpal's. Chosen by `KT_AUDIO_DEVICE=wall`; the product opens the system's default device.
pub struct WallDevice;

/// The wall device's quantum: what a PipeWire graph of 1024 frames hands at 48 kHz.
const WALL_QUANTUM: usize = 1024;

/// The wall device's state: paused or not, and stopped; the thread sleeps on it while paused (no wake at rest).
type WallState = Arc<(std::sync::Mutex<(bool, bool)>, std::sync::Condvar)>;

struct WallStream {
    state: WallState,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl WallStream {
    fn set(&self, f: impl FnOnce(&mut (bool, bool))) {
        let (m, cv) = &*self.state;
        f(&mut m.lock().unwrap());
        cv.notify_all();
    }
}

impl Stream for WallStream {
    fn pause(&self) -> Result<(), String> {
        self.set(|s| s.0 = true);
        Ok(())
    }

    fn resume(&self) -> Result<(), String> {
        self.set(|s| s.0 = false);
        Ok(())
    }
}

impl Drop for WallStream {
    fn drop(&mut self) {
        self.set(|s| s.1 = true);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Device for WallDevice {
    fn open(&mut self, mut sink: Sink, _ctl: &Arc<OutputCtl>) -> Result<Box<dyn Stream>, String> {
        // the stand's slow sound server, on request (`KT_AUDIO_OPEN_DELAY_MS`, the live `device_wait`): the open stands
        // as a busy server's does (found-defects 1176), so the program's wait for it can be seen
        if let Some(ms) = std::env::var("KT_AUDIO_OPEN_DELAY_MS").ok().and_then(|v| v.parse::<u64>().ok()) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
        let mut edge = OutputEdge::new(AUDIO_SAMPLE_RATE, AUDIO_CHANNELS, MAX_CALLBACK_FRAMES)?;
        let state: WallState = Arc::new((std::sync::Mutex::new((false, false)), std::sync::Condvar::new()));
        let st = state.clone();
        let quantum = std::time::Duration::from_nanos(WALL_QUANTUM as u64 * 1_000_000_000 / AUDIO_SAMPLE_RATE as u64);
        let thread = std::thread::Builder::new()
            .name("audio-wall".into())
            .spawn(move || {
                // the callback's own priority: it stands for the device's callback (invariant 6)
                let _ = kt_time::prio::ask(kt_time::prio::Want::Device);
                let mut buf = vec![0f32; WALL_QUANTUM * AUDIO_CHANNELS];
                let mut next = std::time::Instant::now();
                loop {
                    {
                        // paused: asleep until resumed or stopped, no clock (the program at rest wakes nothing)
                        let (m, cv) = &*st;
                        let mut s = m.lock().unwrap();
                        let was_paused = s.0;
                        while s.0 && !s.1 {
                            s = cv.wait(s).unwrap();
                        }
                        if s.1 {
                            return;
                        }
                        if was_paused {
                            next = std::time::Instant::now();
                        }
                    }
                    next += quantum;
                    sink.fill(&mut edge, &mut buf, AUDIO_CHANNELS);
                    let now = std::time::Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        // a late quantum is not made up for: the clock goes on from now, as a device does
                        next = now;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Box::new(WallStream { state, thread: Some(thread) }))
    }
}

/// Start the sound output on the system's default device: it opens on Play. `KT_AUDIO_DEVICE=wall` (the live stand)
/// opens the wall-clock device instead.
pub fn start(ring: rtrb::Consumer<f32>, player: &kt_engine::Player) -> AudioOutput {
    if std::env::var("KT_AUDIO_DEVICE").is_ok_and(|v| v == "wall") {
        return start_with(WallDevice, ring, player.shared.clone(), player.transport.clone(), player.wake(), CLOSE_AFTER_REST);
    }
    start_with(CpalDevice, ring, player.shared.clone(), player.transport.clone(), player.wake(), CLOSE_AFTER_REST)
}

/// Said once by the output thread at its start, before its first call to cpal: the thread joins COM's multithreaded
/// apartment and never leaves it (found-defects 1216; `kt_time::apartment`). One record in the trace with the answer —
/// `b` the thread's, `c` the anchor's; the person is told nothing: the HRESULT rides the trace, and the device opens
/// as it would have. The wall-clock device never calls cpal: there the apartment stands unused.
#[cfg(windows)]
fn apartment_joined() {
    let joined = kt_time::apartment::join();
    kt_time::trace::ev(kt_time::trace::Ev::Play)
        .b(joined.code() as u32 as u64)
        .c(kt_time::apartment::anchor().map_or(0, |a| a.said()))
        .aux(kt_time::trace::play::DEVICE_APARTMENT)
        .emit();
}

/// [`start`] on any device, with the rest it waits before pausing the stream.
pub fn start_with<D: Device>(
    device: D,
    ring: rtrb::Consumer<f32>,
    shared: Arc<AudioShared>,
    transport: Arc<Transport>,
    wake: Arc<kt_engine::Wake>,
    close_after: std::time::Duration,
) -> AudioOutput {
    let ctl = Arc::new(OutputCtl::default());
    let thread = {
        let (ctl, wake) = (ctl.clone(), wake.clone());
        // rest-is-said D1: registered before it runs (the second reading's A)
        let me = kt_time::rest::Actor::new("audio-output");
        wake.heard_by(&me);
        *ctl.thread.lock().unwrap() = Some(me.hand());
        std::thread::Builder::new()
            .name("audio-output".into())
            .spawn(move || {
                // the thread's name for the fault record at once: its first life can be 27 ms, short of a park (found-defects 860)
                me.name_here();
                // before cpal's first call on this thread (found-defects 1216)
                #[cfg(windows)]
                apartment_joined();
                output_loop(device, Feed { ring }, shared, transport, wake, ctl, close_after, me)
            })
            .expect("the audio output thread starts")
    };
    AudioOutput { ctl, wake, thread: Some(thread) }
}

/// `AudioShared::device_waiting` while an open or a resume of this Play and its first callback are awaited (P1). A stream
/// that opened hands the wait to its first callback (`keep`), which clears it; every other way out (an error, a
/// `continue`) clears it here.
struct DeviceWait<'a>(&'a AudioShared);

impl<'a> DeviceWait<'a> {
    fn new(shared: &'a AudioShared) -> Self {
        shared.device_waiting.store(true, Ordering::Release);
        DeviceWait(shared)
    }

    /// The stream is open: its first callback ends the wait (`Sink::fill`), unless it came already.
    fn keep(self) {
        std::mem::forget(self);
    }
}

impl Drop for DeviceWait<'_> {
    fn drop(&mut self) {
        self.0.device_waiting.store(false, Ordering::Release);
    }
}

/// How long a paused stream is watched for callbacks that keep coming (a backend whose pause does
/// not stop them is closed, as before play-start-and-prefetch).
const PAUSE_CHECK: std::time::Duration = std::time::Duration::from_millis(300);

/// The stream the output thread holds.
struct Held {
    s: Box<dyn Stream>,
    opened: std::time::Instant,
    /// Paused at rest: the callbacks counted at the pause and when; `checked` once they stood.
    paused: Option<(u64, std::time::Instant, bool)>,
}

/// The output thread: parks on the player's wake with no clock; opens on the first Play, pauses the
/// stream after rest and resumes it on the next Play (play-start-and-prefetch D6).
#[allow(clippy::too_many_arguments)] // its actor joined the parts the thread owns (rest-is-said: made before the spawn)
fn output_loop<D: Device>(
    mut device: D,
    feed: Feed,
    shared: Arc<AudioShared>,
    transport: Arc<Transport>,
    wake: Arc<kt_engine::Wake>,
    ctl: Arc<OutputCtl>,
    close_after: std::time::Duration,
    me: kt_time::rest::Actor,
) {
    // rest-is-said D1: what it does, said after every flag of its pass
    use kt_time::trace::{self, play};
    use std::time::{Duration, Instant};
    let (back, returned) = std::sync::mpsc::channel::<Feed>();
    let mut feed = Some(feed);
    let mut stream: Option<Held> = None;
    let mut rest_since: Option<Instant> = None;
    // an open failed for the Play of this count: the next Play tries again
    let mut failed: Option<u64> = None;
    let first = Arc::new(AtomicU64::new(0));
    let epoch = Instant::now();
    let started_ns = Arc::new(AtomicU64::new(0));
    // the callbacks are counted from `now` again; `first` reports the first one after it
    let mark = |first: &AtomicU64| {
        first.store(0, Ordering::Relaxed);
        started_ns.store(epoch.elapsed().as_nanos() as u64, Ordering::Relaxed);
    };
    // the first callback after an open or a resume: when the first sound can leave (D7); bounded
    let first_callback = |first: &AtomicU64| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while first.load(Ordering::Relaxed) == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        first.load(Ordering::Relaxed) / 1000
    };
    // drop the stream: the callback hands the ring back
    let close = |held: Held, feed: &mut Option<Feed>| {
        drop(held.s);
        *feed = returned.recv_timeout(Duration::from_secs(2)).ok();
        ctl.open.store(false, Ordering::Release);
        ctl.paused.store(false, Ordering::Release);
        ctl.closes.fetch_add(1, Ordering::Release);
        trace::ev(trace::Ev::Play).b(held.opened.elapsed().as_millis() as u64).aux(play::DEVICE_CLOSE).emit();
    };
    // the consumer drains every flush itself: a start holds its pass until it has (D3)
    shared.drains_flush.store(true, Ordering::Release);
    // the callback thread asked real time for, this open (0: none yet)
    let mut asked_tid = 0i64;
    loop {
        let seen = wake.seen();
        ctl.passes.fetch_add(1, Ordering::Relaxed);
        // a stream's callback thread, named by its first callback: asked once per open, after it (D2), at whatever
        // pass sees it first — the open's own, or a later one when the first callback came late (the review's M1)
        if stream.is_some() {
            let tid = ctl.callback_tid.load(Ordering::Acquire);
            if tid != 0 && tid != asked_tid {
                asked_tid = tid;
                let got = kt_time::prio::ask_for(kt_time::prio::Want::Device, Some(tid));
                *ctl.device_priority.lock().unwrap() = got.said(kt_time::prio::Want::Device);
            }
        }
        if ctl.stop.load(Ordering::Acquire) {
            break;
        }
        // closed, the ring is ours: a seek's flush is done here, so the first callback of the next
        // open does not drop the new start's pass (D6); the render thread may now fill the start
        if let Some(f) = feed.as_mut()
            && shared.flush.swap(false, Ordering::AcqRel)
        {
            while f.ring.pop().is_ok() {}
            wake.notify();
        }
        if transport.is_playing() {
            rest_since = None;
            let plays = shared.plays.load(Ordering::Acquire);
            if let Some(h) = stream.as_mut().filter(|h| h.paused.is_some()) {
                mark(&first);
                let waiting = DeviceWait::new(&shared);
                let t = Instant::now();
                match h.s.resume() {
                    Ok(()) => {
                        waiting.keep();
                        let resume_us = t.elapsed().as_micros() as u64;
                        let first_us = first_callback(&first);
                        h.paused = None;
                        ctl.first_callback_us.store(first_us, Ordering::Relaxed);
                        ctl.resumes.fetch_add(1, Ordering::Relaxed);
                        ctl.paused.store(false, Ordering::Release);
                        ctl.open.store(true, Ordering::Release);
                        trace::ev(trace::Ev::Play).b(resume_us).c(first_us).aux(play::DEVICE_RESUME).emit();
                    }
                    Err(e) => {
                        // the next pass opens it again
                        eprintln!("audio output: the paused device did not resume: {e}");
                        let h = stream.take().expect("held");
                        close(h, &mut feed);
                        continue;
                    }
                }
            } else if stream.is_none() && failed != Some(plays) {
                let Some(f) = feed.take() else {
                    failed = Some(plays);
                    ctl.report("the sound device kept the ring after it closed".into());
                    continue;
                };
                mark(&first);
                // the open may stand in the sound server for seconds (found-defects 1176: 49 s): the program says so
                let waiting = DeviceWait::new(&shared);
                // a new stream is a new thread of the library's: its first callback says which
                ctl.callback_tid.store(0, Ordering::Release);
                asked_tid = 0;
                *ctl.device_priority.lock().unwrap() = String::new();
                let opened = Instant::now();
                let sink = Sink {
                    feed: Some(f),
                    back: back.clone(),
                    shared: shared.clone(),
                    transport: transport.clone(),
                    first: first.clone(),
                    started_ns: started_ns.clone(),
                    epoch,
                    ctl: ctl.clone(),
                };
                match device.open(sink, &ctl) {
                    Ok(s) => {
                        waiting.keep();
                        // the sound server's client libraries are behind the process's end, once
                        // (found-defects 784/785)
                        static END: std::sync::Once = std::sync::Once::new();
                        END.call_once(kt_time::shutdown::end_before_libraries);
                        let open_us = opened.elapsed().as_micros() as u64;
                        let first_us = first_callback(&first);
                        ctl.open_us.store(open_us, Ordering::Relaxed);
                        ctl.first_callback_us.store(first_us, Ordering::Relaxed);
                        ctl.opens.fetch_add(1, Ordering::Relaxed);
                        ctl.open.store(true, Ordering::Release);
                        trace::ev(trace::Ev::Play).b(open_us).c(first_us).aux(play::DEVICE_OPEN).emit();
                        stream = Some(Held { s, opened, paused: None });
                        // real time for the callback's thread (deadline-thread-priority D2): asked once its first
                        // callback named it; one that came later than the wait above is asked at the next pass
                        let tid = ctl.callback_tid.load(Ordering::Acquire);
                        if tid == 0 {
                            *ctl.device_priority.lock().unwrap() = "not asked yet: no callback within a second of the open".into();
                        } else {
                            asked_tid = tid;
                            let got = kt_time::prio::ask_for(kt_time::prio::Want::Device, Some(tid));
                            *ctl.device_priority.lock().unwrap() = got.said(kt_time::prio::Want::Device);
                        }
                    }
                    Err(e) => {
                        failed = Some(plays);
                        feed = returned.recv_timeout(Duration::from_secs(1)).ok();
                        ctl.report(format!("the sound device did not open: {e}"));
                    }
                }
            }
        } else if let Some(h) = stream.as_mut() {
            match h.paused {
                None => {
                    let since = *rest_since.get_or_insert_with(Instant::now);
                    let left = close_after.saturating_sub(since.elapsed());
                    if !left.is_zero() {
                        {
            let d = left;
            wake.due_for(&me, d);
            me.working("its time");
        }
                        continue;
                    }
                    rest_since = None;
                    let calls = ctl.callbacks.load(Ordering::Relaxed);
                    match h.s.pause() {
                        Ok(()) => {
                            h.paused = Some((calls, Instant::now(), false));
                            ctl.open.store(false, Ordering::Release);
                            trace::ev(trace::Ev::Play).b(h.opened.elapsed().as_millis() as u64).aux(play::DEVICE_PAUSE).emit();
                        }
                        Err(_) => {
                            let h = stream.take().expect("held");
                            close(h, &mut feed);
                        }
                    }
                    continue;
                }
                Some((calls, at, false)) => {
                    let left = PAUSE_CHECK.saturating_sub(at.elapsed());
                    if !left.is_zero() {
                        {
            let d = left;
            wake.due_for(&me, d);
            me.working("its time");
        }
                        continue;
                    }
                    // one callback in flight at the pause may still land
                    if ctl.callbacks.load(Ordering::Relaxed) > calls + 1 {
                        let h = stream.take().expect("held");
                        close(h, &mut feed);
                        continue;
                    }
                    h.paused = Some((calls, at, true));
                    ctl.paused.store(true, Ordering::Release);
                    // a seek that came during the check is drained on the next pass, not parked over
                    continue;
                }
                Some((_, _, true)) => {
                    // a seek while paused: the callback drains the flush, so a short resume hands it
                    // the ring for a callback of silence; then the render thread fills the start (D3)
                    if shared.flush.load(Ordering::Acquire) {
                        let drained = h.s.resume().is_ok() && {
                            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
                            while shared.flush.load(Ordering::Acquire) && Instant::now() < deadline {
                                std::thread::sleep(Duration::from_millis(1));
                            }
                            !shared.flush.load(Ordering::Acquire)
                        };
                        if !drained || h.s.pause().is_err() {
                            let h = stream.take().expect("held");
                            close(h, &mut feed);
                            continue;
                        }
                        h.paused = Some((ctl.callbacks.load(Ordering::Relaxed), Instant::now(), true));
                        wake.notify();
                    }
                }
            }
        }
        {
            wake.park_since(&me, seen);
            me.working("a notify");
        }
    }
}

/// The largest callback the edge expects in one piece; a larger one is served in pieces.
const MAX_CALLBACK_FRAMES: usize = 8192;
/// Engine frames per resampler chunk (10 ms at 48 kHz).
const EDGE_CHUNK_IN: usize = 480;

/// The varispeed kernel's state between callbacks.
#[derive(Default)]
struct Varispeed {
    prev: (f32, f32),
    cur: (f32, f32),
    primed: bool,
    phase: f64,
}

/// The conversion between the engine (48 kHz stereo) and the device (see the module doc).
pub struct OutputEdge {
    channels: usize,
    vs: Varispeed,
    rs: Option<Resample>,
}

struct Resample {
    fft: rubato::FftFixedInOut<f32>,
    input: [Vec<f32>; 2],
    output: [Vec<f32>; 2],
    /// Device-rate stereo frames resampled but not yet given to the device.
    fifo_l: Vec<f32>,
    fifo_r: Vec<f32>,
    head: usize,
    len: usize,
    delay_engine: i64,
}

impl OutputEdge {
    pub fn new(device_rate: u32, channels: usize, _max_callback: usize) -> Result<Self, String> {
        if channels == 0 {
            return Err("the output device has no channels".into());
        }
        let rs = if device_rate == AUDIO_SAMPLE_RATE {
            None
        } else {
            use rubato::Resampler;
            let fft = rubato::FftFixedInOut::<f32>::new(
                AUDIO_SAMPLE_RATE as usize,
                device_rate as usize,
                EDGE_CHUNK_IN,
                2,
            )
            .map_err(|e| format!("output resampler {AUDIO_SAMPLE_RATE} to {device_rate} Hz: {e}"))?;
            let mut fft = fft;
            let n_in = fft.input_frames_max();
            let n_out = fft.output_frames_max();
            let delay_engine =
                (fft.output_delay() as i64 * AUDIO_SAMPLE_RATE as i64) / device_rate as i64;
            let input = [vec![0.0; n_in], vec![0.0; n_in]];
            let mut output = [vec![0.0; n_out], vec![0.0; n_out]];
            // One pass on silence HERE, then a reset: the FFT allocates its scratch lazily on
            // the first process, and on some CPUs (another SIMD path of rustfft — the CI runner,
            // not this workshop) that happened in the first callbacks: 4 allocations, invariant 6.
            let _ = fft.process_into_buffer(&input, &mut output, None);
            fft.reset();
            Some(Resample {
                fft,
                input,
                output,
                fifo_l: vec![0.0; n_out],
                fifo_r: vec![0.0; n_out],
                head: 0,
                len: 0,
                delay_engine,
            })
        };
        Ok(OutputEdge { channels, vs: Varispeed::default(), rs })
    }

    /// The extra delay of the edge, in engine frames (latency compensation adds it).
    pub fn latency_frames(&self) -> i64 {
        self.rs.as_ref().map(|r| r.delay_engine).unwrap_or(0)
    }

    /// Has a frame of this start reached the output?
    pub fn started(&self) -> bool {
        self.vs.primed
    }

    /// After a seek: the old position's tail must not sound.
    pub fn reset(&mut self) {
        self.vs = Varispeed::default();
        if let Some(r) = self.rs.as_mut() {
            use rubato::Resampler;
            r.fft.reset();
            r.head = 0;
            r.len = 0;
        }
    }

    /// Fill one callback buffer (interleaved, `channels` per frame). Returns the ENGINE
    /// frames consumed from the ring — what advances the playhead (invariant 6). No
    /// allocations, no locks.
    pub fn fill(&mut self, data: &mut [f32], step: f64, next: &mut dyn FnMut() -> Option<(f32, f32)>) -> i64 {
        let ch = self.channels;
        let out_frames = data.len() / ch;
        let vs = &mut self.vs;
        let Some(r) = self.rs.as_mut() else {
            return kt_engine::varispeed_fill(
                next,
                step,
                out_frames,
                &mut vs.prev,
                &mut vs.cur,
                &mut vs.primed,
                &mut vs.phase,
                |f, lr| put(data, ch, f, lr),
            );
        };
        use rubato::Resampler;
        let mut consumed = 0i64;
        let mut written = 0usize;
        while written < out_frames {
            if r.len == 0 {
                // one chunk of engine frames through the kernel, then through the resampler
                let n_in = r.fft.input_frames_next();
                let [il, ir] = &mut r.input;
                consumed += kt_engine::varispeed_fill(
                    next,
                    step,
                    n_in,
                    &mut vs.prev,
                    &mut vs.cur,
                    &mut vs.primed,
                    &mut vs.phase,
                    |f, (l, rr)| {
                        il[f] = l;
                        ir[f] = rr;
                    },
                );
                let (_, n_out) = r
                    .fft
                    .process_into_buffer(&r.input, &mut r.output, None)
                    .unwrap_or((0, 0));
                r.fifo_l[..n_out].copy_from_slice(&r.output[0][..n_out]);
                r.fifo_r[..n_out].copy_from_slice(&r.output[1][..n_out]);
                r.head = 0;
                r.len = n_out;
                if n_out == 0 {
                    break;
                }
            }
            let take = r.len.min(out_frames - written);
            for i in 0..take {
                put(data, ch, written + i, (r.fifo_l[r.head + i], r.fifo_r[r.head + i]));
            }
            r.head += take;
            r.len -= take;
            written += take;
        }
        for x in &mut data[written * ch..] {
            *x = 0.0;
        }
        consumed
    }
}

/// One engine frame into a device frame: L→front left, R→front right, silence in every other
/// channel; a mono device gets (L+R)/2.
fn put(data: &mut [f32], ch: usize, f: usize, (l, r): (f32, f32)) {
    let frame = &mut data[f * ch..(f + 1) * ch];
    match ch {
        1 => frame[0] = 0.5 * (l + r),
        _ => {
            frame[0] = l;
            frame[1] = r;
            for x in &mut frame[2..] {
                *x = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    /// Allocations made on the thread that runs the fills — only while it is measuring
    /// (another thread of the harness allocating at the same time must not count: on the CI
    /// runner the process-wide count saw 4 that the fills did not make). The flag is a
    /// const-initialised thread-local: reading it does not allocate.
    struct Counting;
    static ALLOCS: AtomicU64 = AtomicU64::new(0);
    thread_local! {
        static MEASURING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    unsafe impl std::alloc::GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
            if MEASURING.with(|m| m.get()) {
                ALLOCS.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { std::alloc::System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
            unsafe { std::alloc::System.dealloc(p, l) }
        }
    }
    #[global_allocator]
    static A: Counting = Counting;

    /// Run `edge` for `frames` device frames in callbacks cycling through `sizes`; the source
    /// is a 1 kHz sine on L and silence on R at 48 kHz. Returns (output, consumed, allocs).
    fn run(edge: &mut OutputEdge, ch: usize, frames: usize, sizes: &[usize]) -> (Vec<f32>, i64, u64) {
        let mut n = 0u64;
        let mut next = move || -> Option<(f32, f32)> {
            let t = n as f64 / 48_000.0;
            n += 1;
            Some(((2.0 * std::f64::consts::PI * 1000.0 * t).sin() as f32 * 0.5, 0.0))
        };
        let mut out = vec![0.0f32; frames * ch];
        let mut buf = vec![0.0f32; 1024 * ch];
        let mut consumed = 0;
        let mut done = 0;
        let mut i = 0;
        let before = ALLOCS.load(Ordering::Relaxed);
        let mut allocs = 0;
        while done < frames {
            let k = sizes[i % sizes.len()].min(frames - done);
            i += 1;
            // only the fill is measured: the copy into `out` is the test's own bookkeeping
            MEASURING.with(|m| m.set(true));
            consumed += edge.fill(&mut buf[..k * ch], 1.0, &mut next);
            MEASURING.with(|m| m.set(false));
            out[done * ch..(done + k) * ch].copy_from_slice(&buf[..k * ch]);
            done += k;
        }
        allocs += ALLOCS.load(Ordering::Relaxed) - before;
        (out, consumed, allocs)
    }

    /// t857 (windows-build, transport): 44.1 kHz and 6-channel devices are converted at the
    /// edge; a 48 kHz stereo device gets the engine's frames byte for byte; no allocation in
    /// the fills.
    #[test]
    fn t857_output_edge_converts_rate_and_channels() {
        let sizes = [441, 512, 1024];
        // per-thread counting: valid under cargo test's shared process as well
        let strict_allocs = true;

        // 44.1 kHz stereo: one second of device time
        let mut e = OutputEdge::new(44_100, 2, MAX_CALLBACK_FRAMES).unwrap();
        let (out, consumed, allocs) = run(&mut e, 2, 44_100, &sizes);
        let chunk = EDGE_CHUNK_IN as i64;
        assert!(
            (48_000..=48_000 + chunk + 2).contains(&consumed),
            "44 100 device frames take 48 000 engine frames (plus one chunk held in the FIFO and the \
             kernel's two priming frames): {consumed}"
        );
        if strict_allocs {
            assert_eq!(allocs, 0, "the 44.1 kHz fills allocated");
        }
        // spectrum of the last 16384 samples of L: the 1 kHz line, and nothing else within 60 dB
        let n = 16_384;
        let l: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
        let tail = &l[l.len() - n..];
        let mut planner = realfft::RealFftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(n);
        let mut input: Vec<f64> = tail
            .iter()
            .enumerate()
            .map(|(i, x)| {
                // Blackman-Harris: sidelobes far below 60 dB
                let a = 2.0 * std::f64::consts::PI * i as f64 / (n - 1) as f64;
                let w = 0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() - 0.01168 * (3.0 * a).cos();
                *x as f64 * w
            })
            .collect();
        let mut spec = fft.make_output_vec();
        fft.process(&mut input, &mut spec).unwrap();
        let mag: Vec<f64> = spec.iter().map(|c| c.norm()).collect();
        let hz = |bin: usize| bin as f64 * 44_100.0 / n as f64;
        let (peak_bin, peak) = mag.iter().enumerate().fold((0, 0.0), |a, (i, m)| if *m > a.1 { (i, *m) } else { a });
        assert!((hz(peak_bin) - 1000.0).abs() < 10.0, "the peak is at 1 kHz: {} Hz", hz(peak_bin));
        let worst = mag
            .iter()
            .enumerate()
            .filter(|(i, _)| (hz(*i) - 1000.0).abs() > 100.0)
            .map(|(_, m)| *m)
            .fold(0.0, f64::max);
        let db = 20.0 * (worst / peak).log10();
        assert!(db < -60.0, "aliasing products at {db:.1} dB (must be below -60 dB)");

        // 48 kHz, 6 channels: the sine in channel 0, exact zeros in 1..5
        let mut e = OutputEdge::new(48_000, 6, MAX_CALLBACK_FRAMES).unwrap();
        let (out, consumed, allocs) = run(&mut e, 6, 48_000, &sizes);
        // the kernel primes its interpolation with two frames (transport design: at rate 1,
        // 100 output frames consume 102)
        assert_eq!(consumed, 48_002);
        assert!(out.chunks(6).any(|f| f[0] != 0.0));
        assert!(out.chunks(6).all(|f| f[1..].iter().all(|x| *x == 0.0)), "R and the surrounds are silent");
        if strict_allocs {
            assert_eq!(allocs, 0, "the 6-channel fills allocated");
        }

        // 48 kHz stereo: byte for byte the engine's frames, through the same kernel call as
        // before the edge existed (after priming it emits from the engine's second frame)
        let mut e = OutputEdge::new(48_000, 2, MAX_CALLBACK_FRAMES).unwrap();
        let (out, consumed, _) = run(&mut e, 2, 4_800, &sizes);
        assert_eq!(consumed, 4_802);
        for (i, f) in out.chunks(2).enumerate() {
            let t = (i + 1) as f64 / 48_000.0;
            let want = ((2.0 * std::f64::consts::PI * 1000.0 * t).sin() as f32) * 0.5;
            assert_eq!(f[0].to_bits(), want.to_bits(), "frame {i}");
            assert_eq!(f[1], 0.0);
        }
    }

    // ---- the device opens on Play (kept-mix-settle D5–D7, found-defects 274) ----

    use kt_media::synthetic::{AudioPattern, SyntheticSource};
    use kt_model::*;
    use kt_time::Tick;
    use std::time::Duration;

    const SEC: i64 = 48_000;

    /// A device double: its callback is a thread calling [`Sink::fill`] on 1024-frame buffers every
    /// 5 ms through a 48 kHz stereo edge; what it hands out is kept, the fills' allocations counted.
    /// `fail` opens fail first; dropping the guard stops the thread, which drops the sink.
    #[derive(Clone, Default)]
    struct Double {
        fail: Arc<AtomicU64>,
        heard: Arc<Mutex<Vec<f32>>>,
        allocs: Arc<AtomicU64>,
        /// How its stream pauses: `NO_PAUSE` (an error: closed at rest, as before
        /// play-start-and-prefetch), `PAUSES`, `LYING` (says yes and keeps calling back).
        pause: Arc<AtomicU64>,
    }

    const NO_PAUSE: u64 = 0;
    const PAUSES: u64 = 1;
    const LYING: u64 = 2;

    struct Guard {
        stop: Arc<AtomicBool>,
        paused: Arc<AtomicBool>,
        /// Held by the callback thread across its "paused?" check, the fill and the append: a pause
        /// returns only once no callback is in flight, as a backend's pause does. Without it a fill
        /// begun before the pause landed in `heard` after the test cleared it (t2644 under load).
        in_callback: Arc<Mutex<()>>,
        mode: u64,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Stream for Guard {
        fn pause(&self) -> Result<(), String> {
            match self.mode {
                NO_PAUSE => Err("this device cannot pause (test)".into()),
                PAUSES => {
                    let _out = self.in_callback.lock().unwrap();
                    self.paused.store(true, Ordering::Release);
                    Ok(())
                }
                _ => Ok(()),
            }
        }

        fn resume(&self) -> Result<(), String> {
            self.paused.store(false, Ordering::Release);
            Ok(())
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    impl Device for Double {
        fn open(&mut self, sink: Sink, _ctl: &Arc<OutputCtl>) -> Result<Box<dyn Stream>, String> {
            if self.fail.load(Ordering::Acquire) > 0 {
                self.fail.fetch_sub(1, Ordering::AcqRel);
                return Err("no device here (test)".into());
            }
            let stop = Arc::new(AtomicBool::new(false));
            let paused = Arc::new(AtomicBool::new(false));
            let in_callback = Arc::new(Mutex::new(()));
            let (heard, allocs, halt, quiet) = (self.heard.clone(), self.allocs.clone(), stop.clone(), paused.clone());
            let busy = in_callback.clone();
            let thread = std::thread::spawn(move || {
                let mut sink = sink;
                let mut edge = OutputEdge::new(AUDIO_SAMPLE_RATE, 2, MAX_CALLBACK_FRAMES).unwrap();
                let mut buf = vec![0f32; 1024 * 2];
                while !halt.load(Ordering::Acquire) {
                    let held = busy.lock().unwrap();
                    if quiet.load(Ordering::Acquire) {
                        drop(held);
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    let before = ALLOCS.load(Ordering::Relaxed);
                    MEASURING.with(|m| m.set(true));
                    sink.fill(&mut edge, &mut buf, 2);
                    MEASURING.with(|m| m.set(false));
                    allocs.fetch_add(ALLOCS.load(Ordering::Relaxed) - before, Ordering::Relaxed);
                    heard.lock().unwrap().extend_from_slice(&buf);
                    drop(held);
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            Ok(Box::new(Guard { stop, paused, in_callback, mode: self.pause.load(Ordering::Acquire), thread: Some(thread) }))
        }
    }

    fn project() -> Project {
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
        p.clips = vec![ClipEvent {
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
            duration: Tick::from_audio_frames(30 * SEC),
            source_in: Tick::ZERO,
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        }].into();
        p.ensure_tracks(LaneKind::Audio, 1);
        p
    }

    fn source() -> Box<dyn kt_media::MediaSource> {
        Box::new(SyntheticSource::new(Tick(90_000 * 60), AudioPattern::Sine { hz: 330.0 }))
    }

    fn player_with<D: Device>(dev: D, close_after: Duration) -> (kt_engine::Player, AudioOutput) {
        let (player, ring) = kt_engine::Player::new(project(), vec![(MediaId(1), source())]);
        let out = start_with(dev, ring, player.shared.clone(), player.transport.clone(), player.wake(), close_after);
        (player, out)
    }

    fn wait(what: &str, mut ok: impl FnMut() -> bool) {
        let deadline = kt_time::test_deadline();
        while !ok() {
            assert!(std::time::Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Wait until the output thread has done its designed passes and parked, as it says itself (rest-is-said D1). The
    /// pass after a close or a pause's check comes when the thread runs, not at a time the test can name: under load
    /// it landed inside the quiet window that followed the flag the test had read (found-defects 782); "no pass over
    /// 100 ms" was the same race with a wider margin. A thread that never parks fails at the guard, naming it.
    fn settled(out: &AudioOutput) -> kt_time::rest::Rest {
        let deadline = kt_time::test_deadline();
        let hand = loop {
            if let Some(h) = out.ctl().thread.lock().unwrap().clone() {
                break h;
            }
            assert!(std::time::Instant::now() < deadline, "the output thread never started");
            std::thread::sleep(Duration::from_millis(1));
        };
        match kt_time::rest::reached_for(deadline, &[&hand]) {
            Ok(r) => r,
            Err(busy) => panic!("the output thread never parked: {}", kt_time::rest::said(&busy)),
        }
    }

    /// Does the output thread stand still over `d` (a pause parks it with no clock)? From where its
    /// designed passes ended: the flags a test waits for are set inside a pass that has one more behind it
    /// (a close, a pause's check), and under load that one landed in the window (found-defects 782, 967).
    fn parked(out: &AudioOutput, d: Duration) -> bool {
        let rest = settled(out);
        let p0 = out.ctl().passes.load(Ordering::Relaxed);
        std::thread::sleep(d);
        match rest.still() {
            Ok(()) => out.ctl().passes.load(Ordering::Relaxed) == p0,
            Err(woke) => {
                eprintln!("woke in the window: {woke:?}");
                false
            }
        }
    }

    /// t2380: nothing is open before Play and the output thread stands; Play opens the device and
    /// the clock runs; a pause closes it after the rest, and the thread stands again.
    #[test]
    fn t2380_the_device_opens_on_play_and_closes_at_rest() {
        let rest = Duration::from_millis(150);
        let (player, out) = player_with(Double::default(), rest);
        let ctl = out.ctl();
        // the thread has STARTED (its first pass), not "50 ms have passed": under load it had not,
        // and its first pass landed inside the quiet window (found-defects 782)
        wait("the output thread started", || ctl.passes.load(Ordering::Relaxed) > 0);
        assert!(!ctl.open.load(Ordering::Acquire), "a device open before Play");
        assert!(parked(&out, Duration::from_millis(300)), "the output thread wakes on a pause");
        player.play();
        wait("Play opened the device", || ctl.open.load(Ordering::Acquire));
        let head = player.transport.playhead_frames();
        wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 10);
        assert!(ctl.first_callback_us.load(Ordering::Relaxed) > 0, "the first callback was timed");
        player.pause();
        let paused = std::time::Instant::now();
        wait("the device closed at rest", || !ctl.open.load(Ordering::Acquire));
        assert!(paused.elapsed() >= rest, "closed before its rest: {:?}", paused.elapsed());
        // the close has its designed passes after the flag (a device that pauses checks, `PAUSE_CHECK`
        // later, that no callback lands; one that cannot pause is closed and passes once more): the
        // quiet is measured once they are done (found-defects 782)
        assert!(parked(&out, Duration::from_millis(300)), "the output thread wakes on a pause after a play");
        assert_eq!(ctl.opens.load(Ordering::Relaxed), 1);
    }

    /// A device whose open stands in the sound server until `go`, and whose callbacks begin only at `calls` after the
    /// open returned (a server that answers the open and calls back later).
    struct SlowOpen {
        go: Arc<AtomicBool>,
        calls: Arc<AtomicBool>,
    }

    struct LateStream {
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl Stream for LateStream {
        fn pause(&self) -> Result<(), String> {
            Err("this device cannot pause (test)".into())
        }

        fn resume(&self) -> Result<(), String> {
            Ok(())
        }
    }

    impl Drop for LateStream {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    impl Device for SlowOpen {
        fn open(&mut self, sink: Sink, _ctl: &Arc<OutputCtl>) -> Result<Box<dyn Stream>, String> {
            while !self.go.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(5));
            }
            let stop = Arc::new(AtomicBool::new(false));
            let (halt, calls) = (stop.clone(), self.calls.clone());
            let thread = std::thread::spawn(move || {
                let mut sink = sink;
                let mut edge = OutputEdge::new(AUDIO_SAMPLE_RATE, 2, MAX_CALLBACK_FRAMES).unwrap();
                let mut buf = vec![0f32; 1024 * 2];
                while !halt.load(Ordering::Acquire) {
                    if calls.load(Ordering::Acquire) {
                        sink.fill(&mut edge, &mut buf, 2);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            Ok(Box::new(LateStream { stop, thread: Some(thread) }))
        }
    }

    /// t3672 (found-defects 1176 P1): while a Play's device stands in its open, the program knows it waits for the device
    /// (`device_waiting`, which the preview says after two seconds and the stall watch does not count), Stop is taken at
    /// once though the open still stands, and a device that opened after the Stop does not start the time. The wait
    /// lasts to the device's FIRST CALLBACK, not to the open's return: a server that answered the open and called back
    /// later still held the time (spec-engine's N1 on P1).
    #[test]
    fn t3672_a_play_waits_for_the_device_and_stop_is_taken_meanwhile() {
        let (go, calls) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (player, out) = player_with(SlowOpen { go: go.clone(), calls: calls.clone() }, Duration::from_millis(150));
        let ctl = out.ctl();
        player.play();
        wait("the Play waits for the device", || player.shared.device_waiting.load(Ordering::Acquire));
        let head = player.transport.playhead_frames();
        assert!(!ctl.open.load(Ordering::Acquire), "the device opened while its open stands");
        // Stop on the UI thread does not wait for the device's thread
        player.pause();
        assert!(!player.transport.is_playing(), "Stop was not taken while the device opened");
        // the open returns and the device calls back after the Stop: the time stays where the Stop left it
        go.store(true, Ordering::Release);
        calls.store(true, Ordering::Release);
        wait("the device opened after the Stop", || ctl.callbacks.load(Ordering::Relaxed) > 20);
        assert_eq!(player.transport.playhead_frames(), head, "a device that opened after the Stop started the time");
        drop(out);

        // a server that answers the open at once and calls back later: the wait lasts to the first callback
        let (go, calls) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        let (player, out) = player_with(SlowOpen { go, calls: calls.clone() }, Duration::from_millis(150));
        let ctl = out.ctl();
        player.play();
        wait("the open returned", || ctl.opens.load(Ordering::Relaxed) == 1);
        assert!(player.shared.device_waiting.load(Ordering::Acquire), "the wait ended with the open, before any callback");
        calls.store(true, Ordering::Release);
        wait("the first callback ends the wait", || !player.shared.device_waiting.load(Ordering::Acquire));
        let head = player.transport.playhead_frames();
        wait("the time runs", || player.transport.playhead_frames() > head);
        player.pause();
    }

    /// t3669 (found-defects 1176): the wall-clock device of the live stand opens on Play with no sound server behind it,
    /// its time runs at the wall clock's pace (half a second of playhead takes at least 0.4 s; a device that does not pace
    /// would race), and a pause stops it.
    #[test]
    fn t3669_the_wall_device_runs_at_the_clocks_pace() {
        let (player, out) = player_with(WallDevice, Duration::from_millis(150));
        let ctl = out.ctl();
        let head = player.transport.playhead_frames();
        let t0 = std::time::Instant::now();
        player.play();
        wait("Play opened the wall device", || ctl.open.load(Ordering::Acquire));
        wait("the clock runs", || player.transport.playhead_frames() >= head + SEC / 2);
        assert!(t0.elapsed() >= Duration::from_millis(400), "half a second played in {:?}: the device races", t0.elapsed());
        player.pause();
        let rest = settled(&out);
        let stood = player.transport.playhead_frames();
        drop(rest);
        assert!(parked(&out, Duration::from_millis(200)), "the output thread wakes on a pause");
        assert_eq!(player.transport.playhead_frames(), stood, "the paused wall device kept the clock running");
    }

    /// t4120 (rest-is-said D4): with every actor held 400 ms before it parks, the output thread's tests read its rest and
    /// stay green; the former reading of a close (its flag, then a quiet window counted by passes) is red on it every run.
    #[test]
    fn t4120_the_stretch_tells_an_early_window() {
        if std::env::var("KT_REST_STRETCH_MS").is_ok() {
            return;
        }
        let run = |test: &str| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args([test, "--exact", "--include-ignored", "--nocapture"])
                .env("KT_REST_STRETCH_MS", "400")
                .output()
                .unwrap()
        };
        for test in ["audio_out::tests::t2380_the_device_opens_on_play_and_closes_at_rest", "audio_out::tests::t2642_the_device_pauses_at_rest_and_resumes_on_play", "audio_out::tests::t2643_a_pause_that_keeps_calling_back_is_a_close"] {
            let out = run(test);
            let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success() && all.contains("1 passed"), "{test} under the stretch: {all}");
        }
        let out = run("audio_out::tests::t4120_former_reading");
        let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(!out.status.success() && all.contains("the former reading"), "the flag's window was not red: {all}");
    }

    /// The reading t4120 shows red: a close's flag taken as the thread's rest. The stretch holds the thread between its
    /// last flag and its park, so a reading that believes the flag is red on it every run. (A window counted by passes
    /// from the flag is not: the pass after a close starts at once, before the park the stretch delays — the review of
    /// 666d2620, finding 4. That reading is cured by asking the rest, as `settled` does, not shown by the stretch.)
    #[test]
    #[ignore = "t4120 runs it under the stretch"]
    fn t4120_former_reading() {
        let (player, out) = player_with(Double::default(), Duration::from_millis(50));
        let ctl = out.ctl();
        player.play();
        wait("Play opened the device", || ctl.open.load(Ordering::Acquire));
        player.pause();
        wait("the device closed at rest", || !ctl.open.load(Ordering::Acquire));
        let hand = ctl.thread.lock().unwrap().clone().expect("the output thread's address");
        let at_rest = kt_time::rest::reached_for(std::time::Instant::now(), &[&hand]);
        assert!(at_rest.is_ok(), "the former reading: the flag stood, the thread had not parked");
    }

    /// What a host was asked: (want, tid).
    static ASKED: Mutex<Vec<(kt_time::prio::Want, Option<i64>)>> = Mutex::new(Vec::new());

    struct Recording;
    impl kt_time::prio::Prio for Recording {
        fn ask(&self, want: kt_time::prio::Want, tid: Option<i64>) -> kt_time::prio::Got {
            ASKED.lock().unwrap().push((want, tid));
            kt_time::prio::Got::Granted { by: "test", level: 7 }
        }
    }

    /// t4174 (deadline-thread-priority D2): the device's callback thread is named by its first callback and asked real
    /// time by the output thread after each open, never inside the callback; the answer is in the trace and in the line
    /// the performance panel shows. A second open (after a close) is a new thread, asked again.
    #[test]
    fn t4174_the_callback_thread_is_asked_real_time_after_each_open() {
        crate::alone::own_process!();
        kt_time::prio::install(&Recording);
        let (player, out) = player_with(Double::default(), Duration::from_millis(50));
        let ctl = out.ctl();
        let items = kt_time::trace::testing::capture(|| {
            for round in 1..=2u64 {
                player.play();
                wait("Play opened the device", || ctl.opens.load(Ordering::Relaxed) == round);
                wait("the callback's thread was asked", || {
                    ASKED.lock().unwrap().iter().filter(|(w, _)| *w == kt_time::prio::Want::Device).count() as u64 == round
                });
                player.pause();
                wait("the device closed at rest", || !ctl.open.load(Ordering::Acquire));
            }
        });
        let asked: Vec<_> = ASKED.lock().unwrap().iter().filter(|(w, _)| *w == kt_time::prio::Want::Device).cloned().collect();
        // a thread of the device, named: not the test's, not none; two opens, two threads
        assert!(asked.iter().all(|(_, t)| t.is_some_and(|t| t != 0 && t != kt_prio::current_tid())), "{asked:?}");
        assert_ne!(asked[0].1, asked[1].1, "the second open's thread was not asked anew");
        assert_eq!(*ctl.device_priority.lock().unwrap(), "real-time 7 (test)");
        let recs = kt_time::trace::testing::recs(&items);
        let said = recs.iter().filter(|r| r.kind() == Some(kt_time::trace::Ev::Priority) && r.a == kt_time::prio::Want::Device as u64);
        assert_eq!(said.filter(|r| r.aux == 1 && r.b == 7).count(), 2, "the grants are not in the trace");
    }

    /// t2381: the ring comes back when the stream closes: the next Play opens again and sounds.
    #[test]
    fn t2381_the_ring_survives_a_close() {
        let dev = Double::default();
        let (player, out) = player_with(dev.clone(), Duration::from_millis(50));
        let ctl = out.ctl();
        for round in 1..=3u64 {
            player.play();
            wait("Play opened the device", || ctl.opens.load(Ordering::Relaxed) == round);
            let head = player.transport.playhead_frames();
            wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 10);
            player.pause();
            wait("the device closed", || !ctl.open.load(Ordering::Acquire));
        }
        let heard = dev.heard.lock().unwrap();
        assert!(heard.iter().filter(|v| v.abs() > 1e-3).count() > 3 * SEC as usize / 10, "the reopened device did not sound");
        assert!(out.take_error().is_none());
    }

    /// t2382: a seek while the device is closed is flushed by the output thread: the ring holds no
    /// frame of the old place when the next Play opens it.
    #[test]
    fn t2382_a_seek_while_closed_is_flushed() {
        let (player, out) = player_with(Double::default(), Duration::from_millis(30));
        let ctl = out.ctl();
        player.play();
        wait("Play opened the device", || ctl.open.load(Ordering::Acquire));
        player.pause();
        wait("the device closed", || !ctl.open.load(Ordering::Acquire));
        player.seek(Tick::from_audio_frames(10 * SEC));
        wait("the flush was done while closed", || !player.shared.flush.load(Ordering::Acquire));
        assert!(!ctl.open.load(Ordering::Acquire), "a seek opened the device");
    }

    /// t2383: a device that does not open at Play says so (the bell takes it), the clock stands with
    /// no device, and the next Play tries again with the ring intact.
    #[test]
    fn t2383_an_open_error_at_play_is_reported_and_retried() {
        let dev = Double::default();
        dev.fail.store(1, Ordering::Release);
        let (player, out) = player_with(dev, Duration::from_millis(30));
        let ctl = out.ctl();
        let head = player.transport.playhead_frames();
        player.play();
        let mut err = None;
        wait("the open's error was reported", || {
            err = out.take_error();
            err.is_some()
        });
        assert!(err.unwrap().contains("no device here"));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(player.transport.playhead_frames(), head, "the clock ran with no device");
        player.pause();
        player.play();
        wait("the next Play opened the device", || ctl.open.load(Ordering::Acquire));
        wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 10);
    }

    /// t2384: the first sound after the open is the start's first frame: before it only silence
    /// (time stood), from it the engine's frames byte for byte; the callback allocates nothing.
    #[test]
    fn t2384_the_first_sound_after_the_open_is_the_starts_first_frame() {
        let dev = Double::default();
        let (player, out) = player_with(dev.clone(), Duration::from_millis(30));
        let at = 5 * SEC + 333;
        player.seek(Tick::from_audio_frames(at));
        wait("the seek was flushed", || !player.shared.flush.load(Ordering::Acquire));
        player.play();
        let head = player.transport.playhead_frames();
        wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 2);
        player.pause();
        drop(out);
        first_sound_is_the_start(&dev, &player);
        assert_eq!(dev.allocs.load(Ordering::Relaxed), 0, "the callback allocated");
    }

    /// What the device heard begins with the start's frames (after the kernel's priming), and the
    /// callback allocated nothing.
    fn first_sound_is_the_start(dev: &Double, player: &kt_engine::Player) {
        let heard = dev.heard.lock().unwrap().clone();
        let r = kt_engine::AudioRenderer::new(&project());
        let mut f = kt_engine::DirectFetcher::new(None);
        f.add_source(MediaId(1), source());
        let n = 8192usize;
        let mut want = vec![0f32; n * 2];
        r.render_frames(&mut f, player.transport.last_seek_frames(), &mut want);
        let k = heard.iter().position(|v| *v != 0.0).expect("the device sounded");
        let j = want.iter().position(|v| *v != 0.0).unwrap();
        assert_eq!((k % 2, j % 2), (0, 0));
        // the varispeed kernel primes on the first frame and hands out from the next (t284: the
        // two frames of interpolation priming); nothing else stands between the ring and the device
        let from = (0..=1).find(|m| heard[k..k + 4096 * 2] == want[j + m * 2..j + m * 2 + 4096 * 2]);
        assert!(
            from.is_some(),
            "the first sound is not the start's frames: {:?} against {:?}",
            &heard[k..k + 6],
            &want[j..j + 6]
        );
        assert_eq!(dev.allocs.load(Ordering::Relaxed), 0, "the callback allocated");
    }

    fn pausing() -> Double {
        let dev = Double::default();
        dev.pause.store(PAUSES, Ordering::Release);
        dev
    }

    /// Play, run the clock a tenth of a second, pause.
    fn play_a_little(player: &kt_engine::Player) {
        player.play();
        let head = player.transport.playhead_frames();
        wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 10);
        player.pause();
    }

    /// t2642 (play-start-and-prefetch D6): at rest a device that can pause is paused, not closed; the
    /// output thread then stands, and the next Play resumes it without an open and the clock runs.
    #[test]
    fn t2642_the_device_pauses_at_rest_and_resumes_on_play() {
        let rest = Duration::from_millis(100);
        let (player, out) = player_with(pausing(), rest);
        let ctl = out.ctl();
        player.play();
        wait("Play opened the device", || ctl.open.load(Ordering::Acquire));
        player.pause();
        wait("the device paused at rest", || ctl.paused.load(Ordering::Acquire));
        assert!(!ctl.open.load(Ordering::Acquire), "a paused device counted as open");
        // `paused` is set by the pass that checked the callbacks stood; after it the thread has no clock
        assert!(parked(&out, Duration::from_millis(500)), "the output thread wakes with the device paused");
        let calls = ctl.callbacks.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(ctl.callbacks.load(Ordering::Relaxed), calls, "a paused device calls back");
        for round in 1..=2u64 {
            play_a_little(&player);
            assert_eq!(ctl.resumes.load(Ordering::Relaxed), round, "Play did not resume the paused device");
            wait("the device paused again", || ctl.paused.load(Ordering::Acquire));
        }
        assert_eq!(ctl.opens.load(Ordering::Relaxed), 1, "Play opened the device again");
        assert!(out.take_error().is_none());
    }

    /// t2643: a backend whose pause leaves the callbacks running is closed after the check, as a
    /// device that cannot pause is at once; the ring comes back and the next Play opens again.
    #[test]
    fn t2643_a_pause_that_keeps_calling_back_is_a_close() {
        for mode in [LYING, NO_PAUSE] {
            let dev = Double::default();
            dev.pause.store(mode, Ordering::Release);
            let (player, out) = player_with(dev.clone(), Duration::from_millis(50));
            let ctl = out.ctl();
            play_a_little(&player);
            wait("the device closed", || ctl.closes.load(Ordering::Acquire) == 1);
            assert!(!ctl.paused.load(Ordering::Acquire) && !ctl.open.load(Ordering::Acquire));
            assert!(parked(&out, Duration::from_millis(300)), "the output thread wakes after the close (mode {mode})");
            play_a_little(&player);
            assert_eq!(ctl.opens.load(Ordering::Relaxed), 2, "the next Play did not open again (mode {mode})");
            assert_eq!(ctl.resumes.load(Ordering::Relaxed), 0);
        }
    }

    /// t2644 (D3): a seek while the device is paused is drained by a short resume, without Play; the
    /// device pauses again, and the next Play's first sound is the start's first frame.
    #[test]
    fn t2644_a_seek_while_paused_is_drained_and_the_start_is_whole() {
        let dev = pausing();
        let (player, out) = player_with(dev.clone(), Duration::from_millis(30));
        let ctl = out.ctl();
        play_a_little(&player);
        wait("the device paused at rest", || ctl.paused.load(Ordering::Acquire));
        player.seek(Tick::from_audio_frames(7 * SEC + 111));
        wait("the seek's flush was drained", || !player.shared.flush.load(Ordering::Acquire));
        wait("the device paused again", || ctl.paused.load(Ordering::Acquire) && !ctl.open.load(Ordering::Acquire));
        assert!(!player.transport.is_playing());
        dev.heard.lock().unwrap().clear();
        player.play();
        let head = player.transport.playhead_frames();
        wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 2);
        player.pause();
        assert_eq!(ctl.opens.load(Ordering::Relaxed), 1);
        first_sound_is_the_start(&dev, &player);
        // a seek inside the pause's check window is drained too, once the check is over
        play_a_little(&player);
        wait("the pause began", || !ctl.open.load(Ordering::Acquire));
        player.seek(Tick::from_audio_frames(3 * SEC + 7));
        wait("the seek during the check was drained", || !player.shared.flush.load(Ordering::Acquire));
        dev.heard.lock().unwrap().clear();
        player.play();
        let head = player.transport.playhead_frames();
        wait("the clock runs", || player.transport.playhead_frames() > head + SEC / 2);
        player.pause();
        assert_eq!(ctl.opens.load(Ordering::Relaxed), 1);
        drop(out);
        first_sound_is_the_start(&dev, &player);
    }
}
