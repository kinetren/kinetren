use super::*;
use std::sync::atomic::AtomicUsize;

fn until(what: &str, f: impl Fn() -> bool) {
    let deadline = crate::test_deadline();
    while !f() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Every test that holds a pause vote runs alone: a vote pauses the whole process's pausable classes.
static VOTES: Mutex<()> = Mutex::new(());

/// Test t2230: a lane runs one job at a time in its FIFO order, a pump drains its own queue and is
/// coalesced (a kick while due adds nothing, a kick while running runs it once more), and the
/// classes are taken in priority order when the pool is held.
#[test]
fn t2230_lanes_are_fifo_one_at_a_time_and_classes_run_in_order() {
    let lane = Lane::open("t2230:fifo", Class::Answer);
    let order = Arc::new(Mutex::new(Vec::new()));
    let inflight = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    for i in 0..60u32 {
        let (order, inflight, most) = (order.clone(), inflight.clone(), most.clone());
        lane.post(move |_| {
            let n = inflight.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(n, Ordering::SeqCst);
            std::thread::sleep(Duration::from_micros(200));
            order.lock().unwrap().push(i);
            inflight.fetch_sub(1, Ordering::SeqCst);
        });
    }
    assert!(lane.wait_idle(crate::test_deadline()));
    assert_eq!(*order.lock().unwrap(), (0..60).collect::<Vec<_>>(), "FIFO");
    assert_eq!(most.load(Ordering::SeqCst), 1, "two jobs of one lane ran at once");

    // a pump: its own queue, drained; kicks coalesce
    let q = Arc::new(Mutex::new(VecDeque::<u32>::new()));
    let runs = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(Mutex::new(Vec::new()));
    let pump = {
        let (q, runs, done) = (q.clone(), runs.clone(), done.clone());
        Lane::service("t2230:pump", Class::Answer, move |_| {
            runs.fetch_add(1, Ordering::SeqCst);
            // one item per run: the scheduler runs it again while it says More
            let Some(v) = q.lock().unwrap().pop_front() else { return Pump::Idle };
            done.lock().unwrap().push(v);
            if q.lock().unwrap().is_empty() { Pump::Idle } else { Pump::More }
        })
    };
    q.lock().unwrap().extend(0..10);
    for _ in 0..5 {
        pump.kick();
    }
    assert!(pump.wait_idle(crate::test_deadline()));
    assert_eq!(*done.lock().unwrap(), (0..10).collect::<Vec<_>>());
    assert!(runs.load(Ordering::SeqCst) <= 12, "kicks were not coalesced: {} runs", runs.load(Ordering::SeqCst));

    // priority: fill the lowered pool with held Background jobs, queue Visible, Background and Answer jobs; the Answer
    // runs at once (it has the normal pool, background-during-play D2), the rest wait for a lowered worker
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    // each holder has its own release: freeing them together would start the Visible and the
    // Background job in parallel, in either order (found-defects 463); one free slot shows the pick
    let releases: Vec<Arc<AtomicBool>> = (0..low_workers()).map(|_| Arc::new(AtomicBool::new(false))).collect();
    let entered = Arc::new(AtomicUsize::new(0));
    let holders: Vec<LaneRef> = releases
        .iter()
        .map(|release| {
            let l = Lane::open("t2230:hold", Class::Background);
            let (r, e) = (release.clone(), entered.clone());
            l.post(move |_| {
                e.fetch_add(1, Ordering::SeqCst);
                while !r.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            });
            l
        })
        .collect();
    until("the holders run", || entered.load(Ordering::SeqCst) == low_workers());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let bg = Lane::open("t2230:bg", Class::Background);
    let vis = Lane::open("t2230:vis", Class::Visible);
    let ans = Lane::open("t2230:ans", Class::Answer);
    let s = seen.clone();
    bg.post(move |_| s.lock().unwrap().push("background"));
    let s = seen.clone();
    vis.post(move |_| s.lock().unwrap().push("visible"));
    let s = seen.clone();
    ans.post(move |_| s.lock().unwrap().push("answer"));
    assert!(ans.wait_idle(crate::test_deadline()), "the person's answer waited behind background work");
    assert_eq!(*seen.lock().unwrap(), vec!["answer"], "a capped class took the kept worker");
    releases[0].store(true, Ordering::Release);
    assert!(bg.wait_idle(crate::test_deadline()) && vis.wait_idle(crate::test_deadline()));
    assert_eq!(*seen.lock().unwrap(), vec!["answer", "visible", "background"], "classes out of order");
    for r in &releases {
        r.store(true, Ordering::Release);
    }
    for h in &holders {
        assert!(h.wait_idle(crate::test_deadline()));
    }
}

/// Test t2231: while a vote is up the pausable classes start nothing and a running job's checkpoint
/// waits (no clock); the person's answers still run; the vote's drop resumes them.
#[test]
fn t2231_votes_pause_background_classes_and_resume_them() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let vis = Lane::open("t2231:thumbs", Class::Visible);
    let entered = Arc::new(AtomicBool::new(false));
    let passed = Arc::new(AtomicUsize::new(0));
    let go = Arc::new(AtomicBool::new(false));
    {
        let (entered, passed, go) = (entered.clone(), passed.clone(), go.clone());
        vis.post(move |ctx| {
            entered.store(true, Ordering::Release);
            while !go.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
            }
            for _ in 0..3 {
                if ctx.checkpoint() {
                    return;
                }
                passed.fetch_add(1, Ordering::SeqCst);
            }
        });
    }
    until("the job runs", || entered.load(Ordering::Acquire));
    // a play's PRESSURE holds them (background-during-play D1: the playing vote alone no longer does, t4533)
    let vote = Vote::new(why::PRESSED);
    vote.set(true);
    assert_eq!(paused() & why::PRESSED, why::PRESSED);
    go.store(true, Ordering::Release);
    let later = Arc::new(AtomicBool::new(false));
    let l2 = later.clone();
    vis.post(move |_| l2.store(true, Ordering::Release));
    let bg = Lane::open("t2231:index", Class::Background);
    let l3 = later.clone();
    bg.post(move |_| l3.store(true, Ordering::Release));
    let ans = Lane::open("t2231:save", Class::Answer);
    assert!(ans.post(|_| {}) != 0);
    assert!(ans.wait_idle(crate::test_deadline()), "a save waited for the pause");
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(passed.load(Ordering::SeqCst), 0, "a checkpoint passed while paused");
    assert!(!later.load(Ordering::Acquire), "a paused class started a job");
    assert!(stats().paused != 0);
    drop(vote);
    assert!(vis.wait_idle(crate::test_deadline()) && bg.wait_idle(crate::test_deadline()));
    assert_eq!(passed.load(Ordering::SeqCst), 3);
    assert!(later.load(Ordering::Acquire));
}

/// Test t2232: closing a lane drops its queued jobs unrun and its running job sees the cancel; a
/// keyed post supersedes the queued one of the same key; a cancelled token releases a job waiting
/// at a paused checkpoint; a panicking job leaves the worker alive.
#[test]
fn t2232_cancellation_supersede_and_panics() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let lane = Lane::open("t2232:close", Class::Answer);
    let started = Arc::new(AtomicBool::new(false));
    let saw_cancel = Arc::new(AtomicBool::new(false));
    let ran_after = Arc::new(AtomicBool::new(false));
    {
        let (started, saw) = (started.clone(), saw_cancel.clone());
        lane.post(move |ctx| {
            started.store(true, Ordering::Release);
            while !ctx.cancelled() {
                std::thread::sleep(Duration::from_millis(1));
            }
            saw.store(true, Ordering::Release);
        });
    }
    let r = ran_after.clone();
    lane.post(move |_| r.store(true, Ordering::Release));
    until("the first job runs", || started.load(Ordering::Acquire));
    let raw = lane.0.clone();
    drop(lane);
    until("the running job sees the close", || saw_cancel.load(Ordering::Acquire));
    assert!(raw.wait_idle(crate::test_deadline()));
    assert!(!ran_after.load(Ordering::Acquire), "a job of a closed lane ran");

    // supersede
    let lane = Lane::open("t2232:save", Class::Answer);
    let gate = Arc::new(AtomicBool::new(false));
    let g = gate.clone();
    lane.post(move |_| {
        while !g.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let wrote = Arc::new(Mutex::new(Vec::new()));
    for i in 0..5 {
        let w = wrote.clone();
        lane.post_keyed(7, Token::new(), move |_| w.lock().unwrap().push(i));
    }
    gate.store(true, Ordering::Release);
    assert!(lane.wait_idle(crate::test_deadline()));
    assert_eq!(*wrote.lock().unwrap(), vec![4], "only the newest of a key is written");

    // a token releases a paused checkpoint
    let vis = Lane::open("t2232:vis", Class::Visible);
    let tok = Token::new();
    let entered = Arc::new(AtomicBool::new(false));
    let stopped = Arc::new(AtomicBool::new(false));
    let hold = Arc::new(AtomicBool::new(false));
    {
        let (entered, stopped, hold) = (entered.clone(), stopped.clone(), hold.clone());
        vis.post_keyed(0, tok.clone(), move |ctx| {
            entered.store(true, Ordering::Release);
            while !hold.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
            }
            stopped.store(ctx.checkpoint(), Ordering::Release);
        });
    }
    until("the job runs", || entered.load(Ordering::Acquire));
    let vote = Vote::new(why::HELD);
    vote.set(true);
    hold.store(true, Ordering::Release);
    std::thread::sleep(Duration::from_millis(20));
    tok.cancel(why_cancel::ASKED);
    assert!(vis.wait_idle(crate::test_deadline()), "the cancel did not release the checkpoint");
    assert!(stopped.load(Ordering::Acquire));
    drop(vote);

    // a panic is contained
    let lane = Lane::open("t2232:panic", Class::Answer);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    lane.post(|_| panic!("t2232"));
    let ok = Arc::new(AtomicBool::new(false));
    let o = ok.clone();
    lane.post(move |_| o.store(true, Ordering::Release));
    assert!(lane.wait_idle(crate::test_deadline()));
    std::panic::set_hook(prev);
    assert!(ok.load(Ordering::Acquire), "a job after a panic did not run");
}

/// Test t2233: at rest the pool sleeps — its workers make no context switch while nothing is posted,
/// and one post wakes one of them.
#[cfg(target_os = "linux")]
#[test]
fn t2233_at_rest_no_worker_wakes() {
    let lane = Lane::open("t2233:one", Class::Answer);
    lane.post(|_| {});
    assert!(lane.wait_idle(crate::test_deadline()));
    let workers_now = || -> Vec<(String, u64)> {
        let mut v = Vec::new();
        for e in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() {
            let comm = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default();
            if comm.trim().starts_with("sched-") {
                let st = std::fs::read_to_string(e.path().join("status")).unwrap_or_default();
                let sw: u64 = st
                    .lines()
                    .filter(|l| l.contains("ctxt_switches"))
                    .filter_map(|l| l.split(':').nth(1)?.trim().parse::<u64>().ok())
                    .sum();
                v.push((e.file_name().to_string_lossy().into_owned(), sw));
            }
        }
        v.sort();
        v
    };
    // other tests of this binary post jobs too: wait for a quiet window, then require it stays quiet.
    // A worker just spawned carries its name only once it first runs (the thread names itself), so
    // on a loaded machine the pool is counted whole only when it rests (finish.sh 2026-11-09: 5 of 6)
    let deadline = crate::test_deadline();
    loop {
        let a = workers_now();
        std::thread::sleep(Duration::from_millis(1500));
        let b = workers_now();
        if a == b && a.len() == workers() + low_workers() && stats().running == 0 {
            break;
        }
        assert!(Instant::now() < deadline, "the pool never rested: {} of {} workers named", b.len(), workers() + low_workers());
    }
}

/// Test t2234: the trace says what ran: the post, the run (with its queue wait and outcome), the
/// cancel with its reason, the pause and the resume; the job's own records carry it as their cause.
#[test]
fn t2234_every_job_and_pause_is_traced() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let lane = Lane::open("t2234:lane", Class::Answer);
    let (mut ran, mut gone) = (0, 0);
    let items = trace::testing::capture(|| {
        ran = lane.post(|ctx| {
            trace::ev(Ev::Job).id(ctx.id()).aux(99).emit();
        });
        assert!(lane.wait_idle(crate::test_deadline()));
        let gate = Arc::new(AtomicBool::new(false));
        let g = gate.clone();
        lane.post(move |_| {
            while !g.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        gone = lane.post(|_| {});
        lane.cancel_queued(why_cancel::ASKED);
        gate.store(true, Ordering::Release);
        assert!(lane.wait_idle(crate::test_deadline()));
        let v = Vote::new(why::PLAYING);
        v.set(true);
        v.set(false);
    });
    let recs = trace::testing::recs(&items);
    let lane_name = trace::name("t2234:lane") as u64;
    let q = recs.iter().find(|r| r.kind() == Some(Ev::SchedQueue) && r.id == ran).expect("queued");
    assert_eq!((q.aux, q.a), (Class::Answer as u32, lane_name));
    let run = recs.iter().find(|r| r.kind() == Some(Ev::SchedRun) && r.id == ran).expect("ran");
    assert_eq!(run.c, outcome::DONE);
    let inner = recs.iter().find(|r| r.kind() == Some(Ev::Job) && r.id == ran).expect("its own record");
    assert_eq!(inner.cause, ran, "the job's record does not name it as its cause");
    let c = recs.iter().find(|r| r.kind() == Some(Ev::SchedCancel) && r.id == gone).expect("cancelled");
    assert_eq!(c.aux, why_cancel::ASKED);
    let p: Vec<u32> = recs.iter().filter(|r| r.kind() == Some(Ev::SchedPause)).map(|r| r.aux).collect();
    assert!(p.windows(2).any(|w| w == [1, 0]), "pause and resume: {p:?}");
}

/// Test t2256 (gpu-arbiter, D5): a thread's class follows its work — a scheduled job runs as its
/// lane's class, a block set by `with_class` as its own and the thread's class comes back after it,
/// a fresh thread is background.
#[test]
fn t2256_a_threads_class_follows_its_work() {
    let lane = Lane::open("t2256:visible", Class::Visible);
    let seen = Arc::new(Mutex::new(None));
    let s = seen.clone();
    lane.post(move |_| *s.lock().unwrap() = Some(current_class()));
    assert!(lane.wait_idle(crate::test_deadline()));
    assert_eq!(*seen.lock().unwrap(), Some(Class::Visible), "a job runs as its lane's class");

    std::thread::spawn(|| {
        assert_eq!(current_class(), Class::Background, "an untagged thread is background");
        let _now = with_class(Class::Now);
        {
            let _near = with_class(Class::Near);
            assert_eq!(current_class(), Class::Near);
        }
        assert_eq!(current_class(), Class::Now, "the outer class comes back");
    })
    .join()
    .unwrap();
}

/// t2953 (close-while-busy): a running job's `cancel_check` turns true when its lane closes, so the
/// layer under it (the render-ahead producer's stream history walk) stops with the lane.
#[test]
fn t2953_a_job_sees_its_lane_close_through_its_check() {
    let lane = Lane::open("t2953:close", Class::Near);
    let (tx, rx) = std::sync::mpsc::channel();
    let (go_tx, go) = std::sync::mpsc::channel::<()>();
    lane.post(move |ctx| {
        let check = ctx.cancel_check();
        tx.send(check()).unwrap();
        let _ = go.recv();
        tx.send(check()).unwrap();
    });
    assert!(!rx.recv().unwrap(), "a running job's check is false while its lane is open");
    lane.close();
    go_tx.send(()).unwrap();
    assert!(rx.recv().unwrap(), "the closed lane's job did not see it");
}

/// Test t3725 (one-process-tests): a waiter of an answer whose job is gone (superseded, cancelled) is told
/// at once, not at the end of its grace: a Ctrl+S replaced by a newer one stood its whole wait.
#[test]
fn t3725_an_abandoned_answer_ends_its_wait() {
    let (answer, reply) = Answer::<u32>::new();
    let waiter = std::thread::spawn(move || {
        let got = answer.take_within(crate::TEST_WAIT);
        (got, answer.abandoned())
    });
    drop(reply);
    let deadline = crate::test_deadline();
    while !waiter.is_finished() {
        // the wait itself is as long as the guard: an ended wait is one that ended early
        assert!(deadline.saturating_duration_since(Instant::now()) > crate::TEST_WAIT / 100, "the waiter stood out its grace");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(waiter.join().unwrap(), (None, true));
    let (answer, reply) = Answer::<u32>::new();
    reply.send(5);
    assert!(!answer.abandoned(), "a sent answer is not abandoned");
    assert_eq!(answer.take_within(Duration::ZERO), Some(5));
}

/// Test t3261 (found-defects 915): a thread of its own that parks under a vote hears the last one of its
/// reason go down, once, and nothing after its guard.
#[test]
fn t3261_a_parked_thread_hears_the_vote_go_down() {
    let heard = Arc::new(AtomicU64::new(0));
    let h = heard.clone();
    let guard = when_down(why::HELD, move || {
        h.fetch_add(1, Ordering::SeqCst);
    });
    let (a, b) = (Vote::new(why::HELD), Vote::new(why::HELD));
    a.set(true);
    b.set(true);
    let before = heard.load(Ordering::SeqCst);
    // other tests of the process hold this reason too: only a fall to none is told, and while `b` is up
    // there is none
    drop(a);
    assert_eq!(heard.load(Ordering::SeqCst), before, "told while a vote of the reason is up");
    b.set(false);
    let deadline = crate::test_deadline();
    while heard.load(Ordering::SeqCst) == before {
        assert!(Instant::now() < deadline, "the vote's end was not heard");
        b.set(true);
        b.set(false);
        std::thread::yield_now();
    }
    drop(guard);
    let after = heard.load(Ordering::SeqCst);
    let c = Vote::new(why::HELD);
    c.set(true);
    drop(c);
    assert_eq!(heard.load(Ordering::SeqCst), after, "heard past its guard");
}

/// Test t3265 (found-defects 843): a pump that panics on one item is run again for the items behind it; one
/// that panics every time stops after a bound and waits for a kick.
#[test]
fn t3265_a_panic_in_a_pump_ends_no_queue() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let items = Arc::new(Mutex::new(VecDeque::from([1u32, 2, 3])));
    let (done, left) = (Arc::new(Mutex::new(Vec::new())), items.clone());
    let d = done.clone();
    let lane = Lane::service("t3265", Class::Answer, move |_| {
        let Some(i) = left.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { return Pump::Idle };
        assert!(i != 2, "a broken item (test)");
        d.lock().unwrap().push(i);
        Pump::More
    });
    lane.kick();
    until("the items behind the broken one", || *done.lock().unwrap() == [1, 3]);
    let runs = Arc::new(AtomicU64::new(0));
    let r = runs.clone();
    let bad = Lane::service("t3265:bad", Class::Answer, move |_| -> Pump {
        r.fetch_add(1, Ordering::SeqCst);
        panic!("always (test)");
    });
    bad.kick();
    assert!(bad.wait_idle(crate::test_deadline()));
    let n = runs.load(Ordering::SeqCst);
    assert!((2..=20).contains(&n), "{n} runs of a pump that only panics");
}

/// t3641 (found-defects 1150): the close's vote pauses only `Visible`. With the playing vote and the closing vote up both
/// classes wait; the playing vote down (the close pauses the player) frees `Background` — the poster's lane runs — and keeps
/// `Visible` (the reel strips that took the poster's device inside the bounded exit) waiting until the closing vote goes.
#[test]
fn t3641_the_closing_vote_holds_visible_and_frees_background() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let playing = Vote::new(why::PRESSED);
    let closing = Vote::new(why::CLOSING);
    // every change of the mask is a record (spec-engine's M1): playing, playing+closing, closing, nothing
    let items = trace::testing::capture(|| {
        playing.set(true);
        closing.set(true);
        playing.set(false);
        playing.set(true);
    });
    let masks: Vec<u64> =
        trace::testing::recs(&items).iter().filter(|r| r.kind() == Some(Ev::SchedPause)).map(|r| r.a).collect();
    let (p, c) = (why::PRESSED as u64, why::CLOSING as u64);
    assert_eq!(masks, [p, p | c, c, p | c], "a change of the mask was not said");
    let ran = |name: &'static str, class: Class| {
        let lane = Lane::open(name, class);
        let done = Arc::new(AtomicBool::new(false));
        let d = done.clone();
        lane.post(move |_| d.store(true, Ordering::Release));
        (lane, done)
    };
    let (_vis, vis_done) = ran("t3641:strips", Class::Visible);
    let (_bg, bg_done) = ran("t3641:poster", Class::Background);
    assert!(class_paused(Class::Visible) && class_paused(Class::Background));
    // the close pauses the player: the poster's class is free, the strips' is not
    playing.set(false);
    assert!(!class_paused(Class::Background) && class_paused(Class::Visible));
    until("the Background job runs while the close holds Visible", || bg_done.load(Ordering::Acquire));
    assert!(!vis_done.load(Ordering::Acquire), "a Visible job ran under the closing vote");
    closing.set(false);
    until("the Visible job runs once the closing vote is down", || vis_done.load(Ordering::Acquire));
}

/// Test t4533 (background-during-play D1, the owner's 2026-12-06 rule: caches fill during play): a `PLAYING` vote pauses
/// nothing — a visible and a background job start and pass their checkpoints while it is up; a `PRESSED` vote pauses both
/// classes as the playing vote did, and the person's answers still run under it.
#[test]
fn t4533_a_play_pauses_nothing_its_pressure_pauses_the_background() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let playing = Vote::new(why::PLAYING);
    playing.set(true);
    assert!(!class_paused(Class::Visible) && !class_paused(Class::Background), "a play paused the background");
    let vis = Lane::open("t4533:thumbs", Class::Visible);
    let bg = Lane::open("t4533:index", Class::Background);
    let ran = Arc::new(AtomicUsize::new(0));
    for lane in [&vis, &bg] {
        let r = ran.clone();
        lane.post(move |ctx| {
            if !ctx.checkpoint() {
                r.fetch_add(1, Ordering::SeqCst);
            }
        });
    }
    assert!(vis.wait_idle(crate::test_deadline()) && bg.wait_idle(crate::test_deadline()));
    assert_eq!(ran.load(Ordering::SeqCst), 2, "the jobs did not run through a play");
    // pressure: nothing new starts, an answer still runs
    let pressed = Vote::new(why::PRESSED);
    pressed.set(true);
    assert!(class_paused(Class::Visible) && class_paused(Class::Background));
    assert!(!class_paused(Class::Answer));
    let later = Arc::new(AtomicBool::new(false));
    let l = later.clone();
    bg.post(move |_| l.store(true, Ordering::Release));
    let ans = Lane::open("t4533:save", Class::Answer);
    assert!(ans.post(|_| {}) != 0);
    assert!(ans.wait_idle(crate::test_deadline()), "an answer waited for the pressure");
    std::thread::sleep(Duration::from_millis(50));
    assert!(!later.load(Ordering::Acquire), "a background job started under pressure");
    drop(pressed);
    assert!(bg.wait_idle(crate::test_deadline()));
    assert!(later.load(Ordering::Acquire), "the pressure's drop did not resume the background");
}

/// Test t4532 (background-during-play D2): the pausable classes run on the lowered pool — a `background` and a `visible`
/// job land on a `sched-low-*` worker; a `now`, an `answer` and a `near` job never do. (The worker's lowering is the
/// host's, kt-prio's t4532b.)
#[test]
fn t4532_the_pausable_classes_run_on_the_lowered_pool() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let names = Arc::new(Mutex::new(Vec::<(Class, String)>::new()));
    let mut lanes = Vec::new();
    for (name, class) in [
        ("t4532:bg", Class::Background),
        ("t4532:vis", Class::Visible),
        ("t4532:now", Class::Now),
        ("t4532:answer", Class::Answer),
        ("t4532:near", Class::Near),
    ] {
        let lane = Lane::open(name, class);
        for _ in 0..4 {
            let n = names.clone();
            lane.post(move |_| {
                let me = std::thread::current().name().unwrap_or("").to_string();
                n.lock().unwrap().push((class, me));
            });
        }
        lanes.push(lane);
    }
    for lane in &lanes {
        assert!(lane.wait_idle(crate::test_deadline()));
    }
    let seen = names.lock().unwrap().clone();
    assert_eq!(seen.len(), 20);
    for (class, thread) in seen {
        assert_eq!(
            thread.starts_with("sched-low-"),
            class.pausable(),
            "a {class:?} job ran on {thread}: the pausable classes belong to the lowered pool, the rest to the normal one"
        );
    }
    assert!((1..=3).contains(&low_workers()), "the lowered pool is one to three workers");
}

/// Test t4538 (background-during-play 2.3, found-defects 1183: a poster ran 43 s and a thumbnail 16 s with no checkpoint
/// inside): a long job of a pausable lane whose deep code reaches `checkpoint_here` between its steps stops within one
/// step of a pressure vote, not at its end; it goes on when the vote drops; and the longest stretch between its
/// checkpoints is measured (the bound a pause waits at most).
#[test]
fn t4538_a_long_job_stops_within_its_step_under_pressure() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    reset_longest_stretch_for_tests();
    const STEPS: usize = 400;
    let step = Duration::from_millis(5);
    let done = Arc::new(AtomicUsize::new(0));
    let lane = Lane::open("t4538:long", Class::Background);
    {
        let done = done.clone();
        lane.post(move |_| {
            for _ in 0..STEPS {
                // deep code: no Ctx at hand, the thread's job is reached through checkpoint_here
                if checkpoint_here() {
                    return;
                }
                std::thread::sleep(step);
                done.fetch_add(1, Ordering::SeqCst);
            }
        });
    }
    until("the long job runs", || done.load(Ordering::SeqCst) >= 10);
    let pressed = Vote::new(why::PRESSED);
    pressed.set(true);
    // the step under way ends, then the job stands at its next checkpoint
    let at = done.load(Ordering::SeqCst);
    let mut stood = 0;
    for _ in 0..200 {
        std::thread::sleep(step);
        stood = done.load(Ordering::SeqCst);
        if stood == at + 1 || stood == at {
            continue;
        }
        break;
    }
    assert!(stood <= at + 1, "the job ran {} steps past the vote: no checkpoint stopped it", stood - at);
    assert!(stood < STEPS, "the job ran to its end under the pressure");
    drop(pressed);
    assert!(lane.wait_idle(crate::test_deadline()));
    assert_eq!(done.load(Ordering::SeqCst), STEPS, "the job did not go on when the pressure dropped");
    // a checkpoint every step: the longest stretch is a step's, not the job's
    let longest = longest_stretch(Class::Background);
    // the job's whole length is STEPS steps; a stretch of half of it would mean the checkpoints were not inside
    assert!(longest >= step && longest < step * (STEPS as u32 / 2), "the stretch between checkpoints was {longest:?}, not a step's");
}

/// Test t4535b (background-during-play D2, the control of t4535): a play-path lock taken on a lowered worker is recorded
/// with its name and thread; taken on a normal worker it is not.
#[test]
fn t4535b_a_lowered_worker_taking_a_play_lock_is_recorded() {
    let _v = VOTES.lock().unwrap_or_else(|e| e.into_inner());
    let bg = Lane::open("t4535b:bg", Class::Background);
    let ans = Lane::open("t4535b:ans", Class::Answer);
    bg.post(|_| note_play_lock("t4535b lock (lowered)"));
    ans.post(|_| note_play_lock("t4535b lock (normal)"));
    assert!(bg.wait_idle(crate::test_deadline()) && ans.wait_idle(crate::test_deadline()));
    let taken = play_locks_taken_lowered();
    assert!(taken.iter().any(|t| t.starts_with("t4535b lock (lowered) by sched-low-")), "not recorded: {taken:?}");
    assert!(!taken.iter().any(|t| t.starts_with("t4535b lock (normal)")), "a normal worker's lock recorded: {taken:?}");
}
