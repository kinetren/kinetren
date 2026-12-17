use super::*;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kt-trace-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Test t2140: records of three threads, with causes, names, spans and texts, come back from the
/// files whole and in time order, the threads and names resolved.
#[test]
fn t2140_records_come_back_from_the_files() {
    let _g = testing::lock();
    let dir = tmp("t2140");
    install(Config::new(Some(dir.clone()), "t2140"));
    let frame = next_id();
    let hs: Vec<_> = (0..3u64)
        .map(|i| {
            std::thread::Builder::new()
                .name(format!("t2140-{i}"))
                .spawn(move || {
                    let _c = with_cause(frame);
                    let n = name("datamosh:search");
                    for k in 0..100u64 {
                        ev(Ev::DecReq).id(key_id(7, 640, 360, k as i64)).a(7).b(k).c(size(640, 360)).aux(i as u32).emit();
                    }
                    let mut s = span(Ev::ComputeJob);
                    s.aux(n).a(i);
                    std::thread::sleep(Duration::from_millis(2));
                })
                .unwrap()
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    journal(5, "ACT window opened: Effects");
    testing::flush();
    let runs = load(&dir).unwrap();
    let run = runs.iter().find(|r| r.label.starts_with("t2140")).expect("our run");
    let reqs: Vec<&Rec> = run.recs.iter().filter(|r| r.kind() == Some(Ev::DecReq) && r.cause == frame).collect();
    assert_eq!(reqs.len(), 300, "every request with the frame as its cause");
    assert!(reqs.iter().all(|r| r.id >> 63 == 1 && r.c == size(640, 360)));
    assert!(run.recs.windows(2).all(|w| w[0].t <= w[1].t), "time order");
    let jobs: Vec<&Rec> = run.recs.iter().filter(|r| r.kind() == Some(Ev::ComputeJob) && r.cause == frame).collect();
    assert_eq!(jobs.len(), 3);
    assert!(jobs.iter().all(|j| j.dur >= 2_000_000), "a span carries its length");
    assert!(jobs.iter().all(|j| run.name_of(j.aux) == "datamosh:search"));
    let names: Vec<String> = jobs.iter().map(|j| run.thread_of(j.th)).collect();
    for i in 0..3 {
        assert!(names.contains(&format!("t2140-{i}")), "{names:?}");
    }
    assert!(run.texts.iter().any(|t| t.kind == text::JOURNAL && t.s.contains("Effects")));
    assert!(run.machine.iter().any(|(k, _)| k == "cores"), "the machine is described");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t2141: past its segment size the trace opens a new segment, the directory stays within its
/// budget, every segment reads alone (it repeats the names and threads), the newest record is kept.
#[test]
fn t2141_ring_files_are_bounded() {
    let _g = testing::lock();
    let dir = tmp("t2141");
    install(Config { dir: Some(dir.clone()), segment_bytes: 64 << 10, budget_bytes: 256 << 10, label: "t2141".into() });
    let n = name("t2141:job");
    let last = 20_000u64;
    for k in 1..=last {
        ev(Ev::Job).aux(n).id(k).emit();
        if k % 2000 == 0 {
            testing::flush();
        }
    }
    testing::flush();
    let segs = segments(&dir);
    let total: u64 = segs.iter().map(|p| std::fs::metadata(p).unwrap().len()).sum();
    assert!(segs.len() >= 3, "{} segments", segs.len());
    assert!(total <= (256 + 64) << 10, "{total} bytes");
    for s in &segs {
        let (_, _, _, items) = read_segment(s).unwrap();
        assert!(items.iter().any(|i| matches!(i, Item::Text(t) if t.kind == text::THREAD)), "{s:?} names its threads");
        assert!(items.iter().any(|i| matches!(i, Item::Text(t) if t.kind == text::NAME && t.s == "t2141:job")));
    }
    let runs = load(&dir).unwrap();
    assert!(runs.iter().flat_map(|r| &r.recs).any(|r| r.kind() == Some(Ev::Job) && r.id == last));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t2142: with nothing recorded the writer thread makes no context switch for a second and a
/// half; one record wakes it and is written.
#[test]
fn t2142_at_rest_the_writer_sleeps() {
    let _g = testing::lock();
    let dir = tmp("t2142");
    install(Config::new(Some(dir.clone()), "t2142"));
    testing::flush();
    // at rest means PARKED (found-defects 961, row 141's class), said by the writer itself, not read of the thread's
    // state in /proc (rest-is-said D1: Linux only, and a thread asleep in a disk call reads as a parked one). The flag is
    // its last act before the park and the pass count its first after it, so a writer preempted on its way to the park
    // counts no pass, and any wake does.
    let deadline = crate::test_deadline();
    while !PARKED.load(Ordering::SeqCst) {
        assert!(std::time::Instant::now() < deadline, "the writer never parked");
        std::thread::sleep(BATCH);
    }
    let before = PASSES.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(PARKED.load(Ordering::SeqCst), "the writer left its park at rest");
    assert_eq!(PASSES.load(Ordering::Relaxed), before, "the writer woke at rest");
    let id = next_id();
    ev(Ev::Edit).id(id).emit();
    testing::flush();
    let runs = load(&dir).unwrap();
    assert!(runs.iter().flat_map(|r| &r.recs).any(|r| r.id == id));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t2143 (part): a full ring drops, never waits, and the writer says how many it lost.
#[test]
fn t2143_a_full_ring_drops_and_says_so() {
    let _g = testing::lock();
    install(Config::new(None, "t2143"));
    testing::flush();
    let lost0 = dropped();
    let items = {
        let _cap = CAPTURE.lock().unwrap().replace(Vec::new());
        let p = testing::pause_writer();
        let t0 = Instant::now();
        for k in 0..(RING as u64 + 5000) {
            ev(Ev::Job).id(k).emit();
        }
        let spent = t0.elapsed();
        assert!(spent < Duration::from_secs(5), "recording waited: {spent:?}");
        drop(p);
        testing::flush();
        CAPTURE.lock().unwrap().take().unwrap_or_default()
    };
    assert!(dropped() - lost0 >= 5000);
    let said: u64 = testing::recs(&items).iter().filter(|r| r.kind() == Some(Ev::Dropped)).map(|r| r.a).sum();
    assert!(said >= 5000, "the writer said it lost {said}");
}

/// Test t4119 (rest-is-said D2): a writer held past the flush's limit: the product's flush answers no, the tests' one
/// returns once the records are written, and asked with a deadline already past it names the writer and what is left.
#[test]
fn t4119_a_held_writer_is_named_not_read_past() {
    let _g = testing::lock();
    let dir = tmp("t4119");
    install(Config::new(Some(dir.clone()), "t4119"));
    testing::flush();
    let id = next_id();
    let p = testing::pause_writer();
    for k in 0..50 {
        ev(Ev::Edit).id(id).a(k).emit();
    }
    let t0 = Instant::now();
    assert!(!flush(), "the product's flush said the records were written");
    assert!(t0.elapsed() >= FLUSH_LIMIT);
    let said = std::panic::catch_unwind(|| testing::flush_until(Instant::now())).expect_err("a deadline past");
    let said = said.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(said.contains("held (pause_writer)") && said.contains("50 records") && said.contains("load "), "{said}");
    let release = std::thread::spawn(move || {
        std::thread::sleep(FLUSH_LIMIT + Duration::from_millis(500));
        drop(p);
    });
    testing::flush();
    release.join().unwrap();
    let runs = load(&dir).unwrap();
    assert_eq!(runs.iter().flat_map(|r| &r.recs).filter(|r| r.id == id).count(), 50);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Test t3664 (found-defects 1172): what is taken and not yet written is counted, records and names alike; the count
/// is zero once the writer caught up. A reader that measures the trace's growth waits for it.
#[test]
fn t3664_the_unwritten_records_are_counted() {
    let _g = testing::lock();
    let dir = tmp("t3664");
    install(Config::new(Some(dir.clone()), "t3664"));
    testing::flush();
    assert_eq!(unwritten(), 0, "a caught-up writer left records");
    let p = testing::pause_writer();
    let id = next_id();
    for k in 0..20 {
        ev(Ev::Edit).id(id).a(k).emit();
    }
    let _ = name("t3664 a name of its own");
    assert!(unwritten() >= 21, "the held records and the name are not counted: {}", unwritten());
    drop(p);
    testing::flush();
    assert_eq!(unwritten(), 0, "the writer caught up and records are still counted");
    let _ = std::fs::remove_dir_all(&dir);
}
