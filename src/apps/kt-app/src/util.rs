//! Auxiliary: sources, paths, the background index worker.

use kt_media::MediaSource;
pub use kt_media::factory::Purpose;
use kt_model::MediaId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// Parsing of pseudo-paths (`synth:`, `gen:`) moved to kt-media (R.52,
// `kt_media::factory`): before, it was written here and a SECOND time in
// kt-cli, and the copies drifted apart by case (footnote to item 211).

pub type Peaks = Vec<(Vec<(i16, i16)>, Vec<(i16, i16)>)>; // [level] -> (L, R) by blocks

pub fn open_source(path: &str) -> Result<Box<dyn MediaSource>, String> {
    open_source_indexed(path, None)
}

/// Opening via the project's cache folder: if the file has not changed,
/// the packet index is taken from it and the full scan pass is skipped
/// (fast opening of large files, test 34).
/// Pseudo-paths (`synth:`, `gen:`) are resolved by the kt-media factory.
pub fn open_source_indexed(
    path: &str,
    db_path: Option<&Path>,
) -> Result<Box<dyn MediaSource>, String> {
    open_source_for(path, db_path, Purpose::Facts)
}

/// `open_source_indexed` for who reads its pictures (device-decode-sources D6).
pub fn open_source_for(
    path: &str,
    db_path: Option<&Path>,
    purpose: Purpose,
) -> Result<Box<dyn MediaSource>, String> {
    // A pseudo-path is cut off BEFORE the cache folder (R.53, item 413): looking there
    // for a source that has no file is pure waste, and this is called on every edit of generator parameters and on every placement
    // of a clip.
    if let Some(r) = kt_media::factory::open_pseudo(path) {
        return r;
    }
    // a file: FFmpeg's probe and the sidecar — never on the UI thread (one-scheduler, row 148)
    let _w = kt_time::block::wait(kt_time::block::kind::FILE_OPEN);
    let mut db = db_path.and_then(|p| kt_media::index::MediaStore::open(p).ok());
    kt_media::factory::open_source(path, db.as_mut(), purpose)
}

/// Source or a PLACEHOLDER in its place (R.33 item 10): an unavailable file must not
/// prevent opening the project, playing and rendering. It returns the error text
/// as a second value — the caller decides how to report it.
///
/// `open_source_indexed` itself is untouched: its “error = error” is needed
/// where a placeholder is harmful — adding media to the project (a typo in the path
/// would silently turn into a stub) and polling the real permissions
/// of the sources for the render menu.
pub fn open_source_or_placeholder(
    path: &str,
    db_path: Option<&Path>,
    label: &str,
    purpose: Purpose,
) -> (Box<dyn MediaSource>, Option<String>) {
    match open_source_for(path, db_path, purpose) {
        Ok(s) => (s, None),
        Err(e) => (Box::new(kt_media::placeholder::PlaceholderSource::new(label)), Some(e)),
    }
}

/// File name for the placeholder caption and notifications.
pub fn media_label(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

/// A media path of the model → the path to open. Absolute on EITHER OS stays as it is (a
/// path of the other OS becomes a placeholder showing it, windows-build); a relative one is
/// joined to the project directory with the native separators.
pub fn resolve_media_path(base: Option<&Path>, path: &str) -> String {
    if kt_model::is_pseudo_path(path) || kt_otio::is_absolute_anywhere(path) {
        return path.to_string();
    }
    match base {
        Some(b) => kt_otio::resolve_media_path(b, path).to_string_lossy().to_string(),
        None => path.to_string(),
    }
}

/// Index service: ONE thread per project, a task queue (R.49, item 368).
///
/// Previously this was `spawn_index_worker` — a TASK pretending to be a service.
/// Each call of it started a new thread: opened the project (once), saved
/// as… (twice), added media (three times) — and all three kept writing into a shared
/// `Arc<Mutex<..>>`, and the one opened first was writing already into a table that
/// nobody reads. The difference between task and service is now carried by the type: the service is
/// an endless thread with a queue, it lives as long as the project lives, and dies on
/// `Drop` (the `WatchdogHandle` disease).
///
/// Errors are now PUBLISHED: four `let _ =` were silent about the index not
/// being built, and the user saw placeholders instead of waveforms without
/// a single word about the cause.
/// Media loudness: (LUFS, dBTP, LRA).
pub type LoudnessMap = HashMap<MediaId, (f64, f64, f64)>;

pub struct IndexService {
    tx: std::sync::mpsc::Sender<IndexTask>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    /// What went wrong (read by the UI). Not `let _ =`.
    pub errors: Arc<Mutex<Vec<String>>>,
    /// Its lane on the scheduler (one-scheduler): class `Background` (paused while playing, the
    /// owner's "Yes"), closed with the service. It polled its channel every 200 ms before.
    lane: kt_time::sched::LaneRef,
}

struct IndexTask {
    /// The project's cache folder.
    db_path: Option<PathBuf>,
    /// A project just opened or named: its folder is noted and a former sidecar read
    /// (project-cache-folder D3, D5).
    project: Option<PathBuf>,
    /// Where the project's caches lay, and the file it was.
    carry: Option<(PathBuf, Option<PathBuf>)>,
    media: Vec<(MediaId, String)>,
}

impl Drop for IndexService {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
    }
}

/// What the index pump keeps between runs: the channel and the media index of the last path.
struct IndexState {
    rx: std::sync::mpsc::Receiver<IndexTask>,
    db: Option<(PathBuf, kt_media::index::MediaStore)>,
}

impl IndexService {
    pub fn start(
        out: Arc<Mutex<HashMap<MediaId, Peaks>>>,
        loud: Arc<Mutex<LoudnessMap>>,
    ) -> IndexService {
        let (tx, rx) = std::sync::mpsc::channel::<IndexTask>();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let stop_t = stop.clone();
        let err_t = errors.clone();
        let state = Mutex::new(IndexState { rx, db: None });
        let lane = kt_time::sched::Lane::service("index", kt_time::sched::Class::Background, move |ctx| {
            use kt_time::sched::Pump;
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            let IndexState { rx, db } = &mut *st;
            let stopped = || stop_t.load(std::sync::atomic::Ordering::Acquire) || ctx.cancelled();
            // one task per run: a project's list is one task, and a pause is seen between files
            // and inside a file (`checkpoint`)
            let Ok(task) = rx.try_recv() else { return Pump::Idle };
            // reopened only when the folder has changed
            if let (Some((from, was)), Some(to), Some(now)) = (&task.carry, &task.db_path, &task.project) {
                // the handle on the folder that may move goes first
                *db = None;
                if let Err(e) = kt_media::cache_folder::carry(from, to, was.as_deref(), now) {
                    err_t.lock().unwrap().push(format!("{}: {e}", to.display()));
                }
            }
            if db.as_ref().map(|(p, _)| p) != task.db_path.as_ref() {
                *db = task.db_path.as_ref().and_then(|p| {
                    let _w = kt_time::block::wait(kt_time::block::kind::SIDECAR);
                    match kt_media::index::MediaStore::open(p) {
                        Ok(d) => {
                            // Preferences list the folder (project-cache-folder D3)
                            kt_media::cache_folder::registry::note(d.folder().root(), None);
                            Some((p.clone(), d))
                        }
                        Err(e) => {
                            err_t.lock().unwrap().push(format!("{}: {e}", p.display()));
                            None
                        }
                    }
                });
            }
            if let (Some(project), Some((_, db))) = (&task.project, db.as_ref()) {
                let folder = db.folder();
                kt_media::cache_folder::registry::note(folder.root(), Some(project));
                kt_media::old_sidecar::import(project, folder, &|| {
                    stop_t.load(std::sync::atomic::Ordering::Acquire) || ctx.checkpoint()
                });
                kt_media::cache_folder::sweep_untitled();
                // an earlier build's folder shared by the project folder, once every living project it
                // listed has a folder of its own (found-defects 1154)
                kt_media::cache_folder::drop_former_if_unused(&kt_media::cache_folder::former_beside(project));
                kt_engine::render_cache::remove_former(&crate::journal::data_dir());
            }
            for (id, path) in task.media {
                if stopped() {
                    return Pump::Idle;
                }
                if out.lock().unwrap().contains_key(&id) {
                    continue;
                }
                let stop_here = || stop_t.load(std::sync::atomic::Ordering::Acquire) || ctx.checkpoint();
                // one job of the folder's writers: a Delete in Preferences while it runs drops what it writes (found-defects 1171)
                let built = kt_media::cache_folder::job(|| crate::bg::caught(|| build_peaks(&path, db.as_mut().map(|(_, d)| d), &stop_here)));
                match built.unwrap_or_else(|| Err("the index of this file failed".into())) {
                    Ok(Some((p, l))) => {
                        out.lock().unwrap().insert(id, p);
                        if let Some(l) = l {
                            loud.lock().unwrap().insert(id, l);
                        }
                        crate::wake::soon();
                    }
                    Ok(None) => {}
                    Err(e) => {
                        err_t.lock().unwrap().push(format!("{path}: {e}"));
                        crate::wake::now();
                    }
                }
            }
            // the folder's stamps and its size in the list, while this lane has the folder at hand
            if let Some((_, db)) = db.as_ref() {
                db.folder().flush();
            }
            Pump::More
        });
        IndexService { tx, stop, errors, lane }
    }

    /// A project was opened or named: its cache folder is made known, and what a former build kept in
    /// a sidecar is read into it before its media are indexed.
    pub fn open_cache(&self, folder: PathBuf, project: PathBuf) {
        let _ = self.tx.send(IndexTask { db_path: Some(folder), project: Some(project), carry: None, media: Vec::new() });
        self.lane.kick();
    }

    /// The project is now `now`, whose caches lie in `to`: carry what lies in `from` (the folder of
    /// `was`, `None` — an untitled project's) there.
    pub fn carry_cache(&self, from: PathBuf, to: PathBuf, was: Option<PathBuf>, now: PathBuf) {
        let carry = Some((from, was));
        let _ = self.tx.send(IndexTask { db_path: Some(to), project: Some(now), carry, media: Vec::new() });
        self.lane.kick();
    }

    /// Queue the media. The service is dead — not a disaster: the waveforms
    /// will appear on the next opening of the project.
    pub fn enqueue(&self, db_path: Option<PathBuf>, media: Vec<(MediaId, String)>) {
        if media.is_empty() {
            return;
        }
        let _ = self.tx.send(IndexTask { db_path, project: None, carry: None, media });
        self.lane.kick();
    }

    /// Wait until the index has nothing queued or running (tests).
    #[cfg(test)]
    pub(crate) fn wait_idle(&self) -> bool {
        self.lane.wait_idle(kt_time::test_deadline())
    }

    /// Take the accumulated errors (the UI shows them once).
    pub fn take_errors(&self) -> Vec<String> {
        std::mem::take(&mut *self.errors.lock().unwrap())
    }
}

/// The peak pyramid of one media. A separate function — it is called by the service, and
/// by tests, and by offline analysis.
///
/// It also MEASURES LOUDNESS (R.49, item 373) and puts it into the index DB: the pass over the
/// file already runs, and a second one for LUFS on a one-hour source would take minutes.
type PeaksAndLoudness = (Peaks, Option<(f64, f64, f64)>);

fn build_peaks(
    path: &str,
    db: Option<&mut kt_media::index::MediaStore>,
    stop: &dyn Fn() -> bool,
) -> Result<Option<PeaksAndLoudness>, String> {
    let stopped = || stop();
    let from_source = |path: &str, measure: bool| -> Result<Option<PeaksAndLoudness>, String> {
        let mut s = open_source(path).map_err(|e| e.to_string())?;
        let mut meter = kt_fx::audio::loudness::LoudnessMeter::new();
        let Some(pyr) = kt_media::index::PeakPyramid::build_until(
            s.as_mut(),
            &mut |b| {
                if measure {
                    meter.feed(b.data.as_slice())
                }
            },
            &stopped,
        ) else {
            return Ok(None);
        };
        let l = meter.finish();
        let loud = measure.then(|| l.lufs.map(|lufs| (lufs, l.dbtp, l.lra))).flatten();
        Ok(Some((pyramid_to_peaks(pyr), loud)))
    };
    if kt_model::is_pseudo_path(path) {
        // Pseudo-sources do NOT measure loudness: they are a generator, not
        // material — their level is exactly what the parameters say, and
        // “normalising a sine to −23” is needed by nobody. Also, we do not pay
        // for a measurement where there is no decoder at all. For `gen:` without audio
        // (duration = 0) the pyramid comes out empty — and that is correct.
        return from_source(path, false);
    }
    let Some(db) = db else {
        // A project without a path → no DB, but peaks are needed (item 3: “the audio preview
        // disappeared” for an unnamed project): we build the pyramid in memory — on
        // saving the project the service gets the job already with a DB
        return from_source(path, true);
    };
    let (mid, status) = db.ensure_media(Path::new(path)).map_err(|e| e.to_string())?;
    let complete =
        db.is_complete(mid).unwrap_or(false) && status == kt_media::index::MediaEntryStatus::Reused;
    if !complete && !stop() {
        // a separate short-lived source — not the playback decoders;
        // the batch index is persisted as a side effect (test 34)
        let mut src = kt_media::ffmpeg::FfmpegSource::open_indexed(path, Some(db))
            .map_err(|e| e.to_string())?;
        let mut meter = kt_fx::audio::loudness::LoudnessMeter::new();
        let built = db
            .build_audio_peaks_until(mid, &mut src, &mut |b| meter.feed(b.data.as_slice()), &stopped)
            .map_err(|e| e.to_string())?;
        if !built {
            return Ok(None);
        }
        let l = meter.finish();
        // silence — not “−70”: a number that does not exist is not written to the DB
        if let Some(lufs) = l.lufs {
            let _ = db.set_loudness(mid, lufs, l.dbtp, l.lra);
        }
        db.mark_complete(mid).map_err(|e| e.to_string())?;
    }
    let levels = db.pyramid(mid).ok().flatten().map(pyramid_to_peaks).unwrap_or_default();
    // loudness is taken from the DB: the PREVIOUS launch could have computed it too — a second
    // full decode for an already known number is needed by nobody
    let loud = db.loudness(mid).ok().flatten();
    Ok(Some((levels, loud)))
}

pub(crate) fn pyramid_to_peaks(p: kt_media::index::PeakPyramid) -> Peaks {
    p.levels
        .into_iter()
        .map(|mut chs| {
            let l = if chs.is_empty() { Vec::new() } else { chs.remove(0) };
            let r = if chs.is_empty() { l.clone() } else { chs.remove(0) };
            (l, r)
        })
        .collect()
}

/// Watchdog of media file availability (the v1 port polled every 900 ms, mediaSourceProbeTimer):
/// the offline set is read by the UI (clip tint). Since one-scheduler it is a lane looked at on
/// events, never on a clock. The handle: Drop closes the lane (before, when the project was
/// reopened the old watchdogs lived forever — a thread leak, item 1).
pub struct WatchdogHandle {
    /// Its lane (one-scheduler): one stat pass per poke, closed with the handle. It slept 900 ms
    /// in a loop before, at rest too: a file that comes back or goes is now noticed at the next
    /// event that can follow it — the project opening, the window getting or losing focus (a file
    /// copied back in a file manager, a drive plugged in and the person back at the program), play
    /// or stop. Not a pointer move: a hover over a still place runs no job (idle-cpu).
    lane: kt_time::sched::LaneRef,
}

impl WatchdogHandle {
    /// Look at the files now (coalesced with a look already due).
    pub fn poke(&self) {
        self.lane.kick();
    }

}

pub fn spawn_media_watchdog(
    project: &kt_model::Project,
    base: Option<&Path>,
) -> (Arc<Mutex<std::collections::HashSet<MediaId>>>, WatchdogHandle) {
    let set: Arc<Mutex<std::collections::HashSet<MediaId>>> =
        Arc::new(Mutex::new(std::collections::HashSet::new()));
    let paths: Vec<(MediaId, String)> = project
        .media
        .iter()
        .filter(|m| !kt_model::is_pseudo_path(&m.path))
        .map(|m| (m.id, resolve_media_path(base, &m.path)))
        .collect();
    let out = set.clone();
    let lane = kt_time::sched::Lane::service("media-watch", kt_time::sched::Class::Background, move |ctx| {
        let mut offline = std::collections::HashSet::new();
        for (id, p) in &paths {
            if ctx.cancelled() {
                return kt_time::sched::Pump::Idle;
            }
            if !Path::new(p).exists() {
                offline.insert(*id);
            }
        }
        let changed = {
            let mut set = out.lock().unwrap();
            let changed = *set != offline;
            *set = offline;
            changed
        };
        // after the lock (found-defects 750): the wake takes egui's context lock, which a UI frame
        // holds while it reads this set
        if changed {
            crate::wake::now();
        }
        kt_time::sched::Pump::Idle
    });
    let handle = WatchdogHandle { lane };
    handle.poke();
    (set, handle)
}

/// Timecode “hh:mm:ss.mls Fkk” (item 19 round 6, test 63) — the top line.
///
/// Negative time (the zone before zero inside the reel, R.58 item 462) is written
/// with a sign and fields from |t|: “-00:00:01.000 F00”, not a set of
/// negative fields.
pub fn format_timecode(t: kt_time::Tick, fps: u32) -> String {
    let sign = if t.0 < 0 { "-" } else { "" };
    let t = kt_time::Tick(t.0.abs());
    let ms = t.as_ms();
    let fps = fps.max(1) as i64;
    let frame = t.0.rem_euclid(90_000) / (90_000 / fps);
    format!(
        "{sign}{:02}:{:02}:{:02}.{:03} F{:02}",
        ms / 3_600_000,
        ms % 3_600_000 / 60_000,
        ms % 60_000 / 1000,
        ms % 1000,
        frame
    )
}

/// Parsing the entered timecode (item 4 round 10). Tolerant: “90” → 90 s,
/// “1:30” → mm:ss, “1:02:03” → hh:mm:ss, may include a fractional part
/// (“1:02:03.250”). The result is aligned to the frame grid — otherwise
/// after a transition the frame number jumps. Junk → None.
pub fn parse_timecode(s: &str, fps: u32) -> Option<kt_time::Tick> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = s.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    // the last group may carry a fractional part of seconds
    let last = parts.pop()?;
    let (sec_str, frac_str) = match last.split_once(['.', ',']) {
        Some((a, b)) => (a, Some(b)),
        None => (last, None),
    };
    let mut secs: f64 = 0.0;
    for p in &parts {
        let v: f64 = p.trim().parse().ok()?;
        if v < 0.0 {
            return None;
        }
        secs = secs * 60.0 + v;
    }
    let tail: f64 = if sec_str.trim().is_empty() && !parts.is_empty() {
        0.0 // “1:” — minutes without seconds
    } else {
        sec_str.trim().parse().ok()?
    };
    if tail < 0.0 {
        return None;
    }
    secs = secs * 60.0 + tail;
    if let Some(f) = frac_str {
        let f = f.trim();
        if !f.is_empty() {
            let digits: f64 = f.parse().ok()?;
            secs += digits / 10f64.powi(f.len() as i32);
        }
    }
    let grid = kt_time::FpsGrid::new(fps.max(1));
    Some(grid.align_floor(kt_time::Tick::from_secs_f64(secs)))
}

/// The input mask of the timecode (item 9 round 11): digits are typed RIGHT TO LEFT
/// (the user’s decision) into the HHMMSS places, and the unentered higher places are
/// zeros. So “130” is 00:01:30, not “something from the current position”: as in
/// editing suites, where a partial timecode is always padded with zeros.
pub const TC_MASK_DIGITS: usize = 6;

/// The places of the mask (exactly 6 characters) for the current input.
pub fn mask_digits(input: &str) -> String {
    let d: Vec<char> = input.chars().filter(|c| c.is_ascii_digit()).collect();
    let d: String = d[d.len().saturating_sub(TC_MASK_DIGITS)..].iter().collect();
    format!("{}{}", "0".repeat(TC_MASK_DIGITS - d.len()), d)
}

/// A tick from the mask. Minutes/seconds are deliberately not normalised to 0..59:
/// “00:99:00” = 99 minutes, typing it is faster this way and it is no surprise.
pub fn mask_to_tick(input: &str, fps: u32) -> kt_time::Tick {
    let d = mask_digits(input);
    let n = |a: usize, b: usize| -> i64 { d[a..b].parse::<i64>().unwrap_or(0) };
    let secs = n(0, 2) * 3600 + n(2, 4) * 60 + n(4, 6);
    let step = 90_000 / fps.max(1) as i64;
    kt_time::Tick(secs * 90_000 / step * step)
}

/// The HHMMSS places from the tick — for inserting a ready timecode into the mask.
pub fn tick_to_mask(t: kt_time::Tick) -> String {
    let ms = t.as_ms().max(0);
    format!(
        "{:02}{:02}{:02}",
        (ms / 3_600_000).min(99),
        ms % 3_600_000 / 60_000,
        ms % 60_000 / 1000
    )
}

/// How the mask looks on screen: (the unentered part, the entered part).
/// The first is drawn muted — it is immediately clear what is already fixed.
pub fn mask_text(input: &str) -> (String, String) {
    let d = mask_digits(input);
    let typed = input.chars().filter(|c| c.is_ascii_digit()).count().min(TC_MASK_DIGITS);
    let full = format!("{}:{}:{}", &d[0..2], &d[2..4], &d[4..6]);
    // indices of the first typed character in “hh:mm:ss” for 0..6 digits
    let cut = [8usize, 7, 6, 4, 3, 1, 0][typed];
    (full[..cut].to_string(), full[cut..].to_string())
}

/// Show a folder in the system's file manager (ffmpeg-download-window-info, D5): `explorer.exe`
/// on Windows, `xdg-open` elsewhere, detached and never waited on — the window must not freeze
/// on a file manager that takes its time. A spawn failure comes back as text for the window.
///
/// A test or a live scenario never reaches the person's desktop: the live bench runs on its own
/// display, but `xdg-open` goes over the session bus to the person's file manager, and every run
/// of the load scenario opened its data folder on the owner's screen (2026-11-07). Under
/// `cfg!(test)` or `KT_NO_EXTERNAL_OPEN` nothing is spawned; the path is appended to the file
/// `KT_OPEN_LOG` names, so a scenario can still check what the button asked for.
pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
    if cfg!(test) || std::env::var_os("KT_NO_EXTERNAL_OPEN").is_some() {
        if let Some(log) = std::env::var_os("KT_OPEN_LOG") {
            use std::io::Write;
            let line = format!("{}\n", path.display());
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
                .and_then(|mut f| f.write_all(line.as_bytes()));
        }
        return Ok(());
    }
    let program = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    std::process::Command::new(program)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{program} {}: {e}", path.display()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn fixture(name: &str) -> String {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        // already generated (on Windows the fixtures come generated with the test archive:
        // there is no bash there to run gen.sh)
        if dir.join("out").join(name).exists() {
            return dir.join("out").join(name).to_string_lossy().to_string();
        }
        static GEN: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        GEN.get_or_init(|| {
            let st = std::process::Command::new("bash")
                .arg(dir.join("gen.sh"))
                .status()
                .expect("run fixtures/gen.sh");
            assert!(st.success());
        });
        dir.join("out").join(name).to_string_lossy().to_string()
    }

    /// Test 63 (item 19 round 6): the timecode of the top line.
    #[test]
    fn t63_format_timecode() {
        use kt_time::Tick;
        assert_eq!(format_timecode(Tick(0), 30), "00:00:00.000 F00");
        assert_eq!(format_timecode(Tick(90_000 - 3000), 30), "00:00:00.966 F29");
        assert_eq!(format_timecode(Tick(59 * 90_000), 30), "00:00:59.000 F00");
        assert_eq!(format_timecode(Tick(3600 * 90_000), 30), "01:00:00.000 F00");
        assert_eq!(format_timecode(Tick(90_000 / 24 * 5), 24), "00:00:00.208 F05");
    }

    /// Test 93 (item 4 round 10): parsing an entered timecode.
    #[test]
    fn t93_parse_timecode() {
        use kt_time::{FpsGrid, Tick};
        let g = FpsGrid::new(30);
        let p = |s: &str| parse_timecode(s, 30);
        // input forms
        assert_eq!(p("90"), Some(g.align_floor(Tick(90 * 90_000))));
        assert_eq!(p("1:30"), Some(g.align_floor(Tick(90 * 90_000))));
        assert_eq!(p("1:02:03"), Some(g.align_floor(Tick(3723 * 90_000))));
        assert_eq!(p("0:00:01.5"), Some(g.align_floor(Tick(90_000 + 45_000))));
        assert_eq!(p("  2:00  "), Some(g.align_floor(Tick(120 * 90_000))));
        // the result is always on a frame boundary
        let t = p("0:00:01.999").unwrap();
        assert_eq!(g.align_floor(t), t, "not aligned to the frame grid");
        // round-trip with the formatter: the string carries milliseconds, so
        // the tolerance is one frame (grid step)
        for ticks in [0i64, 90_000, 3_723_000, 12_345_678] {
            let s = format_timecode(Tick(ticks), 30);
            let head = s.split(' ').next().unwrap();
            let back = parse_timecode(head, 30).expect("round-trip");
            assert!(
                (back.0 - g.align_floor(Tick(ticks)).0).abs() <= g.frame_step(),
                "round-trip {s}: {} vs {}",
                back.0,
                ticks
            );
        }
        // junk
        assert_eq!(p(""), None);
        assert_eq!(p("abc"), None);
        assert_eq!(p("1:2:3:4"), None);
        assert_eq!(p("-5"), None);
    }

    /// Test 399 (R.49 B2): the service is ONE thread with a queue, not a task for
    /// each call. Two jobs in a row are served by both, and the second is
    /// not lost.
    #[test]
    fn t399_index_service_serves_a_queue() {
        let out: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let loud: Arc<Mutex<LoudnessMap>> = Arc::new(Mutex::new(Default::default()));
        let svc = IndexService::start(out.clone(), loud.clone());
        // the synthetic source needs neither FFmpeg nor files on disk
        svc.enqueue(None, vec![(MediaId(1), "synth:sine:440".into())]);
        svc.enqueue(None, vec![(MediaId(2), "synth:ramp".into())]);
        // The deadline is deliberately GENEROUS: the `synth:` source lasts an HOUR
        // (the factory’s SYNTH_DURATION), and the peak pyramid for it in a
        // debug build takes seconds, and under a parallel run of the whole
        // workspace — tens of seconds. The test asserts “the queue does not lose
        // the work”, not “the service is fast”: SPEED is judged on the release build
        // (item 301), and mixing these two claims in one expectation is
        // exactly the flake caught before on t411/t476 (R.52).
        let deadline = kt_time::test_deadline();
        loop {
            if out.lock().unwrap().len() == 2 {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the service served {} of two jobs — the queue loses work",
                out.lock().unwrap().len()
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        for id in [MediaId(1), MediaId(2)] {
            let g = out.lock().unwrap();
            let p = g.get(&id).expect("pyramid");
            assert!(!p.is_empty() && !p[0].0.is_empty(), "empty pyramid for {id:?}");
        }
        assert!(svc.take_errors().is_empty(), "healthy work must produce no errors");
        // the synthetic source does not measure loudness: it is a generator, not material
        assert!(loud.lock().unwrap().is_empty(), "there is no need to measure synthetics");
    }

    /// Test 400 (R.49 B2): the service dies together with its owner, and errors
    /// are PUBLISHED. Four `let _ =` were silent about the index not
    /// being built, and the person saw placeholders without a single word about the cause.
    #[test]
    fn t400_index_service_dies_with_owner_and_reports_errors() {
        // 1) the error gets through
        let out: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let loud: Arc<Mutex<LoudnessMap>> = Arc::new(Mutex::new(Default::default()));
        let svc = IndexService::start(out.clone(), loud.clone());
        svc.enqueue(None, vec![(MediaId(9), "/proc/self/no-such-file.wav".into())]);
        let deadline = kt_time::test_deadline();
        let mut errs = Vec::new();
        while errs.is_empty() && std::time::Instant::now() < deadline {
            errs = svc.take_errors();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!errs.is_empty(), "the index failure is not mentioned at all");
        assert!(errs[0].contains("no-such-file"), "no address in the message: {errs:?}");
        assert!(svc.take_errors().is_empty(), "errors are reported once");

        // 2) Drop stops the thread: the next job is not served
        let out2: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let tx = {
            let svc = IndexService::start(out2.clone(), Arc::new(Mutex::new(Default::default())));
            svc.tx.clone()
        }; // here Drop
        std::thread::sleep(std::time::Duration::from_millis(400));
        let _ =
            tx.send(IndexTask { db_path: None, project: None, carry: None, media: vec![(MediaId(3), "synth:ramp".into())] });
        std::thread::sleep(std::time::Duration::from_millis(600));
        assert!(
            out2.lock().unwrap().is_empty(),
            "the service survived its owner and keeps working — exactly the thread leak \
             for which the service was created"
        );
    }

    /// Test 411 (R.49 B7): the loudness of the REAL material is computed in the same
    /// pass as the pyramid and goes into the index DB — the second launch takes
    /// it from there, without decoding the file again.
    #[test]
    fn t411_source_loudness_is_measured_on_the_pyramid_pass() {
        let dir = std::env::temp_dir().join(format!("kt-t411-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("kinetren-cache");
        let file = fixture("sine48k_stereo.flac");

        let peaks: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let loud: Arc<Mutex<LoudnessMap>> = Arc::new(Mutex::new(Default::default()));
        let svc = IndexService::start(peaks.clone(), loud.clone());
        svc.enqueue(Some(db_path.clone()), vec![(MediaId(5), file.clone())]);
        let deadline = kt_time::test_deadline();
        while loud.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let first = *loud.lock().unwrap().get(&MediaId(5)).expect("loudness not computed");
        assert!(first.0 < 0.0 && first.0 > -60.0, "loudness is suspicious: {first:?}");
        assert!(first.1 <= 0.5, "true peak above zero: {}", first.1);
        assert!(svc.take_errors().is_empty());
        drop(svc);

        // second launch: the number is taken from the DB, not computed again
        let peaks2: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let loud2: Arc<Mutex<LoudnessMap>> = Arc::new(Mutex::new(Default::default()));
        let svc2 = IndexService::start(peaks2, loud2.clone());
        svc2.enqueue(Some(db_path), vec![(MediaId(5), file)]);
        let deadline = kt_time::test_deadline();
        while loud2.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let second = *loud2.lock().unwrap().get(&MediaId(5)).expect("loudness not read from the DB");
        assert_eq!(first, second, "the round trip through the DB changed the number");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Test 1740 (test-stability, row 88): a picture has no sound and no end. Its source says 1000
    /// hours and answers every read at once with silence, so the pass held a core for hours and
    /// nothing queued behind it ever got its waveform: a sound file next to one still, on the
    /// index service of the program, is what this asserts. Both with the sidecar and without.
    #[test]
    fn t1740_a_still_does_not_stop_the_waveforms_behind_it() {
        let dir = std::env::temp_dir().join(format!("kt-t1740-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for db in [None, Some(dir.join("kinetren-cache"))] {
            let out: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
            let loud: Arc<Mutex<LoudnessMap>> = Arc::new(Mutex::new(Default::default()));
            let svc = IndexService::start(out.clone(), loud);
            let media = vec![
                (MediaId(1), fixture("still.jpg")),
                (MediaId(2), fixture("sine48k_stereo.flac")),
            ];
            svc.enqueue(db.clone(), media);
            let deadline = kt_time::test_deadline();
            while !out.lock().unwrap().contains_key(&MediaId(2)) {
                assert!(std::time::Instant::now() < deadline, "the file behind the still got no peaks");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(svc.take_errors().is_empty());
            let peaks = out.lock().unwrap();
            let still = peaks.get(&MediaId(1)).expect("the still is answered too");
            assert!(still.iter().all(|(l, r)| l.is_empty() && r.is_empty()), "a still has no envelope");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Test 23 (item 3): peaks are built even WITHOUT an index DB (an unnamed project) —
    /// before, db_path=None meant “there will be no peaks at all”.
    #[test]
    fn t23_peaks_build_without_db() {
        let out: Arc<Mutex<HashMap<MediaId, Peaks>>> = Arc::new(Mutex::new(HashMap::new()));
        let loud: Arc<Mutex<LoudnessMap>> = Arc::new(Mutex::new(Default::default()));
        let svc = IndexService::start(out.clone(), loud.clone());
        svc.enqueue(None, vec![(MediaId(7), fixture("sine48k_stereo.flac"))]); // unnamed project
        let deadline = kt_time::test_deadline();
        loop {
            if let Some(p) = out.lock().unwrap().get(&MediaId(7)) {
                assert!(!p.is_empty(), "the pyramid must have levels");
                let l0 = &p[0].0;
                assert!(!l0.is_empty(), "level 0 is not empty");
                assert!(
                    l0.iter().any(|(lo, hi)| *lo != 0 || *hi != 0),
                    "sine peaks must not be zeros"
                );
                break;
            }
            assert!(std::time::Instant::now() < deadline, "peaks did not build within 15 s");
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    }

    /// Test 23 (item 3): thumbnails for media added AFTER the service started
    /// (before, the media map was frozen at start).
    #[test]
    fn t23_thumbs_for_media_added_after_start() {
        let project = kt_model::Project::new(kt_model::ProjectSettings {
            fps: 30,
            width: 640,
            height: 360,
            sample_rate: 48000,
            pitch_engine: Default::default(),

            default_shape: Default::default(),

            conform: Default::default(),

            settings_explicit: false, precision: Default::default(),
        });
        let svc = crate::thumbs::ThumbService::start(&project, None);
        svc.add_media(MediaId(3), fixture("testsrc_h264.mp4"));
        let key = crate::thumbs::ThumbKey { media: MediaId(3), t: 0 };
        let deadline = kt_time::test_deadline();
        loop {
            svc.request(key);
            if svc.get(&key).is_some() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the thumbnail of the added media did not build within 15 s"
            );
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    }
}
