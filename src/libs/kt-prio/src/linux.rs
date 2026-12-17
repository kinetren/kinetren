//! Linux (deadline-thread-priority D1, D4): the kernel first, then rtkit or the Realtime portal; every grant read back.

use crate::dbus::{Arg, Bus, address};
use kt_time::prio::{Got, Want};

/// The real-time priority asked for the device thread: below PipeWire's own data thread.
const RT_PRIORITY: i64 = 10;
/// The nice asked for the render thread.
const RENDER_NICE: i64 = -10;
/// How much a background thread gives up.
const BACKGROUND_STEP: i32 = 10;
/// rtkit's own default when the property cannot be read.
const RTTIME_DEFAULT_US: i64 = 200_000;

const RTKIT: &str = "org.freedesktop.RealtimeKit1";
const RTKIT_PATH: &str = "/org/freedesktop/RealtimeKit1";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_IFACE: &str = "org.freedesktop.portal.Realtime";

fn errno() -> String {
    std::io::Error::last_os_error().to_string()
}

/// A thread's nice value, read from the system.
pub(crate) fn nice_of(tid: i64) -> Result<i32, String> {
    // SAFETY: getpriority returns -1 both as a value and as an error: errno tells them apart
    unsafe {
        *libc::__errno_location() = 0;
        let v = libc::getpriority(libc::PRIO_PROCESS, tid as libc::id_t);
        if v == -1 && *libc::__errno_location() != 0 {
            return Err(errno());
        }
        Ok(v)
    }
}

/// A thread's real-time priority, or 0 when it is not in a real-time class.
fn rt_of(tid: i64) -> Result<i32, String> {
    // SAFETY: plain system calls on a thread of this process
    unsafe {
        let policy = libc::sched_getscheduler(tid as libc::pid_t);
        if policy < 0 {
            return Err(errno());
        }
        let policy = policy & !libc::SCHED_RESET_ON_FORK;
        if policy != libc::SCHED_RR && policy != libc::SCHED_FIFO {
            return Ok(0);
        }
        let mut p: libc::sched_param = std::mem::zeroed();
        if libc::sched_getparam(tid as libc::pid_t, &mut p) != 0 {
            return Err(errno());
        }
        Ok(p.sched_priority)
    }
}

fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

pub(crate) fn ask(want: Want, tid: Option<i64>) -> Got {
    let tid = tid.unwrap_or_else(crate::current_tid);
    match want {
        Want::Background => background(tid),
        Want::Pool => pool(tid),
        Want::Render => raise(tid),
        Want::Device => realtime(tid),
    }
}

/// Lowered by its own permission: any thread may give up priority.
fn background(tid: i64) -> Got {
    let now = match nice_of(tid) {
        Ok(v) => v,
        Err(e) => return Got::Refused(e),
    };
    let to = (now + BACKGROUND_STEP).min(19);
    // SAFETY: a system call on a thread of this process
    if unsafe { libc::setpriority(libc::PRIO_PROCESS, tid as libc::id_t, to) } != 0 {
        return Got::Refused(errno());
    }
    match nice_of(tid) {
        Ok(v) if v == to => Got::Granted { by: "setpriority", level: v },
        Ok(v) => Got::Refused(format!("asked nice {to}, the system has {v}")),
        Err(e) => Got::Refused(e),
    }
}

/// The lowered pool's worker (background-during-play D2): lowered as `Background`, then the idle I/O class
/// (`ioprio_set`, IOPRIO_CLASS_IDLE): its reads wait while anything else reads. Any thread may give up its I/O priority.
fn pool(tid: i64) -> Got {
    let got = background(tid);
    const IOPRIO_WHO_PROCESS: libc::c_long = 1;
    const IOPRIO_CLASS_IDLE: libc::c_long = 3;
    const IOPRIO_CLASS_SHIFT: libc::c_long = 13;
    // SAFETY: a system call on a thread of this process, no memory passed
    let io = unsafe { libc::syscall(libc::SYS_ioprio_set, IOPRIO_WHO_PROCESS, tid as libc::c_long, IOPRIO_CLASS_IDLE << IOPRIO_CLASS_SHIFT) };
    match (got, io) {
        (Got::Granted { by: _, level }, 0) => Got::Granted { by: "setpriority+ioprio", level },
        (Got::Granted { .. }, _) => Got::Refused(format!("lowered, but the idle I/O class refused: {}", errno())),
        (other, _) => other,
    }
}

/// Raised: the kernel if it allows it, else rtkit's `MakeThreadHighPriority` (the portal's inside Flatpak).
fn raise(tid: i64) -> Got {
    // SAFETY: a system call on a thread of this process
    if unsafe { libc::setpriority(libc::PRIO_PROCESS, tid as libc::id_t, RENDER_NICE as i32) } == 0 {
        return read_nice(tid, RENDER_NICE, "sched");
    }
    let asked = bus_raise(tid);
    match asked {
        Ok((by, nice)) => read_nice(tid, nice, by),
        Err(e) => Got::Refused(e),
    }
}

fn read_nice(tid: i64, asked: i64, by: &'static str) -> Got {
    match nice_of(tid) {
        Ok(v) if v as i64 <= asked => Got::Granted { by, level: v },
        Ok(v) => Got::Refused(format!("{by} said yes to nice {asked}, the system has {v}")),
        Err(e) => Got::Refused(e),
    }
}

fn bus_raise(tid: i64) -> Result<(&'static str, i64), String> {
    if in_flatpak() {
        let mut bus = Bus::open(&address(false)).map_err(|e| format!("the session bus: {e}"))?;
        let min = bus
            .property(PORTAL, PORTAL_PATH, PORTAL_IFACE, "MinNiceLevel")
            .ok()
            .and_then(|v| v.as_i64())
            .unwrap_or(RENDER_NICE);
        let nice = RENDER_NICE.max(min);
        // SAFETY: a plain system call
        let pid = unsafe { libc::getpid() } as u64;
        let r = bus
            .call(PORTAL, PORTAL_PATH, PORTAL_IFACE, "MakeThreadHighPriorityWithPID", &[
                Arg::U64(pid),
                Arg::U64(tid as u64),
                Arg::I32(nice as i32),
            ])
            .map_err(|e| format!("the portal: {e}"))?;
        return match r.error {
            Some(e) => Err(format!("the portal: {e}")),
            None => Ok(("portal", nice)),
        };
    }
    let mut bus = Bus::open(&address(true)).map_err(|e| format!("the system bus: {e}"))?;
    let min = bus.property(RTKIT, RTKIT_PATH, RTKIT, "MinNiceLevel").ok().and_then(|v| v.as_i64()).unwrap_or(RENDER_NICE);
    let nice = RENDER_NICE.max(min);
    let r = bus
        .call(RTKIT, RTKIT_PATH, RTKIT, "MakeThreadHighPriority", &[Arg::U64(tid as u64), Arg::I32(nice as i32)])
        .map_err(|e| format!("rtkit: {e}"))?;
    match r.error {
        Some(e) => Err(format!("rtkit: {e}")),
        None => Ok(("rtkit", nice)),
    }
}

/// Real time: the kernel if it allows it, else rtkit's `MakeThreadRealtime` (the portal's inside Flatpak), with
/// `RLIMIT_RTTIME` set first.
fn realtime(tid: i64) -> Got {
    let param = libc::sched_param { sched_priority: RT_PRIORITY as i32 };
    // SAFETY: a system call on a thread of this process
    if unsafe { libc::sched_setscheduler(tid as libc::pid_t, libc::SCHED_RR | libc::SCHED_RESET_ON_FORK, &param) } == 0 {
        return read_rt(tid, RT_PRIORITY, "sched");
    }
    match bus_realtime(tid) {
        Ok((by, prio)) => read_rt(tid, prio, by),
        Err(e) => Got::Refused(e),
    }
}

fn read_rt(tid: i64, asked: i64, by: &'static str) -> Got {
    match rt_of(tid) {
        Ok(v) if v as i64 == asked => Got::Granted { by, level: v },
        Ok(v) => Got::Refused(format!("{by} said yes to real-time {asked}, the system has {v}")),
        Err(e) => Got::Refused(e),
    }
}

/// rtkit refuses a thread of a process whose `RLIMIT_RTTIME` is above its cap (or infinite): the hard limit is set to the
/// cap, the soft one a quarter below it. It applies to real-time threads only; the ordinary ones are untouched.
fn cap_rttime(us: i64) -> Result<(), String> {
    // the soft limit below the hard one: past it the kernel sends SIGXCPU, which the crash handler reports, before the
    // hard limit's SIGKILL, which leaves nothing (the review's L3)
    let lim = libc::rlimit { rlim_cur: (us - us / 4) as libc::rlim_t, rlim_max: us as libc::rlim_t };
    // SAFETY: a system call into our own struct
    if unsafe { libc::setrlimit(libc::RLIMIT_RTTIME, &lim) } != 0 {
        return Err(format!("RLIMIT_RTTIME: {}", errno()));
    }
    Ok(())
}

fn bus_realtime(tid: i64) -> Result<(&'static str, i64), String> {
    let (system, dest, path, iface) =
        if in_flatpak() { (false, PORTAL, PORTAL_PATH, PORTAL_IFACE) } else { (true, RTKIT, RTKIT_PATH, RTKIT) };
    let mut bus = Bus::open(&address(system)).map_err(|e| format!("the {} bus: {e}", if system { "system" } else { "session" }))?;
    let max = bus.property(dest, path, iface, "MaxRealtimePriority").ok().and_then(|v| v.as_i64()).unwrap_or(RT_PRIORITY);
    let rttime = bus.property(dest, path, iface, "RTTimeUSecMax").ok().and_then(|v| v.as_i64()).unwrap_or(RTTIME_DEFAULT_US);
    let prio = RT_PRIORITY.min(max);
    if prio < 1 {
        return Err(format!("the bus grants no real-time priority (max {max})"));
    }
    cap_rttime(rttime)?;
    let r = if system {
        bus.call(dest, path, iface, "MakeThreadRealtime", &[Arg::U64(tid as u64), Arg::U32(prio as u32)])
    } else {
        // SAFETY: a plain system call
        let pid = unsafe { libc::getpid() } as u64;
        bus.call(dest, path, iface, "MakeThreadRealtimeWithPID", &[Arg::U64(pid), Arg::U64(tid as u64), Arg::U32(prio as u32)])
    }
    .map_err(|e| format!("{}: {e}", if system { "rtkit" } else { "the portal" }))?;
    let by = if system { "rtkit" } else { "portal" };
    match r.error {
        Some(e) => Err(format!("{by}: {e}")),
        None => Ok((by, prio)),
    }
}
