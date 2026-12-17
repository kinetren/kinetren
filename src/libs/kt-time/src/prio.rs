//! The priority a thread that keeps a deadline asks of the system, and the one a background thread gives up
//! (deadline-thread-priority D1, found-defects 933). This crate holds only the question: the answer is the host's
//! (`kt-prio`, installed by kt-app and kt-cli), so tests and offline paths never talk to a bus or change a thread.
//!
//! Every answer is said in the trace (`Ev::Priority`): what was asked, what was granted, and why not.

use std::sync::OnceLock;

/// What a thread asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// The sound device's callback thread: real time (its work is a bounded copy, invariant 6).
    Device = 1,
    /// The audio render thread: raised, never real time on Linux (a long pass would be killed).
    Render = 2,
    /// A thread with no deadline: lowered, so it loses to the render under contention.
    Background = 3,
    /// A worker of the scheduler's lowered pool (background-during-play D2): lowered CPU as `Background`, and the idle
    /// I/O class where the system has one, so a thumbnail's or an index's reads lose to the play's decode too.
    Pool = 4,
}

/// What the system granted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Got {
    /// No host is installed, or `KT_THREAD_PRIORITY=off`: nothing was asked.
    Off,
    /// Granted: by what (`"rtkit"`, `"portal"`, `"sched"`, `"setpriority"`, `"thread"`), and the level read back
    /// (a real-time priority, a nice value, a Windows thread priority).
    Granted { by: &'static str, level: i32 },
    /// Refused, and why (the system's error, or the reason it was not asked).
    Refused(String),
}

/// The host's way to ask.
pub trait Prio: Send + Sync {
    /// Ask `want` for the thread `tid` of this process (the calling thread when `None`).
    fn ask(&self, want: Want, tid: Option<i64>) -> Got;
}

static HOST: OnceLock<&'static dyn Prio> = OnceLock::new();

/// Install the host's way to ask, once per process. A second install is ignored.
pub fn install(host: &'static dyn Prio) {
    let _ = HOST.set(host);
}

/// Ask `want` for the calling thread; the answer is said in the trace.
pub fn ask(want: Want) -> Got {
    ask_for(want, None)
}

/// Ask `want` for the thread `tid` of this process (the sound callback's, asked by the thread that opened the device).
pub fn ask_for(want: Want, tid: Option<i64>) -> Got {
    let got = match HOST.get() {
        Some(h) => h.ask(want, tid),
        None => Got::Off,
    };
    let (aux, b) = match &got {
        Got::Off => (0, 0),
        Got::Granted { level, .. } => (1, *level as i64 as u64),
        Got::Refused(_) => (2, 0),
    };
    let what = match &got {
        Got::Off => "off".to_string(),
        Got::Granted { by, .. } => (*by).to_string(),
        Got::Refused(why) => why.clone(),
    };
    crate::trace::ev(crate::trace::Ev::Priority)
        .a(want as u64)
        .b(b)
        .c(tid.unwrap_or(0) as u64)
        .id(crate::trace::name(&what) as u64)
        .aux(aux)
        .emit();
    got
}

impl Got {
    /// The answer in a line for a person: "real-time 10 (rtkit)", "nice -10 (rtkit)", "refused: …", "off".
    pub fn said(&self, want: Want) -> String {
        match self {
            Got::Off => "off".into(),
            Got::Granted { by, level } => match (want, *by) {
                (_, "thread") => format!("thread priority {level}"),
                (Want::Device, _) => format!("real-time {level} ({by})"),
                _ => format!("nice {level} ({by})"),
            },
            Got::Refused(why) => format!("refused: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// deadline-thread-priority D7: with no host installed nothing is asked: a test and an offline path never change a
    /// thread or talk to a bus.
    #[test]
    fn with_no_host_nothing_is_asked() {
        assert_eq!(ask(Want::Render), Got::Off);
        assert_eq!(ask_for(Want::Device, Some(1)), Got::Off);
        assert_eq!(Got::Granted { by: "rtkit", level: 10 }.said(Want::Device), "real-time 10 (rtkit)");
        assert_eq!(Got::Granted { by: "rtkit", level: -10 }.said(Want::Render), "nice -10 (rtkit)");
    }
}
