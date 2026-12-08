//! Windows (deadline-thread-priority D2, D3, D5): thread priorities through a real handle (`OpenThread`), every grant read
//! back. The device's thread is `TIME_CRITICAL`, the render's `HIGHEST`, below it. MMCSS is not used: "Pro Audio" lifts
//! the calling thread above `TIME_CRITICAL`, so the render would outrank the callback it feeds (the review's L1), and the
//! callback's thread is cpal's.

use kt_time::prio::{Got, Want};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, GetThreadPriority, OpenThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
    THREAD_PRIORITY_BELOW_NORMAL,
    THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_TIME_CRITICAL, THREAD_QUERY_INFORMATION, THREAD_SET_INFORMATION,
};

fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}

/// The thread's handle: the pseudo-handle for the calling thread, else an opened one (closed by the caller).
fn handle(tid: Option<i64>) -> Result<(HANDLE, bool), String> {
    // SAFETY: plain calls; a handle opened here is closed by `with_thread`
    unsafe {
        match tid {
            Some(t) if t as u32 != GetCurrentThreadId() => {
                let h = OpenThread(THREAD_SET_INFORMATION | THREAD_QUERY_INFORMATION, 0, t as u32);
                if h.is_null() { Err(last_error()) } else { Ok((h, true)) }
            }
            _ => Ok((GetCurrentThread(), false)),
        }
    }
}

fn with_thread(tid: Option<i64>, f: impl FnOnce(HANDLE) -> Got) -> Got {
    match handle(tid) {
        Ok((h, opened)) => {
            let got = f(h);
            if opened {
                // SAFETY: our own handle
                unsafe { CloseHandle(h) };
            }
            got
        }
        Err(e) => Got::Refused(e),
    }
}

/// Set and read back a thread priority.
fn set(h: HANDLE, level: i32) -> Got {
    // SAFETY: a live handle with the rights asked
    unsafe {
        if SetThreadPriority(h, level) == 0 {
            return Got::Refused(last_error());
        }
        let got = GetThreadPriority(h);
        if got == level { Got::Granted { by: "thread", level: got } } else { Got::Refused(format!("asked {level}, the thread has {got}")) }
    }
}

pub(crate) fn ask(want: Want, tid: Option<i64>) -> Got {
    match want {
        Want::Background => with_thread(tid, |h| set(h, THREAD_PRIORITY_BELOW_NORMAL)),
        // the lowered pool's worker asks for itself: background mode lowers its CPU and its I/O together (it may be set
        // only on the calling thread); another thread is lowered as `Background`
        Want::Pool if tid.is_none() => unsafe {
            // SAFETY: the calling thread's pseudo-handle
            if SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN as i32) == 0 {
                Got::Refused(last_error())
            } else {
                Got::Granted { by: "thread background mode", level: GetThreadPriority(GetCurrentThread()) }
            }
        },
        Want::Pool => with_thread(tid, |h| set(h, THREAD_PRIORITY_BELOW_NORMAL)),
        Want::Device => with_thread(tid, |h| set(h, THREAD_PRIORITY_TIME_CRITICAL)),
        // HIGHEST, below the device's TIME_CRITICAL: MMCSS "Pro Audio" put the render above the callback it feeds (the
        // review of 73b25c86, L1), and the device's thread is cpal's, out of MMCSS's reach
        Want::Render => with_thread(tid, |h| set(h, THREAD_PRIORITY_HIGHEST)),
    }
}
