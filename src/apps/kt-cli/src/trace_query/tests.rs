use super::*;
use kt_time::trace::{exec, mix, play, stream, wait};

const MS: u64 = 1_000_000;

fn rec(ev: Ev, t: u64, f: impl FnOnce(&mut Rec)) -> Rec {
    let mut r = Rec { t, ev: ev as u16, th: 1, ..Default::default() };
    f(&mut r);
    r
}

fn run_of(mut recs: Vec<Rec>) -> Run {
    recs.sort_by_key(|r| r.t);
    let mut run = Run { label: "test".into(), recs, ..Default::default() };
    run.threads.insert(1, "preview-compose".into());
    run.threads.insert(2, "prefetch".into());
    run.names.insert(77, "datamosh:search".into());
    run
}

/// A paused frame that waits 2 s: a decode, then a stream history computed by the prefetch thread.
fn paused_wait() -> Run {
    let key = 1u64 << 63 | 5;
    let mut v = vec![];
    for (id, at, done_ok) in [(1u64, 0, false), (2, 300 * MS, false), (3, 2000 * MS, true)] {
        v.push(rec(Ev::FrameAsk, at, |r| {
            r.id = id;
            r.a = 9000;
        }));
        v.push(rec(Ev::FramePlan, at + MS, |r| {
            r.id = id;
            r.dur = 2 * MS;
            r.aux = 2;
            r.b = u64::from(!done_ok);
        }));
        if !done_ok {
            v.push(rec(Ev::FrameWait, at + MS, |r| {
                r.id = id;
                r.aux = wait::DECODE;
                r.a = key;
            }));
        }
        v.push(rec(Ev::StreamRun, at + MS, |r| {
            r.id = 9;
            r.cause = id;
            r.dur = MS;
            r.a = 120;
            r.b = if done_ok { 0 } else { 60 };
            r.aux = if done_ok { stream::RENDERED } else { stream::SHORT };
        }));
        v.push(rec(Ev::FrameExec, at + 4 * MS, |r| {
            r.id = id;
            r.dur = 10 * MS;
            r.aux = if done_ok { exec::COMPLETE | exec::MEMO_STORED } else { 0 };
        }));
        v.push(rec(Ev::FrameDone, at + 15 * MS, |r| {
            r.id = id;
            r.a = 9000;
            r.aux = done_ok as u32;
        }));
    }
    v.push(rec(Ev::DecReq, MS, |r| {
        r.id = key;
        r.cause = 1;
        r.a = 3;
        r.b = 9000;
    }));
    v.push(rec(Ev::Decoded, 400 * MS, |r| {
        r.id = key;
        r.a = 3;
        r.b = 9000;
    }));
    v.push(rec(Ev::StreamAdvance, 410 * MS, |r| {
        r.th = 2;
        r.id = 9;
        r.dur = 1500 * MS;
        r.a = 120;
        r.b = 60;
        r.c = 60;
        r.aux = stream::DONE;
    }));
    for k in 0..60u64 {
        v.push(rec(Ev::ComputeJob, 420 * MS + k * 24 * MS, |r| {
            r.th = 2;
            r.dur = 20 * MS;
            r.aux = 77;
            r.b = 4 * MS;
        }));
    }
    run_of(v)
}

/// Test t2146: "why was the preview Loading": the stretch of a paused frame's wait, its waits ranked
/// by time (the stream history first, the decode next), and the critical path of its last composite.
#[test]
fn t2146_loading_ranks_the_waits() {
    let run = paused_wait();
    let st = stretches(&run, 180 * MS);
    assert_eq!(st.len(), 1, "{st:?}");
    assert_eq!(st[0].frames, vec![1, 2, 3]);
    assert!(st[0].shown);
    let out = loading(&run, None, None);
    println!("{out}");
    let lines: Vec<&str> = out.lines().filter(|l| l.contains(" ms  ")).collect();
    assert!(lines[0].contains("stream history"), "{out}");
    assert!(lines[0].contains("computed 60 positions"), "{out}");
    assert!(out.contains("compute datamosh:search ×60"), "{out}");
    assert!(out.contains("decoded frames (1 keys"), "{out}");
    assert!(out.contains("the last composite (3)") && out.contains("done at") && out.contains("complete"), "{out}");
    // the UI's own scrim records decide the stretch when it recorded them
    let mut ui = run.clone();
    ui.recs.push(rec(Ev::Loading, 180 * MS, |r| r.aux = 1));
    ui.recs.push(rec(Ev::Loading, 2016 * MS, |r| r.aux = 0));
    ui.recs.sort_by_key(|r| r.t);
    let st = stretches(&ui, 180 * MS);
    assert_eq!(st.len(), 1);
    assert_eq!(st[0].to, 2016 * MS);
}

/// Test t2417 (catch-up-shows-loading): a Loading stretch whose scrim came with a stream stage short
/// says the history was catching up and by how much; one that came with nothing short does not.
#[test]
fn t2417_a_loading_stretch_over_a_catch_up_says_so() {
    let mut run = paused_wait();
    run.recs.push(rec(Ev::Loading, 180 * MS, |r| {
        r.aux = 1;
        r.b = 37;
    }));
    run.recs.push(rec(Ev::Loading, 900 * MS, |r| r.aux = 0));
    run.recs.push(rec(Ev::Loading, 1180 * MS, |r| r.aux = 1));
    run.recs.push(rec(Ev::Loading, 2016 * MS, |r| r.aux = 0));
    run.recs.sort_by_key(|r| r.t);
    let st = stretches(&run, 180 * MS);
    assert_eq!(st.iter().map(|s| s.catching_up).collect::<Vec<_>>(), vec![37, 0], "{st:?}");
    let out = loading(&run, None, None);
    assert_eq!(out.matches("catching up").count(), 1, "{out}");
    assert!(out.contains("catching up: 37 positions short"), "{out}");
}

/// A loop of three ticks over three laps: kept composites, one evicted, one whose key moved; the
/// kept mix replays on the second lap but for a chunk never kept in the lap context.
fn looped() -> Run {
    let mut v = vec![
        rec(Ev::Play, 0, |r| {
            r.aux = play::REGION;
            r.b = 9000;
            r.c = 9000 + 3 * 3000;
        }),
        rec(Ev::Play, MS, |r| r.aux = play::PLAY),
    ];
    let mut id = 100;
    let mut frame = |v: &mut Vec<Rec>, at: u64, tick: u64, key: u64, flags: u32| {
        id += 1;
        let i = id;
        v.push(rec(Ev::FrameAsk, at, |r| {
            r.id = i;
            r.a = tick;
        }));
        v.push(rec(Ev::FrameExec, at + MS, |r| {
            r.id = i;
            r.a = key;
            r.dur = if flags & exec::MEMO_HIT != 0 { MS } else { 30 * MS };
            r.aux = flags;
        }));
        v.push(rec(Ev::FrameDone, at + 32 * MS, |r| {
            r.id = i;
            r.a = tick;
            r.aux = 1;
        }));
        if flags & exec::MEMO_STORED != 0 {
            v.push(rec(Ev::MemoStore, at + 31 * MS, |r| r.id = key));
        }
    };
    let stored = exec::COMPLETE | exec::MEMO_STORED;
    let hit = exec::COMPLETE | exec::MEMO_HIT;
    // lap 0
    frame(&mut v, 10 * MS, 9000, 11, stored);
    frame(&mut v, 50 * MS, 12000, 12, stored);
    frame(&mut v, 90 * MS, 15000, 13, stored);
    v.push(rec(Ev::Play, 120 * MS, |r| r.aux = play::WRAP));
    // lap 1: tick 1 kept; tick 2 evicted meanwhile; tick 3's key moved
    v.push(rec(Ev::MemoEvict, 125 * MS, |r| {
        r.id = 12;
        r.cause = 99;
    }));
    frame(&mut v, 130 * MS, 9000, 11, hit);
    frame(&mut v, 170 * MS, 12000, 12, stored);
    frame(&mut v, 210 * MS, 15000, 14, stored);
    v.push(rec(Ev::MixChunk, 135 * MS, |r| r.aux = mix::REPLAY));
    v.push(rec(Ev::MixChunk, 175 * MS, |r| {
        r.aux = mix::KEPT;
        r.c = 1 | 1 << 8;
    }));
    v.push(rec(Ev::Play, 240 * MS, |r| r.aux = play::WRAP));
    // lap 2: all kept
    frame(&mut v, 250 * MS, 9000, 11, hit);
    frame(&mut v, 290 * MS, 12000, 12, hit);
    frame(&mut v, 330 * MS, 15000, 14, hit);
    v.push(rec(Ev::Play, 360 * MS, |r| r.aux = play::PAUSE));
    run_of(v)
}

/// Test t2147: "pass N over the loop": per lap the kept and composed frames, and for every frame
/// composed again on a later lap the reason (evicted, key moved), and the kept mix's misses.
#[test]
fn t2147_loop_names_why_a_frame_was_composed_again() {
    let run = looped();
    let b = lap_bounds(&run);
    assert_eq!(b.len(), 3, "{b:?}");
    let out = laps(&run);
    println!("{out}");
    let rows: Vec<&str> =
        out.lines().filter(|l| l.split_whitespace().nth(1).is_some_and(|w| w.starts_with('+'))).collect();
    let cols = |l: &str| l.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(cols(rows[0])[3..6], ["3", "0", "3"], "lap 0: three composed");
    assert_eq!(cols(rows[1])[3..6], ["3", "1", "2"], "lap 1: one kept, two composed again");
    assert!(out.contains("1 × evicted from the kept composites before this lap"), "{out}");
    assert!(out.contains("1 × the frame's key changed since the last lap"), "{out}");
    assert!(out.contains("lap context never kept ×1"), "{out}");
    let lap2 = cols(rows.last().unwrap());
    assert_eq!(lap2[3..6], ["3", "3", "0"], "lap 2: all kept");
}

/// Test t3269 (found-defects 846; capability `telemetry`): a lap is what was played. The render thread's
/// own seek behind Play cuts no empty lap, the opening's seek (in either order with the region's record)
/// and a click of a paused transport start none, a seek while playing starts one.
#[test]
fn t3269_a_lap_is_what_was_played() {
    let p = |t: u64, aux: u32, a: u64| rec(Ev::Play, t * MS, |r| (r.aux, r.a) = (aux, a));
    let region = |t: u64| rec(Ev::Play, t * MS, |r| (r.aux, r.b, r.c) = (play::REGION, 9000, 99_000));
    let laps_of = |open: [Rec; 2]| {
        let mut v = open.to_vec();
        v.extend([
            p(3, play::SEEK, 9000),
            p(100, play::PLAY, 9000),
            p(101, play::SEEK, 9000),
            p(200, play::WRAP, 9500),
            p(250, play::SEEK, 20_000),
            p(300, play::PAUSE, 0),
            p(310, play::SEEK, 9000),
        ]);
        lap_bounds(&run_of(v)).into_iter().map(|(a, b, ..)| (a / MS, b / MS)).collect::<Vec<_>>()
    };
    let want = vec![(101, 200), (200, 250), (250, 300)];
    assert_eq!(laps_of([p(1, play::SEEK, 9000), region(2)]), want, "the seek first");
    assert_eq!(laps_of([region(1), p(2, play::SEEK, 9000)]), want, "the region first");
}

/// Test t2148: "the slowest frames and their critical path": ordered by ask → done, each with its
/// plan, stream runs, compute and executor lines.
#[test]
fn t2148_slow_frames_carry_their_critical_path() {
    let mut run = paused_wait();
    if let Some(d) = run.recs.iter_mut().find(|r| r.kind() == Some(Ev::FrameDone) && r.id == 3) {
        d.t += 30 * MS;
    }
    for k in 0..3u64 {
        run.recs.push(rec(Ev::ComputeJob, 2001 * MS + k, |r| {
            r.cause = 3;
            r.dur = 5 * MS;
            r.aux = 77;
        }));
    }
    run.recs.sort_by_key(|r| r.t);
    let out = slow(&run, 2);
    println!("{out}");
    let heads: Vec<&str> = out.lines().filter(|l| l.starts_with("-- frame")).collect();
    assert_eq!(heads.len(), 2);
    assert!(heads[0].contains("frame 3") && heads[0].contains("45.0 ms"), "{out}");
    assert!(out.contains("compute datamosh:search ×3: 15.0 ms"), "{out}");
    assert!(out.contains("stream stage of clip 9 at position 120: short of history (60 positions lacked)"), "{out}");
    assert!(out.contains("executor at"), "{out}");
}

/// Test t2149: "what ran in this window", one frame's life, and the exports a tool reads: JSON
/// lines and a Chrome trace that parses, with the threads named.
#[test]
fn t2149_window_frame_and_exports() {
    let run = paused_wait();
    let out = during(&run, 400 * MS, 1000 * MS);
    println!("{out}");
    assert!(out.contains("prefetch"), "{out}");
    assert!(out.contains("compute_job:datamosh:search"), "{out}");
    let f = frame(&run, 1);
    assert!(f.contains("asked +0.001 (prio 0) → decoded +0.400"), "{f}");
    let d = dump(&run, None, None);
    assert_eq!(d.lines().count(), run.recs.len());
    assert!(d.lines().all(|l| serde_json::from_str::<serde_json::Value>(l).is_ok()));
    let c: serde_json::Value = serde_json::from_str(&chrome(&run)).expect("chrome JSON");
    let evs = c["traceEvents"].as_array().unwrap();
    assert!(evs.iter().any(|e| e["name"] == "thread_name" && e["args"]["name"] == "prefetch"));
    assert!(evs.iter().any(|e| e["name"] == "compute_job:datamosh:search" && e["ph"] == "X"));
}

/// Test t2243 (one-scheduler): `during` names what the scheduler did in the window — each job by
/// its class and lane, a pause and a resume, a cancel, and a blocking call on the UI thread.
#[test]
fn t2243_during_names_scheduled_jobs_pauses_and_blocking_calls() {
    use kt_time::sched::Class;
    let mut run = run_of(vec![
        rec(Ev::SchedQueue, 10 * MS, |r| {
            r.id = 5;
            r.aux = Class::Visible as u32;
            r.a = 41;
        }),
        rec(Ev::SchedRun, 11 * MS, |r| {
            r.id = 5;
            r.aux = Class::Visible as u32;
            r.a = 41;
            r.dur = 30 * MS;
        }),
        rec(Ev::SchedPause, 50 * MS, |r| {
            r.aux = 1;
            r.a = kt_time::sched::why::PLAYING as u64;
        }),
        rec(Ev::SchedCancel, 60 * MS, |r| {
            r.id = 6;
            r.aux = kt_time::sched::why_cancel::CLOSED;
            r.a = 42;
        }),
        rec(Ev::SchedPause, 90 * MS, |r| r.aux = 0),
        rec(Ev::Block, 95 * MS, |r| {
            r.aux = kt_time::block::kind::FSYNC;
            r.a = kt_time::block::role::UI as u64;
            r.dur = 7 * MS;
        }),
    ]);
    run.names.insert(41, "thumbs".into());
    run.names.insert(42, "analysis".into());
    let o = during(&run, 0, 200 * MS);
    for want in [
        "sched_queue:visible:thumbs",
        "sched_run:visible:thumbs",
        "sched_pause",
        "sched_resume",
        "sched_cancel:analysis",
        "block:ui:fsync",
    ] {
        assert!(o.contains(want), "{want} missing in:\n{o}");
    }
}

/// Test t3253 (gpu-waits-named, found-defects 835): a frame whose executor stood says what it stood on —
/// the lock and who else was inside the file — in `frame` and in `during`; another thread's wait and one
/// outside the executor are not the frame's.
#[test]
fn t3253_a_standing_frame_names_what_it_waited_for() {
    let mut run = run_of(vec![
        rec(Ev::FrameAsk, 10 * MS, |r| r.id = 7),
        rec(Ev::FramePlan, 10 * MS, |r| r.id = 7),
        rec(Ev::FrameExec, 11 * MS, |r| {
            r.id = 7;
            r.dur = 4820 * MS;
        }),
        rec(Ev::FrameDone, 10 * MS, |r| {
            r.id = 7;
            r.aux = 1;
            r.dur = 4822 * MS;
        }),
        rec(Ev::GpuWait, 12 * MS, |r| {
            r.aux = 51;
            r.a = kt_time::trace::gpu_wait::LOCK;
            r.dur = 4818 * MS;
        }),
        rec(Ev::GpuWait, 12 * MS, |r| {
            r.th = 9;
            r.aux = 52;
            r.a = kt_time::trace::gpu_wait::FILE;
            r.dur = 4817 * MS;
        }),
        rec(Ev::GpuWait, 5000 * MS, |r| {
            r.aux = 53;
            r.a = kt_time::trace::gpu_wait::CALL;
            r.b = 54;
            r.dur = 2 * MS;
        }),
    ]);
    for (n, s) in [(51, "pass times"), (52, "pass times write"), (53, "submit"), (54, "preview")] {
        run.names.insert(n, s.into());
    }
    let f = frame(&run, 7);
    assert!(f.contains("lock pass times for 4818"), "{f}");
    assert!(!f.contains("file pass times write") && !f.contains("call submit"), "{f}");
    let d = during(&run, 0, 6000 * MS);
    for want in ["gpu_wait:lock pass times", "gpu_wait:file pass times write", "gpu_wait:call submit (preview)"] {
        assert!(d.contains(want), "{want} missing in:\n{d}");
    }
}

/// t2300 (memory-ledger): the ledger's sizings and the grants they changed are records, and
/// `trace memory` prints both sizings and the stream tenant's last cap.
#[test]
fn t2300_the_ledger_is_in_the_trace_and_the_query_reads_it() {
    crate::alone::own_process!();
    use kt_time::mem::{Ledger, Tenant};
    const MB: u64 = 1 << 20;
    let l: &'static Ledger = Box::leak(Box::new(Ledger::new()));
    l.set_probe(|| Some(2000 * MB));
    let kept = l.open(Tenant::Kept, 0);
    let hist = l.open(Tenant::History, 256 * MB);
    let items = kt_time::trace::testing::capture(|| {
        hist.want(800 * MB);
        kept.want(900 * MB); // takes back the stream grant
        kept.want(900 * MB); // the same: nothing
    });
    // this ledger's records only: other tests of the process record their own
    let mine: Vec<Rec> = kt_time::trace::testing::recs(&items)
        .into_iter()
        .filter(|r| matches!(r.kind(), Some(Ev::MemBudget | Ev::MemGrant)))
        .collect();
    let budgets: Vec<_> = mine.iter().filter(|r| is(r, Ev::MemBudget)).collect();
    assert_eq!(budgets.len(), 2, "two sizings: {mine:?}");
    let grants: Vec<_> = mine.iter().filter(|r| is(r, Ev::MemGrant)).collect();
    assert!(grants.iter().any(|r| r.aux == Tenant::History as u32 && r.b == 356 * MB), "the stream grant taken back");
    // the first sizing names every growing tenant, the second the composites' new grant; the third,
    // unchanged, writes nothing
    assert_eq!(grants.iter().filter(|r| r.aux == Tenant::Kept as u32).count(), 2, "the unchanged sizing wrote nothing");
    let out = memory(&run_of(mine));
    assert_eq!(out.matches("budget ").count(), 2, "{out}");
    assert!(out.contains("history   cap 356 MB"), "{out}");
}

/// t2396 (frames-cache-growth): `trace memory` prints the frames cache's sizings, each tenant's bytes
/// at the last busy second, the process's peak with the part the caches held and the rest named, and
/// the frames cache's evictions a second.
#[test]
fn t2396_memory_names_the_frames_cap_and_the_whole_process() {
    use kt_time::mem::Tenant;
    const MB: u64 = 1 << 20;
    const S: u64 = 1_000_000_000;
    let mut v = vec![
        rec(Ev::FramesCap, S, |r| {
            r.a = 1600 * MB;
            r.b = 200 * MB;
            r.c = 1200 * MB;
            r.aux = 720;
        }),
        rec(Ev::MemSample, 2 * S, |r| {
            r.a = 3000 * MB;
            r.b = 1000 * MB;
        }),
        rec(Ev::MemSample, 3 * S, |r| {
            r.a = 4700 * MB;
            r.b = 2500 * MB;
        }),
        rec(Ev::MemUsed, 3 * S, |r| {
            r.aux = Tenant::Frames as u32;
            r.a = 1500 * MB;
            r.b = 1664 * MB;
        }),
    ];
    for i in 0..5 {
        v.push(rec(Ev::CacheEvict, 4 * S + i, |_| {}));
    }
    v.push(rec(Ev::CacheEvict, 5 * S, |_| {}));
    let out = memory(&run_of(v));
    assert!(out.contains("frames cache 720 lines: cap 1600 MB, window 200 MB, loop 1200 MB"), "{out}");
    assert!(out.contains("frames    holds 1500 MB of cap 1664 MB"), "{out}");
    assert!(out.contains("process peak 4700 MB") && out.contains("the caches 2500 MB, the rest 2200 MB"), "{out}");
    assert!(out.contains("frames cache evictions: 6 in 2 seconds with any, at most 5 in one"), "{out}");
}

/// Test t2263 (gpu-arbiter): `gpu` reports the ring by class — admissions and their waits, the pieces
/// of a cut frame, a stopped history, compute jobs by class, and the display presents' wait.
#[test]
fn t2263_gpu_reports_the_ring_by_class() {
    use kt_time::sched::Class;
    let mut v = vec![
        rec(Ev::GpuAdmit, 0, |r| {
            r.id = 3;
            r.aux = Class::Now as u32;
            r.c = 1;
            r.dur = 2 * MS;
        }),
        rec(Ev::GpuAdmit, 10 * MS, |r| {
            r.id = 3;
            r.aux = Class::Near as u32;
            r.c = 1;
            r.dur = 9 * MS;
        }),
        // t2747: the preview's own device on GL fronts the person's frame without a display
        rec(Ev::GpuAdmit, 20 * MS, |r| {
            r.id = 5;
            r.aux = Class::Now as u32;
            r.c = 2;
            r.dur = MS;
        }),
        rec(Ev::StreamStop, 30 * MS, |r| {
            r.id = 2;
            r.aux = kt_time::trace::stop::PREFETCH;
        }),
        rec(Ev::ComputeJob, 40 * MS, |r| {
            r.id = Class::Near as u64;
            r.b = 5 * MS;
        }),
    ];
    for i in 0..3 {
        v.push(rec(Ev::GpuPiece, (50 + i) * MS, |r| {
            r.id = 3;
            r.aux = Class::Offline as u32;
            r.a = i;
        }));
    }
    for (i, d) in [4u64, 6, 30].into_iter().enumerate() {
        v.push(rec(Ev::FrameWait, (100 + 10 * i as u64) * MS, |r| {
            r.aux = wait::DEVICE;
            r.dur = d * MS;
        }));
    }
    let o = gpu(&run_of(v));
    for want in [
        "ring 3 (carries the display)",
        "ring 5 (fronts the person's frame)",
        "now",
        "near",
        "max 9.0 ms",
        "offline",
        "3 pieces cut",
        "compute jobs near",
        "stopped by prefetch: 1",
        "display presents 3: device wait p50 6.0 ms",
        "max 30.0 ms",
    ] {
        assert!(o.contains(want), "{want:?} missing:\n{o}");
    }
}

/// Test t2362 (stream-history-on-device, found-defects 398): `gpu` tells a late start from a late
/// signal: per class, how long a compute job waited before the device started it, its run on the
/// device and the wait for its buffers after it ended; a device with no timestamps is said so.
#[test]
fn t2362_gpu_tells_a_late_start_from_a_late_signal() {
    use kt_time::sched::Class;
    let mut v = Vec::new();
    // near: submitted at 0, started 40 ms later, ran 1 ms, buffers back 2 ms after the end
    for i in 0..3u64 {
        let base = i * 100 * MS;
        v.push(rec(Ev::GpuStart, base + 43 * MS, |r| {
            r.id = Class::Near as u64;
            r.a = base;
            r.b = base + 40 * MS;
            r.c = base + 41 * MS;
            r.aux = 12;
        }));
    }
    v.push(rec(Ev::GpuStart, 900 * MS, |r| {
        r.id = Class::Now as u64;
        r.a = 899 * MS;
        r.aux = u32::MAX;
    }));
    let o = gpu(&run_of(v));
    for want in ["near", "3 on the device: start after submit p50 40.0 ms", "run p50 1.0 ms", "buffers after end p50 2.0 ms", "≤ 12 µs", "1 with no device timestamps"] {
        assert!(o.contains(want), "{want:?} missing:\n{o}");
    }
}

/// Test t2863 (datamosh-history-wait D1, found-defects 693): a job's pieces are one job however far
/// apart their records were written: the wait for its buffers is read from its LAST piece's end, and
/// a piece that ended before the job's admission waits is not a buffer wait.
#[test]
fn t2863_a_jobs_pieces_read_as_one_job() {
    use kt_time::sched::Class;
    let mut v = Vec::new();
    // two near jobs on the prefetch thread, each of five pieces 100 ms apart (the admission waits
    // between them), the last piece ending 3 ms before its buffers came back; the records are written
    // at the end, each with its own instant a microsecond apart
    for j in 0..2u64 {
        let base = j * 1000 * MS;
        let back = base + 405 * MS;
        v.push(rec(Ev::ComputeJob, base, |r| {
            r.th = 2;
            r.dur = 406 * MS;
            r.id = Class::Near as u64;
        }));
        for p in 0..5u64 {
            v.push(rec(Ev::GpuStart, back + p * 1000, |r| {
                r.th = 2;
                r.id = Class::Near as u64;
                r.a = base + p * 100 * MS;
                r.b = r.a + MS;
                r.c = r.a + 2 * MS;
                r.aux = 50;
            }));
        }
    }
    let o = gpu(&run_of(v));
    assert!(o.contains("10 on the device"), "{o}");
    assert!(o.contains("buffers after end p50 3.0 ms p95 3.0 ms"), "the buffers were read from every piece:\n{o}");
}

/// Test t2364 (stream-history-on-device, found-defects 394): `loop` counts, per lap, the stream history
/// positions the walks computed and how many were distinct.
#[test]
fn t2364_loop_counts_the_history_walked_and_distinct() {
    let mut run = looped();
    let b = lap_bounds(&run);
    let (a0, _, _, _) = b[0];
    // lap 0: two batches over 0..40 and a re-walk of 20..30
    for (at, first, n) in [(1, 0u64, 32u64), (2, 32, 8), (3, 20, 10)] {
        run.recs.push(rec(Ev::StreamWalk, a0 + at * MS, |r| {
            r.a = first;
            r.b = n;
        }));
    }
    run.recs.sort_by_key(|r| r.t);
    assert_eq!(walked_in(&run, b[0].0, b[0].1), (50, 40));
    let out = laps(&run);
    assert!(out.contains("history: 50 positions walked, 40 distinct;"), "{out}");
}

/// Test t2438 (gpu-throughput D6, found-defects 480, 486): `gpu` reports a class's admission waits
/// against its compute jobs' wall, the device's idle time between consecutive pieces and how many were
/// submitted before the earlier one ended, and the executors.
#[test]
fn t2438_gpu_tells_admission_from_device() {
    use kt_time::sched::Class;
    let mut v = Vec::new();
    // a near job of 100 ms wall that waited 60 ms for admission over three pieces
    v.push(rec(Ev::ComputeJob, 0, |r| {
        r.id = Class::Near as u64;
        r.dur = 100 * MS;
    }));
    for (i, wait) in [0u64, 30, 30].iter().enumerate() {
        v.push(rec(Ev::GpuAdmit, i as u64 * 30 * MS, |r| {
            r.aux = Class::Near as u32;
            r.dur = wait * MS;
            r.id = 1;
        }));
    }
    // pieces: [0,10) submitted at 0; [12,22) submitted at 11 (after the end: 2 ms idle); [22,32) submitted at 20
    // (a device start of 0 reads as "unknown": the pieces start a second in)
    for (a, b, c) in [(1000u64, 1000u64, 1010u64), (1011, 1012, 1022), (1020, 1022, 1032)] {
        v.push(rec(Ev::GpuStart, (c + 1) * MS, |r| {
            r.id = Class::Near as u64;
            r.a = a * MS;
            r.b = b * MS;
            r.c = c * MS;
            r.aux = 10;
        }));
        v.push(rec(Ev::GpuExec, a * MS, |r| r.id = 1));
    }
    v.sort_by_key(|r| r.t);
    let o = gpu(&run_of(v));
    for want in [
        "admission waits 60.0 ms of the compute jobs' wall 100.0 ms (60 %)",
        "pieces on the device 3: busy 30.0 ms, idle between consecutive pieces 2.0 ms (gaps under 100.0 ms), 2.0 ms of it with nothing queued",
        "1 of 2 submitted before the earlier ended",
        "executors: device 3 pieces, processor 0",
    ] {
        assert!(o.contains(want), "{want:?} missing:\n{o}");
    }
}

/// Test t2572 (load-report-into-trace): the load report's header is in the trace — `trace machine`
/// names the run, its start on the clock and every fact (each adapter, the cards the monitors hang
/// off, the power choice, the program's local clock); `summary` carries the same lines and `dump`
/// starts with them as one JSON line.
#[test]
fn t2572_machine_summary_and_dump_carry_the_machine() {
    let mut run = run_of(vec![rec(Ev::Load, MS, |r| r.a = 1000)]);
    run.pid = 4242;
    run.start_unix_ns = 1_762_498_800_250_000_000;
    run.machine = [
        ("clock", "2025-11-07 10:00:00.250+03:00"),
        ("cores", "16"),
        ("adapter.0", "AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO) / IntegratedGpu / Vulkan / 1002:164e"),
        ("adapter.1", "llvmpipe (LLVM 19.1.1, 256 bits) / Cpu / Vulkan / 10005:0000"),
        ("monitors", "1002:164e"),
        ("power", "LowPower"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let m = machine(&run);
    for want in [
        "run: test (pid 4242)",
        "started: 2025-11-07 07:00:00.250 UTC",
        "clock: 2025-11-07 10:00:00.250+03:00",
        "adapter.0: AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO) / IntegratedGpu / Vulkan / 1002:164e",
        "adapter.1: llvmpipe",
        "monitors: 1002:164e",
        "power: LowPower",
    ] {
        assert!(m.contains(want), "{want:?} missing:\n{m}");
    }
    let s = summary(&run);
    assert!(s.contains("  monitors: 1002:164e") && s.contains("  power: LowPower"), "{s}");
    let d = dump(&run, None, None);
    let head: serde_json::Value = serde_json::from_str(d.lines().next().unwrap()).expect("JSON");
    assert_eq!(head["machine"]["power"], "LowPower", "{d}");
    assert_eq!(d.lines().count(), run.recs.len() + 1, "the machine line, then one line a record");
}

/// Test t2760 (loop-laps-regression D1): a moment incomplete on one lap and complete on the next is
/// not "the frame's key changed": only a complete composite names the moment's key (the owner's
/// kkt-26.11.16 trace read 6-25 such moments a lap as unstable keys; every complete composite of a
/// moment had one key).
#[test]
fn t2760_an_incomplete_lap_is_not_a_key_change() {
    let mut v = vec![
        rec(Ev::Play, 0, |r| {
            r.aux = play::REGION;
            r.b = 9000;
            r.c = 9000 + 3000;
        }),
        rec(Ev::Play, MS, |r| r.aux = play::PLAY),
    ];
    let mut id = 200;
    let mut frame = |v: &mut Vec<Rec>, at: u64, key: u64, flags: u32| {
        id += 1;
        let i = id;
        v.push(rec(Ev::FrameAsk, at, |r| {
            r.id = i;
            r.a = 9000;
        }));
        v.push(rec(Ev::FrameExec, at + MS, |r| {
            r.id = i;
            r.a = key;
            r.dur = 30 * MS;
            r.aux = flags;
        }));
        v.push(rec(Ev::FrameDone, at + 32 * MS, |r| {
            r.id = i;
            r.a = 9000;
            r.aux = flags & exec::COMPLETE;
        }));
    };
    // lap 0: composed incomplete under another key (a stream stage short)
    frame(&mut v, 10 * MS, 77, 0);
    v.push(rec(Ev::Play, 60 * MS, |r| r.aux = play::WRAP));
    // lap 1: complete
    frame(&mut v, 70 * MS, 78, exec::COMPLETE | exec::MEMO_STORED);
    v.push(rec(Ev::Play, 120 * MS, |r| r.aux = play::PAUSE));
    let out = laps(&run_of(v));
    assert!(!out.contains("key changed"), "an incomplete lap read as a key change: {out}");
    assert!(out.contains("never kept on an earlier lap"), "{out}");
}

/// t2791 (render-speed D2): an export's stage records read back as where its time went — the real-time
/// factor, each busy stage's share of the wall, and the admission waits its submissions had on a ring
/// a display shares; a run without an export says so.
#[test]
fn t2791_trace_export_reads_where_an_export_spent_its_time() {
    use kt_time::trace::export_stage as st;
    let s = 1_000 * MS;
    let end = 30 * s;
    let mut v = vec![];
    for (aux, busy) in [(st::DECODE, 6 * s), (st::COMPOSE, 18 * s), (st::READBACK, 0), (st::GPU_WAIT, 15 * s)] {
        v.push(rec(Ev::ExportStage, end, |r| {
            r.aux = aux;
            r.a = busy;
            r.b = 20 * s;
            r.c = 250;
            r.id = 4;
        }));
    }
    v.push(rec(Ev::ExportStage, end, |r| {
        r.aux = st::WALL;
        r.a = 20 * s;
        r.b = 10 * s;
        r.c = 250;
        r.id = 4;
    }));
    // inside the export: two offline admissions on a ring with a display, one cut piece; before it, a
    // preview admission that is not the export's
    for (t, class, dur) in [(15 * s, kt_time::sched::Class::Offline, 2 * s), (20 * s, kt_time::sched::Class::Offline, s), (2 * s, kt_time::sched::Class::Near, 5 * s)] {
        v.push(rec(Ev::GpuAdmit, t, |r| {
            r.aux = class as u32;
            r.dur = dur;
            r.c = 1;
        }));
    }
    v.push(rec(Ev::GpuPiece, 21 * s, |r| r.aux = kt_time::sched::Class::Offline as u32));
    let out = export(&run_of(v));
    assert!(out.contains("export 0: 250 frames, 10.00 s of the timeline in 20.00 s — 0.50× real time (pipelined, 4 frame workers)"), "{out}");
    assert!(out.contains("compose          18.00 s busy    90.0 % of wall"), "{out}");
    assert!(out.contains("gpu wait         15.00 s busy    75.0 % of wall"), "{out}");
    assert!(!out.contains("readback"), "an idle stage is not listed: {out}");
    assert!(out.contains("2 export submissions waited 3000.0 ms for admission (15.0 % of wall), 1 pieces cut — a display shares the device"), "{out}");
    assert!(export(&run_of(vec![])).contains("no export in this run"));
}

/// Test t2926 (render-ahead D7): `trace loop` reads the device's busy share per lap from the `GpuFrame`
/// records harvested in it, and over the laps that had a moment not kept, the share while frames were
/// missing.
#[test]
fn t2926_a_lap_reads_its_device_share() {
    let mut run = looped();
    // lap 0 [first play .. 120 ms) and lap 1 [120 .. 240 ms) miss frames; lap 2 is all kept
    let first = lap_bounds(&run)[0].0;
    for (t, ns) in [(first + 20 * MS, 30 * MS), (first + 60 * MS, 30 * MS), (130 * MS, 60 * MS), (250 * MS, MS)] {
        run.recs.push(rec(Ev::GpuFrame, t, |r| r.a = ns));
    }
    run.recs.sort_by_key(|r| r.t);
    let b = lap_bounds(&run);
    let out = laps(&run);
    println!("{out}");
    let lap = |n: usize| out.lines().filter(|l| l.split_whitespace().nth(1).is_some_and(|w| w.starts_with('+'))).nth(n).unwrap().to_string();
    let pct = |ns: u64, (a, z): (u64, u64)| format!("device {:.0} %;", ns as f64 * 100.0 / (z - a) as f64);
    assert!(lap(0).contains(&pct(60 * MS, (b[0].0, b[0].1))), "{}", lap(0));
    assert!(lap(1).contains(&pct(60 * MS, (b[1].0, b[1].1))), "{}", lap(1));
    assert!(lap(2).contains(&pct(MS, (b[2].0, b[2].1))), "{}", lap(2));
    let wall = (b[0].1 - b[0].0) + (b[1].1 - b[1].0);
    let line = out.lines().find(|l| l.starts_with("device busy while frames were missing")).expect("the summary");
    assert!(line.contains(&format!("{:.0} %", 120.0 * MS as f64 * 100.0 / wall as f64)), "{line}");
    assert!(line.contains("over 2 laps"), "{line}");
    let g = gpu(&run);
    assert!(g.contains("frames timed 4 (preview 4"), "{g}");
}

/// Test t2932 (ahead-kept D3): `trace loop` says why the producer's moments were not kept — short of
/// the stream history, incomplete otherwise, refused by the memo — and how long submissions waited for
/// their ring in the lap.
#[test]
fn t2932_a_lap_says_why_moments_ahead_were_not_kept() {
    let mut run = looped();
    let first = lap_bounds(&run)[0].0;
    for (k, b) in [0u64, 4, 4, 1, 3].into_iter().enumerate() {
        run.recs.push(rec(Ev::Job, first + (k as u64 + 1) * MS, |r| {
            r.aux = trace::job::RENDER_AHEAD;
            r.b = b;
            r.c = 1;
        }));
    }
    for w in [300 * MS, 400 * MS] {
        run.recs.push(rec(Ev::GpuAdmit, first + 10 * MS, |r| r.dur = w));
    }
    run.recs.sort_by_key(|r| r.t);
    let out = laps(&run);
    println!("{out}");
    let lap = out.lines().find(|l| l.split_whitespace().nth(1).is_some_and(|w| w.starts_with('+'))).unwrap();
    assert!(lap.contains("ahead: 1 kept of 5 composed, up to 1 in flight (2 short of the history, 1 incomplete, 1 refused by the memo);"), "{lap}");
    assert!(lap.contains("ring waits 0.7 s over 2;"), "{lap}");
}

/// t2962 (export-readback D2, D3): the export view states the device's own time a frame beside the
/// ring — its depth, the most and the mean in flight and a frame's time back — and lists the render's
/// journal lines inside the export, not a later one; a run recorded before the ring's records reads the
/// collects' waits instead.
#[test]
fn t2962_trace_export_states_the_device_time_the_ring_and_the_render_log() {
    use kt_time::trace::export_stage as st;
    let s = 1_000 * MS;
    let end = 30 * s;
    let wall = |v: &mut Vec<Rec>| {
        v.push(rec(Ev::ExportStage, end, |r| {
            r.aux = st::WALL;
            r.a = 10 * s;
            r.b = 10 * s;
            r.c = 3;
            r.id = 4;
        }));
    };
    let mut v = vec![];
    for (i, ns) in [MS, MS, 4 * MS].into_iter().enumerate() {
        v.push(rec(Ev::GpuFrame, 21 * s + i as u64 * MS, |r| {
            r.a = ns;
            r.aux = 2;
        }));
    }
    // a preview frame is not the export's
    v.push(rec(Ev::GpuFrame, 22 * s, |r| r.a = 40 * MS));
    v.push(rec(Ev::ExportStage, end, |r| {
        r.aux = st::RING;
        r.a = 16;
        r.b = 30;
        r.c = 3;
        r.id = 12;
    }));
    v.push(rec(Ev::ExportStage, end, |r| {
        r.aux = st::LATENCY;
        r.a = 150 * MS;
        r.b = 60 * MS;
        r.c = 3;
    }));
    wall(&mut v);
    let mut run = run_of(v);
    let text = |t: u64, line: &str| kt_time::trace::Text { t, id: 0, th: 1, kind: kt_time::trace::text::JOURNAL, s: line.into() };
    run.texts = vec![
        text(20 * s, "EXPORT encoder h264_vaapi opened"),
        text(end + MS, "EXPORT done"),
        text(end + 5 * s, "EXPORT phase: video"),
        text(25 * s, "ACT something else"),
    ];
    let out = export(&run);
    assert!(out.contains("device: 1.00 ms a frame of work (p50 of 3 timed frames)"), "{out}");
    assert!(out.contains("readback: up to 12 in flight of 16 (mean 10.0), a frame back 50.0 ms after its submission"), "{out}");
    assert!(!out.contains("  ring ") && !out.contains("  latency "), "the ring is not a stage line: {out}");
    assert!(out.contains("render log:") && out.contains("encoder h264_vaapi opened") && out.contains("done"), "{out}");
    assert!(!out.contains("phase: video") && !out.contains("something else"), "a line past the export, or not the render's: {out}");

    let mut v = vec![];
    for (i, ms) in [10u64, 15, 20].into_iter().enumerate() {
        v.push(rec(Ev::Job, 21 * s + i as u64 * s, |r| {
            r.aux = kt_time::trace::job::EXPORT_FRAME;
            r.dur = ms * MS;
        }));
    }
    wall(&mut v);
    let out = export(&run_of(v));
    assert!(out.contains("readback: a collect waited 15.0 ms (p50 of 3)"), "{out}");
}

/// Test t4134 (export-into-surface D11): an export of sixty frames, fifty by the encoder's own surfaces and
/// ten by upload: both counts and the reason are said, the record is no stage, and the host's part of a
/// frame is the ten's alone. One that kept no record says nothing of it.
#[test]
fn t4134_trace_export_names_the_way_to_the_encoder() {
    use kt_time::trace::export_stage as st;
    let s = 1_000 * MS;
    let stage = |aux: u32, f: &dyn Fn(&mut Rec)| {
        rec(Ev::ExportStage, 30 * s, |r| {
            r.aux = aux;
            f(r);
        })
    };
    let wall = || stage(st::WALL, &|r| (r.a, r.b, r.c, r.id) = (10 * s, 2 * s, 60, 4));
    let mut run = run_of(vec![
        // ten uploads of 3 ms each
        stage(st::SURFACE_UPLOAD, &|r| (r.a, r.c) = (30 * MS, 60)),
        stage(st::SURFACE, &|r| (r.a, r.b, r.id) = (50, 10, 7)),
        wall(),
    ]);
    run.names.insert(7, "from frame 51: the encoder refused a surface".into());
    let out = export(&run);
    assert!(out.contains("handed to the encoder on the card: 50 of 60; by upload: 10 (from frame 51: the encoder refused a surface)"), "{out}");
    assert!(out.contains("copy out 0.00 ms, convert 0.00 ms, surface upload 0.50 ms"), "{out}");
    assert!(!out.lines().any(|l| l.trim_start().starts_with("surface  ")), "the record is not a stage: {out}");
    let mut all = run_of(vec![stage(st::SURFACE, &|r| (r.a, r.b, r.id) = (60, 0, 7)), wall()]);
    all.names.insert(7, String::new());
    assert!(export(&all).lines().any(|l| l.trim() == "handed to the encoder on the card: 60 of 60"));
    assert!(!export(&run_of(vec![wall()])).contains("handed to the encoder"));
}

/// Test t3308 (device-decode-sources D7): forty pictures of the device with their way to memory, ten of the
/// processor, a refusal for room and one by the proof: the summary says the split, the way's median and
/// both reasons; a sound's burst is no picture.
#[test]
fn t3308_the_summary_reads_the_decode_split() {
    use kt_time::trace::{decode_open, size};
    let mut v: Vec<Rec> = (0..40u64)
        .map(|i| {
            rec(Ev::Decoded, i * MS, |r| {
                r.aux = 1;
                r.dur = (i + 1) * MS / 10;
                r.c = size(1920, 1080);
            })
        })
        .collect();
    v.extend((0..10u64).map(|i| rec(Ev::Decoded, (50 + i) * MS, |r| r.c = size(640, 360))));
    v.push(rec(Ev::Decoded, 70 * MS, |_| {}));
    let open = |file: u64, aux: u32, a: u64, b: u64| rec(Ev::DecodeOpen, 5 * MS, |r| (r.id, r.aux, r.a, r.b) = (file, aux, a, b));
    v.push(open(1, decode_open::DEVICE, 90 << 20, 4));
    v.push(open(2, decode_open::PROCESSOR, 0, 5));
    v.push(open(3, decode_open::PROCESSOR, 0, 6));
    let mut run = run_of(v);
    for (id, s) in [
        (1, "a.mp4"),
        (2, "b.mp4"),
        (3, "c.mp4"),
        (4, "vaapi /dev/dri/renderD128"),
        (5, "no room for its surfaces (90 MB of 20)"),
        (6, "vaapi /dev/dri/renderD128: the device's samples differ from the standard's (first keyframe, 7 bytes)"),
    ] {
        run.names.insert(id, s.into());
    }
    let out = summary(&run);
    assert!(out.contains("decode: 40 pictures on the device (transfer p50 2.1 ms), 10 on the processor"), "{out}");
    assert!(out.contains("a.mp4: vaapi /dev/dri/renderD128 (90 MB of surfaces)"), "{out}");
    assert!(out.contains("b.mp4: the processor: no room for its surfaces (90 MB of 20)"), "{out}");
    assert!(out.contains("c.mp4: the processor: vaapi /dev/dri/renderD128: the device's samples differ"), "{out}");
}

/// Test t2987 (render-cache-disk D6): `trace cache` prints the tier's counts and bytes per kind, the
/// restores of a lap, the prerender's heavy and light moments with their device time, and why it stopped.
#[test]
fn t2987_trace_cache_reads_the_tiers_work() {
    use kt_time::trace::render_cache as k;
    let mut run = looped();
    let first = lap_bounds(&run)[0].0;
    let mut push = |t: u64, aux: u32, b: u64| {
        run.recs.push(rec(Ev::RenderCache, t, |r| {
            r.aux = aux;
            r.b = b;
        }))
    };
    push(1, k::HEAVY, 40 * MS);
    push(2, k::HEAVY, 60 * MS);
    push(3, k::LIGHT, 2 * MS);
    push(4, k::ABANDON, k::why::INPUT);
    for i in 0..3 {
        push(first + (i + 1) * MS, k::RESTORE, 1 << 20);
    }
    run.names.insert(91, "h264_vaapi".into());
    run.recs.push(rec(Ev::RenderCache, 5, |r| {
        r.aux = k::STORE;
        r.id = 91;
        r.a = 2;
        r.b = 3 << 20;
    }));
    run.recs.push(rec(Ev::RenderCache, 6, |r| {
        r.aux = k::EVICT;
        r.a = 4;
        r.b = 1 << 20;
    }));
    run.recs.sort_by_key(|r| r.t);
    let out = cache(&run);
    println!("{out}");
    assert!(out.contains("restored 3 (3.0 MB read"), "{out}");
    assert!(out.contains("written 2 moments in 1 segments (3.0 MB on disk, encoder h264_vaapi)"), "{out}");
    assert!(out.contains("evicted 4 moments in 1 segments (1.0 MB)"), "{out}");
    assert!(out.contains("prerendered heavy: 2 (device 50.0 ms a moment on average, 60.0 ms at most)"), "{out}");
    assert!(out.contains("prerendered light: 1"), "{out}");
    assert!(out.contains("stopped: input 1"), "{out}");
    assert!(out.lines().any(|l| l.contains("lap 0") && l.contains("3 restored")), "{out}");
}

/// Test t3841 (project-cache-folder D8): `trace cache` names the cache folder's place, each cache's bytes
/// with its hits and misses as last counted, the drops with their reasons and the skipped writes; a real
/// folder's records read back so, and its sizes are what it counts itself.
#[test]
fn t3841_trace_cache_names_each_cache_of_the_folder() {
    use kt_media::cache_folder::{Folder, Tenant};
    let dir = std::env::temp_dir().join(format!("kt-cli-t3841-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("kinetren-cache");
    let mut sizes = Default::default();
    let items = kt_time::trace::testing::capture(|| {
        let f = Folder::open(&root).unwrap();
        f.set_free_for_tests(Some(1 << 40));
        f.set_protect_for_tests(Some(std::time::Duration::ZERO));
        f.set_cap(4000);
        for i in 0..6u32 {
            let rel = format!("results/v3/dev/frames/s{i}.mkv");
            assert!(f.ask_room(1000));
            std::fs::create_dir_all(root.join("results/v3/dev/frames")).unwrap();
            std::fs::write(root.join(&rel), vec![0u8; 1000]).unwrap();
            f.wrote(&rel, 1000, 10);
            f.used(&rel);
        }
        let _ = f.read("media/none/peaks", b"PEAK", 1);
        assert!(!f.ask_room(10_000), "more than the folder may hold");
        sizes = f.sizes();
        f.trace_sizes();
    });
    let run = run_of(kt_time::trace::testing::recs(&items).into_iter().collect());
    let out = cache(&run);
    println!("{out}");
    assert!(out.contains("(beside the project), the cap 20.0 GB"), "{out}");
    assert!(out.contains("frames  4000 bytes, 6 hits, 0 misses"), "{out}");
    assert!(out.contains("media   0 bytes, 0 hits, 1 misses"), "{out}");
    assert!(out.contains("dropped 2 of frames (2000 bytes): the cap"), "{out}");
    assert!(out.contains("1 writes skipped"), "{out}");
    assert_eq!(sizes[&Tenant::Frames], (4000, 4), "the trace's last count is the folder's own");
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3316 (export-host-copy D1, found-defects 741): the export view states every move of a frame after
/// the composite — copy out, convert, the device encoder's surface upload and the encode without it — per
/// frame, and the surface upload as a stage line of its own.
#[test]
fn t3316_trace_export_names_copy_convert_and_upload() {
    use kt_time::trace::export_stage as st;
    let s = 1_000 * MS;
    let end = 30 * s;
    let mut v = vec![];
    for (aux, ns) in [(st::COPY_OUT, 132 * MS), (st::CONVERT, 300 * MS), (st::ENCODE, 600 * MS), (st::SURFACE_UPLOAD, 90 * MS)] {
        v.push(rec(Ev::ExportStage, end, |r| {
            r.aux = aux;
            r.a = ns;
            r.b = 10 * s;
            r.c = 60;
            r.id = 4;
        }));
    }
    v.push(rec(Ev::ExportStage, end, |r| {
        r.aux = st::WALL;
        r.a = 10 * s;
        r.b = 2 * s;
        r.c = 60;
        r.id = 4;
    }));
    let out = export(&run_of(v));
    assert!(
        out.contains("a frame: copy out 2.20 ms, convert 5.00 ms, surface upload 1.50 ms, encode 10.00 ms"),
        "{out}"
    );
    assert!(out.contains("  surface upload"), "the upload is a stage line of its own: {out}");
}

/// Test t3813 (stream-picture-stays D1, D3): `trace loop` sums per lap the stream pictures that
/// crossed the bus (their count, megabytes and the conversion's processor time) and says how much of
/// the device the history held at the lap's end; a lap with neither says nothing of them.
#[test]
fn t3813_a_lap_counts_the_stream_frames_that_crossed() {
    let mut run = looped();
    let b = lap_bounds(&run);
    // lap 0: two crossings of 1 MB + 2 MB each, 3 ms and 5 ms; lap 1: none; held 64 MB from lap 0
    for (t, dur) in [(b[0].0 + 10 * MS, 3 * MS), (b[0].0 + 50 * MS, 5 * MS)] {
        run.recs.push(rec(Ev::StreamCross, t, |r| {
            r.dur = dur;
            r.a = 1 << 20;
            r.b = 2 << 20;
        }));
    }
    run.recs.push(rec(Ev::StreamHeld, b[0].0 + 60 * MS, |r| r.a = 64 << 20));
    run.recs.push(rec(Ev::StreamHeld, b[1].1 + MS, |r| r.a = 0));
    run.recs.sort_by_key(|r| r.t);
    let out = laps(&run);
    println!("{out}");
    let lap = |n: usize| out.lines().filter(|l| l.split_whitespace().nth(1).is_some_and(|w| w.starts_with('+'))).nth(n).unwrap().to_string();
    assert!(lap(0).contains("stream frames crossed: 2, 6.0 MB, 8.0 ms of a core;"), "{}", lap(0));
    assert!(lap(0).contains("history on the device 64 MB;"), "{}", lap(0));
    assert!(!lap(1).contains("crossed"), "{}", lap(1));
    assert!(lap(1).contains("history on the device 64 MB;"), "the last said stands: {}", lap(1));
    assert!(!lap(2).contains("history on the device"), "back to none: {}", lap(2));
}

/// t4104 (track-stage-preroll D2): a stage pre-roll is a `Play` record of its own (`b` frames, `c`
/// µs), and the summary sums it beside what Play waited for: how many, the time, the sound run.
#[test]
fn t4104_the_summary_sums_the_stage_prerolls() {
    let run = run_of(vec![
        rec(Ev::Play, MS, |r| r.aux = play::PLAY),
        rec(Ev::Play, 2 * MS, |r| (r.aux, r.b, r.c) = (play::STAGE_PREROLL, 96_000, 30_000)),
        rec(Ev::Play, 9 * MS, |r| (r.aux, r.b, r.c) = (play::STAGE_PREROLL, 48_000, 10_000)),
    ]);
    let s = summary(&run);
    let line = s.lines().find(|l| l.contains("stage pre-roll")).unwrap_or_else(|| panic!("no pre-roll line:\n{s}"));
    assert!(line.contains(" 2 "), "{line}");
    assert!(line.contains("max 30.0 ms"), "{line}");
    assert!(line.contains("3.0 s of sound"), "{line}");
    assert_eq!(play_name(play::STAGE_PREROLL), "stage_preroll");
    assert_eq!(play_name(play::DEVICE_APARTMENT), "device_apartment");
}

/// t3336 (durable-history-and-mix D1): the summary says what a restart cost over the run's first minute —
/// the history positions walked and their time, the audio bursts rendered live, the bursts restored — and
/// counts nothing past that minute.
#[test]
fn t3336_the_summary_says_what_a_restart_cost() {
    use kt_time::trace::render_cache as rc;
    let run = run_of(vec![
        rec(Ev::StreamAdvance, MS, |r| (r.c, r.dur) = (40, 120 * MS)),
        rec(Ev::StreamAdvance, 2 * MS, |r| (r.c, r.dur) = (10, 30 * MS)),
        rec(Ev::MixChunk, 3 * MS, |r| (r.aux, r.b) = (mix::KEPT, 2048)),
        rec(Ev::MixChunk, 4 * MS, |r| (r.aux, r.b) = (mix::REPLAY, 2048)),
        rec(Ev::RenderCache, 5 * MS, |r| (r.aux, r.b) = (rc::MIX_RESTORE, 64)),
        // past the first minute
        rec(Ev::StreamAdvance, 61_000 * MS, |r| (r.c, r.dur) = (999, MS)),
    ]);
    let s = summary(&run);
    let line = s.lines().find(|l| l.contains("after the start")).unwrap_or_else(|| panic!("no restart line:\n{s}"));
    assert!(line.contains("50 history positions walked"), "{line}");
    assert!(line.contains("150.0 ms of walking") || line.contains("150 ms of walking"), "{line}");
    assert!(line.contains("2 audio bursts rendered live"), "{line}");
    assert!(line.contains("64 restored from disk"), "{line}");
    assert!(!summary(&run_of(vec![rec(Ev::Play, MS, |r| r.aux = play::PLAY)])).contains("after the start"), "nothing to say, no line");
}

/// t3337 (durable-history-and-mix D1): `kt-cli trace cache` names the kept mix's bursts written and restored,
/// with their bytes.
#[test]
fn t3337_trace_cache_names_the_kept_mix() {
    use kt_time::trace::render_cache as rc;
    let run = run_of(vec![
        rec(Ev::RenderCache, MS, |r| (r.aux, r.b) = (rc::MIX_WRITE, 128)),
        rec(Ev::RenderCache, 2 * MS, |r| (r.aux, r.b) = (rc::MIX_RESTORE, 64)),
    ]);
    let out = cache(&run);
    assert!(out.contains("kept mix: 128 bursts written (1.0 MB, 0 of them while playing), 64 restored (0.5 MB)"), "{out}");
}
