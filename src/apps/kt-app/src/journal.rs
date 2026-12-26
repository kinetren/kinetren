//! The program journal — the only channel when there is no one to show it to.
//!
//! Why it exists at all (R.49, item 350). Everything the program wants to say goes into
//! the bell. But the window's `on_exit` is ALREADY GONE: egui is closed, there will be no more
//! frames, and our `.desktop` has `Terminal=false` — output to stderr goes
//! nowhere (at best into journald, where the editor will never look). The project's
//! final record lives exactly there: a failure on it is the worst possible, and before
//! R.49 it left no trace. The same goes for the panic hook (item 355): there is no one to show
//! the report to, the window is already dead.
//!
//! Therefore the journal does NOT duplicate the bell: it records what the
//! person would otherwise never see, plus warnings — so that the complaint
//! “it said something and it vanished” has an address.
//!
//! Format — one line per record: `YYYY-MM-DD HH:MM:SS+HH:MM level text`, LOCAL time with its
//! offset (render-crash-and-recovery D5: the journal said UTC without saying so). ONE FILE PER
//! RUN: `start_run` moves the previous run to `kt-app.log.1` (a fan of four previous runs) and
//! opens the new file with a header; past 1 MiB a run shifts the same fan. The owner's crash
//! (kkt-26.11.01 item 9) came with a journal of several runs glued together: "it seems the log
//! from an old run stayed".

use std::io::Write;
use std::path::{Path, PathBuf};

/// The rotation threshold. A megabyte is about ten thousand lines: more than the
/// program produces in a day of work, and less than is noticeable on disk.
pub const ROTATE_BYTES: u64 = 1024 * 1024;
/// Previous runs kept next to the current journal (`kt-app.log.1` … `.4`).
pub const KEEP_RUNS: usize = 4;
/// The start of a run's header line — what `last_run_tail` cuts at.
pub const RUN_HEADER: &str = "==== kinetren ";
/// The line the supervisor appends to a crash report it showed in its window (D4).
pub const SHOWN_MARK: &str = "shown: ";
/// The native-crash handler's raw report in the data directory (segv-crashes), and where it goes
/// once a healthy process has symbolized it into `kt-app-crash.txt`.
pub const NATIVE_RAW: &str = "kt-app-crash.raw";
pub const NATIVE_RAW_SEEN: &str = "kt-app-crash.raw.seen";
/// A report's one-line summary of a native crash: the signal, the thread, the function.
pub const SUMMARY_MARK: &str = "summary: ";

/// Name of the per-user data directory under `$XDG_DATA_HOME`. Read by `data_dir_in` and the test t830 — Linux's and the tests'.
#[cfg(any(target_os = "linux", test))]
pub const DATA_DIR_NAME: &str = "kinetren";
/// The directory of the program's former name (before 2026-10-21). It is
/// moved into place once (`data_dir_in`); nothing reads it afterwards.
#[cfg(any(target_os = "linux", test))]
pub const FORMER_DATA_DIR_NAME: &str = "kinotrain";

/// The program's data directory (`$XDG_DATA_HOME/kinetren`, `%APPDATA%\kinetren\data`).
/// Shared with the autosave — there is no need for a separate home for the journal.
/// Recovery, journal, locks, presets, workspace and eframe's own storage (`app.ron`,
/// `NativeOptions::persistence_path`) all live here. The resolver is `kt-dirs`, shared with
/// kt-cli; it never answers with the working directory (windows-build).
///
/// A TEST never reaches the person's directory (render-finish-crash D3): every path of the
/// program's data hangs off this one function, and in a test build it answers with
/// `test_data_dir`. The tests wrote into the owner's own journal, locks, recovery and workspace
/// until 2026-11-01 — his real records rotated away under thousands of test lines.
/// The old eframe storage folder of the crash window (bad-gpu-is-said, row 1368's second half):
/// the crash window named no `persistence_path`, so eframe made its own folder beside ours —
/// `com.kinetren.Kinetren` (with an empty `data` inside) on Windows, `com.kinetren.kinetren` on
/// Linux. The path is eframe's own formula (`storage_dir("com.kinetren.Kinetren")`). The folder is
/// removed only when it is EMPTY inside, or holds nothing but an EMPTY `data` folder — it is OUR
/// folder from a past version and nothing of the person's can be there; anything else is left in
/// place and named in the journal.
pub fn remove_old_eframe_folder() {
    // the old folder's PATH is eframe's own answer (the same call the crash window's old storage
    // used) — the product never rebuilds the path a second time (the review's 11:32: the levels
    // under the base differ per platform, and the second assembly was silent)
    let Some(dir) = eframe::storage_dir("com.kinetren.Kinetren") else { return };
    let Some(folder) = old_eframe_folder_of(&dir, cfg!(windows)) else { return };
    remove_old_eframe_folder_in(&folder);
}

/// The old crash-window storage FOLDER over a given eframe storage dir: under the Windows layout
/// the storage dir sits INSIDE the app-id folder (`%APPDATA%\com.kinetren.Kinetren\data`) — that
/// folder is the one; under the Linux layout the app-id folder IS the storage dir
/// (`$XDG/com.kinetren.kinetren`). The layout is an argument: a test carries both on any machine.
fn old_eframe_folder_of(storage_dir: &std::path::Path, windows_layout: bool) -> Option<std::path::PathBuf> {
    if windows_layout {
        storage_dir.parent().map(|p| p.to_path_buf())
    } else {
        Some(storage_dir.to_path_buf())
    }
}

/// The removal over a GIVEN folder (the tests'): empty inside, or holding nothing but an EMPTY
/// `data` folder — ours from a past version; anything else stays and is named in the journal.
pub(crate) fn remove_old_eframe_folder_in(folder: &std::path::Path) {
    let target = folder;
    if !target.exists() {
        return;
    }
    let only_empty_data = |root: &std::path::Path| -> bool {
        let mut entries = match std::fs::read_dir(root) {
            Ok(d) => d.flatten().collect::<Vec<_>>(),
            Err(_) => return false,
        };
        // quite an empty folder is ours too (the review's point Б)
        if entries.is_empty() {
            return true;
        }
        if entries.len() != 1 || entries[0].file_name() != "data" {
            return false;
        }
        entries.pop().map(|e| e.path()).map(|d| std::fs::read_dir(d).map(|mut d| d.next().is_none()).unwrap_or(false)) == Some(true)
    };
    if only_empty_data(&target) {
        match std::fs::remove_dir_all(&target) {
            Ok(()) => log("INFO", &format!("the old eframe storage folder {} was empty and is removed", target.display())),
            Err(e) => log("WARN", &format!("the old eframe storage folder {} could not be removed: {e}", target.display())),
        }
    } else {
        let count = std::fs::read_dir(&target).map(|d| d.flatten().count()).unwrap_or(0);
        log("INFO", &format!("the old eframe storage folder {} holds {count} entries and is left in place", target.display()));
    }
}

pub fn data_dir() -> PathBuf {
    if cfg!(test) {
        return test_data_dir();
    }
    let dir = kt_dirs::data_dir();
    // The former name existed only on Linux, and only a REAL per-user root may hold it:
    // migrating inside a fallback (temp) directory would move someone else's folder.
    #[cfg(target_os = "linux")]
    if !kt_dirs::is_fallback()
        && let Some(base) = dir.parent()
    {
        return data_dir_in(base);
    }
    dir
}

/// `base/kinetren`, after moving the former `base/kinotrain` into place if
/// only that one exists (kinetren-rename). A rename is atomic on one
/// filesystem; if it fails, the content is copied into a staging directory
/// that is then renamed, and the former directory is left as it was. When
/// both exist the new one wins and nothing is merged: a merge could bring
/// back deleted presets or stale locks.
/// Its one caller is Linux's (`data_dir`); the test t830 stands on every system, so the item is Linux's or a test's — never dead
/// in a build that compiles it for nothing (found-defects 1253).
#[cfg(any(target_os = "linux", test))]
pub fn data_dir_in(base: &Path) -> PathBuf {
    let new = base.join(DATA_DIR_NAME);
    let former = base.join(FORMER_DATA_DIR_NAME);
    if !new.exists() && former.is_dir() && std::fs::rename(&former, &new).is_err() {
        let staging = base.join(format!("{DATA_DIR_NAME}.moving"));
        let _ = std::fs::remove_dir_all(&staging);
        if copy_tree(&former, &staging).is_ok() {
            let _ = std::fs::rename(&staging, &new);
        } else {
            let _ = std::fs::remove_dir_all(&staging);
        }
    }
    new
}

/// Prefix of a test process's data directory in the temp directory.
pub const TEST_DATA_PREFIX: &str = "kt-test-data-";

/// The data directory of a test process: `KINETREN_DATA_DIR` when the test that started this
/// process set it (the supervisor's child), otherwise `<temp>/kt-test-data-<pid>`, made once.
/// The folders of test processes that are gone are swept on the way (Linux: no `/proc/<pid>`).
fn test_data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KINETREN_DATA_DIR").map(PathBuf::from).filter(|p| p.is_absolute()) {
        return d;
    }
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let tmp = std::env::temp_dir();
        if cfg!(target_os = "linux")
            && let Ok(rd) = std::fs::read_dir(&tmp)
        {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(pid) = name.strip_prefix(TEST_DATA_PREFIX).and_then(|p| p.parse::<u32>().ok())
                    && pid != std::process::id()
                    && !Path::new(&format!("/proc/{pid}")).exists()
                {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        let d = tmp.join(format!("{TEST_DATA_PREFIX}{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    })
    .clone()
}

#[cfg(any(target_os = "linux", test))]
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dst = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), dst)?;
        }
    }
    Ok(())
}

pub fn path() -> PathBuf {
    data_dir().join("kt-app.log")
}

/// Report about the last crash. One file: it is overwritten by each new
/// crash, and the read one moves to `.seen` — so the warning appears
/// exactly once per crash, while the last report is always in place.
pub fn crash_path() -> PathBuf {
    data_dir().join("kt-app-crash.txt")
}

pub fn crash_seen_path() -> PathBuf {
    data_dir().join("kt-app-crash.seen.txt")
}

/// “Black box” for the panic hook. Stored SEPARATELY from the application:
/// the hook has no right to touch the model (invariant 2 — the FX state belongs to the
/// render thread; invariant 6 — in a callback, no locks and no allocations),
/// while the event ring is self-sufficient and can be read from any thread.
static FLIGHT: std::sync::OnceLock<
    std::sync::Mutex<Option<std::sync::Arc<kt_engine::flight::FlightRecorder>>>,
> = std::sync::OnceLock::new();

fn flight_slot()
-> &'static std::sync::Mutex<Option<std::sync::Arc<kt_engine::flight::FlightRecorder>>> {
    FLIGHT.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn set_flight(f: std::sync::Arc<kt_engine::flight::FlightRecorder>) {
    if let Ok(mut slot) = flight_slot().lock() {
        *slot = Some(f);
    }
}

/// Install the panic hook. The division of labor with `Drop for KtApp` (item 354)
/// is direct: **the hook is diagnostics, `Drop` is data**. The hook does not save the project
/// (one may not reach into the model from an arbitrary panicking thread) and does not interfere
/// with unwinding: the previous hook is called next, and `Drop` runs its own course.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        static WRITTEN: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
        let p = crash_path();
        {
            let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
            write_panic_report(&p, &mut written, || crash_report(&info.to_string()), &info.to_string());
        }
        log("CRASH", &format!("panic report written to {}", p.display()));
        // the records queued before the panic reach the file before the process goes
        flush(std::time::Duration::from_millis(300));
        crate::tele_journal::flush(std::time::Duration::from_millis(300));
        if !kt_time::trace::flush() {
            log("CRASH", "the trace's last records were not written: its writer stands");
        }
        prev(info);
    }));
}

/// One file for the process's panics: the FIRST writes the report (`report`), each later one —
/// another thread's, or the panic of a destructor during the unwind that aborts the process — adds
/// its time, thread and message under it. Before, every panic rewrote the file, and the cause was
/// lost under the cleanup's "panic in a destructor during cleanup" (segv-crashes, t2089).
pub(crate) fn write_panic_report(p: &Path, written: &mut bool, report: impl FnOnce() -> String, later: &str) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if !*written {
        *written = std::fs::write(p, report()).is_ok();
        return;
    }
    let t = std::thread::current();
    let line = format!("\n--- a later panic ({}, thread {}) ---\n{later}\n", stamp(), t.name().unwrap_or("<unnamed>"));
    let _ = std::fs::OpenOptions::new().append(true).open(p).and_then(|mut f| f.write_all(line.as_bytes()));
}

/// The native-crash handler (segv-crashes): a fatal signal writes the raw report into the data
/// directory; the supervisor (or, without one, the next start) symbolizes it. The editor's
/// process only — the supervisor runs no native code that could fault.
pub fn install_crash_handler() {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    kt_crash::install(&kt_crash::Config {
        raw: dir.join(NATIVE_RAW),
        header: format!("kinetren {}", kt_version::FULL),
        symbolizer: None,
    });
}

/// A raw report no supervisor took (`KT_NO_SUPERVISOR`, a supervisor killed with its child):
/// the start symbolizes it into the crash report the bell then announces.
pub fn absorb_native_report() {
    absorb_native_report_in(&data_dir());
}

pub(crate) fn absorb_native_report_in(dir: &Path) {
    let raw = dir.join(NATIVE_RAW);
    let Ok(text) = std::fs::read_to_string(&raw) else { return };
    // A raw file without a RECORD is not a death (row 1373): the catcher's counter line alone
    // («C++ exceptions are caught and are not recorded») is the work of a launch that LIVED —
    // gathering it wrote a false «the previous session crashed» report and sent a false
    // `app_crashed` on every start of a machine whose first GPU question throws (the owner's stand
    // r7 and r11). The sign is textual, on every platform: a `fault-record[` line (the Windows
    // catcher's record) or a `signal: ` line (kt_crash's own raw, Linux). NOT through
    // `kt_crash::summary`: it answers `None` on Windows even for a real record (kt-crash/src/lib.rs).
    let recorded =
        text.lines().any(|l| l.starts_with("fault-record[") || l.starts_with("signal: "));
    if !recorded {
        return;
    }
    let sig = text.lines().find_map(|l| l.strip_prefix("signal: ")).and_then(|v| v.trim().parse().ok()).unwrap_or(11);
    // a panic report written just before the abort that followed it still counts as the crash's
    let since = std::fs::metadata(&raw)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.checked_sub(std::time::Duration::from_secs(60)))
        .unwrap_or(std::time::UNIX_EPOCH);
    crate::supervisor::gather(crate::supervisor::Death::Signal(sig), since, dir, None);
}

/// The one-line summary a crash report carries (`summary: `), for the journal's record of it.
pub fn report_summary(report: &Path) -> Option<String> {
    let text = std::fs::read_to_string(report).ok()?;
    text.lines().find_map(|l| l.strip_prefix(SUMMARY_MARK)).map(str::to_string)
}

/// The session the report will name (telemetry's `$session_id`, set once at start): the next
/// start's `app_crashed` says which session ended in the crash (telemetry D8).
static SESSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// The last loss's block and the number of losses of the session (video-device-recovery D5):
/// the crash report carries them under their heading, after the flight recorder — the last
/// block of the session and how many losses came before it. Set by the recovery machine's run
/// start; the panic hook's rule holds — the block is made from facts that need no lock of the
/// player or of the model, and this write is one `Mutex` set from the UI frame.
static LAST_LOSS: std::sync::Mutex<Option<(String, u32)>> = std::sync::Mutex::new(None);

/// The machine's run start hands the block here (D5): the crash report reads it when the
/// process dies later — the death of a session that lost its device carries the loss's facts.
pub fn note_video_loss(block: &str) {
    if let Ok(mut l) = LAST_LOSS.lock() {
        // the count rides with the block: the app bumps its own and tells the pair
        let count = l.as_ref().map(|(_, n)| *n).unwrap_or(0);
        *l = Some((block.to_string(), count + 1));
    }
}

pub fn set_session(id: &str) {
    let _ = SESSION.set(id.to_string());
}

/// The body of the report. Taken out of the hook so that it can be checked without
/// replacing the global hook in a test (the replacement would affect neighboring tests).
pub(crate) fn crash_report(panic_text: &str) -> String {
    let dump = flight_slot().lock().ok().and_then(|s| s.as_ref().map(|f| f.dump()));
    let video = LAST_LOSS.lock().ok().and_then(|l| l.clone());
    let mut out = crash_report_with(
        panic_text,
        dump.as_deref(),
        SESSION.get().map(String::as_str),
        video.as_ref().map(|(b, n)| (b.as_str(), *n)),
    );
    // who is inside a device call now (gl-context-holder): a paint that could not lock the GL
    // context names the call that held it
    let holds = kt_gpu::holds::in_flight();
    if !holds.is_empty() {
        out.push_str("\n--- GPU calls in flight ---\n");
        for h in holds {
            out.push_str(&h);
            out.push('\n');
        }
    }
    out
}

pub(crate) fn crash_report_with(
    panic_text: &str,
    flight: Option<&str>,
    session: Option<&str>,
    video: Option<(&str, u32)>,
) -> String {
    let mut out = String::with_capacity(8 * 1024);
    // the FULL version even in a release build: "which exact build crashed"
    out.push_str(&format!("kinetren {}\n", kt_version::FULL));
    out.push_str(&format!("time: {}\n", stamp()));
    let t = std::thread::current();
    out.push_str(&format!("thread: {}\n", t.name().unwrap_or("<unnamed>")));
    if let Some(s) = session {
        out.push_str(&format!("session: {s}\n"));
    }
    out.push_str(&format!("panic: {panic_text}\n\n"));
    out.push_str(&format!("{}\n", std::backtrace::Backtrace::force_capture()));
    // dump of the “black box”: what the program was doing in the last seconds
    if let Some(f) = flight {
        out.push_str("\n--- flight recorder ---\n");
        out.push_str(f);
    }
    // the video device's loss (video-device-recovery D5): the last block of the session, after
    // the flight recorder, with the number of losses beside it; with no loss — no heading
    if let Some((block, count)) = video {
        out.push_str("\n--- the video device ---\n");
        out.push_str(block);
        if !block.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("losses in the session: {count}\n"));
    }
    out
}

/// A report taken at start: where it lies now, and whether the crash window already showed it.
#[derive(Debug, Clone, PartialEq)]
pub struct TakenReport {
    pub path: PathBuf,
    pub shown: bool,
}

/// If the previous session left a report — return it ONCE and set the report itself aside.
pub fn take_crash_report() -> Option<TakenReport> {
    take_crash_report_at(&crash_path(), &crash_seen_path())
}

pub(crate) fn take_crash_report_at(p: &Path, seen: &Path) -> Option<TakenReport> {
    if !p.exists() {
        return None;
    }
    let shown = std::fs::read_to_string(p)
        .map(|t| t.lines().any(|l| l.starts_with(SHOWN_MARK)))
        .unwrap_or(false);
    let path = match kt_otio::replace_file(p, seen) {
        Ok(()) => seen.to_path_buf(),
        // renaming did not work — still must say so, the report is in place
        Err(_) => p.to_path_buf(),
    };
    Some(TakenReport { path, shown })
}

/// The crash window showed this report (D4): the next start takes it without a second bell line.
pub fn mark_shown(report: &Path) {
    let _ = std::fs::OpenOptions::new()
        .append(true)
        .open(report)
        .and_then(|mut f| f.write_all(format!("\n{SHOWN_MARK}{}\n", stamp()).as_bytes()));
}

/// Open this run's journal (D5): the previous run moves into the fan, the new file starts with
/// the header. Called once, at the editor's start.
pub fn start_run() {
    start_run_at(&path(), &ffmpeg_line());
}

/// "FFmpeg 7" or "FFmpeg missing": the run header's and the trace's `ffmpeg` fact.
pub(crate) fn ffmpeg_line() -> String {
    match kt_ffmpeg::backend_info() {
        Some(i) => format!("FFmpeg {}", i.major),
        None => "FFmpeg missing".to_string(),
    }
}

pub(crate) fn start_run_at(path: &Path, ffmpeg: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false) {
        shift(path);
    }
    let header = format!(
        "{RUN_HEADER}{} · run {} · pid {} · {} {} · {ffmpeg} ====\n",
        kt_version::FULL,
        stamp(),
        std::process::id(),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(header.as_bytes()));
}

/// The last `n` lines of the LAST run in the journal (after its header) — what the crash window
/// shows. A journal without a header (an older build) gives its last lines.
pub fn last_run_tail(path: &Path, n: usize) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.iter().rposition(|l| l.starts_with(RUN_HEADER)).unwrap_or(0);
    let run = &lines[from..];
    run[run.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// Append a line. Journal write errors are SWALLOWED on purpose: the journal is
/// an auxiliary channel, and crashing or making noise because of it, when the user
/// is just losing a project, would be mockery.
pub fn log(level: &str, text: &str) {
    if cfg!(test) {
        // a test reads the file after the line
        write_to(&path(), level, text);
    } else {
        lines().push(line_of(level, text));
    }
    // the same line in the telemetry journal, among what the person did (telemetry-journal)
    crate::tele_journal::record(crate::tele_journal::Kind::Log, &format!("{level} {text}"));
}

/// The journal's lines on their way to the file (found-defects 833): a refusal or a warning is said on
/// the UI thread, and opening and writing a file there waits for the disk — on a busy one a locked
/// track's refusal held the frame for 5.2 s. Written by a thread of its own, in order, at once.
pub(crate) struct Lines {
    st: std::sync::Mutex<LinesSt>,
    cv: std::sync::Condvar,
}

#[derive(Default)]
struct LinesSt {
    queue: std::collections::VecDeque<String>,
    /// Lines that found the queue full: a disk that answers nothing must not take the memory.
    lost: u64,
    writing: bool,
}

/// Lines waiting at most.
const LINES_KEPT: usize = 4096;

impl Lines {
    pub(crate) fn start(mut write: impl FnMut(&str) + Send + 'static) -> std::sync::Arc<Lines> {
        let l = std::sync::Arc::new(Lines { st: Default::default(), cv: Default::default() });
        let me = l.clone();
        let _ = std::thread::Builder::new().name("journal".into()).spawn(move || {
            loop {
                let (line, lost) = {
                    let mut st = me.st.lock().unwrap_or_else(|e| e.into_inner());
                    st.writing = false;
                    me.cv.notify_all();
                    while st.queue.is_empty() {
                        st = me.cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    }
                    st.writing = true;
                    (st.queue.pop_front().unwrap_or_default(), std::mem::take(&mut st.lost))
                };
                write(&line);
                if lost > 0 {
                    write(&line_of("WARN", &format!("{lost} lines of the journal were dropped: the disk did not answer")));
                }
            }
        });
        l
    }

    pub(crate) fn push(&self, line: String) {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        if st.queue.len() >= LINES_KEPT {
            st.lost += 1;
            return;
        }
        st.queue.push_back(line);
        self.cv.notify_all();
    }

    /// Wait until what was pushed is written, at most `bound`; `false` — it is not.
    pub(crate) fn flush(&self, bound: std::time::Duration) -> bool {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        let waits = |s: &mut LinesSt| s.writing || !s.queue.is_empty();
        let (st, _) = self.cv.wait_timeout_while(st, bound, waits).unwrap_or_else(|e| e.into_inner());
        !st.writing && st.queue.is_empty()
    }
}

fn lines() -> &'static std::sync::Arc<Lines> {
    static L: std::sync::OnceLock<std::sync::Arc<Lines>> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        let p = path();
        Lines::start(move |line| write_line(&p, line))
    })
}

/// The lines said so far are in the file (the program's end), or `bound` ran out.
pub fn flush(bound: std::time::Duration) -> bool {
    cfg!(test) || lines().flush(bound)
}

fn line_of(level: &str, text: &str) -> String {
    format!("{} {:<5} {}\n", stamp(), level, text.replace('\n', " | "))
}

pub(crate) fn write_to(path: &Path, level: &str, text: &str) {
    write_line(path, &line_of(level, text));
}

fn write_line(path: &Path, line: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    rotate(path);
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}

fn rotate(path: &Path) {
    let big = std::fs::metadata(path).map(|m| m.len() >= ROTATE_BYTES).unwrap_or(false);
    if big {
        shift(path);
    }
}

/// Move the journal into the fan: `.3 → .4`, …, `kt-app.log → .1`; the oldest falls off. On
/// Windows a held file is retried (kt-otio).
fn shift(path: &Path) {
    let nth = |i: usize| nth_run(path, i);
    for i in (1..KEEP_RUNS).rev() {
        if nth(i).exists() {
            let _ = kt_otio::replace_file(&nth(i), &nth(i + 1));
        }
    }
    let _ = kt_otio::replace_file(path, &nth(1));
}

/// The journal of the `i`-th previous run: `kt-app.log` → `kt-app.log.<i>`.
pub(crate) fn nth_run(path: &Path, i: usize) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(format!(".{i}"));
    PathBuf::from(s)
}

/// Date and time without external dependencies: the program does not pull in chrono for the
/// sake of one line. The algorithm is civil_from_days by Howard Hinnant.
pub(crate) fn stamp() -> String {
    stamp_of(std::time::SystemTime::now())
}

/// The same label for an arbitrary moment, in local time with its offset — the recovery dialog
/// uses it to show the time of each candidate (item 353; its first 16 characters are the
/// minute).
pub fn stamp_of(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    stamp_with(secs, local_offset(secs))
}

/// `YYYY-MM-DD HH:MM:SS±HH:MM` for a Unix second and an offset in seconds east of UTC.
pub(crate) fn stamp_with(unix_secs: i64, offset_secs: i64) -> String {
    let local = unix_secs + offset_secs;
    let (days, rem) = (local.div_euclid(86_400), local.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    let sign = if offset_secs < 0 { '-' } else { '+' };
    let off = offset_secs.unsigned_abs() / 60;
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}{sign}{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        off / 60,
        off % 60
    )
}

/// The local offset from UTC at that moment, in seconds east (D5): `localtime_r`'s `tm_gmtoff`.
#[cfg(target_os = "linux")]
pub(crate) fn local_offset(unix_secs: i64) -> i64 {
    let t = unix_secs as libc::time_t;
    // SAFETY: a zeroed plain-data `tm` filled by the reentrant call; `t` outlives the call
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return 0;
    }
    tm.tm_gmtoff as i64
}

/// Windows: the zone's CURRENT bias (a moment across a daylight change is an hour off; the journal
/// stamps "now", the recovery dialog a recent file).
#[cfg(windows)]
pub(crate) fn local_offset(_unix_secs: i64) -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    const TIME_ZONE_ID_DAYLIGHT: u32 = 2;
    const TIME_ZONE_ID_INVALID: u32 = u32::MAX;
    // SAFETY: a zeroed plain-data struct filled by the call
    let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let r = unsafe { GetTimeZoneInformation(&mut tz) };
    if r == TIME_ZONE_ID_INVALID {
        return 0;
    }
    let bias = tz.Bias + if r == TIME_ZONE_ID_DAYLIGHT { tz.DaylightBias } else { tz.StandardBias };
    -(bias as i64) * 60
}

#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) fn local_offset(_unix_secs: i64) -> i64 {
    0
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kt-jr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("kt-app.log")
    }

    /// t354: the journal appends and does not overwrite, and rotates at the threshold,
    /// without losing the old. A failure to write the journal must not be noticeable.
    #[test]
    fn t354_journal_appends_and_rotates() {
        let p = tmp("rot");
        write_to(&p, "WARN", "first line");
        write_to(&p, "INFO", "second line");
        let body = std::fs::read_to_string(&p).unwrap();
        assert!(body.contains("first line") && body.contains("second line"), "{body}");
        assert_eq!(body.lines().count(), 2, "appending overwrote the log");
        assert!(body.starts_with("20"), "no date at the start of the line: {body}");

        // the threshold crossed — the past moves into .log.1, the new one starts from zero
        std::fs::write(&p, "x".repeat(ROTATE_BYTES as usize + 1)).unwrap();
        write_to(&p, "WARN", "after rotate");
        let fresh = std::fs::read_to_string(&p).unwrap();
        assert_eq!(fresh.lines().count(), 1, "rotation did not reset the log");
        assert!(fresh.contains("after rotate"));
        let old = std::fs::read_to_string(p.with_extension("log.1")).unwrap();
        assert_eq!(old.len(), ROTATE_BYTES as usize + 1, "old data lost on rotation");

        // an unreachable path — silently past it: the journal does not dare to bring the program down
        write_to(
            &crate::layout_tests::unwritable_path("journal").with_file_name("kt-test.log"),
            "WARN",
            "ignored",
        );
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    /// t375: the crash report names the version, the thread and the place, carries the backtrace
    /// and the dump of the “black box” — otherwise the complaint “the program closed” remains
    /// without a single clue. The symmetric guard against poisoning of the ring — t373
    /// in kt-engine: the hook reads the box exactly when someone has already panicked.
    #[test]
    fn t375_crash_report_names_version_thread_and_flight() {
        use kt_engine::flight::{Ev, FlightRecorder};
        let f = FlightRecorder::new();
        f.push(Ev::Play, 48_000, 0);
        // the dump is passed explicitly: the “black box” slot is global, and tests
        // run in parallel — a neighboring harness manages to put its own there
        let r = crash_report_with(
            "assertion failed: everything broke for the user",
            Some(&f.dump()),
            None,
            None,
        );
        assert!(r.contains(kt_version::display()), "no version: a complaint without it is useless");
        assert!(r.contains("thread:"), "no thread");
        assert!(r.contains("assertion failed"), "the panic message itself is missing");
        assert!(
            r.contains("crash_report_with"),
            "the backtrace has no names — the report is made of bare addresses"
        );
        assert!(r.contains("--- flight recorder ---"), "no black box dump");
        assert!(r.to_lowercase().contains("play"), "black box is empty: {r}");
    }

    /// t2089 (segv-crashes): the first panic of the process keeps the report; later panics — the
    /// other render threads', the destructor's during the unwind — are added under it. The live
    /// `render` scenario's report showed only "panic in a destructor during cleanup": nine reports
    /// in 10 ms, each rewriting the last, and the EGL error that started it was gone.
    #[test]
    fn t2089_the_first_panic_keeps_the_report() {
        let p = tmp("first-panic").with_file_name("kt-app-crash.txt");
        let mut written = false;
        write_panic_report(&p, &mut written, || "panic: EGL BadAccess\nthe first one's backtrace\n".into(), "EGL BadAccess");
        write_panic_report(&p, &mut written, || unreachable!("a later panic builds no report"), "another thread: EGL BadAccess");
        write_panic_report(&p, &mut written, || unreachable!(), "panic in a destructor during cleanup");
        let body = std::fs::read_to_string(&p).unwrap();
        assert!(body.starts_with("panic: EGL BadAccess\nthe first one's backtrace"), "the first panic lost: {body}");
        assert_eq!(body.matches("--- a later panic").count(), 2, "{body}");
        assert!(body.contains("panic in a destructor during cleanup"), "{body}");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    /// t374: the previous session's report is handed out exactly ONCE and is not lost.
    #[test]
    fn t374_crash_report_is_reported_once() {
        let dir = std::env::temp_dir().join(format!("kt-t374-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let crash = dir.join("kt-app-crash.txt");
        let seen = dir.join("kt-app-crash.seen.txt");
        std::fs::write(&crash, "report").unwrap();

        // The same logic as in `take_crash_report`, on explicit paths: the data directory
        // is one per process, and tests run in parallel
        let take = |c: &Path, s: &Path| -> Option<PathBuf> {
            if !c.exists() {
                return None;
            }
            match std::fs::rename(c, s) {
                Ok(()) => Some(s.to_path_buf()),
                Err(_) => Some(c.to_path_buf()),
            }
        };
        assert_eq!(take(&crash, &seen), Some(seen.clone()), "the crash is not mentioned");
        assert_eq!(std::fs::read_to_string(&seen).unwrap(), "report", "report lost");
        assert_eq!(take(&crash, &seen), None, "one crash is reported twice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// t1075 (render-crash-and-recovery D5): each run has its own journal with a header, the
    /// previous runs live in a fan of four, and the tail is the last run's.
    #[test]
    fn t1075_journal_is_per_run_with_a_header() {
        let p = tmp("runs");
        start_run_at(&p, "FFmpeg 7");
        write_to(&p, "INFO", "first run, line one");
        write_to(&p, "WARN", "first run, line two");
        start_run_at(&p, "FFmpeg 7");
        write_to(&p, "INFO", "second run");
        let cur = std::fs::read_to_string(&p).unwrap();
        let first = cur.lines().next().unwrap();
        assert!(first.starts_with(RUN_HEADER), "no header: {cur}");
        for part in [kt_version::FULL, std::env::consts::OS, "FFmpeg 7", &format!("pid {}", std::process::id())] {
            assert!(first.contains(part), "the header lacks {part}: {first}");
        }
        assert!(
            first.split(" · ").nth(1).is_some_and(|r| r.len() == "run 2026-11-01 18:10:12+03:00".len()),
            "the header's time has no offset: {first}"
        );
        assert_eq!(cur.lines().count(), 2, "the second run's journal holds another run: {cur}");
        assert!(cur.contains("second run") && !cur.contains("first run"), "{cur}");
        let prev = std::fs::read_to_string(nth_run(&p, 1)).unwrap();
        assert!(prev.contains("first run, line one") && prev.contains("first run, line two"), "{prev}");

        let tail = last_run_tail(&p, 10);
        assert_eq!(tail.len(), 2, "{tail:?}");
        assert!(tail[1].contains("second run"));
        // a journal of glued runs (an older build's): the tail is the last run's only
        std::fs::write(&p, format!("{prev}{cur}")).unwrap();
        let tail = last_run_tail(&p, 10);
        assert!(tail.iter().all(|l| !l.contains("first run")), "{tail:?}");

        for _ in 0..5 {
            start_run_at(&p, "FFmpeg missing");
            write_to(&p, "INFO", "later");
        }
        assert!(nth_run(&p, KEEP_RUNS).exists(), "the fan lost a run");
        assert!(!nth_run(&p, KEEP_RUNS + 1).exists(), "the fan grows without bound");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }

    /// Test t4938 (bad-gpu-is-said, row 1368's second half): the old empty eframe storage folder
    /// of the crash window is removed at start; a folder with anything inside stays.
    #[test]
    fn t4938_the_old_eframe_folder_is_removed_when_empty() {
        let home = std::env::temp_dir().join(format!("kt-t4938-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        // what the PRODUCT hands over is the app-id folder of the old crash window: on every platform
        // it holds nothing but an EMPTY `data` (the stand's r8: «com.kinetren.Kinetren [1 entries inside]»).
        // The test lays that layout under a temp home and hands the FOLDER itself — the real
        // environment is never touched
        let old = home.join(if cfg!(windows) { "com.kinetren.Kinetren" } else { "com.kinetren.kinetren" });
        std::fs::create_dir_all(old.join("data")).unwrap();
        crate::journal::remove_old_eframe_folder_in(&old);
        assert!(!old.exists(), "the old folder (an empty `data` inside) was not removed");
        // a quite empty folder goes too
        std::fs::create_dir_all(&old).unwrap();
        crate::journal::remove_old_eframe_folder_in(&old);
        assert!(!old.exists(), "the quite empty folder was not removed");
        // a folder with anything inside stays: a file in `data`…
        std::fs::create_dir_all(old.join("data")).unwrap();
        std::fs::write(old.join("data").join("app.ron"), "whatever").unwrap();
        crate::journal::remove_old_eframe_folder_in(&old);
        assert!(old.exists(), "a folder with a file inside was removed");
        // …and a foreign file beside the empty `data`
        std::fs::remove_file(old.join("data").join("app.ron")).unwrap();
        std::fs::write(old.join("notes.txt"), "the person's").unwrap();
        crate::journal::remove_old_eframe_folder_in(&old);
        assert!(old.exists(), "a folder with a foreign file inside was removed");
        let _ = std::fs::remove_dir_all(&home);
        println!("t4938: the folder with an empty `data` removed, the filled ones left");
    }

    /// Test t4941 (bad-gpu-is-said, row 1368): the product's folder-of matches the REAL eframe on
    /// this platform (the seam product × eframe), and the pure function carries BOTH platforms'
    /// layouts on synthetic paths — on any machine, without cfg: red on the review's 11:32 form,
    /// which assembled the path a second time and got a doubly-named copy that exists nowhere.
    #[test]
    fn t4941_the_old_folder_path_matches_eframe_and_both_platforms() {
        use crate::journal::old_eframe_folder_of;
        // the seam with the REAL eframe: the answer is read, the pure fn applied — no file is touched
        let mut real_said = "eframe answered None here: only the two layouts are checked";
        if let Some(dir) = eframe::storage_dir("com.kinetren.Kinetren") {
            let t = old_eframe_folder_of(&dir, cfg!(windows)).expect("the folder-of said None on a real path");
            let wanted = if cfg!(windows) { "com.kinetren.Kinetren" } else { "com.kinetren.kinetren" };
            assert_eq!(t.file_name().and_then(|n| n.to_str()), Some(wanted), "the folder's name is not the platform's");
            if cfg!(windows) {
                assert_eq!(t, dir.parent().unwrap(), "Windows: the folder is the storage dir's parent");
            } else {
                assert_eq!(t, dir, "Linux: the folder IS the storage dir");
            }
            real_said = "the folder-of matches the real eframe here";
        }
        // the pure function on the two layouts, both on every machine
        let win = std::path::Path::new("C:\\Users\\x\\AppData\\Roaming").join("com.kinetren.Kinetren").join("data");
        let lin = std::path::Path::new("/home/x/.local/share").join("com.kinetren.kinetren");
        assert_eq!(old_eframe_folder_of(&win, true).as_deref(), win.parent(), "the Windows layout drops `data`");
        assert_eq!(old_eframe_folder_of(&lin, false).as_deref(), Some(lin.as_path()), "the Linux layout keeps the app-id folder");
        assert_eq!(old_eframe_folder_of(&win, false).as_deref(), Some(win.as_path()), "the Linux layout never drops a level");
        assert_eq!(old_eframe_folder_of(&lin, true).as_deref(), lin.parent(), "the Windows layout always drops one level");
        println!("t4941: {real_said}; both layouts carried on the synthetic paths");
    }

    /// Test t4936 (bad-gpu-is-said, row 1371): the start's journal names the adapters of every
    /// backend, the GPU decision and the stages — a log is judged by the worst hour it is read in.
    #[test]
    fn t4936_the_start_journal_names_the_cards_and_the_stages() {
        let dir = std::env::temp_dir().join(format!("kt-t4936-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        unsafe { std::env::set_var("KINETREN_DATA_DIR", &dir) };
        crate::journal::start_run();
        crate::app::journal_gpu_facts("ok: the machine answers DirectX 12 or Vulkan");
        crate::journal::log("GPU", "stage: the window created and shown");
        crate::journal::log("GPU", "stage: the display device opened");
        crate::journal::flush(std::time::Duration::from_secs(5));
        let lines = crate::journal::last_run_tail(&crate::journal::path(), 30);
        // the adapters' facts depend on the machine: a line per adapter, or the explicit
        // «none answered» on a machine where no adapter answered (both are honest)
        let adapters_said = lines.iter().any(|l| l.contains("adapter:") && l.contains("vendor"))
            || lines.iter().any(|l| l.contains("adapters: none answered"));
        assert!(adapters_said, "the journal neither names the adapters nor says none answered: {lines:?}");
        assert!(
            lines.iter().any(|l| l.contains("decision: ok: the machine answers DirectX 12 or Vulkan")),
            "the journal does not name the decision: {lines:?}"
        );
        assert!(lines.iter().any(|l| l.contains("stage: the window created")), "the stages are not told: {lines:?}");
        // …and the product says them UNDER this run's header: a line said before start_run is written
        // into the previous run's file and travels with it into the fan (the orchestrator's probe of
        // 2026-12-24) — the crash window of a later crash reads the tail after the last header
        let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("app.rs")).unwrap();
        let after = &src[src.find("pub fn run() -> eframe::Result").expect("app::run is not found")..];
        let header = after.find("crate::journal::start_run();").expect("start_run is not called in app::run");
        let facts = after.find("journal_gpu_facts(").expect("journal_gpu_facts is not called in app::run");
        assert!(header < facts, "the GPU facts are said before the run's header: they travel with the previous run");
        unsafe { std::env::remove_var("KINETREN_DATA_DIR") };
        let _ = std::fs::remove_dir_all(&dir);
        println!("t4936: the adapters, the decision and the stages are in the journal");
    }

    /// Test t4942 (bad-gpu-is-said, the stand's r15): the desc struct `dxgi_name` hands GetDesc is
    /// the FULL DXGI_ADAPTER_DESC — `adapter_luid` is its LAST field — and the struct with its
    /// size/offset asserts stands at the module level, where EVERY target compiles them. The
    /// stand's r15: the struct was 8 bytes short (no AdapterLuid), GetDesc wrote the full 304
    /// bytes regardless, the LUID landed over a saved register, and the refused run died in
    /// Display::fmt reading that register as a &str — after the `card:` line, before the dialog,
    /// on every Windows machine, at every GetDesc.
    #[test]
    fn t4942_dxgi_desc_carries_the_full_adapter_desc() {
        let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("app.rs")).unwrap();
        let at = src.find("struct DxgiDesc {").expect("DxgiDesc is not in app.rs");
        // module level: the closing brace at column 0 — a struct nested in a cfg(windows) fn is
        // invisible to Linux, and the layout's asserts must be compiled by every target
        let end = src[at..].find("\n}").map(|i| at + i).expect("DxgiDesc's closing brace is not at column 0 (the struct is not at the module level)");
        let fields = &src[at..end];
        let last = fields
            .lines()
            .filter(|l| l.contains(": ") && l.trim_end().ends_with(','))
            .last()
            .expect("DxgiDesc has no fields");
        assert!(
            last.trim_start().starts_with("adapter_luid"),
            "DxgiDesc's last field is not adapter_luid (GetDesc writes 304 bytes regardless): {last:?}"
        );
        // the header's numbers are pinned next to the struct: the size and the LUID's offset
        assert!(src.contains("size_of::<DxgiDesc>() == 304"), "the size assert (DXGI_ADAPTER_DESC = 304) is missing");
        assert!(src.contains("offset_of!(DxgiDesc, adapter_luid) == 296"), "the LUID's offset assert (296) is missing");
        println!("t4942: adapter_luid is DxgiDesc's last field; the struct and its 304/296 asserts are at the module level");
    }

    /// t1079 (D5): the stamp is local wall-clock time followed by its offset.
    #[test]
    fn t1079_stamp_is_local_time_with_offset() {
        // 2026-10-31 18:10:12 UTC
        let t = 1_793_470_212;
        assert_eq!(stamp_with(t, 3 * 3600), "2026-10-31 21:10:12+03:00");
        assert_eq!(stamp_with(t, -(5 * 3600 + 1800)), "2026-10-31 12:40:12-05:30");
        assert_eq!(stamp_with(t, 0), "2026-10-31 18:10:12+00:00");
        // past midnight the date rolls over
        assert_eq!(stamp_with(t, 6 * 3600), "2026-11-01 00:10:12+06:00");
        // the journal's own lines carry an offset
        let p = tmp("offset");
        write_to(&p, "INFO", "x");
        let line = std::fs::read_to_string(&p).unwrap();
        let stamp = &line[..25];
        assert!(matches!(stamp.as_bytes()[19], b'+' | b'-') && &stamp[22..23] == ":", "{line}");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }


    /// t4686 (native-report-windows, row 1373): a raw file WITHOUT a record is not a death — the
    /// catcher's one counter line is the work of a launch that LIVED, and gathering it wrote a false
    /// «the previous session crashed» report with «SIGSEGV, 11» (the owner's stand r7 and r11: the
    /// process ran all 150 s, no Windows events, no WER). A file WITH a record — a `fault-record[`
    /// line, the Windows catcher's shape — is gathered as before. No OS cfg: the sign is textual.
    #[test]
    fn t4686_a_raw_file_without_a_record_is_not_a_death() {
        let base = std::env::temp_dir().join(format!("kt-t4686-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let data = base.join("kinetren");
        std::fs::create_dir_all(&data).unwrap();
        // the r11 file whole: the counter line of the first GPU question, nothing else
        std::fs::write(
            data.join(NATIVE_RAW),
            "fault-record: C++ exceptions are caught and are not recorded\n",
        )
        .unwrap();
        absorb_native_report_in(&data);
        assert!(
            !data.join("kt-app-crash.txt").exists(),
            "a counter-only raw was gathered into a false crash report:\n{}",
            std::fs::read_to_string(data.join("kt-app-crash.txt")).unwrap_or_default()
        );
        assert!(
            !data.join(NATIVE_RAW_SEEN).exists(),
            "the counter-only raw was taken aside"
        );
        assert!(
            data.join(NATIVE_RAW).exists(),
            "the raw vanished without a gather"
        );

        // a raw with a RECORD is gathered, as before (the report carries it, the raw moves aside):
        std::fs::write(
            data.join(NATIVE_RAW),
            "fault-record[1]: process 2496, thread 9932, 53767 ms after its start\n",
        )
        .unwrap();
        absorb_native_report_in(&data);
        let report = data.join("kt-app-crash.txt");
        assert!(report.exists(), "a record was not gathered");
        let text = std::fs::read_to_string(&report).unwrap();
        assert!(
            text.contains("--- native crash ---") && text.contains("fault-record[1]"),
            "the record is not in the report:\n{text}"
        );
        assert!(
            !data.join(NATIVE_RAW).exists() && data.join(NATIVE_RAW_SEEN).exists(),
            "the gathered raw was not taken aside"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// t1078 (D4): a report the crash window showed is taken without a second announcement; an
    /// unmarked one is announced. Both are taken (moved aside, handed to telemetry).
    #[test]
    fn t1078_shown_report_is_taken_but_not_announced() {
        let dir = tmp("shown").parent().unwrap().to_path_buf();
        let (crash, seen) = (dir.join("kt-app-crash.txt"), dir.join("kt-app-crash.seen.txt"));
        std::fs::write(&crash, "kinetren x\npanic: boom\n").unwrap();
        mark_shown(&crash);
        let r = take_crash_report_at(&crash, &seen).expect("the shown report is not taken");
        assert!(r.shown, "the shown mark is not seen");
        assert_eq!(r.path, seen);
        assert!(!crash.exists(), "the report was not moved aside");
        std::fs::write(&crash, "kinetren x\npanic: boom\n").unwrap();
        let r = take_crash_report_at(&crash, &seen).unwrap();
        assert!(!r.shown, "an unshown report reads as shown");
        assert_eq!(take_crash_report_at(&crash, &seen), None, "one crash is reported twice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The date is assembled by hand — a guard on known values.
    #[test]
    fn t354b_civil_from_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1)); // leap year
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(20_713), (2026, 9, 17));
    }

    /// t830 (kinetren-rename): the first resolve moves the former directory
    /// with everything in it; the next resolve changes nothing; with both
    /// present the new one wins and the former one is not touched.
    #[test]
    fn t830_former_data_dir_is_moved_once() {
        let base = std::env::temp_dir().join(format!("kt-t830-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let former = base.join(FORMER_DATA_DIR_NAME);
        std::fs::create_dir_all(former.join("locks")).unwrap();
        std::fs::write(former.join("fx-presets.json"), "[1]").unwrap();
        std::fs::write(former.join("locks/0123.lock"), "4242\n").unwrap();

        let dir = data_dir_in(&base);
        assert_eq!(dir, base.join(DATA_DIR_NAME));
        assert_eq!(std::fs::read_to_string(dir.join("fx-presets.json")).unwrap(), "[1]");
        assert_eq!(std::fs::read_to_string(dir.join("locks/0123.lock")).unwrap(), "4242\n");
        assert!(!former.exists(), "the former directory is moved, not duplicated");

        // a second resolve changes nothing
        std::fs::write(dir.join("workspace.json"), "{}").unwrap();
        assert_eq!(data_dir_in(&base), dir);
        assert!(dir.join("workspace.json").exists() && !former.exists());

        // both present: the new one wins, the former one is untouched
        std::fs::create_dir_all(&former).unwrap();
        std::fs::write(former.join("fx-presets.json"), "[2]").unwrap();
        assert_eq!(data_dir_in(&base), dir);
        assert_eq!(std::fs::read_to_string(dir.join("fx-presets.json")).unwrap(), "[1]");
        assert_eq!(std::fs::read_to_string(former.join("fx-presets.json")).unwrap(), "[2]");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// windows-build task 3.2: the settings file passed to eframe explicitly
    /// (`persistence_path`) is the one eframe picks by itself, so no settings move.
    #[test]
    fn eframe_settings_file_is_where_eframe_puts_it() {
        // the resolver itself: a test's `data_dir()` is its own temp folder (D3)
        let ours = kt_dirs::data_dir().join(kt_dirs::EFRAME_SETTINGS_FILE);
        let eframe = eframe::storage_dir("kinetren").map(|d| d.join(kt_dirs::EFRAME_SETTINGS_FILE));
        assert_eq!(Some(ours), eframe);
    }

    /// Test 3727 (found-defects 833): a line is said while the disk answers nothing; the lines reach the
    /// file in order once it does, and the end waits for them no longer than its bound.
    #[test]
    fn t3727_a_line_of_the_journal_waits_for_no_disk() {
        use std::sync::{Arc, Condvar, Mutex};
        let disk = Arc::new((Mutex::new(false), Condvar::new()));
        let file = Arc::new(Mutex::new(Vec::<String>::new()));
        let l = {
            let (disk, file) = (disk.clone(), file.clone());
            Lines::start(move |line| {
                let mut free = disk.0.lock().unwrap();
                while !*free {
                    free = disk.1.wait(free).unwrap();
                }
                file.lock().unwrap().push(line.to_string());
            })
        };
        // every push returns: the writer holds the first line and the disk is stuck
        for i in 0..LINES_KEPT + 10 {
            l.push(format!("line {i}"));
        }
        assert!(file.lock().unwrap().is_empty());
        assert!(!l.flush(std::time::Duration::ZERO), "nothing is written yet");
        *disk.0.lock().unwrap() = true;
        disk.1.notify_all();
        assert!(l.flush(kt_time::TEST_WAIT), "the lines never reached the file");
        let got = file.lock().unwrap().clone();
        let said: Vec<&String> = got.iter().filter(|x| x.starts_with("line ")).collect();
        assert!(said.len() >= LINES_KEPT && said.iter().enumerate().all(|(i, x)| **x == format!("line {i}")), "in order");
        assert!(got.iter().any(|x| x.contains("were dropped")), "what the bound cost is said");
    }

    /// Test 1310 (render-finish-crash D3): a test process never reaches the person's data
    /// directory. The owner's journal (`~/.local/share/kinetren/kt-app.log`) was full of t959
    /// lines and rotated his own records away; the same directory held 7934 lock files, the
    /// recovery and the workspace the tests had written.
    #[test]
    fn t1310_tests_write_into_their_own_data_dir() {
        let ours = data_dir();
        let real = kt_dirs::data_dir();
        assert_ne!(ours, real, "a test resolved the person's data directory");
        assert!(!ours.starts_with(&real) && !real.starts_with(&ours), "{ours:?} overlaps {real:?}");
        if std::env::var_os("KINETREN_DATA_DIR").is_none() {
            assert!(ours.starts_with(std::env::temp_dir()), "{ours:?} is not in the temp directory");
            assert!(ours.is_dir(), "the test data directory is not made");
        }
        // every path of the program's data hangs off it
        for p in [
            path(),
            crash_path(),
            crash_seen_path(),
            crate::app::autosave_path(),
            crate::project_lock::lock_file_for(Path::new("/x/t1310.kt")),
            crate::ffmpeg_setup::download_root(),
        ] {
            assert!(p.starts_with(&ours), "{p:?} is outside the test data directory {ours:?}");
        }
        if crate::bench::store_dir().is_none() && std::env::var_os("KT_USER_STORE_DIR").is_none() {
            assert!(crate::user_store::store_dir().starts_with(&ours));
        }
        // a journal line of a test lands in the test's journal, not in the person's
        let mark = format!("t1310 mark {}", std::process::id());
        log("INFO", &mark);
        let mine = std::fs::read_to_string(path()).unwrap_or_default();
        assert!(mine.contains(&mark), "the test's journal did not get the line");
        let theirs = std::fs::read_to_string(real.join("kt-app.log")).unwrap_or_default();
        assert!(!theirs.contains(&mark), "the line went into the person's journal");
    }

    /// Test 1311 (render-finish-crash D3): the person's directories are resolved in ONE place.
    /// A call that asks `kt-dirs` (or eframe) for them directly would bypass the test redirection
    /// of `data_dir` and write into the home directory again.
    #[test]
    fn t1311_only_data_dir_resolves_the_persons_directories() {
        const FORBIDDEN: &[&str] = &[
            "kt_dirs::data_dir(",
            "kt_dirs::local_dir(",
            "kt_dirs::ffmpeg_download_root(",
            "kt_dirs::ffmpeg_download_dir(",
            "eframe::storage_dir(",
            "home_dir(",
            "var_os(\"HOME\")",
            "var(\"HOME\")",
            "var_os(\"APPDATA\")",
            "var_os(\"XDG_DATA_HOME\")",
        ];
        // (file, token, how many uses are expected) — each with its reason
        const ALLOWED: &[(&str, &str, usize)] = &[
            // `data_dir` itself, and the eframe test comparing the resolver with eframe
            ("journal.rs", "kt_dirs::data_dir(", 3),
            // the second is the OLD eframe folder's own formula (bad-gpu-is-said, row 1368's cleanup: a
            // removal, not a write of ours); the third is t4941's seam with the REAL eframe — a path that
            // is read and compared, no file touched
            ("journal.rs", "eframe::storage_dir(", 3),
            // the download root outside a test build
            ("ffmpeg_setup.rs", "kt_dirs::ffmpeg_download_root(", 1),
        ];
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut bad = Vec::new();
        let mut files = vec![dir.clone()];
        while let Some(d) = files.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                let mut text = std::fs::read_to_string(&p).unwrap();
                // this test's own lists name the tokens; they are not uses
                if let Some(at) = text.find("fn t1311_only_data_dir") {
                    text.truncate(at);
                }
                for tok in FORBIDDEN {
                    let n = text.matches(tok).count();
                    let allowed =
                        ALLOWED.iter().find(|(f, t, _)| *f == name && t == tok).map(|a| a.2).unwrap_or(0);
                    if n != allowed {
                        bad.push(format!("{name}: `{tok}` used {n} times, allowed {allowed}"));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "go through `journal::data_dir()`: {bad:#?}");
    }
}

#[cfg(test)]
mod video_loss_tests {
    //! Test t4665 (video-device-recovery D5, task 1.7): the crash report carries the last block
    //! under its heading with the number of losses, after the flight recorder; with no loss — no
    //! heading.

    #[test]
    fn t4665_the_crash_report_carries_the_last_loss_block_and_the_count() {
        // with no loss — no heading
        let plain = super::crash_report_with("t4665: a panic", Some("--- flight ---"), None, None);
        assert!(!plain.contains("--- the video device ---"), "no loss: the report has the heading");
        assert!(plain.contains("--- flight recorder ---"), "the flight recorder moved");
        // the loss: the block under its heading, after the flight recorder, with the count
        let block = "--- the video device ---\ntime: t\ntype: lost\nrole: preview\nsource: lost — the video device is lost\nattempt: 1 of 5\n";
        let r = super::crash_report_with(
            "t4665: a panic",
            Some("--- flight ---"),
            None,
            Some((block, 2)),
        );
        let heading = r.find("\n--- the video device ---\n").expect("no heading in the report");
        let flight = r.find("--- flight recorder ---").expect("no flight recorder");
        assert!(heading > flight, "the block does not stand after the flight recorder");
        assert!(r.contains(block), "the report does not carry the block verbatim");
        assert!(r.contains("losses in the session: 2"), "the report does not name the count");
        // a block without its trailing newline: the count stands on its own line
        let r2 = super::crash_report_with("p", None, None, Some(("--- the video device ---\nx", 1)));
        assert!(
            r2.contains("x\nlosses in the session: 1"),
            "the count is not on its own line after a block without the trailing newline"
        );
    }
}
