//! Tests t3824–t3829, t3831, t3832, t3835–t3840, t3650 (project-cache-folder): the cache folder of a project.

use kt_media::cache_folder::{self, DIR_NAME, Folder, Notice, Place, Tenant, registry};
use kt_media::index::{MediaEntryStatus, MediaStore, PeakPyramid, ReelStore};
use kt_media::old_sidecar::{self, Imported};
use kt_media::synthetic::{AudioPattern, SyntheticSource};
use kt_time::Tick;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

/// The user's data folder of this test process.
fn data() -> &'static Path {
    static D: OnceLock<tempfile::TempDir> = OnceLock::new();
    let d = D.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        cache_folder::set_data_root(d.path());
        d
    });
    d.path()
}

fn media_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let f = dir.join(name);
    std::fs::write(&f, text).unwrap();
    // the scenes of this file are about OLD files — renames, adoptions and copies of an existing cache
    // that must hit with nothing hashed — and a just-written file is hashed anew by the freshness margin
    // of the media identity (found-defects 1362, the change media-identity-fresh): the mtime goes an hour
    // back, beyond the margin, by hand
    std::fs::OpenOptions::new()
        .write(true)
        .open(&f)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new()
                .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)),
        )
        .unwrap();
    f
}

fn tone() -> SyntheticSource {
    SyntheticSource::new(Tick(90_000), AudioPattern::Ramp)
}

/// Peaks, loudness and a thumb of `file` through the folder a project prefers.
fn cache_clip(preferred: &Path, file: &Path) -> MediaStore {
    let mut db = MediaStore::open(preferred).unwrap();
    let (id, _) = db.ensure_media(file).unwrap();
    db.build_audio_peaks(id, &mut tone()).unwrap();
    db.set_loudness(id, -20.0, -1.0, 5.0).unwrap();
    db.put_thumb_size(id, 320, 180).unwrap();
    db.put_thumbnail(id, 0, b"jpeg").unwrap();
    db.mark_complete(id).unwrap();
    db
}

/// A project folder no file can be made in.
fn no_files(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    }
    // root writes through the mode, Windows has none: a file stands where the folder would
    if std::fs::write(dir.join("probe"), b"x").is_ok() {
        std::fs::remove_file(dir.join("probe")).unwrap();
        std::fs::write(cache_folder::beside(&dir.join("film.kt")), b"a file").unwrap();
    }
}

fn writable(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let _ = dir;
}

/// t3824: a named project in a writable folder caches beside it, and the folder says what it is.
#[test]
fn t3824_the_folder_lies_beside_the_project_and_says_what_it_is() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let clip = media_file(dir.path(), "a.bin", "media");
    let preferred = cache_folder::beside(&dir.path().join("film.kt"));
    assert_eq!(preferred, dir.path().join("film.kinetren-cache"));
    let db = cache_clip(&preferred, &clip);
    assert_eq!(db.folder().place(), &Place::Project);
    let tag = std::fs::read_to_string(preferred.join("CACHEDIR.TAG")).unwrap();
    // the Cache Directory Tagging signature, which backup tools look for byte for byte
    assert!(tag.starts_with("Signature: 8a477f597d28d172789f06886806bc55"), "{tag}");
    assert_eq!(std::fs::read_to_string(preferred.join(".gitignore")).unwrap(), "*\n");
    assert!(std::fs::read_to_string(preferred.join("README.txt")).unwrap().contains("delete this folder"));

    // deleted while the program runs: a miss, and the next write makes it again with its marks
    std::fs::remove_dir_all(&preferred).unwrap();
    let mut db = MediaStore::open(&preferred).unwrap();
    let (id, st) = db.ensure_media(&clip).unwrap();
    assert_eq!(st, MediaEntryStatus::Rebuilt);
    assert!(db.audio_peaks(id, 0, 0).unwrap().is_none());
    db.mark_complete(id).unwrap();
    assert!(db.is_complete(id).unwrap() && preferred.join("CACHEDIR.TAG").exists());
}

/// t3825: a project whose folder takes no files, and an untitled one, cache under the user's folder;
/// the place and the reason are known, the first is told once.
#[test]
fn t3825_a_folder_that_takes_no_files_and_an_untitled_project_cache_in_the_users_folder() {
    let data = data();
    let dir = tempfile::tempdir().unwrap();
    let clip = media_file(dir.path(), "a.bin", "media");
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    no_files(&locked);
    let preferred = cache_folder::beside(&locked.join("film.kt"));
    let db = cache_clip(&preferred, &clip);
    let f = db.folder();
    assert!(f.root().starts_with(data.join("project-caches")), "{:?}", f.root());
    assert!(matches!(f.place(), Place::NoFiles(why) if !why.is_empty()), "{:?}", f.place());
    assert!(f.root().join("CACHEDIR.TAG").exists());
    // a lane's later handle is the same folder, and nothing is told twice
    drop(MediaStore::open(&preferred).unwrap());
    let told: Vec<Notice> = cache_folder::take_notices()
        .into_iter()
        .filter(|n| matches!(n, Notice::Elsewhere { folder, .. } if *folder == locked))
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    writable(&locked);

    let untitled = cache_folder::untitled().unwrap();
    let db = cache_clip(&untitled, &clip);
    assert_eq!(db.folder().place(), &Place::Untitled);
    assert!(untitled.starts_with(data.join("project-caches")));
    // a session that crashed left its folder; a running one's is held
    let left = data.join("project-caches/untitled-1-1");
    std::fs::create_dir_all(left.join("media")).unwrap();
    std::fs::write(left.join("owner"), b"").unwrap();
    cache_folder::sweep_untitled();
    assert!(!left.exists(), "a crashed session's folder stays");
    assert!(untitled.join("media").exists(), "the running session's folder was swept");
}

/// What t3826's other process runs. A write the system refuses is "not kept" (`Folder::write`): under wine the
/// system refuses a replace while the parent's read holds the file, what Linux allows (found-defects 1043). It is
/// counted; a writer that kept nothing is the failure.
#[test]
#[ignore = "run by t3826 as another process"]
fn t3826_writer() {
    let root = PathBuf::from(std::env::var("KT_T3826").unwrap());
    let f = Folder::open(&root).unwrap();
    let payload = vec![std::process::id() as u8; 1 << 20];
    let (mut kept, mut refused) = (0, 0);
    for _ in 0..50 {
        if f.write("media/shared/both", b"TEST", 1, &payload).is_ok() {
            kept += 1;
        } else {
            refused += 1;
        }
    }
    println!("t3826_writer: {kept} kept, {refused} refused");
    assert!(kept > 0, "t3826_writer: nothing was kept ({refused} writes refused)");
}

/// t3826: a torn entry and one of a foreign kind are misses and go, every other entry hits; an entry
/// two processes write at once reads back whole whenever it is read.
#[test]
fn t3826_a_broken_entry_costs_only_itself() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(DIR_NAME);
    let f = Folder::open(&root).unwrap();
    for n in ["torn", "foreign", "whole", "newer"] {
        f.write(&format!("media/{n}/e"), b"TEST", 1, n.as_bytes()).unwrap();
    }
    let p = |n: &str| root.join(format!("media/{n}/e"));
    let whole = std::fs::read(p("torn")).unwrap();
    std::fs::write(p("torn"), &whole[..whole.len() - 1]).unwrap();
    f.write("media/foreign/e", b"ELSE", 1, b"foreign").unwrap();
    f.write("media/newer/e", b"TEST", 2, b"newer").unwrap();
    for n in ["torn", "foreign", "newer"] {
        assert_eq!(f.read(&format!("media/{n}/e"), b"TEST", 1), None, "{n}");
        assert!(!p(n).exists(), "{n} stays");
    }
    assert_eq!(f.read("media/whole/e", b"TEST", 1).as_deref(), Some(&b"whole"[..]));

    let mut children: Vec<_> = (0..2)
        .map(|_| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["t3826_writer", "--exact", "--ignored"])
                .env("KT_T3826", &root)
                // both streams are kept: a panic of the child is printed by the test harness into its STDOUT, so a
                // child whose stdout goes nowhere fails and says nothing (found-defects 1043)
                .stdout(std::process::Stdio::piped())
                // its message and exit status are said when it fails (found-defects 1185: one failed under load and said
                // nothing)
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut reads = 0;
    while children.iter_mut().any(|c| c.try_wait().unwrap().is_none()) {
        if let Some(b) = f.read("media/shared/both", b"TEST", 1) {
            assert!(b.len() == 1 << 20 && b.iter().all(|x| *x == b[0]), "two processes' bytes mixed");
            reads += 1;
        }
    }
    for c in children {
        let out = c.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "a writer failed: {}\nstderr: {}\nstdout: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
    }
    assert!(f.read("media/shared/both", b"TEST", 1).is_some(), "lost ({reads} reads meanwhile)");
    let left: Vec<_> = std::fs::read_dir(root.join("media/shared")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "temporary files stay: {left:?}");
}

/// What t4842's other process runs: forget and open the same folder again and again, so the two
/// children's write probes of one folder meet hundreds of times.
#[test]
#[ignore = "run by t4842 as another process"]
fn t4842_open_writer() {
    let root = PathBuf::from(std::env::var("KT_T4842").unwrap());
    for _ in 0..600 {
        Folder::forget(&root);
        Folder::open(&root).unwrap();
    }
}

/// t4842 (found-defects 1460): two processes opening one EXISTING folder at once both succeed. The open's
/// write probe made its second name by replacing the extension (`with_extension("ok")`), so every process
/// probed the same `.write-test.ok` in the folder; when two probes met, the second `remove_file` found the
/// file already gone and the open of an existing folder answered NotFound — t3826's writer child died at
/// its `Folder::open` under parallel runs (CI 51679849054) while the parent held the folder open.
#[test]
fn t4842_two_processes_opening_one_folder_at_once_both_succeed() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(DIR_NAME);
    Folder::open(&root).unwrap();
    let children: Vec<_> = (0..2)
        .map(|_| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["t4842_open_writer", "--exact", "--ignored"])
                .env("KT_T4842", &root)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for c in children {
        let out = c.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "an open failed: {}\nstderr: {}\nstdout: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
    }
    assert!(root.is_dir(), "the folder did not survive two processes' opens");
}

/// t3827: the registry lists every folder with its projects and size.
#[test]
fn t3827_the_registry_lists_the_folders() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let clip = media_file(dir.path(), "a.bin", "media");
    let mut roots = Vec::new();
    for n in ["one", "two | tab\tname"] {
        let d = dir.path().join(n);
        if std::fs::create_dir(&d).is_err() {
            // a system whose file names take no tab
            continue;
        }
        let project = d.join("film.kt");
        let preferred = cache_folder::beside(&project);
        let db = cache_clip(&preferred, &clip);
        registry::note(&preferred, Some(&project));
        registry::note(&preferred, Some(&project));
        db.folder().flush();
        let row = registry::list().into_iter().find(|r| r.folder == preferred).expect("not listed");
        assert_eq!(row.projects, vec![project]);
        assert!(row.bytes > 0 && row.last_ms > 0 && row.cap.is_none(), "{row:?}");
        db.folder().set_cap(5_000_000_000);
        roots.push(preferred);
    }
    let rows = registry::list();
    for r in &roots {
        let row = rows.iter().find(|x| x.folder == *r).unwrap();
        assert_eq!(row.cap, Some(5_000_000_000), "a folder's cap is kept");
    }
    registry::remove(&roots[0]);
    assert!(!registry::list().iter().any(|r| r.folder == roots[0]));
}

/// t3828: a folder inside a Dropbox root is marked as not synced; another one is not.
#[test]
fn t3828_a_synced_folder_is_marked() {
    data();
    let dir = tempfile::tempdir().unwrap();
    if !kt_dirs::mark_unsynced(dir.path()) {
        // the file system of the temporary directory takes no mark
        return;
    }
    let dropbox = dir.path().join("Dropbox/films");
    std::fs::create_dir_all(&dropbox).unwrap();
    std::fs::create_dir(dir.path().join("Dropbox/.dropbox.cache")).unwrap();
    let plain = dir.path().join("plain");
    std::fs::create_dir(&plain).unwrap();
    for (d, want) in [(&dropbox, true), (&plain, false)] {
        let f = Folder::open(&cache_folder::beside(&d.join("film.kt"))).unwrap();
        assert_eq!(kt_dirs::is_unsynced(f.root()), want, "{d:?}");
    }
    assert_eq!(cache_folder::synced(Path::new("/home/a/OneDrive - Firm/x/kinetren-cache")), Some(cache_folder::CloudTool::OneDrive));
}

/// t3829: a project folder renamed with its media in it hits every entry, and no file is hashed.
#[test]
fn t3829_a_renamed_project_folder_still_hits() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("before"), dir.path().join("after, renamed"));
    std::fs::create_dir_all(a.join("footage")).unwrap();
    let clip = media_file(&a.join("footage"), "clip.bin", "media");
    let outside = media_file(dir.path(), "outside.bin", "outside");
    let db = cache_clip(&cache_folder::beside(&a.join("film.kt")), &clip);
    cache_clip(&cache_folder::beside(&a.join("film.kt")), &outside);
    assert_eq!(db.folder().hashed_for_tests(), 2);
    drop(db);

    std::fs::rename(&a, &b).unwrap();
    let mut db = MediaStore::open(&cache_folder::beside(&b.join("film.kt"))).unwrap();
    for f in [b.join("footage/clip.bin"), outside] {
        let (id, st) = db.ensure_media(&f).unwrap();
        assert_eq!(st, MediaEntryStatus::Reused, "{f:?}");
        assert!(db.is_complete(id).unwrap() && db.audio_peaks(id, 0, 0).unwrap().is_some());
        assert_eq!(db.thumbnail(id, 0).unwrap().as_deref(), Some(&b"jpeg"[..]));
    }
    assert_eq!(db.folder().hashed_for_tests(), 0, "a file was hashed again");
    // a map another process died writing: its torn line costs a hash of that file, no more
    let map = cache_folder::beside(&b.join("film.kt")).join("media/paths.tsv");
    let mut text = std::fs::read_to_string(&map).unwrap();
    text.push_str("torn.bin\t12");
    std::fs::write(&map, text).unwrap();
    let more = media_file(&b, "more.bin", "more");
    db.ensure_media(&more).unwrap();
    Folder::forget(&b);
    let mut db = MediaStore::open(&cache_folder::beside(&b.join("film.kt"))).unwrap();
    assert_eq!(db.ensure_media(&more).unwrap().1, MediaEntryStatus::Reused);
    assert_eq!(db.ensure_media(&b.join("footage/clip.bin")).unwrap().1, MediaEntryStatus::Reused);
    assert_eq!(db.folder().hashed_for_tests(), 0);
}

/// A sidecar as the former build wrote it: one clip and its every table.
fn former_sidecar(project: &Path, clip: &Path, other: &Path, peaks: &PeakPyramid) -> PathBuf {
    let path = old_sidecar::path_of(project);
    let c = rusqlite::Connection::open(&path).unwrap();
    c.pragma_update(None, "journal_mode", "WAL").unwrap();
    c.execute_batch(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
         INSERT INTO meta VALUES('schema_version', '2');
         CREATE TABLE media (media_id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, size INTEGER NOT NULL,
            mtime_ns INTEGER NOT NULL, xxhash BLOB NOT NULL, probe_json TEXT NOT NULL DEFAULT '',
            built_at INTEGER NOT NULL DEFAULT 0, complete INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE packet_index (media_id INTEGER, stream TEXT, data BLOB, PRIMARY KEY (media_id, stream));
         CREATE TABLE audio_peaks (media_id INTEGER, level INTEGER, channel INTEGER, data BLOB, PRIMARY KEY (media_id, level, channel));
         CREATE TABLE thumbnails (media_id INTEGER, t_ticks INTEGER, jpeg BLOB, PRIMARY KEY (media_id, t_ticks));
         CREATE TABLE poster (media_id INTEGER PRIMARY KEY, t_ticks INTEGER NOT NULL, score INTEGER NOT NULL);
         CREATE TABLE thumb_meta (media_id INTEGER PRIMARY KEY, w INTEGER NOT NULL, h INTEGER NOT NULL);
         CREATE TABLE thumb_pixels (media_id INTEGER PRIMARY KEY, version INTEGER NOT NULL);
         CREATE TABLE audio_series (media_id INTEGER PRIMARY KEY, version INTEGER NOT NULL, data BLOB NOT NULL);
         CREATE TABLE loudness (media_id INTEGER PRIMARY KEY, lufs_x100 INTEGER NOT NULL, dbtp_x100 INTEGER NOT NULL, lra_x100 INTEGER NOT NULL);
         CREATE TABLE sync_offset (a_media INTEGER NOT NULL, b_media INTEGER NOT NULL, ticks INTEGER NOT NULL, conf_x100 INTEGER NOT NULL, PRIMARY KEY (a_media, b_media));
         CREATE TABLE reel_strip (seq INTEGER PRIMARY KEY, hash INTEGER NOT NULL, media_fp INTEGER NOT NULL, step INTEGER NOT NULL, end_ticks INTEGER NOT NULL, n INTEGER NOT NULL);
         CREATE TABLE reel_frame (seq INTEGER, idx INTEGER, jpeg BLOB, PRIMARY KEY (seq, idx));
         CREATE TABLE reel_peaks (seq INTEGER, level INTEGER, channel INTEGER, data BLOB, PRIMARY KEY (seq, level, channel));",
    )
    .unwrap();
    for (n, f) in [(1i64, clip), (2, other)] {
        let md = std::fs::metadata(f).unwrap();
        let ns = md.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as i64;
        let hash = xxhash_rust::xxh3::xxh3_128(&std::fs::read(f).unwrap()).to_le_bytes();
        c.execute(
            "INSERT INTO media(media_id, path, size, mtime_ns, xxhash, complete) VALUES(?1,?2,?3,?4,?5,1)",
            rusqlite::params![n, f.to_string_lossy(), md.len() as i64, ns, hash.as_slice()],
        )
        .unwrap();
    }
    let blob = |b: &[(i16, i16)]| -> Vec<u8> { b.iter().flat_map(|&(a, z)| [a.to_le_bytes(), z.to_le_bytes()].concat()).collect() };
    for (table, row) in [("audio_peaks", 1i64), ("reel_peaks", 7)] {
        for (level, chs) in peaks.levels.iter().enumerate() {
            for (ch, b) in chs.iter().enumerate() {
                c.execute(&format!("INSERT INTO {table} VALUES(?1,?2,?3,?4)"), rusqlite::params![row, level as i64, ch as i64, blob(b)]).unwrap();
            }
        }
    }
    let pts: Vec<u8> = [0i64, 512, 1024].iter().flat_map(|v| v.to_le_bytes()).collect();
    c.execute("INSERT INTO packet_index VALUES(1, 'audio', ?1), (1, 'video', x'')", [pts]).unwrap();
    // thumbs of this build's pixels, and of older ones
    let v = kt_media::index::THUMB_PIXELS_VERSION;
    c.execute_batch(&format!("INSERT INTO thumb_pixels VALUES(1, {v}), (2, {});", v - 1)).unwrap();
    c.execute_batch(
        "INSERT INTO thumbnails VALUES(1, 0, CAST('j0' AS BLOB)), (1, 9000, CAST('j1' AS BLOB)), (2, 0, CAST('stale' AS BLOB));
         INSERT INTO thumb_meta VALUES(1, 320, 180), (2, 320, 180);
         INSERT INTO poster VALUES(1, 9000, 12);
         INSERT INTO audio_series VALUES(1, 3, x'0102');
         INSERT INTO loudness VALUES(1, -2345, -120, 780);
         INSERT INTO sync_offset VALUES(1, 2, -4410, 87);
         INSERT INTO reel_strip VALUES(7, -5, 9, 90000, 270000, 3);
         INSERT INTO reel_frame VALUES(7, 0, CAST('r0' AS BLOB)), (7, 2, CAST('r2' AS BLOB));",
    )
    .unwrap();
    drop(c);
    path
}

/// t3831: a former build's sidecar is read into the folder once — peaks, packets, thumbs of the
/// current pixels, poster, loudness, series, sync offsets, reel previews — and its files go.
#[test]
fn t3831_an_old_sidecar_is_imported_once() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let (clip, other) = (media_file(dir.path(), "a.bin", "media a"), media_file(dir.path(), "b.bin", "media b"));
    let project = dir.path().join("film.kt");
    let peaks = PeakPyramid::build(&mut tone());
    let old = former_sidecar(&project, &clip, &other, &peaks);
    for s in ["-wal", "-shm"] {
        std::fs::write(format!("{}{s}", old.display()), b"").unwrap();
    }
    let mut db = MediaStore::open(&cache_folder::beside(&project)).unwrap();
    // a stop leaves it for the next open
    assert_eq!(old_sidecar::import(&project, db.folder(), &|| true), Imported::Left);
    assert!(old.exists());
    assert_eq!(old_sidecar::import(&project, db.folder(), &|| false), Imported::Yes);
    for s in ["", "-wal", "-shm"] {
        assert!(!Path::new(&format!("{}{s}", old.display())).exists(), "{s} stays");
    }
    assert_eq!(old_sidecar::import(&project, db.folder(), &|| false), Imported::None);

    let (id, st) = db.ensure_media(&clip).unwrap();
    let (id2, _) = db.ensure_media(&other).unwrap();
    assert_eq!(st, MediaEntryStatus::Reused);
    assert_eq!(db.folder().hashed_for_tests(), 0, "the identities came with the sidecar");
    assert!(db.is_complete(id).unwrap());
    assert_eq!(db.pyramid(id).unwrap().as_ref(), Some(&peaks));
    assert_eq!(db.packet_index(id, "audio").unwrap(), Some(vec![0, 512, 1024]));
    assert_eq!(db.packet_index(id, "video").unwrap(), Some(Vec::new()));
    assert_eq!(db.thumb_size(id).unwrap(), Some((320, 180)));
    assert_eq!(db.thumbnail(id, 9000).unwrap().as_deref(), Some(&b"j1"[..]));
    assert_eq!(db.thumb_size(id2).unwrap(), None, "thumbs of older pixels were carried");
    assert_eq!(db.thumbnail(id2, 0).unwrap(), None);
    assert_eq!(db.poster(id).unwrap(), Some(9000));
    assert_eq!(db.audio_series(id, 3).unwrap(), Some(vec![1, 2]));
    assert_eq!(db.loudness(id).unwrap(), Some((-23.45, -1.20, 7.80)));
    assert_eq!(db.sync_offset(id, id2).unwrap(), Some((-4410, 0.87)));
    let reels = ReelStore::open(&cache_folder::beside(&project), Some(&project)).unwrap();
    let row = reels.reel_preview(7, -5i64 as u64, 9).unwrap().expect("the reel's preview");
    assert_eq!((row.step, row.end_ticks, row.has_peaks), (90_000, 270_000, true));
    assert_eq!(row.frames, vec![Some(b"r0".to_vec()), None, Some(b"r2".to_vec())]);
    assert_eq!(row.peaks, peaks);
}

/// t3832: a sidecar another program holds is left for the next open, a garbage one goes; neither
/// stands in the way of the folder.
#[test]
fn t3832_a_locked_sidecar_is_left_and_a_garbage_one_goes() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let (clip, other) = (media_file(dir.path(), "a.bin", "media a"), media_file(dir.path(), "b.bin", "media b"));
    let project = dir.path().join("film.kt");
    let old = former_sidecar(&project, &clip, &other, &PeakPyramid::build(&mut tone()));
    let db = cache_clip(&cache_folder::beside(&project), &clip);
    let holder = rusqlite::Connection::open(&old).unwrap();
    holder.pragma_update(None, "locking_mode", "EXCLUSIVE").unwrap();
    holder.execute_batch("BEGIN EXCLUSIVE; INSERT INTO meta VALUES('held', 'x');").unwrap();
    for _ in 0..5 {
        assert_eq!(old_sidecar::import(&project, db.folder(), &|| false), Imported::Left);
    }
    assert!(old.exists(), "a held sidecar was deleted under its holder");
    holder.execute_batch("ROLLBACK;").unwrap();
    drop(holder);
    assert_eq!(old_sidecar::import(&project, db.folder(), &|| false), Imported::Yes);

    let project = dir.path().join("second.kt");
    std::fs::write(old_sidecar::path_of(&project), b"this is definitely not sqlite").unwrap();
    assert_eq!(old_sidecar::import(&project, db.folder(), &|| false), Imported::Dropped);
    assert!(!old_sidecar::path_of(&project).exists());
}

/// A segment or a run as its owner writes it: files under one stem, then the folder is told.
fn result(f: &Folder, rel: &str, bytes: usize) {
    let p = f.root().join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    assert!(f.ask_room(bytes as u64), "no room for {rel}");
    std::fs::write(&p, vec![0u8; bytes]).unwrap();
    f.wrote(rel, bytes as u64, 0);
}

const DAY: u64 = 86_400_000;

/// t3835: past the cap the folder drops what is worth least: results, the mix and the copies in one
/// order by value per byte (a cheap old frame before a costly one), then the reels, then the media by
/// last use; what this process used in the last minute stays.
#[test]
fn t3835_the_cycle_drops_what_is_worth_least() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let f = Folder::open(&dir.path().join(DIR_NAME)).unwrap();
    f.set_free_for_tests(Some(1 << 40));
    // "used a moment ago" holds for the whole test: under a full parallel run the steps below took 90 s, the
    // minute of protection ran out and the loop and the new writes became droppable (found-defects 997)
    f.set_protect_for_tests(Some(kt_time::TEST_WAIT));
    f.set_cap(10_000);
    result(&f, "results/v3/dev/frames/cheap.mkv", 1000);
    result(&f, "results/v3/dev/frames/cheap2.mkv", 1000);
    result(&f, "results/v3/dev/frames/costly.mkv", 1000);
    result(&f, "results/v3/dev/frames/loop.mkv", 1000);
    result(&f, "mix/v1/run.raw", 1000);
    result(&f, "media/aa/copy-1.mkv", 1000);
    f.write("reels/r1/strip", b"TEST", 1, &[0; 968]).unwrap();
    f.write("media/aa/peaks", b"TEST", 1, &[0; 968]).unwrap();
    f.write("media/bb/peaks", b"TEST", 1, &[0; 968]).unwrap();
    // what each was last used at, how often it was read, what a read saves
    f.age_for_tests("results/v3/dev/frames/cheap", 10 * DAY, 4, 10);
    f.age_for_tests("results/v3/dev/frames/cheap2", 9 * DAY, 4, 10);
    f.age_for_tests("results/v3/dev/frames/costly", DAY, 4, 50_000);
    f.age_for_tests("mix/v1/run", 5 * DAY, 4, 100);
    f.age_for_tests("media/aa/copy-1", 5 * DAY, 4, 1000);
    f.age_for_tests("reels/r1", 20 * DAY, 100, 0);
    f.age_for_tests("media/aa", 2 * DAY, 100, 0);
    f.age_for_tests("media/bb", DAY, 100, 0);
    // the loop being played: the cheapest of all, but used a moment ago
    f.used("results/v3/dev/frames/loop.mkv");

    let order = [
        "results/v3/dev/frames/cheap2",
        "results/v3/dev/frames/cheap",
        "mix/v1/run",
        "media/aa/copy-1",
        "results/v3/dev/frames/costly",
        "reels/r1",
        "media/bb",
        "media/aa",
    ];
    for (i, next) in order.iter().enumerate() {
        // every write is of one entry's size, used a moment ago from then on
        result(&f, &format!("results/v3/dev/frames/new{i}.mkv"), if i == 0 { 2000 } else { 1000 });
        assert!(!f.holds_for_tests(next), "step {i}: {next} should have gone");
        for later in &order[i + 1..] {
            assert!(f.holds_for_tests(later), "step {i}: {later} went before its turn");
        }
    }
    assert!(!dir.path().join(DIR_NAME).join("media/aa").exists(), "the media's files stay");
    assert!(f.holds_for_tests("results/v3/dev/frames/loop"), "the loop being played was eaten");
    // nothing droppable is left: the write is skipped and counted, nothing fails
    assert!(!f.ask_room(1000));
    assert_eq!(f.skipped(), 1);
    assert!(f.write("media/cc/peaks", b"TEST", 1, &[0; 968]).is_err(), "no room is no write");
    let dropped = f.take_dropped("results/v3/dev/frames/");
    assert_eq!(dropped, ["cheap2", "cheap", "costly"].map(|n| format!("results/v3/dev/frames/{n}")));
    // the stamps outlive the process
    f.flush();
    let usage = std::fs::read_to_string(f.root().join("usage.tsv")).unwrap();
    assert!(usage.contains("results/v3/dev/frames/loop\t1000\t"), "{usage}");
}

/// t3836: the disk's room bounds the folder as the cap does, its reserve stays free, and a write the
/// system refuses for lack of space counts again, drops and succeeds on its retry.
#[test]
fn t3836_a_full_disk_is_the_same_event() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let f = Folder::open(&dir.path().join(DIR_NAME)).unwrap();
    f.set_free_for_tests(Some(1 << 40));
    for i in 0..4 {
        result(&f, &format!("results/v3/dev/frames/s{i}.mkv"), 1000);
        f.age_for_tests(&format!("results/v3/dev/frames/s{i}"), (i + 1) * DAY, 1, 10);
    }
    // the reserve is reached: each write takes the place of the oldest
    f.set_free_for_tests(Some(2_000_000_000));
    result(&f, "results/v3/dev/frames/n0.mkv", 1000);
    assert!(!f.holds_for_tests("results/v3/dev/frames/s0"));
    assert!(f.holds_for_tests("results/v3/dev/frames/s1"));

    f.set_free_for_tests(Some(1 << 40));
    for (kind, gone) in [(ErrorKind::StorageFull, 1), (ErrorKind::QuotaExceeded, 2)] {
        let walks = f.walks_for_tests();
        f.fail_writes_for_tests(&[kind]);
        f.write("media/dd/peaks", b"TEST", 1, &[1; 900]).unwrap();
        assert!(f.walks_for_tests() > walks, "the room was not counted again");
        assert!(!f.holds_for_tests(&format!("results/v3/dev/frames/s{gone}")), "{kind:?}: nothing dropped");
        assert_eq!(f.read("media/dd/peaks", b"TEST", 1).map(|b| b.len()), Some(900));
    }
    // refused again on the retry: the write fails, the caller takes it as not kept
    f.fail_writes_for_tests(&[ErrorKind::StorageFull, ErrorKind::StorageFull]);
    assert!(f.write("media/ee/peaks", b"TEST", 1, &[1; 10]).is_err());
}

/// t3837: a folder that writes in its cycle tells it once, again after the cap moved; a folder at rest
/// walks and drops nothing.
#[test]
fn t3837_a_full_folder_says_so_once_and_rests() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(DIR_NAME);
    let f = Folder::open(&root).unwrap();
    f.set_free_for_tests(Some(1 << 40));
    f.set_protect_for_tests(Some(Duration::ZERO));
    f.set_cap(3000);
    // what it says is what the folder held, not what was left of it
    let told = || {
        let n: Vec<u64> = cache_folder::take_notices()
            .into_iter()
            .filter_map(|n| match n {
                Notice::Full { folder, bytes } if folder == root => Some(bytes),
                _ => None,
            })
            .collect();
        assert!(n.iter().all(|b| *b >= 2000), "{n:?}");
        n.len()
    };
    for i in 0..3 {
        result(&f, &format!("results/v3/dev/frames/s{i}.mkv"), 1000);
    }
    assert_eq!((told(), f.is_full()), (0, true), "nothing was replaced yet");
    for i in 3..8 {
        result(&f, &format!("results/v3/dev/frames/s{i}.mkv"), 1000);
    }
    assert_eq!(told(), 1, "once a session");
    let (_, _, drops) = f.counts(Tenant::Frames);
    assert_eq!(drops, 5);
    f.set_cap(2000);
    result(&f, "results/v3/dev/frames/s8.mkv", 1000);
    assert_eq!(told(), 1, "the cap moved");
    assert_eq!(f.known_sizes().get(&Tenant::Frames), Some(&(2000, 2)));

    let (walks, counts) = (f.walks_for_tests(), f.counts(Tenant::Frames));
    let before: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| (e.file_name(), e.metadata().unwrap().modified().unwrap())).collect();
    for _ in 0..3 {
        f.read("media/none/peaks", b"TEST", 1);
        drop(Folder::open(&root).unwrap());
    }
    let after: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().map(|e| (e.file_name(), e.metadata().unwrap().modified().unwrap())).collect();
    assert_eq!((f.walks_for_tests(), f.counts(Tenant::Frames)), (walks, counts), "a read walked or dropped");
    assert_eq!(after, before, "a read wrote into the folder");

    // the person empties it
    assert_eq!(f.clear(Some(Tenant::Frames)), 2000);
    assert_eq!(f.known_sizes().get(&Tenant::Frames), None);
    assert_eq!(f.prune(), 0);
}

/// t3838: an untitled project's cache is in the project's folder after the first save: every entry
/// hits under the new place with nothing hashed or computed, and the untitled folder is gone — on every
/// system, while a lane still holds it (found-defects 1044: Windows removes no file a handle holds, so
/// the carry lets the owner's go first).
#[test]
fn t3838_an_untitled_cache_moves_on_the_first_save() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("film.kt");
    let (inside, outside) = (media_file(dir.path(), "in.bin", "inside"), media_file(tempdir_kept(), "out.bin", "outside"));
    let from = cache_folder::untitled().unwrap();
    // a lane's store of the untitled folder, alive across the first save as the program's are
    let held = cache_clip(&from, &inside);
    cache_clip(&from, &outside);
    assert!(held.folder().owner_held_for_tests(), "an untitled folder is held by its owner");
    let mut reels = ReelStore::open(&from, None).unwrap();
    reels.put_reel_frames(3, 5, 9, 90_000, 90_000, &[Some(b"r")]).unwrap();
    result(&Folder::open(&from).unwrap(), "results/v3/dev/frames/s0.mkv", 100);
    let to = cache_folder::beside(&project);
    cache_folder::carry(&from, &to, None, &project).unwrap();
    assert!(!held.folder().owner_held_for_tests(), "the owner's handle stayed open: Windows removes no such folder");

    let mut db = MediaStore::open(&to).unwrap();
    for f in [&inside, &outside] {
        let (id, st) = db.ensure_media(f).unwrap();
        assert_eq!(st, MediaEntryStatus::Reused);
        assert!(db.is_complete(id).unwrap() && db.audio_peaks(id, 0, 0).unwrap().is_some());
    }
    assert_eq!(db.folder().hashed_for_tests(), 0);
    let reels = ReelStore::open(&to, Some(&project)).unwrap();
    assert!(reels.reel_preview(3, 5, 9).unwrap().is_some());
    assert!(!from.exists(), "the untitled folder stays");
    assert!(!registry::list().iter().any(|r| r.folder == from));
    assert!(registry::list().iter().any(|r| r.folder == to && r.projects == vec![project.clone()]));
    // the prerendered frames came along inside one file system
    if to.join("results/v3/dev/frames/s0.mkv").exists() {
        assert!(db.folder().sizes().contains_key(&Tenant::Frames));
    }
    // the next untitled project of this process begins a folder of its own
    cache_clip(&from, &inside);
    assert_eq!(Folder::open(&from).unwrap().place(), &Place::Untitled);
}

/// t4804 (found-defects 1049, the win-paths-folders review's A2): a lane that still holds the untitled folder
/// after the first save makes nothing under its old name — not `write`, not `append`, not a store's own files, not
/// the stamps — while the new folder has everything; and a folder opened by its path afterwards is a new one,
/// with an owner. Before the fix the folder came back WITHOUT an owner, and no start's sweep took it.
#[test]
fn t4804_a_late_write_through_the_old_folder_makes_nothing() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("film.kt");
    let (inside, later) = (media_file(dir.path(), "in.bin", "inside"), media_file(dir.path(), "late.bin", "late"));
    let from = cache_folder::untitled().unwrap();
    // the lanes' holds on the untitled folder, alive across the first save as the program's are
    let held = Folder::open(&from).unwrap();
    let mut store = MediaStore::open(&from).unwrap();
    let (id, _) = store.ensure_media(&inside).unwrap();
    store.build_audio_peaks(id, &mut tone()).unwrap();
    store.mark_complete(id).unwrap();
    let mut reels = ReelStore::open(&from, None).unwrap();
    reels.put_reel_frames(3, 5, 9, 90_000, 90_000, &[Some(b"r")]).unwrap();
    let to = cache_folder::beside(&project);
    cache_folder::carry(&from, &to, None, &project).unwrap();
    assert!(!from.exists(), "the untitled folder stays after the carry");

    // every kind of a late write, through the folder each lane still holds
    held.write("results/v5/dev/frames/s9.mkv", b"PEAK", 1, &[1u8; 100]).unwrap();
    held.append("media/late.log", b"PEAK", 1, b"late").unwrap();
    let _ = store.ensure_media(&later);
    let _ = store.build_audio_peaks(id, &mut tone());
    let _ = store.put_thumbnail(id, 1, b"jpeg");
    let _ = reels.put_reel_frames(7, 1, 1, 90_000, 90_000, &[Some(b"r")]);
    held.flush();
    cache_folder::sweep_untitled();
    assert!(!from.exists(), "a late write made the untitled folder again (without an owner): it would stay for good");

    // the project's folder has what was carried, and nothing of the late writes
    let mut db = MediaStore::open(&to).unwrap();
    let (id, st) = db.ensure_media(&inside).unwrap();
    assert_eq!(st, MediaEntryStatus::Reused);
    assert!(db.is_complete(id).unwrap() && db.audio_peaks(id, 0, 0).unwrap().is_some());
    assert!(ReelStore::open(&to, Some(&project)).unwrap().reel_preview(3, 5, 9).unwrap().is_some(), "the carried reel");
    assert!(!to.join("results/v5").exists() && !to.join("media/late.log").exists(), "a late write reached the new folder");

    // opened by its path afterwards, the place is a new folder with an owner (as the next untitled project's)
    let again = Folder::open(&from).unwrap();
    assert_eq!(again.place(), &Place::Untitled);
    assert!(again.owner_held_for_tests(), "the folder made again has no owner");
}

/// t4805 (found-defects 1044, the win-paths-folders review's A1): when the system refuses the untitled folder's
/// removal after the carry (a file of it still open, its parent taking no change — staged by a seam, so it holds
/// under root and on Windows too), the program says so: a record of the trace names the folder and the system's
/// answer, and the folder stays for the next start's sweep. Before: silence.
#[test]
fn t4805_a_refused_removal_is_said_in_the_trace() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("film.kt");
    let inside = media_file(dir.path(), "in.bin", "inside");
    let from = cache_folder::untitled().unwrap();
    cache_clip(&from, &inside);
    let to = cache_folder::beside(&project);
    cache_folder::refuse_removal_for_tests(&from);
    let records = kt_time::trace::testing::capture(|| {
        cache_folder::carry(&from, &to, None, &project).unwrap();
    });
    let named = kt_time::trace::name(&from.display().to_string()) as u64;
    let said: Vec<_> = records
        .into_iter()
        .filter_map(|i| match i {
            kt_time::trace::Item::Rec(r) => Some(r),
            _ => None,
        })
        .filter(|r| r.ev == kt_time::trace::Ev::CacheFolder as u16 && r.aux == kt_time::trace::cache_folder::REMOVE_REFUSED)
        .collect();
    assert_eq!(said.len(), 1, "one record of the refusal, whatever the trace recorded meanwhile");
    assert_eq!(said[0].id, named, "the record does not name the folder that stayed");
    // the cache moved all the same, and the folder waits for the next start
    assert!(from.exists(), "the refused removal took the folder after all");
    let mut db = MediaStore::open(&to).unwrap();
    let (id, st) = db.ensure_media(&inside).unwrap();
    assert_eq!(st, MediaEntryStatus::Reused);
    assert!(db.is_complete(id).unwrap() && db.audio_peaks(id, 0, 0).unwrap().is_some());
    assert!(!registry::list().iter().any(|r| r.folder == from), "the registry still lists the folder that goes");
    // it is this process's own untitled folder by name, so this sweep leaves it; the next start's takes it: the
    // owner's lock is free (t3825's rule of `sweep_untitled`)
}

/// A directory of another place than the project's.
fn tempdir_kept() -> &'static Path {
    static D: OnceLock<tempfile::TempDir> = OnceLock::new();
    D.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

/// t3839: a renamed project folder with two projects in it: each has its own folder beside it (found-defects
/// 1154: one folder per project folder was shared by every loose project), and after the rename both projects'
/// media and reels hit, and no file is hashed.
#[test]
fn t3839_a_renamed_folder_keeps_both_projects() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::create_dir(&a).unwrap();
    let clip = media_file(&a, "clip.bin", "media");
    let one = cache_folder::beside(&a.join("one.kt"));
    assert_eq!(one, std::path::absolute(a.join("one.kinetren-cache")).unwrap(), "the project's own folder, by its name");
    assert_ne!(one, cache_folder::beside(&a.join("two.kt")), "two projects of a folder share no cache folder");
    for (n, p) in ["one.kt", "two.kt"].iter().enumerate() {
        let root = cache_folder::beside(&a.join(p));
        cache_clip(&root, &clip);
        ReelStore::open(&root, Some(&a.join(p))).unwrap().put_reel_frames(1, n as u64, 1, 1, 1, &[Some(b"r")]).unwrap();
    }
    std::fs::rename(&a, &b).unwrap();
    for (n, p) in ["one.kt", "two.kt"].iter().enumerate() {
        let root = cache_folder::beside(&b.join(p));
        let mut db = MediaStore::open(&root).unwrap();
        assert_eq!(db.ensure_media(&b.join("clip.bin")).unwrap().1, MediaEntryStatus::Reused);
        assert_eq!(db.folder().hashed_for_tests(), 0);
        assert!(ReelStore::open(&root, Some(&b.join(p))).unwrap().reel_preview(1, n as u64, 1).unwrap().is_some(), "{p}");
    }
}

/// t3650 (found-defects 1154, the owner's kkt-26.12.05 H8): an earlier build's `kinetren-cache`, shared by a
/// project folder, is taken over as the projects open. Alone in it, a project gets it whole by a rename (its
/// media hits with no hash); with another living project listed, it starts its own, and the old folder goes
/// once every living project it listed has its own. The shared folder is the person's choice, and only then
/// do two projects name one folder.
#[test]
fn t3650_an_earlier_shared_folder_is_adopted_and_sharing_is_a_choice() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let (a, c) = (dir.path().join("a"), dir.path().join("c"));
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&c).unwrap();
    // alone: renamed whole
    let clip = media_file(&a, "clip.bin", "media");
    let film = std::path::absolute(a.join("film.kt")).unwrap();
    std::fs::write(&film, "").unwrap();
    let former = cache_folder::former_beside(&film);
    drop(cache_clip(&former, &clip));
    registry::note(&former, Some(&film));
    Folder::forget(&former);
    let own = cache_folder::beside(&film);
    let mut db = MediaStore::open(&own).unwrap();
    assert!(!former.exists(), "the folder of the project alone was not renamed into its own");
    assert_eq!(db.ensure_media(&clip).unwrap().1, MediaEntryStatus::Reused, "its media was computed again");
    assert_eq!(db.folder().hashed_for_tests(), 0);
    assert!(registry::list().iter().any(|r| r.folder == own && r.projects == [film.clone()]), "the registry follows the rename");
    drop(db);

    // two living projects: each starts its own, the folder goes after the second
    let clip = media_file(&c, "clip.bin", "media");
    let (one, two) = (std::path::absolute(c.join("one.kt")).unwrap(), std::path::absolute(c.join("two.kt")).unwrap());
    std::fs::write(&one, "").unwrap();
    std::fs::write(&two, "").unwrap();
    let former = cache_folder::former_beside(&one);
    drop(cache_clip(&former, &clip));
    registry::note(&former, Some(&one));
    registry::note(&former, Some(&two));
    Folder::forget(&former);
    MediaStore::open(&cache_folder::beside(&one)).unwrap();
    assert!(former.exists(), "a folder another living project uses was moved");
    assert!(!cache_folder::drop_former_if_unused(&former), "removed while the second project had no folder of its own");
    assert!(registry::list().iter().any(|r| r.folder == former && r.projects == [two.clone()]), "the first left its list");
    // the second is the last it lists: it takes the rest whole
    let mut db = MediaStore::open(&cache_folder::beside(&two)).unwrap();
    assert!(!former.exists(), "the folder of the last project was not renamed into its own");
    assert_eq!(db.ensure_media(&clip).unwrap().1, MediaEntryStatus::Reused);
    drop(db);

    // a folder whose living projects all have their own goes
    let former = cache_folder::former_beside(&film);
    drop(cache_clip(&former, &clip));
    registry::note(&former, Some(&film));
    Folder::forget(&former);
    assert!(cache_folder::drop_former_if_unused(&former), "a folder no living project needs stayed");
    assert!(!former.exists() && !registry::list().iter().any(|r| r.folder == former));

    // the choice: one folder for every project
    let chosen = dir.path().join("all");
    std::fs::create_dir(&chosen).unwrap();
    assert_ne!(cache_folder::of_project(&one), cache_folder::of_project(&film));
    cache_folder::set_shared(Some(&chosen));
    assert_eq!(cache_folder::of_project(&one), chosen.join(DIR_NAME));
    assert_eq!(cache_folder::of_project(&film), chosen.join(DIR_NAME));
    cache_folder::set_shared(None);
    assert_eq!(cache_folder::of_project(&one), cache_folder::beside(&one));
}

/// t3840: Save As into another folder copies the media index and the reel previews and no prerender;
/// the first folder keeps everything. Save As beside the first file makes a folder of its own, and the
/// copy's reels are its own.
#[test]
fn t3840_save_as_copies_what_is_small() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a"), dir.path().join("b"));
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    let clip = media_file(&a, "clip.bin", "media");
    let (was, now) = (a.join("film.kt"), b.join("film.kt"));
    let (from, to) = (cache_folder::beside(&was), cache_folder::beside(&now));
    cache_clip(&from, &clip);
    result(&Folder::open(&from).unwrap(), "results/v3/dev/frames/s0.mkv", 100);
    result(&Folder::open(&from).unwrap(), "media/aa/copy-1.mkv", 100);
    ReelStore::open(&from, Some(&was)).unwrap().put_reel_frames(3, 5, 9, 1, 1, &[Some(b"r")]).unwrap();
    cache_folder::carry(&from, &to, Some(&was), &now).unwrap();
    for root in [&from, &to] {
        let mut db = MediaStore::open(root).unwrap();
        let hashed = db.folder().hashed_for_tests();
        let (id, st) = db.ensure_media(&clip).unwrap();
        assert!(st == MediaEntryStatus::Reused && db.is_complete(id).unwrap() && db.thumbnail(id, 0).unwrap().is_some());
        assert_eq!(db.folder().hashed_for_tests(), hashed, "hashed again in {root:?}");
        assert!(ReelStore::open(root, Some(&now)).unwrap().reel_preview(3, 5, 9).unwrap().is_some());
    }
    assert!(from.join("results/v3/dev/frames/s0.mkv").exists() && from.join("media/aa/copy-1.mkv").exists());
    assert!(!to.join("results").exists() && !to.join("media/aa").exists(), "a large result was copied");

    // Save As beside the first file: a folder of its own (found-defects 1154), its reels are its own
    let beside = a.join("film 2.kt");
    let theirs = cache_folder::beside(&beside);
    assert_ne!(theirs, from, "a project saved beside another shares its cache folder");
    cache_folder::carry(&from, &theirs, Some(&was), &beside).unwrap();
    let mut copy = ReelStore::open(&theirs, Some(&beside)).unwrap();
    assert_eq!(copy.prune_reels(&[]).unwrap(), 1);
    assert!(ReelStore::open(&from, Some(&was)).unwrap().reel_preview(3, 5, 9).unwrap().is_some(), "the copy's prune took the first's");
}

/// t3679 (found-defects 1171, spec-engine's M2 on 1169): Delete while the project's media are being indexed leaves the
/// folder empty of what was being computed. A job begun before the clear (an index of a file, a thumbnail, a series)
/// writes nothing into the cleared folder, by `write` or `append`; a job begun after it writes as before, and so does a
/// write outside any job.
#[test]
fn t3679_a_job_begun_before_a_clear_does_not_refill_the_folder() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(DIR_NAME);
    let f = Folder::open(&root).unwrap();
    f.write("media/kept/e", b"TEST", 1, b"before").unwrap();
    // the job under way: the person presses Delete while it computes, then it writes what it computed
    cache_folder::job(|| {
        assert!(f.read("media/kept/e", b"TEST", 1).is_some(), "scene: the folder held an entry");
        f.clear(None);
        f.write("media/late/e", b"TEST", 1, b"computed before the clear").unwrap();
        f.append("media/late/thumbs", b"THMB", 1, b"one thumbnail").unwrap();
    });
    assert!(f.read("media/kept/e", b"TEST", 1).is_none(), "Delete left an entry");
    assert!(!root.join("media/late/e").exists(), "a job begun before Delete refilled the folder by a write");
    assert!(!root.join("media/late/thumbs").exists(), "a job begun before Delete refilled the folder by an append");
    // a job begun after the clear writes
    cache_folder::job(|| f.write("media/after/e", b"TEST", 1, b"new").unwrap());
    assert_eq!(f.read("media/after/e", b"TEST", 1).as_deref(), Some(&b"new"[..]), "a job begun after Delete wrote nothing");
    // a write outside any job is kept
    f.write("media/plain/e", b"TEST", 1, b"plain").unwrap();
    assert!(f.read("media/plain/e", b"TEST", 1).is_some());
}

/// t3682 (found-defects 1161): a write skipped for lack of room is counted for the whole process too
/// (`cache_folder::skipped_total`, the live bench's `cache_skipped`), so a live scenario that finds no entry says the disk
/// was under the folder's reserve instead of naming only what was missing.
#[test]
fn t3682_a_skipped_write_is_counted_for_the_process() {
    data();
    let dir = tempfile::tempdir().unwrap();
    let f = Folder::open(&dir.path().join(DIR_NAME)).unwrap();
    let before = cache_folder::skipped_total();
    // no free space at all and nothing to drop: the write is skipped
    f.set_free_for_tests(Some(0));
    assert!(f.write("media/x/peaks", b"TEST", 1, &[0; 1000]).is_err(), "no room is no write");
    assert!(f.skipped() >= 1, "scene: the folder counted its skip");
    assert!(cache_folder::skipped_total() > before, "the process's count did not move");
}

/// t4806 (found-defects 1251, found by the class walk of 1049): an untitled folder without an owner is "just being
/// made" only while its name is young — the name carries the moment it was made. One named two hours ago was left
/// by a removal that took `owner` first, and the sweep takes it; one named a minute ago stays. Before: both stayed
/// for good.
#[test]
fn t4806_an_old_untitled_folder_without_an_owner_is_swept() {
    data();
    let caches = kt_dirs::project_caches_root(data());
    let ago = |d: Duration| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap() - d;
    let (old, young) = (
        caches.join(format!("untitled-9999999-{}", ago(Duration::from_secs(2 * 3600)).as_millis())),
        caches.join(format!("untitled-9999998-{}", ago(Duration::from_secs(60)).as_millis())),
    );
    for d in [&old, &young] {
        std::fs::create_dir_all(d.join("media")).unwrap();
        std::fs::write(d.join("media/x"), b"x").unwrap();
    }
    cache_folder::sweep_untitled();
    assert!(!old.exists(), "an untitled folder without an owner, named two hours ago, stayed for good");
    assert!(young.exists(), "a folder that may still be being made was taken");
}
