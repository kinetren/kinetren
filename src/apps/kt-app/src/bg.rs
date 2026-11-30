//! Background TASK — the common framework (R.49, item 367).
//!
//! **The distinction everything follows from.** The program has TWO forms of background
//! work, and confusing them is costly:
//!
//! - **task** — finite, with progress, cancellation and pause; it has an end,
//!   and the user is entitled to wait for it. The reference — rendering;
//! - **service** — an endless stream with a queue, which lives as long as
//!   the project lives. The reference — the thumbnail service.
//!
//! `spawn_index_worker` was a task PRETENDING to be a service: each call
//! started a new thread, and on one project three of them piled up, and they kept writing
//! into orphaned `Arc`s that nobody read any more.
//!
//! The framework was extracted FROM `RenderJob`, not written alongside it: a copy would diverge
//! from the original at the first edit.
//!
//! **`Drop` stops the thread.** This is a cure for the disease, not a convenience: until
//! `WatchdogHandle` a project re-open left the previous threads alive forever.
//! The thread checks the flag itself — it cannot be interrupted from outside, and this is honest:
//! a task that never asks “is it time to stop?” simply cannot be stopped
//! at all.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The progress sender. It is OWNED by the task body, not lent to it:
/// consumers (the same export) require a `Fn(..) + Send + Sync +
/// 'static` callback and store it, and a reference cannot make such a promise.
pub struct BgSend<P>(std::sync::mpsc::Sender<P>);

impl<P> Clone for BgSend<P> {
    fn clone(&self) -> Self {
        BgSend(self.0.clone())
    }
}

impl<P> BgSend<P> {
    /// Send a step. A closed channel is not an error: it means the task was forgotten,
    /// and it is about to stop anyway by the cancel flag.
    pub fn send(&self, p: P) {
        let _ = self.0.send(p);
        crate::wake::soon();
    }
}

/// The levers that the task MUST poll itself.
#[derive(Clone)]
pub struct BgCtl {
    cancel: kt_time::sched::Token,
    /// The same cancel as a flag, for the engine's offline paths that take one.
    flag: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    /// The scheduler class the task runs in (one-scheduler): a pausable one also waits while
    /// a player plays or an export runs. `None` — a task on a thread of its own.
    class: Option<kt_time::sched::Class>,
}

impl BgCtl {
    /// Levers owned by a SERVICE rather than a `BgJob` (the poster service of the welcome
    /// window outlives every app; welcome-window-and-tour D5).
    pub fn from_flags(cancel: kt_time::sched::Token, pause: Arc<AtomicBool>) -> BgCtl {
        BgCtl { cancel, flag: Arc::new(AtomicBool::new(false)), pause, class: None }
    }

    /// The same levers inside a scheduled job of `class`.
    pub fn in_class(mut self, class: kt_time::sched::Class) -> BgCtl {
        self.class = Some(class);
        self
    }

    /// Held by a pause or a vote now (no wait: `should_stop` waits).
    pub fn is_held(&self) -> bool {
        self.held()
    }

    /// Cancelled, by the token or the flag (no wait).
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled() || self.flag.load(Ordering::Acquire)
    }

    fn held(&self) -> bool {
        !self.cancel.is_cancelled()
            && (self.pause.load(Ordering::Acquire)
                || self.class.is_some_and(|c| c.pausable() && kt_time::sched::paused() != 0))
    }

    /// “Is it time to finish”. Also WAITS until the pause is lifted: a pause is not
    /// a stop, and the one asking about cancellation must still respect it. The wait is the
    /// scheduler's gate (a condvar): it polled every 30 ms before one-scheduler.
    pub fn should_stop(&self) -> bool {
        if self.held() {
            kt_time::sched::wait_gate(|| self.held());
        }
        self.cancel.is_cancelled()
    }

    /// The cancel as a flag (set together with the token by `BgJob::cancel` and its `Drop`).
    pub fn cancel_flag(&self) -> &Arc<AtomicBool> {
        &self.flag
    }

    pub fn pause_flag(&self) -> &Arc<AtomicBool> {
        &self.pause
    }
}

/// A running background task: `P` — progress step, `R` — result.
pub struct BgJob<P, R> {
    prog_rx: std::sync::mpsc::Receiver<P>,
    done_rx: std::sync::mpsc::Receiver<R>,
    cancel: kt_time::sched::Token,
    flag: Arc<AtomicBool>,
    pause: Arc<AtomicBool>,
    /// The task ended without a result (its job was cancelled before it ran).
    gone: bool,
    /// The last progress step received.
    pub progress: Option<P>,
    /// The result. `Some` — the task is finished.
    pub done: Option<R>,
}

/// One item of a service's queue: a panic in it is that item's failure (`None`), not the end of the run
/// and of what waits behind it (found-defects 843). The panic's own line is in the log already.
pub fn caught<T>(item: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(item)).ok()
}

fn job_kind(name: &str) -> u32 {
    match name {
        "reel-preview" => kt_time::trace::job::REEL_PREVIEW,
        n if n.starts_with("analysis") => kt_time::trace::job::ANALYSIS,
        n if n.starts_with("render") || n.starts_with("export") => kt_time::trace::job::EXPORT,
        _ => 0,
    }
}

impl<P: Send + 'static, R: Send + 'static> BgJob<P, R> {
    /// Start on a thread of its own: an export (its own devices and pool, the `Offline` class of
    /// the scheduler as a vote), a clipboard read, a download — work that may hold its thread for
    /// as long as the outside world likes. `body` gets the levers and the “progress sender”.
    pub fn spawn<F>(name: &str, body: F) -> BgJob<P, R>
    where
        F: FnOnce(BgCtl, BgSend<P>) -> R + Send + 'static,
    {
        let (job, ctl, prog_tx, done_tx) = Self::parts(None);
        let kind = job_kind(name);
        std::thread::Builder::new()
            .name(name.to_string())
            .spawn(move || {
                // rest-is-said D1: a job of its own works for its life (an export, a download)
                let _me = kt_time::rest::Actor::new(&format!("job-{kind:?}"));
                // deadline-thread-priority D6: a background job has no deadline
                let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
                // the job in the trace (structured-telemetry): its kind from its name
                let r = {
                    let mut span = kt_time::trace::span(kt_time::trace::Ev::Job);
                    let name = std::thread::current().name().unwrap_or("").to_string();
                    span.aux(kind).a(kt_time::trace::name(&name) as u64);
                    body(ctl, BgSend(prog_tx))
                };
                let _ = done_tx.send(r);
                crate::wake::now();
            })
            .expect("spawn background job");
        job
    }

    /// Start as a job on a scheduler lane (one-scheduler): no thread of its own; a pausable lane
    /// holds it while playing; dropping the `BgJob` cancels it, queued or running.
    pub fn on_lane<F>(lane: &kt_time::sched::LaneRef, body: F) -> BgJob<P, R>
    where
        F: FnOnce(BgCtl, BgSend<P>) -> R + Send + 'static,
    {
        let (job, ctl, prog_tx, done_tx) = Self::parts(Some(lane.class()));
        let kind = job_kind(lane.name());
        let lane_name = lane.name();
        lane.post_keyed(0, job.cancel.clone(), move |_ctx| {
            let r = {
                let mut span = kt_time::trace::span(kt_time::trace::Ev::Job);
                span.aux(kind).a(kt_time::trace::name(lane_name) as u64);
                body(ctl, BgSend(prog_tx))
            };
            let _ = done_tx.send(r);
            crate::wake::now();
        });
        job
    }

    #[allow(clippy::type_complexity)]
    fn parts(
        class: Option<kt_time::sched::Class>,
    ) -> (BgJob<P, R>, BgCtl, std::sync::mpsc::Sender<P>, std::sync::mpsc::Sender<R>) {
        let cancel = kt_time::sched::Token::new();
        let pause = Arc::new(AtomicBool::new(false));
        let (prog_tx, prog_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let flag = Arc::new(AtomicBool::new(false));
        let ctl = BgCtl { cancel: cancel.clone(), flag: flag.clone(), pause: pause.clone(), class };
        let job = BgJob { prog_rx, done_rx, cancel, flag, pause, gone: false, progress: None, done: None };
        (job, ctl, prog_tx, done_tx)
    }

    /// Collect everything that has arrived. `true` — something changed (a reason to redraw a frame).
    pub fn poll(&mut self) -> bool {
        let mut any = false;
        while let Ok(p) = self.prog_rx.try_recv() {
            any = true;
            self.progress = Some(p);
        }
        match self.done_rx.try_recv() {
            Ok(r) => {
                any = true;
                self.done = Some(r);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) if !self.gone && self.done.is_none() => {
                any = true;
                self.gone = true;
            }
            Err(_) => {}
        }
        any
    }

    /// Like `poll`, but EVERY message that arrived is handed to `visit` in order, not only the
    /// last one (render-window-v1-parity D4): the render's log lines and its one encoder report
    /// would otherwise be lost between two frames. `progress` keeps nothing on this path.
    pub fn poll_with(&mut self, mut visit: impl FnMut(P)) -> bool {
        let mut any = false;
        while let Ok(p) = self.prog_rx.try_recv() {
            any = true;
            visit(p);
        }
        match self.done_rx.try_recv() {
            Ok(r) => {
                any = true;
                self.done = Some(r);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) if !self.gone && self.done.is_none() => {
                any = true;
                self.gone = true;
            }
            Err(_) => {}
        }
        any
    }

    /// The task is still counting. It is exactly this, and not `is_some()` of the job itself,
    /// that must keep the repaint going: otherwise a window left on screen after
    /// completion would heat the system round the clock (a repeat of the t38 defect).
    pub fn is_running(&self) -> bool {
        self.done.is_none() && !self.gone
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
        self.cancel.cancel(kt_time::sched::why_cancel::ASKED);
    }

    /// Was the task asked to stop (an export's "cancelled" outcome, not "failed").
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    pub fn set_paused(&self, on: bool) {
        self.pause.store(on, Ordering::Release);
        kt_time::sched::notify_gate();
    }

    pub fn is_paused(&self) -> bool {
        self.pause.load(Ordering::Acquire)
    }
}

impl<P, R> Drop for BgJob<P, R> {
    fn drop(&mut self) {
        // the task was forgotten — the task must finish
        self.flag.store(true, Ordering::Release);
        self.cancel.cancel(kt_time::sched::why_cancel::ASKED);
        self.pause.store(false, Ordering::Release);
        kt_time::sched::notify_gate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// t398 (R.49 B1): the task framework — progress arrives, the pause holds,
    /// cancel stops, and `Drop` stops the thread even if the task was
    /// simply forgotten.
    #[test]
    fn t398_bg_job_reports_pauses_cancels_and_dies_with_drop() {
        // 1) progress and result
        let mut job: BgJob<u32, u32> = BgJob::spawn("t398-a", |_ctl, send: BgSend<u32>| {
            for i in 1..=5 {
                send.send(i);
            }
            42
        });
        let deadline = kt_time::test_deadline();
        while job.done.is_none() && std::time::Instant::now() < deadline {
            job.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(job.done, Some(42), "the total did not arrive");
        assert_eq!(job.progress, Some(5), "progress did not arrive");
        assert!(!job.is_running(), "a finished task counts as running");

        // 2) cancel: the body asks `should_stop` and exits
        let steps = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let s = steps.clone();
        let job2: BgJob<(), &'static str> =
            BgJob::spawn("t398-b", move |ctl, _send: BgSend<()>| {
                loop {
                    if ctl.should_stop() {
                        return "stopped";
                    }
                    s.fetch_add(1, Ordering::Release);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            });
        std::thread::sleep(std::time::Duration::from_millis(40));
        job2.cancel();
        let mut job2 = job2;
        let deadline = kt_time::test_deadline();
        while job2.done.is_none() && std::time::Instant::now() < deadline {
            job2.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(job2.done, Some("stopped"), "the cancelled task did not finish");

        // 3) Drop stops the thread: the task was forgotten — it must stop
        let ticks = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let t = ticks.clone();
        {
            let _job3: BgJob<(), ()> = BgJob::spawn("t398-c", move |ctl, _send: BgSend<()>| {
                while !ctl.should_stop() {
                    t.fetch_add(1, Ordering::Release);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            });
            std::thread::sleep(std::time::Duration::from_millis(40));
        } // here Drop
        std::thread::sleep(std::time::Duration::from_millis(80));
        let a = ticks.load(Ordering::Acquire);
        std::thread::sleep(std::time::Duration::from_millis(120));
        assert_eq!(
            ticks.load(Ordering::Acquire),
            a,
            "after Drop the thread keeps spinning — exactly the leak for which \
             the harness is set up"
        );
    }

    /// The PAUSE holds, and cancel releases it and lets the thread go: otherwise a task
    /// cancelled while paused would hang forever, and with it the progress window.
    #[test]
    fn t398b_cancel_releases_a_paused_job() {
        let ticks = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let t = ticks.clone();
        let mut job: BgJob<(), u32> = BgJob::spawn("t398-d", move |ctl, _send: BgSend<()>| {
            let mut n = 0;
            while !ctl.should_stop() {
                n += 1;
                t.fetch_add(1, Ordering::Release);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            n
        });
        std::thread::sleep(std::time::Duration::from_millis(40));
        job.set_paused(true);
        // the job sees the pause at its next check, whenever the machine lets it run: from then
        // on no tick comes, and a pause that does not hold ticks every 5 ms
        let deadline = kt_time::test_deadline();
        loop {
            let held = ticks.load(Ordering::Acquire);
            std::thread::sleep(std::time::Duration::from_millis(80));
            if ticks.load(Ordering::Acquire) == held {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the pause does not hold");
        }

        job.cancel();
        let deadline = kt_time::test_deadline();
        while job.done.is_none() && std::time::Instant::now() < deadline {
            job.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(job.done.is_some(), "a task cancelled during pause did not exit — the window would hang forever");
    }
}
