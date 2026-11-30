//! Windows (deadline-thread-priority D2, D3, D5): thread priorities through a real handle (`OpenThread`), MMCSS from
//! avrt.dll loaded at run time (the release guard refuses every av* import), every grant read back.

use kt_time::prio::{Got, Want};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, GetThreadPriority, OpenThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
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

type AvSet = unsafe extern "system" fn(*const u16, *mut u32) -> HANDLE;

/// MMCSS "Pro Audio" for the calling thread, avrt.dll loaded now; `None` when there is none.
fn mmcss() -> Option<i32> {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    // SAFETY: a system DLL by name, its documented export, the task name a NUL-terminated wide string
    unsafe {
        let lib = LoadLibraryW(wide("avrt.dll").as_ptr());
        if lib.is_null() {
            return None;
        }
        let f = GetProcAddress(lib, c"AvSetMmThreadCharacteristicsW".as_ptr().cast())?;
        let f: AvSet = std::mem::transmute(f);
        let mut task = 0u32;
        let h = f(wide("Pro Audio").as_ptr(), &mut task);
        if h.is_null() {
            return None;
        }
        // the library stays loaded for the thread's life: MMCSS holds the thread through it
        Some(GetThreadPriority(GetCurrentThread()))
    }
}

pub(crate) fn ask(want: Want, tid: Option<i64>) -> Got {
    match want {
        Want::Background => with_thread(tid, |h| set(h, THREAD_PRIORITY_BELOW_NORMAL)),
        Want::Device => with_thread(tid, |h| set(h, THREAD_PRIORITY_TIME_CRITICAL)),
        Want::Render => {
            // MMCSS takes the calling thread only
            if tid.is_none()
                && let Some(level) = mmcss()
            {
                return Got::Granted { by: "mmcss", level };
            }
            with_thread(tid, |h| set(h, THREAD_PRIORITY_HIGHEST))
        }
    }
}
