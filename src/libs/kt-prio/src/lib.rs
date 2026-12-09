//! The host side of `kt_time::prio` (deadline-thread-priority D1–D5): what each thread that keeps a deadline gets from the
//! system, and what a background thread gives up. kt-app and kt-cli call [`install`] at their start; nothing else does, so
//! the tests of every other crate never change a thread or talk to a bus.
//!
//! - **Linux.** The kernel is asked first (`sched_setscheduler`, `setpriority`): a system that grants it (an audio group's
//!   limits) needs no bus. Else rtkit on the system bus, or the Realtime portal inside Flatpak (`/.flatpak-info`). Before a
//!   real-time grant the process sets `RLIMIT_RTTIME` to rtkit's `RTTimeUSecMax`. The levels are read, not assumed.
//! - **Windows.** The device's thread gets `TIME_CRITICAL` through `OpenThread` (cpal's own call passes a thread id as a
//!   handle and fails, D3); the render thread `HIGHEST`, below it (no MMCSS: it would lift the render above the device).
//! - **Every answer is read back** from the system, not taken from the call's result.
//!
//! `KT_THREAD_PRIORITY=off` installs nothing; `=nice` gives the device thread the render's raise instead of real time.

#[cfg(target_os = "linux")]
pub mod dbus;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use kt_time::prio::{Got, Prio, Want};

/// What `KT_THREAD_PRIORITY` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// No real time: the device thread is raised as the render is.
    Nice,
    All,
}

impl Mode {
    pub fn from_env() -> Mode {
        match std::env::var("KT_THREAD_PRIORITY").as_deref() {
            Ok("off") => Mode::Off,
            Ok("nice") => Mode::Nice,
            _ => Mode::All,
        }
    }
}

struct Host {
    mode: Mode,
}

impl Prio for Host {
    fn ask(&self, want: Want, tid: Option<i64>) -> Got {
        let want = match (want, self.mode) {
            (Want::Device, Mode::Nice) => Want::Render,
            (w, _) => w,
        };
        ask(want, tid)
    }
}

#[cfg(target_os = "linux")]
fn ask(want: Want, tid: Option<i64>) -> Got {
    linux::ask(want, tid)
}

#[cfg(windows)]
fn ask(want: Want, tid: Option<i64>) -> Got {
    windows::ask(want, tid)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn ask(_want: Want, _tid: Option<i64>) -> Got {
    Got::Refused("not on this system".into())
}

/// Install the host's priorities, by `KT_THREAD_PRIORITY`; the mode installed.
pub fn install() -> Mode {
    let mode = Mode::from_env();
    if mode != Mode::Off {
        kt_time::prio::install(Box::leak(Box::new(Host { mode })));
        // the scheduler's pool is born here, on the main thread's priority, never lazily by a lowered thread's first post
        // (a new thread inherits its creator's nice)
        kt_time::sched::start();
    }
    mode
}

/// The calling thread's id as the system names it (Linux: the tid; Windows: the thread id).
pub fn current_tid() -> i64 {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: a system call with no arguments
        unsafe { libc::syscall(libc::SYS_gettid) as i64 }
    }
    #[cfg(windows)]
    {
        // SAFETY: no arguments
        unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() as i64 }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test t4176 (deadline-thread-priority D6): a background thread gives up priority with no permission and the system
    /// says so; the answer is the level read back, not the call's result.
    #[test]
    fn t4176_a_background_thread_is_lowered_and_read_back() {
        #[cfg(target_os = "linux")]
        let before = linux::nice_of(current_tid()).unwrap();
        let got = std::thread::spawn(|| ask(Want::Background, None)).join().unwrap();
        match got {
            // the run's own nice plus ten, at most 19
            #[cfg(target_os = "linux")]
            Got::Granted { by, level } => assert_eq!((by, level), ("setpriority", (before + 10).min(19)), "{got:?}"),
            #[cfg(windows)]
            Got::Granted { by, level } => assert_eq!((by, level), ("thread", -1), "{got:?}"),
            other => panic!("a background thread was not lowered: {other:?}"),
        }
        // the test's own thread is untouched
        #[cfg(target_os = "linux")]
        assert_eq!(linux::nice_of(current_tid()), Ok(before));
    }

    /// t4532b (background-during-play D2): a lowered pool's worker is lowered as a background thread AND put in the idle
    /// I/O class, read back from the system; the test's own thread is untouched.
    #[test]
    #[cfg(target_os = "linux")]
    fn t4532b_a_pool_worker_is_lowered_in_cpu_and_io() {
        let before = linux::nice_of(current_tid()).unwrap();
        let (got, io) = std::thread::spawn(|| {
            let got = ask(Want::Pool, None);
            // SAFETY: a read of the calling thread's I/O priority
            let io = unsafe { libc::syscall(libc::SYS_ioprio_get, 1 as libc::c_long, 0 as libc::c_long) };
            (got, io)
        })
        .join()
        .unwrap();
        match got {
            Got::Granted { by, level } => assert_eq!((by, level), ("setpriority+ioprio", (before + 10).min(19)), "{got:?}"),
            other => panic!("a pool worker was not lowered: {other:?}"),
        }
        assert_eq!(io >> 13, 3, "the pool worker's I/O class is not idle: {io}");
        assert_eq!(linux::nice_of(current_tid()), Ok(before));
    }
}

/// Test t4177 (deadline-thread-priority D2, D3; runs on the Windows CI runner): another thread of this process, named by
/// its thread id as the sound callback's is, gets `TIME_CRITICAL` through a real handle, read back (cpal's own call passed
/// the id as a handle and left the callback at normal priority); the asking thread itself is untouched.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;


    #[test]
    fn t4177_the_device_thread_is_time_critical_read_back() {
        let (tid_tx, tid_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let t = std::thread::spawn(move || {
            tid_tx.send(current_tid()).unwrap();
            done_rx.recv().unwrap();
        });
        let tid = tid_rx.recv().unwrap();
        let got = ask(Want::Device, Some(tid));
        assert_eq!(got, Got::Granted { by: "thread", level: 15 }, "{got:?}");
        done_tx.send(()).unwrap();
        t.join().unwrap();
    }
}

#[cfg(test)]
mod on_this_machine {
    use super::*;

    /// Not a test of the program: asks this machine's bus, for a person to read (`--ignored --nocapture`).
    #[test]
    #[ignore = "talks to this machine's system bus"]
    fn ask_the_bus_here() {
        let render = std::thread::spawn(|| ask(Want::Render, None)).join().unwrap();
        let device = std::thread::spawn(|| ask(Want::Device, None)).join().unwrap();
        eprintln!("render: {render:?}\ndevice: {device:?}");
    }
}
