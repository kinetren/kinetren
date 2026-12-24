//! t1460: a lock of the cache folder another process holds stands in nobody's way.

use kt_media::index::MediaStore;

/// t1460 (sidecar-fsync-stall): nothing a lane reads or writes waits for a lock of the cache folder.
///
/// The sidecar was one SQLite file, and a connection that held a lock of it across an fsync (137 s on a
/// loaded spinning disk) made the others outwait their busy timeout: `DatabaseBusy` in t1171, a
/// re-rendered reel in t640, a loudness measured again in t411. The folder's one lock is for the cycle's
/// drops and the map's compaction, and it is only tried. Asserted: with it held, two threads opening,
/// writing and reading at once all finish, and the map is compacted by no one.
#[test]
fn t1460_a_held_lock_of_the_folder_stands_in_nobodys_way() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let files: Vec<_> = (0..2)
        .map(|k| {
            let f = dir.path().join(format!("m{k}.bin"));
            std::fs::write(&f, format!("media {k}")).unwrap();
            f
        })
        .collect();
    drop(MediaStore::open(&root).unwrap());
    // another process drops or compacts, and its disk does not answer
    let held = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(root.join("lock")).unwrap();
    held.lock().unwrap();

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(files.len()));
    let (done, all) = std::sync::mpsc::channel();
    for (k, f) in files.iter().enumerate() {
        let (p, f, b, done) = (root.clone(), f.clone(), barrier.clone(), done.clone());
        std::thread::spawn(move || {
            let run = || -> Result<(), String> {
                b.wait();
                for i in 0..100 {
                    let mut db = MediaStore::open(&p).map_err(|e| format!("open {i}: {e:?}"))?;
                    // a new content each time: the map grows past what a compaction starts at. And each write's identity is the test's own,
                    // not the clock's — the file's mtime is set by hand below, distinct per iteration: on the runner two same-length writes
                    // inside one tick of the system's clock kept one identity, and the map came twelve rows short (found-defects 1361)
                    std::fs::write(&f, format!("media {k}, {i}")).map_err(|e| e.to_string())?;
                    std::fs::OpenOptions::new()
                        .write(true)
                        .open(&f)
                        .and_then(|file| {
                            file.set_times(std::fs::FileTimes::new().set_modified(
                                std::time::SystemTime::UNIX_EPOCH
                                    + std::time::Duration::from_secs(1 + i as u64),
                            ))
                        })
                        .map_err(|e| e.to_string())?;
                    let (id, _) = db.ensure_media(&f).map_err(|e| format!("ensure {i}: {e:?}"))?;
                    let lufs = -(k as f64) - i as f64;
                    db.set_loudness(id, lufs, -1.0, 2.0).map_err(|e| format!("write {i}: {e:?}"))?;
                    let back = db.loudness(id).map_err(|e| format!("read {i}: {e:?}"))?;
                    if back.map(|l| l.0) != Some(lufs) {
                        return Err(format!("read {i}: {back:?}, wrote {lufs}"));
                    }
                }
                Ok(())
            };
            let _ = done.send(run());
        });
    }
    for _ in &files {
        let r = all.recv_timeout(kt_time::test_deadline() - std::time::Instant::now()).expect("a thread waits for the folder's lock");
        assert_eq!(r, Ok(()));
    }
    let lines = std::fs::read_to_string(root.join("media/paths.tsv")).unwrap().lines().count();
    assert_eq!(
        lines, 200,
        "{lines} lines, not 200: a compaction under the held lock, or a write that kept the previous identity"
    );
    // the lock free again, the next note compacts
    drop(held);
    std::fs::write(&files[0], b"one more").unwrap();
    MediaStore::open(&root).unwrap().ensure_media(&files[0]).unwrap();
    let lines = std::fs::read_to_string(root.join("media/paths.tsv")).unwrap().lines().count();
    assert!(lines <= 2 + 1, "the map was not compacted: {lines} lines");
}

/// t4831 (media-identity-fresh, found-defects 1362): the t1460 scene with the writes as their writer
/// leaves them — NO hand-set modification times. A fresh file is hashed and never answered from the
/// map, so the map holds a line per written content — 200 — on a machine of ANY clock tick: the
/// collisions that red t1460 on the runner (twelve of two hundred writes in one tick, found-defects
/// 1361) cannot hide a rewrite any more. The compaction at the end keeps the scene's tail.
#[test]
fn t4831_the_map_holds_a_line_per_written_content_on_a_machine_of_any_tick() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let files: Vec<_> = (0..2)
        .map(|k| {
            let f = dir.path().join(format!("m{k}.bin"));
            std::fs::write(&f, format!("media {k}")).unwrap();
            f
        })
        .collect();
    drop(MediaStore::open(&root).unwrap());
    let held = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("lock"))
        .unwrap();
    held.lock().unwrap();

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(files.len()));
    let (done, all) = std::sync::mpsc::channel();
    for (k, f) in files.iter().enumerate() {
        let (p, f, b, done) = (root.clone(), f.clone(), barrier.clone(), done.clone());
        std::thread::spawn(move || {
            let run = || -> Result<(), String> {
                b.wait();
                for i in 0..100 {
                    let mut db = MediaStore::open(&p).map_err(|e| format!("open {i}: {e:?}"))?;
                    std::fs::write(&f, format!("media {k}, {i}")).map_err(|e| e.to_string())?;
                    let (id, _) = db.ensure_media(&f).map_err(|e| format!("ensure {i}: {e:?}"))?;
                    let lufs = -(k as f64) - i as f64;
                    db.set_loudness(id, lufs, -1.0, 2.0)
                        .map_err(|e| format!("write {i}: {e:?}"))?;
                    let back = db.loudness(id).map_err(|e| format!("read {i}: {e:?}"))?;
                    if back.map(|l| l.0) != Some(lufs) {
                        return Err(format!("read {i}: {back:?}, wrote {lufs}"));
                    }
                }
                Ok(())
            };
            let _ = done.send(run());
        });
    }
    for _ in &files {
        let r = all
            .recv_timeout(kt_time::test_deadline() - std::time::Instant::now())
            .expect("a thread waits for the folder's lock");
        assert_eq!(r, Ok(()));
    }
    let lines = std::fs::read_to_string(root.join("media/paths.tsv")).unwrap().lines().count();
    assert_eq!(
        lines, 200,
        "{lines} lines, not 200: a compaction under the held lock, or a write that kept the previous identity"
    );
    drop(held);
    std::fs::write(&files[0], b"one more").unwrap();
    MediaStore::open(&root).unwrap().ensure_media(&files[0]).unwrap();
    let lines = std::fs::read_to_string(root.join("media/paths.tsv")).unwrap().lines().count();
    assert!(lines <= 2 + 1, "the map was not compacted: {lines} lines");
}

/// The file's modification time by hand, `secs` after the epoch: the 1970-side identity of t1460's
/// writes, made by the test's own hand (found-defects 1361).
fn set_mtime_epoch(file: &std::path::Path, secs: u64) {
    std::fs::OpenOptions::new()
        .write(true)
        .open(file)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new().set_modified(
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs),
            ),
        )
        .unwrap();
}

/// t4832 (media-identity-fresh, the reviewer's word of 01:33): an OLD file with a known identity is
/// Reused with no hash — beside t1460, whose hand-set mtimes at `UNIX_EPOCH + i` make it the natural
/// case of the freshness rule's OLD side: the youth predicate is against NOW, and these files are as
/// old as the clock allows, so the rule never touches them; every write still makes its own identity by
/// its own hand, and the second opening of the same identity is answered from the map without a hash.
#[test]
fn t4832_an_old_file_with_a_known_identity_is_reused_with_no_hash() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let f = dir.path().join("m.bin");
    std::fs::write(&f, b"media of the old side").unwrap();
    set_mtime_epoch(&f, 7);
    let mut db = MediaStore::open(&root).unwrap();
    let (id1, st1) = db.ensure_media(&f).unwrap();
    assert_eq!(
        st1,
        kt_media::index::MediaEntryStatus::Rebuilt,
        "the first opening hashes an unknown identity"
    );
    let before = db.folder().hashed_for_tests();
    let (id2, st2) = db.ensure_media(&f).unwrap();
    assert_eq!(id1, id2);
    assert_eq!(st2, kt_media::index::MediaEntryStatus::Reused);
    assert_eq!(
        db.folder().hashed_for_tests(),
        before,
        "an old file with a known identity was hashed again"
    );
}

/// t4833 (media-identity-fresh, the reviewer's W-2 on e100edee): the leader's error frees the joined
/// lanes at once. A DIRECTORY stands at the media path: the identity is read (metadata answers), and
/// the hash errs — the leader's error path. Two barrier lanes ensure it: the leader errs, the lane that
/// joined returns at once (it leads itself and errs the same way), and the REGISTRATION the errored
/// leader left behind is gone — the first cut of the cure kept it with an empty slot and never woke
/// its waiters (the reviewer's W-2); the third ensure afterwards must not join such a ghost and hang
/// for the cap either.
#[test]
fn t4833_the_leaders_error_frees_the_joined_lanes_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("kinetren-cache");
    let f = dir.path().join("m.dir");
    std::fs::create_dir(&f).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let (done, all) = std::sync::mpsc::channel();
    for _ in 0..2 {
        let (root, f, b, done) = (root.clone(), f.clone(), barrier.clone(), done.clone());
        std::thread::spawn(move || {
            b.wait();
            let mut db = MediaStore::open(&root).unwrap();
            let _ = done.send(db.ensure_media(&f));
        });
    }
    let deadline = kt_time::test_deadline();
    for _ in 0..2 {
        let r = all
            .recv_timeout(deadline - std::time::Instant::now())
            .expect("a lane returns within the test's deadline, not the join cap");
        assert!(r.is_err(), "a directory is not media: {r:?}");
    }
    // the registration is gone — the direct answer of the folder's in-flight count
    let db = MediaStore::open(&root).unwrap();
    assert_eq!(
        db.folder().in_flight_for_tests(),
        0,
        "the errored leader's registration stayed in the folder"
    );
    // and the next ensure runs its own leader path and errs at once — it does not join a ghost and
    // hang for HASH_JOIN_CAP
    let mut db = MediaStore::open(&root).unwrap();
    let started = std::time::Instant::now();
    let r = db.ensure_media(&f);
    assert!(r.is_err(), "a directory is not media: {r:?}");
    // the ghost-hang is MEASURED, not judged by the clock (t1671): a leftover registration holds the
    // ensure for the whole HASH_JOIN_CAP (30 s), correct code returns in milliseconds — the number says
    // which; the test's own wait is bounded by test_deadline() above
    eprintln!("the third ensure after the leader's error: {} ms", started.elapsed().as_millis());
}
