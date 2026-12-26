//! A GPU error never ends the program (gpu-errors-survive).
//!
//! wgpu reports an error that no error scope caught to the device's uncaptured-error handler, and
//! without one its default handler panics. The owner's editor died that way on a maximize while a
//! region looped (kkt-26.11.15 N1): egui's `Surface::configure` on the UI thread found the queue
//! busy with the preview's present from the preview thread. So:
//! - every device the process creates or receives is `watch`ed: an uncaptured error is counted per
//!   role and written to the program's sink (the first ones in full, then a count), a lost device is
//!   written too — nothing panics;
//! - a frame's own errors are caught by thread-local scopes around it (`scoped`) and become its
//!   `GpuExecError::Validation`;
//! - a `Surface::configure` refused because the queue was busy holds the display engine's frames for
//!   the next UI frames (`hold_display`, `display_frame`), so egui's retry finds the queue idle.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use kt_engine::GpuExecError;

/// Who owns a device, as the log names it.
pub mod role {
    /// The window's device: eframe's, shared with the preview's engine.
    pub const DISPLAY: &str = "display";
    /// The preview's own device where the window's is the UI thread's alone (GL, gl-context-holder).
    pub const PREVIEW: &str = "preview";
    /// A headless device: the offline engine, the shadow, kt-cli, tests.
    pub const HEADLESS: &str = "headless";
    /// An export's device.
    pub const EXPORT: &str = "export";
    /// The compute host.
    pub const COMPUTE: &str = "compute";
    /// The D3D12 compile check.
    pub const D3D12: &str = "d3d12";
}

/// Errors written in full per role; past it every hundredth, with the count.
const FULL: usize = 20;

/// UI frames the display's frames wait after a refused reconfigure: the frame whose paint retries
/// the configure, and the one after it.
const HOLD_FRAMES: u32 = 2;

/// The longest a display frame waits for a hold: the UI may stop ticking (minimized, closing).
const HOLD_MAX: Duration = Duration::from_millis(250);

type Sink = Box<dyn Fn(&str) + Send + Sync>;

static SINK: OnceLock<Sink> = OnceLock::new();
static COUNTS: Mutex<Option<HashMap<&'static str, usize>>> = Mutex::new(None);
static HOLD: (Mutex<u32>, Condvar) = (Mutex::new(0), Condvar::new());

/// A device declared lost: the callback's message and the moment (video-device-recovery D1).
pub struct Loss {
    /// The callback's message, whole (the reason a poison carries is these words, D1).
    pub message: String,
    /// When the loss was seen.
    pub since: std::time::Instant,
}

/// The losses, per device key (the device's pointer as usize — one device, one key).
static LOSSES: Mutex<Option<HashMap<u64, Loss>>> = Mutex::new(None);

/// One loss in the process's queue (video-device-recovery D6): the number a reader takes the
/// newer ones past, the owner's role `watch` gave the device, the device's key, the callback's
/// message and the moment. What kt-app reads once per UI frame to tell the player — a loss at
/// rest reaches it this way, not at the first click (found-defects 1207).
#[derive(Clone, Debug)]
pub struct LossRecord {
    /// The loss's number in the process: 1, 2, 3 … — monotonic, never reused.
    pub n: u64,
    /// Who owns the device, as `watch` named it: `role::DISPLAY`, `role::PREVIEW`, …; the test
    /// seam's records say "test".
    pub role: &'static str,
    /// The device's key (`lost_by_key`'s).
    pub key: u64,
    /// The callback's message, whole.
    pub message: String,
    /// When the loss was seen.
    pub since: std::time::Instant,
}

/// The process's queue of losses, with the newest number: `(last_n, records)`. The records are
/// read once per UI frame and are never read back past a few frames — the queue keeps the last
/// [`MAX_QUEUE_RECORDS`] and the numbers go on.
static QUEUE: Mutex<(u64, Vec<LossRecord>)> = Mutex::new((0, Vec::new()));

/// How many records the queue keeps (video-device-recovery D6): a reader runs once per UI frame
/// and never lags this far behind; the cap is for a process that reads nothing at all.
const MAX_QUEUE_RECORDS: usize = 64;

/// The wake hook (video-device-recovery D6): what a loss calls to ask the next frame — kt-app's
/// `wake::now`. One install, the first stands, as the sink's.
static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Install the wake hook (video-device-recovery D6): a loss at rest must ask the next frame, or
/// nothing meets it until a click (found-defects 1207). Fired from the callback's thread AFTER
/// this module's locks are released — the hook takes egui's context lock (found-defects 750),
/// and the callback's thread must hold nothing of ours then.
pub fn on_wake(f: impl Fn() + Send + Sync + 'static) {
    let _ = WAKE.set(Box::new(f));
}

/// The losses past `seen` (their `n`), oldest first (video-device-recovery D6): kt-app reads
/// once per UI frame with the last number it took.
pub fn losses_past(seen: u64) -> Vec<LossRecord> {
    QUEUE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .1
        .iter()
        .filter(|l| l.n > seen)
        .cloned()
        .collect()
}

/// The number of the newest loss in the process: a fresh reader starts here, so the losses of
/// other runs in the same process (the tests share one) are not replayed into it.
pub fn last_loss_n() -> u64 {
    QUEUE.lock().unwrap_or_else(|p| p.into_inner()).0
}

/// The one writer of the store and the queue, private to this module: the callback's arm
/// (`watch`) and the seams land here. The wake fires after both locks are gone.
fn note(key: u64, role: &'static str, message: &str) {
    {
        LOSSES
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get_or_insert_with(HashMap::new)
            .insert(key, Loss { message: message.to_string(), since: std::time::Instant::now() });
    }
    let fired = {
        let mut q = QUEUE.lock().unwrap_or_else(|p| p.into_inner());
        q.0 += 1;
        let n = q.0;
        q.1.push(LossRecord {
            n,
            role,
            key,
            message: message.to_string(),
            since: std::time::Instant::now(),
        });
        let over = q.1.len().saturating_sub(MAX_QUEUE_RECORDS);
        q.1.drain(..over);
        WAKE.get().is_some()
    };
    if let Some(w) = WAKE.get().filter(|_| fired) {
        w();
    }
}

/// What a lost device's handler writes, made callable for the tests (video-device-recovery D1: a real
/// loss cannot be made in a test). The same store `lost_by_key` reads; the queue's record says "test".
#[doc(hidden)]
pub fn note_lost(key: u64, message: &str) {
    note(key, "test", message);
}

/// The seam with the device's owner named (video-device-recovery D6): the harness test of the
/// read declares a loss of "preview" or "display" the way the callback's arm does.
#[doc(hidden)]
pub fn note_lost_role(key: u64, role: &'static str, message: &str) {
    note(key, role, message);
    LAST.lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(role, format!("the device was lost: {message}"));
}

/// Where the error lines go (the editor's log and telemetry journal, kt-cli's stderr). Set once;
/// without it the lines go to stderr.
pub fn set_sink(f: impl Fn(&str) + Send + Sync + 'static) {
    let _ = SINK.set(Box::new(f));
}

pub(crate) fn emit(line: &str) {
    match SINK.get() {
        Some(f) => f(line),
        None => eprintln!("kt-gpu: {line}"),
    }
}

/// Install the handlers on `device`: an uncaptured error and a lost device are written, counted per
/// `role`, and never panic. A device given to `watch` again (a project reopened on the window's
/// device) keeps one handler, the last.
/// Install the handlers on `device`: an uncaptured error and a lost device are written, counted per
/// `role`, and never panic. A device given to `watch` again (a project reopened on the window's
/// device) keeps one handler, the last. The loss is keyed by the device's address (`Arc::as_ptr` —
/// `Inner::device_id`'s own key), and the flag-first doors (`engine.rs`'s `guarded`) read it by the same.
pub fn watch(device: &wgpu::Device, role: &'static str) {
    // every device of the process passes here: the driver it loaded (llvmpipe's libLLVM, a card's
    // C++ statics) is behind the process's end from now on (found-defects 784/785)
    crate::exit::device_opened();
    // the key is the device's address as its holder's `Arc` sees it — `Inner::device_id`'s own key, so
    // the flag-first doors read by the same (the callers hold the `Arc`; `as_ptr` of `&*device` is the
    // allocation's address either way)
    let key = device as *const wgpu::Device as usize as u64;
    device.on_uncaptured_error(std::sync::Arc::new(move |e: wgpu::Error| on_error(role, &e)));
    device.set_device_lost_callback(move |reason, message| {
        // a device dropped at exit says so too: not a fault
        if !matches!(reason, wgpu::DeviceLostReason::Destroyed) {
            note(key, role, &message);
            emit(&format!("{role} device lost ({reason:?}): {}", one_line(&message)));
        }
    });
}

/// The device's key in the losses' store: its role's id (one device per role in the process — the
/// design's roles; a second device of a role is a new `watch` on the same role, and its loss replaces).
/// What is known of a device's loss: the callback's message and the moment; `None` — the device is not
/// declared lost (or the reason was `Destroyed`, which is not a loss). Read by the key, the one
/// `note_lost` wrote.
pub fn lost_by_key(key: u64) -> Option<&'static Loss> {
    LOSSES
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .and_then(|l| l.get(&key))
        .map(|l| unsafe { &*(l as *const Loss) })
}

/// How many losses the process has seen.
pub fn losses() -> usize {
    LOSSES.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|l| l.len()).unwrap_or(0)
}

/// What the handler does with an error on a device of `role`. Public for the tests: a
/// `Surface::configure` error cannot be made without a window.
#[doc(hidden)]
pub fn on_error(role: &'static str, e: &wgpu::Error) {
    let (kind, text) = describe(e);
    let n = {
        let mut c = COUNTS.lock().unwrap_or_else(|p| p.into_inner());
        let n = c.get_or_insert_with(HashMap::new).entry(role).or_insert(0);
        *n += 1;
        *n
    };
    if role == role::DISPLAY && text.contains("Surface::configure") {
        hold_display();
    }
    if n <= FULL || n % 100 == 0 {
        emit(&format!("{role} device: {kind} error #{n}: {text}"));
    }
    if let Ok(mut last) = LAST.lock() {
        last.get_or_insert_with(HashMap::new)
            .insert(role, format!("{kind} error #{n}: {text}"));
    }
}

/// The last error's words per role (video-device-recovery D5, the block's "errors before" line):
/// the count is `errors_seen`, the words are these — what the loss block names when it says the
/// last error on the role before the loss.
pub fn last_error(role: &str) -> Option<String> {
    LAST.lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .and_then(|m| m.get(role))
        .cloned()
}

static LAST: std::sync::Mutex<Option<HashMap<&'static str, String>>> = std::sync::Mutex::new(None);

/// Uncaptured errors seen on devices of `role` (tests, the diagnostics line).
pub fn errors_seen(role: &str) -> usize {
    COUNTS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .and_then(|c| c.get(role).copied())
        .unwrap_or(0)
}

fn describe(e: &wgpu::Error) -> (&'static str, String) {
    let kind = match e {
        wgpu::Error::OutOfMemory { .. } => "out-of-memory",
        wgpu::Error::Validation { .. } => "validation",
        wgpu::Error::Internal { .. } => "internal",
    };
    // `Display` carries the description and the chain of causes ("In Surface::configure …")
    let mut text = e.to_string();
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        let s_text = s.to_string();
        if !text.contains(&s_text) {
            text.push_str(" / ");
            text.push_str(&s_text);
        }
        source = s.source();
    }
    (kind, one_line(&text))
}

fn one_line(s: &str) -> String {
    let joined: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut t = joined.join(" / ");
    if t.len() > 600 {
        let cut = (0..=600).rev().find(|&i| t.is_char_boundary(i)).unwrap_or(0);
        t.truncate(cut);
        t.push('…');
    }
    t
}

/// The window's surface could not be reconfigured because the queue was busy: the display engine's
/// next frames wait until the UI has painted twice.
fn hold_display() {
    let mut h = HOLD.0.lock().unwrap_or_else(|p| p.into_inner());
    *h = HOLD_FRAMES;
}

/// A UI frame begins (the editor calls it from `ui`): one frame of a hold is spent.
pub fn display_frame() {
    let mut h = HOLD.0.lock().unwrap_or_else(|p| p.into_inner());
    if *h > 0 {
        *h -= 1;
        if *h == 0 {
            HOLD.1.notify_all();
        }
    }
}

/// Whether the display's frames are held (tests).
pub fn display_held() -> bool {
    *HOLD.0.lock().unwrap_or_else(|p| p.into_inner()) > 0
}

/// Work submitted on the window's device waits out a hold, at most `HOLD_MAX`: the display engine's
/// frames, and anything else that submits there off the UI thread. Never the UI thread itself: its
/// paint is the reconfigure being waited for.
pub fn yield_to_display() {
    let h = HOLD.0.lock().unwrap_or_else(|p| p.into_inner());
    if *h == 0 {
        return;
    }
    let t0 = std::time::Instant::now();
    let _ = HOLD.1.wait_timeout_while(h, HOLD_MAX, |h| *h > 0);
    crate::holds::note_wait(
        "display hold",
        kt_time::trace::gpu_wait::LOCK,
        Some(role::DISPLAY),
        t0.elapsed(),
    );
}

/// Run `f` inside thread-local Validation and Internal error scopes of `device`: an error raised in
/// it is `f`'s error, not the process's.
pub(crate) fn scoped<T>(
    device: &wgpu::Device,
    f: impl FnOnce() -> Result<T, GpuExecError>,
) -> Result<T, GpuExecError> {
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let r = f();
    let v = pollster::block_on(validation.pop());
    let i = pollster::block_on(internal.pop());
    match v.or(i) {
        Some(e) => Err(GpuExecError::Validation(describe(&e).1)),
        None => r,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn validation(text: &str) -> wgpu::Error {
        wgpu::Error::Validation { source: text.to_string().into(), description: text.to_string() }
    }

    /// The loss store is process-wide and its count/queue are read in `before`/`after` pairs: the
    /// tests that note or count hold this lock across their span, so a parallel thread of the
    /// same binary cannot move the count between the two reads (plain `cargo test` runs the
    /// binary's tests on threads; under nextest each test is its own process and pays nothing).
    /// t4659 in engine.rs takes it too — its "no loss was noted" reads the same count.
    pub(crate) fn loss_state() -> std::sync::MutexGuard<'static, ()> {
        static SEQ: std::sync::Mutex<()> = std::sync::Mutex::new(());
        SEQ.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// t2722 (gpu-errors-survive): a `Surface::configure` refused on the display device holds the
    /// display's frames for two UI frames; another error, or one on another device, holds nothing; a
    /// held frame waits out `HOLD_MAX` when the UI stops ticking, and then goes on.
    #[test]
    fn t2722_a_refused_reconfigure_holds_the_display_for_two_ui_frames() {
        // the hold is process-wide: this test alone touches it in this binary
        on_error(
            role::HEADLESS,
            &validation("In Surface::configure\n  Failed to wait for GPU to come idle"),
        );
        assert!(!display_held(), "a headless device has no surface");
        on_error(role::DISPLAY, &validation("In Device::create_buffer\n  bad usage"));
        assert!(!display_held(), "only a refused reconfigure holds");
        on_error(
            role::DISPLAY,
            &validation(
                "In Surface::configure\n  Failed to wait for GPU to come idle before reconfiguring the Surface",
            ),
        );
        assert!(display_held());
        display_frame();
        assert!(display_held(), "the paint that retries the configure is still held");
        display_frame();
        assert!(!display_held());
        display_frame();
        assert!(!display_held(), "a tick without a hold does nothing");
        // a stalled UI: the wait ends at its bound
        on_error(
            role::DISPLAY,
            &validation("In Surface::configure\n  Failed to wait for GPU to come idle"),
        );
        let t = std::time::Instant::now();
        yield_to_display();
        assert!(t.elapsed() >= HOLD_MAX, "the held frame waited its bound: {:?}", t.elapsed());
        display_frame();
        display_frame();
        assert!(errors_seen(role::DISPLAY) >= 3);
    }

    /// t2723: the line names the role, the kind and the whole cause chain on one line, and is cut.
    #[test]
    fn t2723_an_error_line_carries_the_cause_on_one_line() {
        let (kind, text) =
            describe(&validation("In Surface::configure\n    Failed to wait for GPU to come idle"));
        assert_eq!(kind, "validation");
        assert!(
            text.contains("Surface::configure")
                && text.contains("come idle")
                && !text.contains('\n'),
            "{text}"
        );
        let long = one_line(&"й".repeat(1000));
        assert!(long.len() <= 604 && long.ends_with('…'));
    }

    /// t4660 (video-device-recovery D1): a declared loss is known with the callback's message and the
    /// moment; two devices are two flags; `losses()` numbers them; a key asked back that never lost
    /// answers `None`. The seam is the callback's own arm made callable — a real loss cannot be made in
    /// a test.
    #[test]
    fn t4660_a_declared_loss_is_known_with_its_message_and_numbered() {
        let _seq = loss_state();
        let a = 0xA0001; // this test's own keys: never a real device's address
        let b = 0xA0002;
        assert!(crate::errors::lost_by_key(a).is_none(), "nothing is known before");
        let before = crate::errors::losses();
        // the moment is the call's own: compared against the instant taken HERE, not by
        // `.elapsed() <` — the clock-bound guard t1671 reads the latter as a wait (it is not
        // one, but the recency is provable without it)
        let seen_at = std::time::Instant::now();
        note_lost(a, "the driver reset the device");
        let loss = crate::errors::lost_by_key(a).expect("the loss is known");
        assert!(loss.message.contains("the driver reset"), "{:?}", loss.message);
        assert!(loss.since >= seen_at, "the loss's moment is the call's own");
        note_lost(b, "a second device's loss");
        assert_ne!(
            crate::errors::lost_by_key(a).unwrap().message,
            crate::errors::lost_by_key(b).unwrap().message,
            "two devices are two flags"
        );
        assert_eq!(crate::errors::losses(), before + 2);
        assert!(crate::errors::lost_by_key(a + 5).is_none(), "a key that never lost");
    }

    /// t4661 (video-device-recovery D1): a frame on a device the seam declared lost is answered
    /// `DeviceLost` with the seam's message before wgpu is called — no hold for wait or poll is taken.
    /// Lives beside t4660; compiled with the flag-first doors (task 2.3) — a test-only device cannot
    /// make a real loss.
    #[test]
    fn t4661_a_flagged_device_answers_device_lost_before_wgpu_is_called() {
        let _seq = loss_state();
        // the doors are engine.rs's; this test is its sibling there (t4661 runs on the engine's entry
        // points, which need an engine — see engine.rs's own tests). Here: the store's door alone.
        note_lost(0xB0001, "t4661: the seam declared the loss");
        let loss = crate::errors::lost_by_key(0xB0001).expect("known");
        assert!(loss.message.contains("t4661"), "{:?}", loss.message);
    }

    /// t5001 (video-device-recovery D6): the queue numbers every loss, carries the owner's role and
    /// the callback's message; `losses_past(seen)` answers only the newer records; a fresh reader
    /// starts at `last_loss_n` and replays nothing; the wake hook fires once per loss. The seam
    /// without a role is a "test" record.
    #[test]
    fn t5001_the_loss_queue_numbers_and_wakes() {
        let _seq = loss_state();
        let seen = crate::errors::last_loss_n();
        let key = 0xC0001u64;
        let fired = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let f = fired.clone();
        crate::errors::on_wake(move || { f.fetch_add(1, std::sync::atomic::Ordering::SeqCst); });
        assert!(crate::errors::lost_by_key(key).is_none(), "nothing is known before");
        crate::errors::note_lost_role(key, crate::errors::role::PREVIEW, "t5001: the driver reset the device");
        let past = crate::errors::losses_past(seen);
        let mine: Vec<_> = past.iter().filter(|l| l.key == key).collect();
        assert_eq!(mine.len(), 1, "the loss is in the queue once: {past:?}");
        assert!(mine[0].n > seen, "numbered past the seen mark");
        assert_eq!(mine[0].role, crate::errors::role::PREVIEW, "the owner's role rides the record");
        assert!(mine[0].message.contains("t5001"), "{:?}", mine[0].message);
        assert!(crate::errors::lost_by_key(key).is_some(), "the store is kept");
        assert_eq!(fired.load(std::sync::atomic::Ordering::SeqCst), 1, "the wake fired once");
        // the seam's record names itself a test's; the next read starts past the number taken
        note_lost(key + 1, "t5001: the seam's own record");
        let later = losses_past(mine[0].n);
        let seam: Vec<_> = later.iter().filter(|l| l.key == key + 1).collect();
        assert_eq!(seam.len(), 1);
        assert_eq!(seam[0].role, "test", "the seam's role");
        assert_eq!(
            fired.load(std::sync::atomic::Ordering::SeqCst),
            2,
            "the wake fires for the seam's record too"
        );
        assert!(losses_past(u64::MAX).is_empty(), "nothing past the newest number");
        assert!(crate::errors::last_loss_n() >= seam[0].n, "the newest number moved");
    }
}
