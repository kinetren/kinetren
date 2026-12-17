//! ui-disk-calls (found-defects 911, 1002): a disk call in the interface stands in a job.

use crate::layout_tests::harness_lang_dt;
use crate::i18n::{Lang, k, tr};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// What reaches the disk.
const CALLS: &[&str] = &[
    "fs::read", "fs::write", "fs::rename", "fs::copy", "fs::remove", "fs::create_dir", "fs::metadata", "fs::canonicalize",
    "fs::OpenOptions", "File::open(", "File::create(", "OpenOptions::new", "write_atomic(", "replace_file(", ".exists()",
    ".is_file()", ".is_dir()", ".try_lock()", "read_to_string(", ".read_dir()",
    // ours that reach it
    "open_in_file_manager(", "project_lock::acquire(", "recovery_candidates(", "missing_sources(", "strip_key(", " read_rows(", "(read_rows(",
    "write_project_atomic(", "write_project_guarded(", "read_project_text(", "kt_ffmpeg::check_folder(", "kt_ffmpeg::rescan(",
    "facts_of(", "MediaStore::open(", "open_source_indexed(", "open_source(", "open_source_or_placeholder(", "open_all(",
    "kt_text::system_families(", "kt_text::resolve_family(",
];

/// (file, function) that reach the disk and run elsewhere than the interface's frame, and where. A whole
/// file — an empty function name. What stands inside a `.disk_…(…)` call needs no row.
const ELSEWHERE: &[(&str, &str, &str)] = &[
    ("bench.rs", "", "the live rig's own channel: KT_BENCH only, never a person's run"),
    ("cache_prefs.rs", "", "jobs of the window's own lane (`cache_job`, `ask_rows`), t3842 counts them"),
    ("later.rs", "", "the small files' thread; `read` at the program's start and on a file that was read before"),
    ("journal.rs", "", "the journal's thread, the program's start and a panic's report"),
    ("load_watch.rs", "", "/proc, and the rig's dump on the watch's thread"),
    ("frame_cost.rs", "", "/proc/thread-self: memory, opened once"),
    ("listen.rs", "", "the listening service's thread"),
    ("plugins.rs", "", "the crash report a test asks for"),
    ("project_lock.rs", "", "`acquire`, asked on its own lane (`claim_project_later`)"),
    ("supervisor.rs", "", "the supervisor's process, which draws one window after a crash"),
    ("tele_journal.rs", "", "the telemetry journal's thread"),
    ("telemetry.rs", "", "the telemetry service's thread, the program's start"),
    ("update_check.rs", "", "the update check's thread"),
    ("app.rs", "read_project_text", "asked on the media lane; `open` at the program's start"),
    ("app.rs", "recovery_candidates_at", "asked on the disk lane; the program's start"),
    ("app.rs", "write_project_guarded", "the save and autosave lanes, the close"),
    ("app.rs", "write_project_atomic", "asked on the disk and media lanes"),
    ("app.rs", "write_recovery_now", "the drop barrier: there is no thread any more"),
    ("app.rs", "draw_all", "the autosave's body, posted on its lane"),
    ("app.rs", "run", "the program's start, before the first frame"),
    ("app.rs", "open", "the program's start (a file on the command line)"),
    ("app.rs", "open_older", "tests"),
    ("app.rs", "load_project_file", "the program's start (a file on the command line)"),
    ("app.rs", "create_generator_at", "a pseudo-path: no file"),
    ("app.rs", "max_source_resolution_of", "a thread of its own (`max_source_resolution_cached`)"),
    ("fx_thumbs.rs", "open_wanted", "the effect cells' job"),
    ("program_ui.rs", "open_heard", "the match jobs of the analysis lane"),
    ("reel_preview.rs", "render_poster", "the poster's job"),
    ("thumbs.rs", "", "the thumbnails' own thread"),
    ("util.rs", "open_source", "asked on the threads that open sources; on the UI thread a counted wait (t2236)"),
    ("util.rs", "open_source_for", "the same (`open_source_indexed` and `open_source_or_placeholder` call it)"),
    ("util.rs", "start", "the index service's thread"),
    ("util.rs", "build_peaks", "the index service's thread"),
    ("copies_ui.rs", "set_persistent_cache", "the copy maker's thread asks the closure"),
    ("fonts.rs", "", "a thread of its own, and a test"),
    ("ffmpeg_setup.rs", "read_user_choice", "the program's start"),
    ("ffmpeg_setup.rs", "download_and_install", "the download's job"),
    ("ffmpeg_setup.rs", "fetch_verified", "the download's job"),
    ("ffmpeg_setup.rs", "extract_dlls", "the download's job"),
    ("ffmpeg_setup.rs", "remove_stale", "the download's job"),
    ("ffmpeg_setup.rs", "lock_free", "the download's job (`remove_stale`)"),
    ("ffmpeg_setup.rs", "attempt_lock", "the download's job"),
    ("ffmpeg_setup.rs", "facts_of", "asked on the disk lane"),
    ("ffmpeg_setup.rs", "read_choice", "asked on the disk lane (`search`)"),
    ("ffmpeg_setup.rs", "search", "asked on the disk lane"),
    ("save_frame.rs", "free_name", "the saved frame's job (`spawn_frame_job`)"),
    ("save_frame.rs", "remove_stills", "the save lane after a save landed, and the close's bounded `close_write` thread (save-frame A6)"),
    ("reel_preview.rs", "media_fingerprint", "the reel preview's job (`strip_key`)"),
    ("reel_preview.rs", "render_reel_preview", "the reel preview's job"),
    ("render_dialog.rs", "on_result", "a test's script"),
    ("render_dialog.rs", "missing_sources", "asked on the disk lane"),
    ("render_dialog.rs", "open_all", "the render's job, and `missing_sources` on the disk lane"),
    ("timeline.rs", "write_dump", "the geometry dump's thread"),
    ("util.rs", "spawn_media_watchdog", "the watchdog's thread"),
    ("util.rs", "open_in_file_manager", "asked on the disk lane"),
    ("welcome.rs", "plan_start", "the program's start, before the first frame"),
    ("welcome.rs", "write_poster", "the poster's job"),
];

/// The spans of the calls that hand a closure to another thread: a disk job and its landing (which
/// reaches nothing), a lane's job, a thread, a background task.
fn jobs(src: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    for call in [".disk_project(", ".disk_program(", ".disk_paths(", ".disk_write(", ".disk_on(", ".post(", ".post_keyed(", ".spawn(", "BgJob::spawn(", "close_write(", ".request_with("] {
        for (at, _) in src.match_indices(call) {
            out.extend(span(src, at, at + call.len() - 1));
        }
    }
    out
}

fn span(src: &str, at: usize, paren: usize) -> Option<std::ops::Range<usize>> {
    let mut depth = 0i32;
    for (i, c) in src[paren..].char_indices() {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        if depth == 0 {
            return Some(at..paren + i);
        }
    }
    None
}

/// t3730: every disk call of kt-app's product code stands in a disk job or in the list of what runs
/// elsewhere, each with where; a row that names nothing any more is red too.
#[test]
fn t3730_a_disk_call_of_the_interface_stands_in_a_job() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|x| x == "rs"));
    files.sort();
    let (mut bad, mut used) = (Vec::new(), std::collections::HashSet::new());
    let mut seen = 0usize;
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if name.ends_with("_tests.rs") || name == "alone.rs" || name == "main.rs" {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        // the test modules at the file's end
        let code = src.split("\n#[cfg(test)]\nmod ").next().unwrap();
        let code = code.split("\n#[cfg(test)]\npub(crate) mod ").next().unwrap();
        let spans = jobs(code);
        let (mut at, mut func) = (0usize, String::new());
        for (n, line) in code.split_inclusive('\n').enumerate() {
            let (start, text) = (at, line.trim());
            at += line.len();
            let sig = text.trim_start_matches("pub(crate) ").trim_start_matches("pub ").trim_start_matches("async ");
            if let Some(rest) = sig.strip_prefix("fn ") {
                func = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                // a signature names a call of ours and makes none
                continue;
            }
            if text.starts_with("//") || !CALLS.iter().any(|c| text.contains(c)) || text.contains("masks.canonicalize") {
                continue;
            }
            seen += 1;
            if spans.iter().any(|s| s.start < at && s.end >= start) {
                continue;
            }
            match ELSEWHERE.iter().position(|(f, g, _)| *f == name && (g.is_empty() || *g == func)) {
                Some(i) => {
                    used.insert(i);
                }
                None => bad.push(format!("{name}:{} in `{func}`: {text}", n + 1)),
            }
        }
    }
    assert!(seen > 80, "the scan found {seen} disk calls: it reads nothing");
    assert!(
        bad.is_empty(),
        "a disk call outside a disk job: on a disk that stands it freezes the window for as long. Give it to \
         `KtApp::disk` (an answer), to `later` (a write that may wait), or add a row saying which thread runs it:\n  {}",
        bad.join("\n  ")
    );
    let stale: Vec<_> = ELSEWHERE.iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(_, r)| (r.0, r.1)).collect();
    assert!(stale.is_empty(), "rows that name no disk call any more: {stale:?}");
}

/// Holds a lane until it is dropped.
struct Held(Arc<(Mutex<bool>, Condvar)>);

impl Held {
    fn on(lane: &kt_time::sched::LaneRef) -> Held {
        let h = Arc::new((Mutex::new(false), Condvar::new()));
        let g = h.clone();
        lane.post(move |_| {
            let mut free = g.0.lock().unwrap();
            while !*free {
                free = g.1.wait(free).unwrap();
            }
        });
        Held(h)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        *self.0.0.lock().unwrap() = true;
        self.0.1.notify_all();
    }
}

/// t3731: a save whose project's lock has not answered (a disk that stands) blocks nothing: it says it
/// waits and goes on when the lock answers; a lock that answers nothing within its bound is one that
/// cannot be had, and the save goes on without it. No gesture here makes a blocking call.
#[test]
fn t3731_a_save_waits_for_the_lock_without_freezing() {
    crate::alone::own_process!();
    let dir = std::env::temp_dir().join(format!("kt-t3731-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    let (a, b) = (dir.join("a.kt"), dir.join("b.kt"));
    crate::app::set_media_grace(Some(Duration::ZERO));
    for (path, answers) in [(&a, true), (&b, false)] {
        let held = Held::on(crate::app::claim_lane());
        let blocked = kt_time::block::here();
        {
            let app = h.state_mut();
            app.project_path = Some(path.clone());
            app.claim_project_later(path);
            app.save();
            assert!(app.saving.is_none(), "the save did not wait for the lock");
        }
        h.step();
        assert_eq!(kt_time::block::here(), blocked, "a blocking call on the UI thread");
        let said = h.state().notices.iter().any(|n| n.text == tr(k::msg::WAITING_FOR_LOCK));
        assert!(said, "nothing says what the save waits for");
        assert!(!path.exists(), "saved before whose file it is was known");
        if answers {
            // the bound counts from here: the lock answers within it. A loaded run's frames before this line had taken
            // past `LOCK_WAIT` of wall clock, the save went on without the lock and its late answer came after the
            // check below (found-defects 1039)
            h.state_mut().lock_ask.as_mut().unwrap().since = std::time::Instant::now();
            drop(held);
            let deadline = kt_time::test_deadline();
            while !(path.exists() && h.state().saving.is_none()) {
                assert!(std::time::Instant::now() < deadline, "the save never went on");
                std::thread::sleep(Duration::from_millis(5));
                h.step();
            }
            assert!(h.state().project_lock.is_some(), "and the project is ours");
        } else {
            // the bound ran out
            let late = std::time::Instant::now().checked_sub(crate::app::LOCK_WAIT).unwrap();
            h.state_mut().lock_ask.as_mut().unwrap().since = late;
            let deadline = kt_time::test_deadline();
            while !(path.exists() && h.state().saving.is_none()) {
                assert!(std::time::Instant::now() < deadline, "the save never went on without the lock");
                std::thread::sleep(Duration::from_millis(5));
                h.step();
            }
            assert!(h.state().project_lock.is_none() && h.state().lock_holder.is_none());
            // the answer that comes late is the state like any other
            drop(held);
            crate::layout_tests::step_until(&mut h, "the late lock", |a| a.project_lock.is_some());
        }
        h.state_mut().notices.clear();
    }
    crate::app::set_media_grace(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3732: what a gesture asks of a disk that stands lands when it answers: the recovery list and the
/// missing sources of the render settings, with the windows drawn meanwhile.
#[test]
fn t3732_an_answer_lands_in_a_later_frame() {
    crate::alone::own_process!();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let g = gate.clone();
    h.state_mut().disk_paths(
        move || {
            let mut free = g.0.lock().unwrap();
            while !*free {
                free = g.1.wait(free).unwrap();
            }
        },
        |app, ()| app.note("the disk answered"),
    );
    let blocked = kt_time::block::here();
    h.state_mut().start_render();
    h.state_mut().offer_recovery(false);
    for _ in 0..5 {
        h.step();
    }
    assert!(h.state().render_setup.open, "the window waits for no disk");
    assert_eq!(kt_time::block::here(), blocked, "a blocking call on the UI thread");
    let said = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, t: &str| h.state().notices.iter().any(|n| n.text == t);
    assert!(!said(&h, "the disk answered") && !said(&h, tr(k::msg::RECOVERY_NONE)));
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    let deadline = kt_time::test_deadline();
    while !(said(&h, "the disk answered") && h.state().disk_asks.is_empty()) {
        assert!(std::time::Instant::now() < deadline, "the answers never landed");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    crate::app::set_media_grace(None);
}

/// t3736 (found-defects 840): an export to OpenTimelineIO on a disk that stands blocks no frame; its notice
/// comes when the file is there, a failure warns, another project opened meanwhile keeps it, and a close
/// waits for it.
#[test]
fn t3736_an_export_waits_for_no_disk() {
    crate::alone::own_process!();
    let dir = std::env::temp_dir().join(format!("kt-t3736-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    type H = egui_kittest::Harness<'static, crate::app::KtApp>;
    let said = |h: &H, t: &str| h.state().notices.iter().any(|n| n.text.contains(t));
    let lands = |h: &mut H, t: &str| {
        let deadline = kt_time::test_deadline();
        while !said(h, t) {
            assert!(std::time::Instant::now() < deadline, "{t:?} was never said");
            std::thread::sleep(Duration::from_millis(5));
            h.step();
        }
    };

    let (good, bad) = (dir.join("film.otio"), dir.join("taken.otio"));
    std::fs::create_dir_all(bad.join("inside")).unwrap();
    let held = Held::on(crate::disk::write_lane());
    let blocked = kt_time::block::here();
    h.state_mut().export_otio_to(&good);
    for _ in 0..5 {
        h.step();
    }
    assert_eq!(kt_time::block::here(), blocked, "a blocking call on the UI thread");
    assert!(!good.exists() && !said(&h, "film.otio"), "said before it was written");
    let next = crate::app::KtApp::new_empty(None);
    h.state_mut().replace_with(next);
    drop(held);
    lands(&mut h, &crate::tf!(k::msg::EXPORTED, good.display().to_string()));
    assert!(good.exists(), "the notice came before the file");

    // the name is a folder's: a warning, no success
    h.state_mut().notices.clear();
    h.state_mut().export_otio_to(&bad);
    lands(&mut h, tr(k::msg::SAVE_FAILED).split("{0}").next().unwrap());
    assert!(bad.join("inside").is_dir() && !said(&h, &crate::tf!(k::msg::EXPORTED, bad.display().to_string())));

    // asked just before the close
    let last = dir.join("last.otio");
    let held = Held::on(crate::disk::write_lane());
    h.state_mut().export_otio_to(&last);
    let freed = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    eframe::App::on_exit(h.state_mut());
    assert!(last.exists(), "the close did not wait for the export");
    freed.join().unwrap();
    crate::app::set_media_grace(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3738 (review of ui-disk-calls): a save that waits for its file's lock is a save in flight. Another
/// project does not take its place and a close waits for it, though nobody edited the document; of two
/// claims only the one of the project's own file is an answer; a file another copy holds is asked about,
/// also when its answer comes after the bound, and a close writes nothing over it.
#[test]
fn t3738_a_save_waiting_for_its_lock_is_not_lost() {
    use crate::app::Ask;
    use crate::project_lock::{LockState, acquire};
    crate::alone::own_process!();
    let dir = std::env::temp_dir().join(format!("kt-t3738-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    let wait_for = |app: &mut crate::app::KtApp, path: &std::path::Path| {
        app.project_path = Some(path.to_path_buf());
        app.claim_project_later(path);
        app.save();
        assert!(app.save_after_lock && app.saving.is_none(), "the save did not wait for the lock");
    };

    // a clean document: File -> New waits for the file the person chose
    let a = dir.join("a.kt");
    let held = Held::on(crate::app::claim_lane());
    (h.state_mut().dirty_content, h.state_mut().dirty_ui) = (false, false);
    wait_for(h.state_mut(), &a);
    h.state_mut().new_project();
    assert_eq!(h.state().project_path.as_deref(), Some(a.as_path()), "the new project came before the save");
    drop(held);
    crate::layout_tests::step_until(&mut h, "the new project", |a| a.project_path.is_none());
    assert!(a.exists(), "the Save As was lost");

    // two claims out: the first file's answer does not start the save of the second, which another copy holds
    let (b, c) = (dir.join("b.kt"), dir.join("c.kt"));
    std::fs::write(&c, "foreign").unwrap();
    let LockState::Owned(other) = acquire(&c) else { panic!("the other copy's lock") };
    let held = Held::on(crate::app::claim_lane());
    h.state_mut().project_path = Some(b.clone());
    h.state_mut().claim_project_later(&b);
    wait_for(h.state_mut(), &c);
    drop(held);
    crate::layout_tests::step_until(&mut h, "the question", |a| matches!(a.ask, Some(Ask::SaveOverLock { .. })));
    assert_eq!(std::fs::read_to_string(&c).unwrap(), "foreign", "written over another copy's project unasked");
    h.state_mut().ask = None;

    // past the bound the save goes on; the late Busy is said and asked about at the next save
    let d = dir.join("d.kt");
    let LockState::Owned(_third) = acquire(&d) else { panic!("the third copy's lock") };
    let held = Held::on(crate::app::claim_lane());
    wait_for(h.state_mut(), &d);
    h.state_mut().lock_ask.as_mut().unwrap().since = std::time::Instant::now().checked_sub(crate::app::LOCK_WAIT).unwrap();
    crate::layout_tests::step_until(&mut h, "the save past the bound", |a| a.saving.is_none() && d.exists());
    h.state_mut().save();
    crate::layout_tests::step_until(&mut h, "a second save, waiting for nothing", |a| a.saving.is_none());
    assert!(!h.state().save_after_lock);
    drop(held);
    crate::layout_tests::step_until(&mut h, "the late answer", |a| a.lock_holder.is_some());
    h.state_mut().save();
    assert!(matches!(h.state().ask, Some(Ask::SaveOverLock { .. })), "a late Busy is not asked about");
    h.state_mut().ask = None;
    drop(other);

    // the close: the lock within the bound, then the save
    let e = dir.join("e.kt");
    let held = Held::on(crate::app::claim_lane());
    wait_for(h.state_mut(), &e);
    let freed = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    eframe::App::on_exit(h.state_mut());
    freed.join().unwrap();
    assert!(e.exists(), "the close left the Save As behind");
    crate::app::set_media_grace(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3739 (review of ui-disk-calls): whose an answer is. A question of the project does not land in another
/// project and starts nothing in a closing program; a question of the program goes on over another
/// project; what stands on the person's paths holds neither the program's own files nor a write; the close
/// gives all its waits one bound and drops the questions.
#[test]
fn t3739_an_answer_lands_where_it_was_asked() {
    crate::alone::own_process!();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    let said = |h: &egui_kittest::Harness<'static, crate::app::KtApp>, t: &str| h.state().notices.iter().any(|n| n.text == t);
    let dead = Held::on(crate::disk::ask_lane());
    h.state_mut().disk_project(|| (), |a, ()| a.note("the first project's answer"));
    h.state_mut().disk_program(|| (), |a, ()| a.note("the program's answer"));
    h.state_mut().disk_write(|| (), |a, ()| a.note("written"));
    crate::layout_tests::step_until(&mut h, "the answers beside a share that stands", |a| {
        let said = |t: &str| a.notices.iter().any(|n| n.text == t);
        said("the program's answer") && said("written")
    });
    h.state_mut().disk_paths(|| (), |a, ()| a.note("the paths' answer"));
    let next = crate::app::KtApp::new_empty(None);
    h.state_mut().replace_with(next);
    drop(dead);
    crate::layout_tests::step_until(&mut h, "the program's question over another project", |a| a.disk_asks.is_empty());
    assert!(said(&h, "the paths' answer") && !said(&h, "the first project's answer"));

    // the close: a question is nobody's, and nothing waits for it
    let _dead = Held::on(crate::disk::ask_lane());
    h.state_mut().disk_project(|| (), |a, ()| a.note("a render started in the close"));
    h.state_mut().disk_write(|| (), |a, ()| a.note("written at the close"));
    h.state_mut().close_disk(kt_time::test_deadline());
    assert!(h.state().disk_asks.is_empty(), "the close keeps a question");
    assert!(said(&h, "written at the close") && !said(&h, "a render started in the close"));
    crate::app::set_media_grace(None);
}

/// t3740 (review of ui-disk-calls): a recovery file's removal that waited for the disk takes no state
/// written there meanwhile, by this project's app or by another one whose revisions are its own.
#[test]
fn t3740_a_late_removal_takes_no_newer_recovery() {
    crate::alone::own_process!();
    let dir = std::env::temp_dir().join(format!("kt-t3740-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    for newer in [true, false] {
        let file = dir.join(format!("r{newer}.kt"));
        std::fs::write(&file, "old").unwrap();
        let held = Held::on(crate::disk::lane());
        h.state_mut().remove_recovery(file.clone());
        if newer {
            // a fresh app: its revisions begin anew
            let guard = Mutex::new(0);
            crate::app::write_project_guarded(&guard, &file, 1, "unsaved work").unwrap();
        }
        drop(held);
        crate::layout_tests::step_until(&mut h, "the removal", |a| a.disk_asks.is_empty());
        assert_eq!(file.exists(), newer, "the removal of {file:?}");
    }
    crate::app::set_media_grace(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3744 (review of ui-disk-calls): "is there such a file" belongs to the press that asked it. Pressed twice
/// it is one question, and starts one render; the settings cancelled meanwhile, it starts nothing.
#[test]
fn t3744_a_render_starts_once_and_only_from_its_window() {
    crate::alone::own_process!();
    let dir = std::env::temp_dir().join(format!("kt-t3744-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    h.state_mut().start_render();
    h.state_mut().render_setup.test_pick = Some(dir.join("out.mp4"));
    crate::layout_tests::step_until(&mut h, "the window's own question", |a| a.disk_asks.is_empty());

    let held = Held::on(crate::disk::ask_lane());
    h.state_mut().launch_render();
    h.state_mut().launch_render();
    assert_eq!(h.state().disk_asks.len(), 1, "two presses are two questions");
    let waits = h.state().notices.iter().filter(|n| n.text == tr(k::render::LOOKING_AT_FILE)).count();
    assert!(waits > 0 && h.state().render_job.is_none(), "nothing says what the press waits for");
    // Cancel, as the button does it
    (h.state_mut().render_setup.open, h.state_mut().render_setup.opened) = (false, h.state().render_setup.opened + 1);
    drop(held);
    crate::layout_tests::step_until(&mut h, "the answer", |a| a.disk_asks.is_empty());
    assert!(h.state().render_job.is_none(), "a render started from a window that was closed");

    h.state_mut().start_render();
    crate::layout_tests::step_until(&mut h, "the window's own question", |a| a.disk_asks.is_empty());
    h.state_mut().launch_render();
    crate::layout_tests::step_until(&mut h, "the render", |a| a.render_job.is_some());
    assert!(h.state().ask.is_none(), "the file the render makes is asked about");
    crate::app::set_media_grace(None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// t3745 (review of ui-disk-calls): a save still writing as the program closes takes its recovery file
/// away before the close ends, or the next start offers to restore what is saved; the close waits for
/// everything on its way until one moment, not for each in turn; another copy's project is not called unsaved
/// when it was saved.
#[test]
fn t3745_a_save_at_the_close_takes_its_recovery_away() {
    crate::alone::own_process!();
    let dir = std::env::temp_dir().join(format!("kt-t3745-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness_lang_dt(Lang::En, Some(0.02));
    h.step();
    crate::app::set_media_grace(Some(Duration::ZERO));
    let (kt, recovery) = (dir.join("a.kt"), dir.join("recovery.kt"));
    std::fs::write(&recovery, "stale").unwrap();
    {
        let app = h.state_mut();
        app.project_path = Some(kt.clone());
        app.claim_project_later(&kt);
    }
    crate::layout_tests::step_until(&mut h, "the lock", |a| a.project_lock.is_some());
    let app = h.state_mut();
    app.recovery_written = Some(recovery.clone());
    app.dirty_content = true;
    // the save waits on its lane, the removal it asks for on the disk's
    let held = Held::on(crate::disk::lane());
    app.save();
    let freed = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
    });
    eframe::App::on_exit(h.state_mut());
    freed.join().unwrap();
    assert!(kt.exists(), "the save did not land");
    assert!(!recovery.exists(), "the recovery of a saved project outlived the close");
    crate::app::set_media_grace(None);
    let _ = std::fs::remove_dir_all(&dir);
}
