//! One statement of rest (rest-is-said D1): every background thread and service of the program says whether it works,
//! is parked, or is parked with a timed wake due, and one question answers whether the program rests, and if not, who
//! does not.
//!
//! An actor says `parked` as the LAST act of its pass, after every flag, counter and hand-over of it: a test that opens its
//! window at a flag of the program measured a pass that had not ended (found-defects 828, 950, 958, 961). Work handed over
//! between that flag and the park moves [`EPOCH`], so a rest seen across it is not believed.
//!
//! `KT_REST_STRETCH_MS=n` (read once) holds every actor `n` ms right before it parks (D4): a test that measures from a flag
//! is then red every run; one that asks [`reached`] is green at any `n`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// Moves on every change to working and every hand-over of work.
static EPOCH: AtomicU64 = AtomicU64::new(0);
static ACTORS: Mutex<Vec<Weak<Slot>>> = Mutex::new(Vec::new());

const WORKING: u64 = 0;
const PARKED: u64 = 1;

struct Slot {
    name: String,
    /// `WORKING`, `PARKED`, or the time a timed wake is due (ns since [`origin`]) plus 2.
    state: AtomicU64,
    /// Since when it is in its state, ns since [`origin`].
    since: AtomicU64,
    /// Its last wake: when, and why.
    woke: Mutex<(u64, &'static str)>,
}

fn origin() -> Instant {
    static O: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *O.get_or_init(Instant::now)
}

fn now() -> u64 {
    origin().elapsed().as_nanos() as u64
}

fn stretch() -> Option<Duration> {
    static S: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("KT_REST_STRETCH_MS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|n| *n > 0).map(Duration::from_millis)
    })
}

/// A thread or a service of the program, registered while it lives. It starts working.
pub struct Actor(Arc<Slot>);

impl Actor {
    pub fn new(name: &str) -> Actor {
        let t = now();
        let slot = Arc::new(Slot {
            name: name.to_string(),
            state: AtomicU64::new(WORKING),
            since: AtomicU64::new(t),
            woke: Mutex::new((t, "started")),
        });
        let mut all = ACTORS.lock().unwrap_or_else(|p| p.into_inner());
        all.retain(|w| w.strong_count() > 0);
        all.push(Arc::downgrade(&slot));
        EPOCH.fetch_add(1, Ordering::AcqRel);
        Actor(slot)
    }

    /// It works from now on, because of `why`.
    pub fn working(&self, why: &'static str) {
        if self.0.state.swap(WORKING, Ordering::AcqRel) != WORKING {
            let t = now();
            self.0.since.store(t, Ordering::Release);
            *self.0.woke.lock().unwrap_or_else(|p| p.into_inner()) = (t, why);
        }
        EPOCH.fetch_add(1, Ordering::AcqRel);
    }

    /// The last act of its pass: it parks with nothing due.
    pub fn parked(&self) {
        self.rest(PARKED);
    }

    /// The last act of its pass: it parks, and a timed wake that does designed work is due at `at`.
    pub fn due(&self, at: Instant) {
        self.rest(at.saturating_duration_since(origin()).as_nanos() as u64 + 2);
    }

    fn rest(&self, state: u64) {
        if let Some(d) = stretch() {
            std::thread::sleep(d);
        }
        self.0.since.store(now(), Ordering::Release);
        self.0.state.store(state, Ordering::Release);
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        EPOCH.fetch_add(1, Ordering::AcqRel);
    }
}

/// Work was handed to an actor (a notify, a post, a request): a rest seen across it is not one.
pub fn handed() {
    EPOCH.fetch_add(1, Ordering::AcqRel);
}

/// An actor that does not rest: its name, what it does, since when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Busy {
    pub name: String,
    /// "working", or "due in N ms".
    pub state: String,
    pub since: Duration,
}

/// Who does not rest now.
pub fn busy() -> Vec<Busy> {
    let t = now();
    let all = ACTORS.lock().unwrap_or_else(|p| p.into_inner());
    let mut out: Vec<Busy> = all
        .iter()
        .filter_map(|w| w.upgrade())
        .filter_map(|s| {
            let st = s.state.load(Ordering::Acquire);
            let state = match st {
                WORKING => "working".to_string(),
                PARKED => return None,
                at => format!("due in {} ms", (at - 2).saturating_sub(t) / 1_000_000),
            };
            Some(Busy { name: s.name.clone(), state, since: Duration::from_nanos(t.saturating_sub(s.since.load(Ordering::Acquire))) })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The names of the registered actors that live.
pub fn actors() -> Vec<String> {
    let all = ACTORS.lock().unwrap_or_else(|p| p.into_inner());
    let mut v: Vec<String> = all.iter().filter_map(|w| w.upgrade()).map(|s| s.name.clone()).collect();
    v.sort();
    v
}

/// `busy()` in one line.
pub fn said(busy: &[Busy]) -> String {
    if busy.is_empty() {
        return "nobody".into();
    }
    busy.iter().map(|b| format!("{} ({}, {} ms)", b.name, b.state, b.since.as_millis())).collect::<Vec<_>>().join(", ")
}

/// The program at rest, or the actors named.
#[derive(Debug, Clone)]
pub struct Rest {
    epoch: u64,
    at: u64,
    /// The actors asked of, by name; `None` — all of them.
    only: Option<Vec<String>>,
}

/// An actor that woke after a rest: its name, when after the rest, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Woke {
    pub name: String,
    pub after: Duration,
    pub why: &'static str,
}

/// Wait until no actor works or has a wake due, and nothing was handed over across the look; or say who did not rest
/// by `deadline`.
#[must_use = "Err: the program did not come to rest"]
pub fn reached(deadline: Instant) -> Result<Rest, Vec<Busy>> {
    loop {
        let before = EPOCH.load(Ordering::Acquire);
        let at = now();
        let b = busy();
        if b.is_empty() && EPOCH.load(Ordering::Acquire) == before {
            return Ok(Rest { epoch: before, at, only: None });
        }
        if Instant::now() >= deadline {
            return Err(b);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// [`reached`] of the actors whose names `which` takes alone: a test that shares its process with others asks of what
/// it drives. Work handed over to others does not count; theirs is not asked.
#[must_use = "Err: they did not come to rest"]
pub fn reached_by(deadline: Instant, which: impl Fn(&str) -> bool) -> Result<Rest, Vec<Busy>> {
    loop {
        let at = now();
        let b: Vec<Busy> = busy().into_iter().filter(|b| which(&b.name)).collect();
        if b.is_empty() {
            let only = actors().into_iter().filter(|n| which(n)).collect();
            return Ok(Rest { epoch: EPOCH.load(Ordering::Acquire), at, only: Some(only) });
        }
        if Instant::now() >= deadline {
            return Err(b);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Rest {
    /// Nothing moved since the rest; or who woke, when and why.
    pub fn still(&self) -> Result<(), Vec<Woke>> {
        if self.only.is_none() && EPOCH.load(Ordering::Acquire) == self.epoch {
            return Ok(());
        }
        let asked = |n: &str| self.only.as_ref().is_none_or(|o| o.iter().any(|x| x == n));
        let all = ACTORS.lock().unwrap_or_else(|p| p.into_inner());
        let mut woke: Vec<Woke> = all
            .iter()
            .filter_map(|w| w.upgrade())
            .filter(|s| asked(&s.name))
            .filter_map(|s| {
                let (t, why) = *s.woke.lock().unwrap_or_else(|p| p.into_inner());
                (t > self.at).then(|| Woke { name: s.name.clone(), after: Duration::from_nanos(t - self.at), why })
            })
            .collect();
        if woke.is_empty() && self.only.is_some() {
            return Ok(());
        }
        if woke.is_empty() {
            // work handed over, or an actor that came or went
            woke.push(Woke { name: "a hand-over".into(), after: Duration::ZERO, why: "work handed to an actor" });
        }
        Err(woke)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test of the process's registry at a time.
    static ONE: Mutex<()> = Mutex::new(());

    /// Test t4118 (rest-is-said D1): an actor held between its flag and its park, with work handed over meanwhile, is not
    /// at rest until its second pass parked; a wake inside a window is named with when and why.
    #[test]
    fn t4118_work_handed_over_between_the_flag_and_the_park_is_seen() {
        let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (go, wait) = std::sync::mpsc::channel::<&'static str>();
        let (passed, passes) = std::sync::mpsc::channel::<()>();
        let worker = {
            let flag = flag.clone();
            std::thread::spawn(move || {
                let me = Actor::new("t4118-worker");
                me.parked();
                while let Ok(why) = wait.recv() {
                    me.working(why);
                    // the flag a former test read as "done"
                    flag.store(true, Ordering::Release);
                    passed.send(()).unwrap();
                    if why == "first" {
                        // held between the flag and the park while a second pass is handed over
                        std::thread::sleep(Duration::from_millis(150));
                    }
                    me.parked();
                }
            })
        };
        let deadline = crate::test_deadline();
        assert!(reached(deadline).is_ok(), "{}", said(&busy()));
        go.send("first").unwrap();
        passes.recv().unwrap();
        assert!(flag.load(Ordering::Acquire));
        assert!(busy().iter().any(|b| b.name == "t4118-worker" && b.state == "working"), "the flag stood, the pass did not end");
        // a hand-over while it is held
        handed();
        go.send("second").unwrap();
        let rest = reached(deadline).expect("at rest after both passes");
        passes.recv().unwrap();
        assert!(passes.try_recv().is_err(), "the second pass had parked before the rest");
        assert!(rest.still().is_ok());
        // a wake inside a window
        go.send("third").unwrap();
        passes.recv().unwrap();
        let woke = rest.still().expect_err("a wake in the window");
        assert!(woke.iter().any(|w| w.name == "t4118-worker" && w.why == "third"), "{woke:?}");
        drop(go);
        worker.join().unwrap();
        assert!(!actors().contains(&"t4118-worker".to_string()), "a thread that ended is no actor");
    }
}
