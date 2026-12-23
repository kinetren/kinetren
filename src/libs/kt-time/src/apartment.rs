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

/// `COINIT_MULTITHREADED`.
const MULTITHREADED: u32 = 0;
/// `S_FALSE`.
const S_FALSE: i32 = 1;
/// `RPC_E_CHANGED_MODE`: the thread has an apartment of another mode, and it is not changed.
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

/// What [`join`] answered.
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
    /// The HRESULT of the answer, for a trace.
    pub fn code(self) -> i32 {
        match self {
            Joined::First => 0,
            Joined::Again => S_FALSE,
            Joined::Kept => RPC_E_CHANGED_MODE,
            Joined::Other(hr) => hr,
        }
    }
}

/// Joins the multithreaded apartment. The call is paired with no `CoUninitialize`, on purpose: the pairing must
/// not happen at the thread's end, with the enumerator alive, and it would be cpal's (the module). A thread of
/// the program is not made to leave an apartment before the end anywhere else either: winit initializes OLE on
/// the thread of the window and never undoes it (`platform_impl/windows/window.rs`, `OleInitialize`).
pub fn join() -> Joined {
    // SAFETY: no reserved parameter; the flags of the multithreaded apartment only.
    let answered = unsafe { CoInitializeEx(core::ptr::null_mut(), MULTITHREADED) };
    match answered {
        0 => Joined::First,
        S_FALSE => Joined::Again,
        RPC_E_CHANGED_MODE => Joined::Kept,
        _ => Joined::Other(answered),
    }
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
    use super::{CoInitializeEx, CoUninitialize, Joined, RPC_E_CHANGED_MODE, join};
    use core::ffi::c_void;

    /// `COINIT_APARTMENTTHREADED`: what cpal asks at its first call on a thread (`host/wasapi/com.rs:17`).
    const APARTMENTTHREADED: u32 = 2;
    const S_OK: i32 = 0;
    /// `APTTYPE_STA`, `APTTYPE_MTA`: the first single-threaded apartment of a process is its main one,
    /// `APTTYPE_MAINSTA`; `APTTYPEQUALIFIER_NONE`.
    const STA: i32 = 0;
    const MAINSTA: i32 = 3;
    const MTA: i32 = 1;
    const NONE: i32 = 0;

    /// A single-threaded apartment of this thread's own: the process's first or a later one.
    fn sta(answer: Result<(i32, i32), i32>) -> bool {
        matches!(answer, Ok((STA | MAINSTA, NONE)))
    }

    /// What COM says of this thread's apartment: its type and the qualifier beside it, or the HRESULT of its
    /// refusal. A thread with no apartment of its own is not `MTA` with no qualifier: Windows refuses
    /// (`CO_E_NOTINITIALIZED`), wine names the implicit apartment of every thread with none.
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
        // The next thread after it has an apartment when it joins: the first one's end took nothing away. What
        // this scene proves, said exactly (A7): the assertion checks the join's answer alone. That the first
        // thread's end took the apartment away Windows does not say — a thread that never initialized reads
        // `CO_E_NOTINITIALIZED` only while NO multithreaded apartment stands (wine answers the implicit
        // apartment always); on Windows alone a scene of the anchor's test asserts the implicit apartment.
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
}
