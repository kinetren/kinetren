//! The COM apartment of a thread of ours that calls a library's COM code (Windows; found-defects 1216).
//!
//! cpal 0.16.0 initializes COM on a thread at the thread's first call — a single-threaded apartment
//! (`CoInitializeEx(COINIT_APARTMENTTHREADED)`, `host/wasapi/com.rs:9-31`) — and tears it down at the thread's end
//! (`CoUninitialize` in the thread-local's `Drop`, for `S_OK` and `S_FALSE` alike; at `RPC_E_CHANGED_MODE` never).
//! Its device enumerator is a static of the whole process, made once, in the apartment of the first thread that
//! asks (`device.rs:826-846`); every later thread uses it with no apartment at all, because the closure that would
//! initialize COM ran for the first one. On that seam a test of ours died twice on the CI runner — `0xc0000005`,
//! and nothing in the log that says where (found-defects 860).
//!
//! So the thread joins the multithreaded apartment first ([`join`]) and never leaves it. By reading it takes both
//! candidates of row 1216: cpal's own call answers `RPC_E_CHANGED_MODE` — an error it keeps, so its `Drop` calls no
//! `CoUninitialize` while the enumerator is alive; and each thread that asks the static has an apartment when it
//! does. The proof of the death's end is the CI's alone: under wine the same sequence is green with and without it.
//!
//! And the apartment has an **anchor** ([`anchor`]): one thread of the process joins it before the first thread of
//! ours does and parks until the process ends. The documentation of COM defines a multithreaded apartment by its
//! threads ("consist of one or more threads"; "zero or one multithreaded apartment" in a process) and demands that
//! every successful `CoInitializeEx` be paired with `CoUninitialize`; of a thread that ends without the pairing it
//! says nothing, so it does not promise that the apartment outlives its last initializing thread. The enumerator is
//! a static of the process, and its apartment is made to be one too: with the anchor the first thread's end takes
//! nothing away, whatever the platform does at a thread's end. While the anchor stands, even a thread of the
//! process with no apartment of its own is in the implicit one (MS Learn, `APTTYPEQUALIFIER_IMPLICIT_MTA`).
//!
//! Nothing of cpal needs the single-threaded apartment on that thread. It asks for it to have COM initialized
//! "when in doubt" (`device.rs:538-540`, `:661-663`; for `CoTaskMemFree` at `:369-371`, `:483-484`), then only
//! calls the interfaces of WASAPI. Its callbacks run on a thread of cpal's own that never initializes COM (`stream.rs` has
//! no call of `com_initialized`): `Start`, `Stop`, `GetCurrentPadding`, `GetBuffer`, `ReleaseBuffer` and the clock
//! are called from a thread with no apartment there, on every machine. What changes on a machine with a working
//! device is where the enumerator and the audio client are made — the multithreaded apartment instead of the
//! single-threaded one — and that cpal tears nothing down at the thread's end.
//!
//! The FFI is by hand, as in [`crate::fault`]: no dependency. On the other systems nothing of this compiles.

use core::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Condvar, Mutex, Once, OnceLock};

/// `COINIT_MULTITHREADED`.
const MULTITHREADED: u32 = 0;
/// `S_FALSE`.
const S_FALSE: i32 = 1;
/// `RPC_E_CHANGED_MODE`: the thread has an apartment of another mode, and it is not changed.
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

/// What a call of `CoInitializeEx` for the multithreaded apartment answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// `S_OK`: the thread joined the apartment.
    First,
    /// `S_FALSE`: the thread was in the apartment already.
    Again,
    /// `RPC_E_CHANGED_MODE`: the thread has a single-threaded apartment — COM was initialized on it before — and
    /// keeps it. Nothing is torn down by [`join`].
    Kept,
    /// Anything else, the HRESULT as it came. The caller says it and goes on as it would have.
    Other(i32),
}

impl Joined {
    fn of(answered: i32) -> Joined {
        match answered {
            0 => Joined::First,
            S_FALSE => Joined::Again,
            RPC_E_CHANGED_MODE => Joined::Kept,
            _ => Joined::Other(answered),
        }
    }

    /// The HRESULT of the answer, for a trace.
    pub fn code(self) -> i32 {
        match self {
            Joined::First => 0,
            Joined::Again => S_FALSE,
            Joined::Kept => RPC_E_CHANGED_MODE,
            Joined::Other(hr) => hr,
        }
    }

    /// The answer as one number for a trace: 1 — [`Joined::First`], 2 — [`Joined::Again`], 3 —
    /// [`Joined::Kept`], else the failing HRESULT's 32 bits. 0 is left to "none".
    pub fn said(self) -> u64 {
        match self {
            Joined::First => 1,
            Joined::Again => 2,
            Joined::Kept => 3,
            other => other.code() as u32 as u64,
        }
    }
}

/// Joins the multithreaded apartment. The call is paired with no `CoUninitialize`, on purpose: the pairing must
/// not happen at the thread's end, with the enumerator alive, and it would be cpal's (the module). A thread of
/// the program is not made to leave an apartment before the end anywhere else either: winit initializes OLE on
/// the thread of the window and never undoes it (`platform_impl/windows/window.rs`, `OleInitialize`).
///
/// The first call of the process makes the anchor first and waits, bounded, until its thread answered (the
/// module): the apartment stands before the first thread of ours joins it. A later call reads one atomic — when
/// the anchor answered; while it has not (up to [`ANCHOR_WAIT`]), it waits beside the first one.
pub fn join() -> Joined {
    anchor_made();
    join_this_thread()
}

/// The process's anchor of the apartment: a thread that joined it and parks until the process ends (the module).
/// What its call answered; `None` until its thread answered, and when it could not be started.
pub fn anchor() -> Option<Joined> {
    match ANCHORED.load(Ordering::Acquire) {
        WAITING | NOT_MADE => None,
        answered => Some(Joined::of(answered)),
    }
}

/// [`ANCHORED`] before the anchor's thread answered, and when it could not be started.
const WAITING: i32 = i32::MIN;
const NOT_MADE: i32 = i32::MIN + 1;
/// The anchor's answer, for every later call: [`WAITING`], [`NOT_MADE`], or the HRESULT of its call.
static ANCHORED: AtomicI32 = AtomicI32::new(WAITING);
/// The anchor's thread was started — once in a process.
static MADE: Once = Once::new();
/// The anchor's thread, for the expiry of the first wait: if it has ended without answering, no answer will ever
/// come, and no later `join()` must wait its [`ANCHOR_WAIT`] again.
static ANCHOR_THREAD: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
/// The anchor's answer as [`Joined`], and what wakes the first join for it.
static ANSWER: Mutex<Option<Option<Joined>>> = Mutex::new(None);
static ANSWERED: Condvar = Condvar::new();
/// How long the first join waits for the anchor's thread; past it the thread joins without waiting more.
const ANCHOR_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
/// Where the anchor's thread parks for the process's life: nobody notifies it.
static STILL: OnceLock<(Mutex<()>, Condvar)> = OnceLock::new();

/// Makes the anchor once and waits, bounded by [`ANCHOR_WAIT`], until its thread answered.
fn anchor_made() -> Option<Joined> {
    MADE.call_once(|| {
        // "com-anchor" is a literal on both lines — the thread's name and its actor's — because t4117 reads the sources
        match std::thread::Builder::new().name("com-anchor".into()).spawn(|| {
            let me = crate::rest::Actor::new("com-anchor");
            anchor_answered(Some(join_this_thread()));
            let still = STILL.get_or_init(|| (Mutex::new(()), Condvar::new()));
            loop {
                let parked = still.0.lock().unwrap_or_else(|p| p.into_inner());
                drop(me.park_wait(&still.1, parked));
            }
        }) {
            Ok(handle) => *ANCHOR_THREAD.lock().unwrap_or_else(|p| p.into_inner()) = Some(handle),
            Err(_) => anchor_answered(None),
        }
    });
    let mut answer = ANSWER.lock().unwrap_or_else(|p| p.into_inner());
    if answer.is_none() {
        // a single `wait_timeout` can wake without the answer and without the wait having run out (the review's W3):
        // the loop waits again in that case, so `None` is returned only after the whole [`ANCHOR_WAIT`]
        let mut timed_out = false;
        while answer.is_none() && !timed_out {
            let (got, waited) =
                ANSWERED.wait_timeout(answer, ANCHOR_WAIT).unwrap_or_else(|p| p.into_inner());
            answer = got;
            timed_out = waited.timed_out();
        }
        // the wait ran out and the thread ended without answering: no answer will ever come — say `None` once, so
        // no later `join()` waits its [`ANCHOR_WAIT`] again (the review's B1)
        if timed_out
            && answer.is_none()
            && ANCHOR_THREAD
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|h| h.is_finished())
        {
            anchor_answered(None);
            *answer = Some(None);
        }
    }
    (*answer).flatten()
}

/// The anchor's answer, kept for every later call.
fn anchor_answered(kind: Option<Joined>) {
    *ANSWER.lock().unwrap_or_else(|p| p.into_inner()) = Some(kind);
    ANCHORED.store(kind.map_or(NOT_MADE, Joined::code), Ordering::Release);
    ANSWERED.notify_all();
}

/// `CoInitializeEx(None, COINIT_MULTITHREADED)` on the calling thread.
fn join_this_thread() -> Joined {
    // SAFETY: no reserved parameter; the flags of the multithreaded apartment only.
    let answered = unsafe { CoInitializeEx(core::ptr::null_mut(), MULTITHREADED) };
    Joined::of(answered)
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
    /// The module never calls it (the module); a test pairs what it initialized itself.
    #[cfg(test)]
    fn CoUninitialize();
}

#[cfg(test)]
mod tests {
    use super::{CoInitializeEx, CoUninitialize, Joined, RPC_E_CHANGED_MODE, anchor, join};
    use core::ffi::c_void;

    /// The anchor's thread and actor (rest-is-said: a thread of the program says its rest).
    const ANCHOR: &str = "com-anchor";
    /// `COINIT_APARTMENTTHREADED`: what cpal asks at its first call on a thread (`host/wasapi/com.rs:17`).
    const APARTMENTTHREADED: u32 = 2;
    const S_OK: i32 = 0;
    /// `APTTYPE_STA`, `APTTYPE_MTA`: the first single-threaded apartment of a process is its main one,
    /// `APTTYPE_MAINSTA`; `APTTYPEQUALIFIER_NONE`.
    const STA: i32 = 0;
    const MAINSTA: i32 = 3;
    const MTA: i32 = 1;
    const NONE: i32 = 0;
    /// `APTTYPEQUALIFIER_IMPLICIT_MTA`: the thread initialized no apartment of its own, and the process has one.
    const IMPLICIT: i32 = 1;

    /// A single-threaded apartment of this thread's own: the process's first or a later one.
    fn sta(answer: Result<(i32, i32), i32>) -> bool {
        matches!(answer, Ok((STA | MAINSTA, NONE)))
    }

    /// What COM says of this thread's apartment: its type and the qualifier beside it, or the HRESULT of its
    /// refusal. A thread with no apartment of its own is not `MTA` with no qualifier: Windows refuses while the
    /// process has no multithreaded apartment (`CO_E_NOTINITIALIZED`), and names the implicit one once it has;
    /// wine names the implicit apartment of every thread with none.
    fn apartment() -> Result<(i32, i32), i32> {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut c_void;
            fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        }
        let combase: Vec<u16> = "combase.dll\0".encode_utf16().collect();
        // SAFETY: combase is loaded with ole32, which this module links; its one function is looked up, then
        // called with two words of ours
        unsafe {
            let combase = GetModuleHandleW(combase.as_ptr());
            assert!(!combase.is_null(), "combase is loaded with ole32");
            let ask = GetProcAddress(combase, c"CoGetApartmentType".as_ptr().cast());
            assert!(!ask.is_null(), "combase answers CoGetApartmentType");
            let ask: unsafe extern "system" fn(*mut i32, *mut i32) -> i32 =
                core::mem::transmute(ask);
            let (mut kind, mut qualifier) = (0i32, 0i32);
            let answered = ask(&mut kind, &mut qualifier);
            if answered < 0 { Err(answered) } else { Ok((kind, qualifier)) }
        }
    }

    /// A scene on a thread of its own: a thread's apartment is nobody else's. A panic of the scene is raised again
    /// here, so the test fails with its words.
    fn on_a_thread(scene: impl FnOnce() + Send + 'static) {
        if let Err(e) = std::thread::spawn(scene).join() {
            std::panic::resume_unwind(e);
        }
    }

    #[test]
    fn t4679_the_apartment_joined_first_stays_against_cpal_s_own_sta_request() {
        // The cure's order (found-defects 1216): the thread joins first, then cpal asks its single-threaded
        // apartment — and gets `RPC_E_CHANGED_MODE`, an error it keeps. The thread ends as the output thread
        // does: in the apartment, no `CoUninitialize`.
        on_a_thread(|| {
            assert_ne!(apartment(), Ok((MTA, NONE)), "a thread with no apartment of its own");
            assert_eq!(join(), Joined::First);
            assert_eq!(apartment(), Ok((MTA, NONE)));
            assert_eq!(join(), Joined::Again);
            assert_eq!(apartment(), Ok((MTA, NONE)));
            assert_eq!(
                unsafe { CoInitializeEx(core::ptr::null_mut(), APARTMENTTHREADED) },
                RPC_E_CHANGED_MODE
            );
            assert_eq!(apartment(), Ok((MTA, NONE)), "nobody changed the apartment");
            assert_eq!(Joined::First.code(), S_OK);
            assert_eq!(Joined::Again.code(), 1);
            assert_eq!(Joined::Kept.code(), RPC_E_CHANGED_MODE);
        });
        // The next thread after it has an apartment when it joins: the first one's end took nothing away — with the
        // anchor standing this holds by construction; what this scene alone proves is the join's answer (the implicit
        // apartment of a thread with none of its own is t4681's, on Windows alone).
        on_a_thread(|| {
            assert_eq!(join(), Joined::First);
            assert_eq!(apartment(), Ok((MTA, NONE)));
        });
        // cpal's order without the cure: its single-threaded apartment first, and the join changes nothing of it.
        on_a_thread(|| {
            assert_eq!(unsafe { CoInitializeEx(core::ptr::null_mut(), APARTMENTTHREADED) }, S_OK);
            assert!(sta(apartment()));
            assert_eq!(join(), Joined::Kept);
            assert!(sta(apartment()), "nobody changed the apartment");
            // paired, as cpal's guard would: this scene made the apartment itself
            unsafe { CoUninitialize() };
            assert!(!sta(apartment()));
        });
        assert_eq!(Joined::Other(0x8000_0005_u32 as i32).code(), 0x8000_0005_u32 as i32);
    }

    #[test]
    fn t4681_the_first_join_makes_an_anchor_that_holds_the_apartment_for_the_process() {
        // Before: a thread with no apartment of its own is outside every apartment of ours.
        on_a_thread(|| assert_ne!(apartment(), Ok((MTA, NONE))));
        // The first join of the process: nextest runs each test in its own process, so this process's anchor is this
        // test's own; under a runner that shares one process (libtest, `cargo test`), whichever test runs first makes
        // the anchor. The anchor's thread has answered before the thread joined. Under load its answer can come past
        // `ANCHOR_WAIT` — then the first `join()` of the test ran alone and the wait is the test's: `anchor()` is
        // asked to the test's deadline (t1671: a test's wait never bounds itself by its own clock), and only then the
        // answer is asserted.
        let _ = join();
        let stood = loop {
            match anchor() {
                Some(answered) => break answered,
                None => assert!(
                    std::time::Instant::now() < crate::test_deadline(),
                    "the anchor's thread did not answer by the test's deadline"
                ),
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        assert!(
            matches!(stood, Joined::First | Joined::Again),
            "the anchor's thread joined the apartment: {stood:?}"
        );
        // It is one thread of the program, and it rests: an actor that parks at once, for the process's life.
        let names = crate::rest::actors();
        assert_eq!(names.iter().filter(|n| n.as_str() == ANCHOR).count(), 1, "{names:?}");
        assert!(
            crate::rest::reached_by(crate::test_deadline(), |n| n == ANCHOR).is_ok(),
            "the anchor rests"
        );
        // While it stands, a thread of the process with no apartment of its own is in the implicit one — and the
        // threads of ours still join themselves.
        on_a_thread(|| assert_eq!(apartment(), Ok((MTA, IMPLICIT))));
        on_a_thread(|| assert_eq!(join(), Joined::First));
        assert_eq!(anchor(), Some(stood));
        assert_eq!(Joined::First.said(), 1);
        assert_eq!(Joined::Again.said(), 2);
        assert_eq!(Joined::Kept.said(), 3);
        assert_eq!(Joined::Other(0x8000_0005_u32 as i32).said(), 0x8000_0005_u64);
    }
}
