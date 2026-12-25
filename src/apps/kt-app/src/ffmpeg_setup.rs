//! Where the program looks for FFmpeg, as far as only the program knows it (change
//! windows-build, capability media-index): the folder the person chose with *Locate
//! folder…* lives in `<data_dir>/ffmpeg-dir` — one line, so kt-cli reads the same choice.
//!
//! The search itself is `kt_ffmpeg::search`; this module only hands it the program's own
//! folders before the first media open.

use std::path::PathBuf;

/// The file holding the person's choice.
pub fn user_choice_file() -> PathBuf {
    crate::journal::data_dir().join("ffmpeg-dir")
}

/// The chosen folder, if one is saved.
pub fn read_user_choice() -> Option<String> {
    let text = std::fs::read_to_string(user_choice_file()).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// Give the search the program's folders. Called at startup, before any source opens,
/// and again after Locate… or a download.
pub fn install_search_dirs() {
    kt_ffmpeg::set_search_dirs(read_user_choice(), download_root_for_search(&download_root()));
}

/// The download root is a step of the Windows search only (Linux has system packages).
/// The ROOT, not the pin's folder (ffmpeg-9): a folder an earlier pin left keeps working.
pub fn download_root_for_search(root: &std::path::Path) -> Option<String> {
    cfg!(windows).then(|| root.to_string_lossy().into_owned())
}

// ---- the download of the pinned build (Windows; media-index) ------------------------------
//
// One PINNED archive, checked against a hash committed HERE (not the `.sha256` next to it on
// the same server — that would prove nothing). The "latest release" link is not used: it
// moves to the next major on its own, and a button that downloads an unsupported FFmpeg is
// worse than none (on 2026-10-22 it was already FFmpeg 9 while the loader knew 6/7/8). The
// GitHub mirror serves a byte-identical file (9.0.2 checked 2026-10-27), so one hash covers
// both URLs. `src/scripts/fetch-ffmpeg-win.sh` and the windows-latest CI job use the same pin
// — dist-check.py (t860) keeps the three equal.

/// The FFmpeg release the Download button installs.
pub const PINNED_VERSION: &str = kt_dirs::FFMPEG_DOWNLOAD_VERSION;
/// The archive's name as published — the cached copy the extraction test compares against.
#[cfg_attr(not(test), allow(dead_code))]
pub const PINNED_ARCHIVE: &str = "ffmpeg-9.0.2-full_build-shared.7z";
pub const PINNED_SHA256: &str = "4d2060a8b34a940aa47d785142055bb92a63053781e55f2ace4546edd519a8f5";
pub const PINNED_URLS: [&str; 2] = [
    "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.0.2-full_build-shared.7z",
    "https://github.com/GyanD/codexffmpeg/releases/download/9.0.2/ffmpeg-9.0.2-full_build-shared.7z",
];
/// Size shown before the download (bytes of the pinned archive).
pub const PINNED_SIZE: u64 = 59_758_994;
/// A guard against a server that never stops sending.
const MAX_ARCHIVE_BYTES: u64 = 200 * 1024 * 1024;
/// A temporary entry of another process untouched this long is a leftover of a killed one.
const STALE_AFTER: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Where downloads live: `<local>/ffmpeg` (Windows: `%LOCALAPPDATA%\kinetren\ffmpeg`).
pub fn download_root() -> PathBuf {
    // a test downloads into its own data folder, never the person's (render-finish-crash D3)
    if cfg!(test) {
        return crate::journal::data_dir().join("ffmpeg");
    }
    kt_dirs::ffmpeg_download_root()
}

/// What to download: the pinned archive, or (debug builds only) a test server's —
/// `KT_FFMPEG_DOWNLOAD_URL` + `KT_FFMPEG_DOWNLOAD_SHA256`, the pattern of `KT_TELEMETRY_URL`.
#[derive(Debug, Clone)]
pub struct DownloadSource {
    pub urls: Vec<String>,
    pub sha256: String,
    pub version: String,
    /// The archive's size, when it is known in advance (the pin): a mirror that announces
    /// another length is skipped before its body is read (ffmpeg-download-window-info, D3).
    pub size: Option<u64>,
    /// The archive's file name, for the window.
    pub archive: String,
}

impl DownloadSource {
    pub fn pinned() -> Self {
        if cfg!(debug_assertions)
            && let (Ok(url), Ok(sha)) =
                (std::env::var("KT_FFMPEG_DOWNLOAD_URL"), std::env::var("KT_FFMPEG_DOWNLOAD_SHA256"))
        {
            // several mirrors, space-separated: the live scenario's 404 and its wrong size
            let urls: Vec<String> = url.split_whitespace().map(str::to_string).collect();
            let size = std::env::var("KT_FFMPEG_DOWNLOAD_SIZE").ok().and_then(|v| v.parse().ok());
            let archive = urls.first().and_then(|u| u.rsplit('/').next()).unwrap_or_default().to_string();
            return DownloadSource { urls, sha256: sha, version: PINNED_VERSION.into(), size, archive };
        }
        DownloadSource {
            urls: PINNED_URLS.iter().map(|s| s.to_string()).collect(),
            sha256: PINNED_SHA256.into(),
            version: PINNED_VERSION.into(),
            size: Some(PINNED_SIZE),
            archive: PINNED_ARCHIVE.into(),
        }
    }
}

/// What the download is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Connecting,
    Receiving,
    Verifying,
    Unpacking,
}

/// A mirror that did not deliver, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    pub url: String,
    pub error: String,
}

/// THE WHOLE STATE of the download at a moment (ffmpeg-download-window-info, D1): the background
/// job keeps only its latest progress value, so each value carries everything the window shows —
/// the mirror in use and its number, the bytes, the announced and the expected size, the
/// unpacking count and the mirrors that already failed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DownloadProgress {
    pub phase: Phase,
    /// 1-based number of the mirror in use, of `mirrors`.
    pub mirror: usize,
    pub mirrors: usize,
    pub url: String,
    pub done: u64,
    /// The size the server announced (Content-Length).
    pub announced: Option<u64>,
    /// The size known in advance (the pin).
    pub expected: Option<u64>,
    pub unpacked: usize,
    pub to_unpack: usize,
    pub attempts: Vec<Attempt>,
}

/// The window's own (time, bytes) samples of the download, for the speed and the time left
/// (ffmpeg-download-window-info, D2). Fixed size, no allocation; taken in `poll` when the bytes
/// change, and reset when the mirror changes, so a failed first mirror does not spoil the rate.
#[derive(Debug, Clone, Default)]
pub struct Samples {
    ring: [Option<(std::time::Instant, u64)>; 16],
    next: usize,
    mirror: usize,
}

impl Samples {
    pub fn push(&mut self, at: std::time::Instant, done: u64, mirror: usize) {
        let newest = self.newest();
        if mirror != self.mirror || newest.is_some_and(|(_, d)| done < d) {
            *self = Samples { mirror, ..Samples::default() };
        }
        if newest.is_some_and(|(_, d)| d == done) {
            return;
        }
        self.ring[self.next] = Some((at, done));
        self.next = (self.next + 1) % self.ring.len();
    }

    fn newest(&self) -> Option<(std::time::Instant, u64)> {
        self.ring.iter().flatten().copied().max_by_key(|(t, _)| *t)
    }

    /// Bytes per second over the last ≤ 5 s of samples; `None` with fewer than two samples or
    /// when nothing arrived for 2 s (a stalled mirror has no speed, not an old one).
    pub fn rate(&self, now: std::time::Instant) -> Option<f64> {
        let (t1, d1) = self.newest()?;
        if now.saturating_duration_since(t1) > std::time::Duration::from_secs(2) {
            return None;
        }
        let from = now.checked_sub(std::time::Duration::from_secs(5));
        let (t0, d0) = self
            .ring
            .iter()
            .flatten()
            .copied()
            .filter(|(t, _)| from.is_none_or(|f| *t >= f) && *t < t1)
            .min_by_key(|(t, _)| *t)?;
        let dt = t1.duration_since(t0).as_secs_f64();
        (dt > 0.0).then(|| (d1 - d0) as f64 / dt)
    }
}

/// The time left at `rate` bytes per second; `None` without a rate or a total.
pub fn eta(done: u64, total: Option<u64>, rate: Option<f64>) -> Option<std::time::Duration> {
    let (total, rate) = (total?, rate.filter(|r| *r > 0.0)?);
    // a tiny positive rate overflows a `Duration`: `try_` — the row goes away, the program stays
    std::time::Duration::try_from_secs_f64(total.saturating_sub(done) as f64 / rate).ok()
}

/// A finished download: where it went and what was verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub folder: PathBuf,
    pub sha256: String,
    pub archive: String,
}

/// The answer of a download whose folder of the final name was there when the unpacking ended (found-defects
/// 1047): that folder is kept and this attempt is not installed — a sentinel in the error's place, as `"cancelled"`.
pub const KEPT: &str = "kept";

/// Download, verify and install into `root/<version>`; the folder appears only whole.
/// Cancellation (`cancel`), a broken connection and a hash mismatch leave `root` without
/// traces of this attempt. A folder of the final name that is there when the unpacking ends is
/// not touched: it appeared after the window looked (another copy's download, the fetch script,
/// a person), it is the same pinned build, and a copy of the program may have its DLLs loaded —
/// the answer is [`KEPT`] and this attempt leaves as a cancelled one (ffmpeg-download-keep-first, D1).
pub fn download_and_install(
    src: &DownloadSource,
    root: &std::path::Path,
    cancel: &dyn Fn() -> bool,
    step: &dyn Fn(DownloadProgress),
) -> Result<Installed, String> {
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    remove_stale(root);
    let pid = std::process::id();
    let archive = root.join(format!(".download-{pid}.7z"));
    let partial = root.join(format!(".partial-{pid}"));
    let lock = root.join(format!(".download-{pid}.lock"));
    // held from before the first byte (found-defects 1250): another copy's `remove_stale` leaves this
    // attempt's files alone however long it stands still
    let held = attempt_lock(&lock);
    let result = (|| {
        let mut p = fetch_verified(src, &archive, cancel, step)?;
        p.phase = Phase::Unpacking;
        step(p.clone());
        extract_dlls(&archive, &partial, cancel, &mut |unpacked, to_unpack| {
            p.unpacked = unpacked;
            p.to_unpack = to_unpack;
            step(p.clone());
        })?;
        let dest = root.join(&src.version);
        // the final name's folder is never removed or replaced (media-index): one that is there now stays whole
        if std::fs::symlink_metadata(&dest).is_ok() {
            return Err(KEPT.into());
        }
        std::fs::rename(&partial, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        Ok(Installed { folder: dest, sha256: src.sha256.to_ascii_lowercase(), archive: src.archive.clone() })
    })();
    let _ = std::fs::remove_file(&archive);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&partial);
    }
    // the lock goes after the attempt's files went, and before its own file does: a sweeper that finds it
    // free finds nothing to take, and Windows removes no file this process holds a handle of
    drop(held);
    let _ = std::fs::remove_file(&lock);
    result
}

/// The attempt's owner lock (found-defects 1250): the file is made and locked before the attempt's first
/// byte, and stays locked until the attempt ended. `None` when the file system gives no lock: the download
/// goes on, and the age rule of [`remove_stale`] alone stands over its files.
fn attempt_lock(path: &std::path::Path) -> Option<std::fs::File> {
    std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .ok()
        .filter(|f| f.try_lock().is_ok())
}

/// Stream the archive to `out`, hashing as the bytes arrive; the first URL that delivers a
/// file with the pinned hash wins.
fn fetch_verified(
    src: &DownloadSource,
    out: &std::path::Path,
    cancel: &dyn Fn() -> bool,
    step: &dyn Fn(DownloadProgress),
) -> Result<DownloadProgress, String> {
    use sha2::Digest;
    use std::io::{Read, Write};
    // the proxy of the environment (HTTPS_PROXY) is used — corporate Windows needs it —
    // except for the machine itself: a proxy for loopback is never right
    let agent = |url: &str| -> ureq::Agent {
        let loopback = ["http://127.0.0.1", "http://localhost", "http://[::1]"]
            .iter()
            .any(|p| url.starts_with(p));
        let mut b = ureq::Agent::config_builder().timeout_connect(Some(std::time::Duration::from_secs(10)));
        if loopback {
            b = b.proxy(None);
        }
        b.build().into()
    };
    let mut p = DownloadProgress { mirrors: src.urls.len(), expected: src.size, ..Default::default() };
    for (i, url) in src.urls.iter().enumerate() {
        p = DownloadProgress {
            phase: Phase::Connecting,
            mirror: i + 1,
            url: url.clone(),
            done: 0,
            announced: None,
            ..p
        };
        step(p.clone());
        let agent = agent(url);
        let attempt = (|| -> Result<(), String> {
            let resp = agent.get(url).call().map_err(|e| e.to_string())?;
            let total = resp
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            p.announced = total;
            // A FILE OF ANOTHER LENGTH CANNOT HAVE THE PINNED HASH (D3): say so before reading
            // up to 57 MB of it
            if let (Some(got), Some(want)) = (total, src.size)
                && got != want
            {
                return Err(format!("announced {got} bytes, expected {want}"));
            }
            p.phase = Phase::Receiving;
            step(p.clone());
            let mut body = resp.into_body().into_with_config().limit(MAX_ARCHIVE_BYTES).reader();
            let mut file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
            let mut hasher = sha2::Sha256::new();
            let mut buf = vec![0u8; 256 * 1024];
            let mut done = 0u64;
            loop {
                if cancel() {
                    return Err("cancelled".into());
                }
                let n = body.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                done += n as u64;
                p.done = done;
                step(p.clone());
            }
            file.sync_all().map_err(|e| e.to_string())?;
            p.phase = Phase::Verifying;
            step(p.clone());
            let got: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if !got.eq_ignore_ascii_case(&src.sha256) {
                return Err(format!("checksum mismatch: expected {}, got {got}", src.sha256));
            }
            Ok(())
        })();
        match attempt {
            Ok(()) => return Ok(p),
            Err(e) if e == "cancelled" => {
                let _ = std::fs::remove_file(out);
                return Err(e);
            }
            Err(e) => {
                let _ = std::fs::remove_file(out);
                p.attempts.push(Attempt { url: url.clone(), error: e });
                step(p.clone());
            }
        }
    }
    Err(p.attempts.iter().map(|a| format!("{}: {}", a.url, a.error)).collect::<Vec<_>>().join("\n"))
}

/// Only `<root>/bin/*.dll` and `<root>/LICENSE*` of the archive, flat — the layout the
/// loader expects in a folder.
/// Is this archive entry one the loader needs (`<root>/bin/*.dll`, `<root>/LICENSE*`)?
fn wanted_entry(name: &str) -> bool {
    let name = name.replace('\\', "/");
    let parts: Vec<&str> = name.split('/').collect();
    match parts.as_slice() {
        [_, "bin", f] => f.to_ascii_lowercase().ends_with(".dll"),
        [_, f] => f.to_ascii_uppercase().starts_with("LICENSE"),
        _ => false,
    }
}

fn extract_dlls(
    archive: &std::path::Path,
    dest: &std::path::Path,
    cancel: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dest);
    std::fs::create_dir_all(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut reader = sevenz_rust2::ArchiveReader::new(file, sevenz_rust2::Password::empty())
        .map_err(|e| format!("not a 7z archive: {e}"))?;
    // THE COUNT IS FREE (D4): the 7z header lists the entries before the solid stream
    let to_unpack = reader
        .archive()
        .files
        .iter()
        .filter(|e| !e.is_directory() && wanted_entry(e.name()))
        .count();
    progress(0, to_unpack);
    let mut count = 0usize;
    let mut cancelled = false;
    reader
        .for_each_entries(|entry, data| {
            if cancel() {
                cancelled = true;
                return Ok(false);
            }
            let name = entry.name().replace('\\', "/");
            let parts: Vec<&str> = name.split('/').collect();
            let wanted = wanted_entry(&name);
            if entry.is_directory() || !wanted {
                // the entry's data must still be consumed for the solid stream to go on
                std::io::copy(data, &mut std::io::sink())?;
                return Ok(true);
            }
            let mut bytes = Vec::with_capacity(entry.size() as usize);
            data.read_to_end(&mut bytes)?;
            std::fs::write(dest.join(parts[parts.len() - 1]), &bytes)?;
            count += 1;
            progress(count, to_unpack);
            Ok(true)
        })
        .map_err(|e| format!("extracting: {e}"))?;
    if cancelled {
        return Err("cancelled".into());
    }
    if count == 0 || !dest.read_dir().map(|mut d| d.any(|e| {
        e.map(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("avcodec-")).unwrap_or(false)
    })).unwrap_or(false) {
        return Err("the archive holds no FFmpeg DLLs".into());
    }
    Ok(())
}

/// What a temporary entry of the download root belongs to: the archive, the owner lock or the partial folder
/// of attempt `<pid>` (the process that made it). Anything else in the root is not an attempt's.
fn attempt_of(name: &str) -> Option<(&'static str, &str)> {
    const KINDS: [(&str, &str, &str); 3] = [
        (".download-", ".7z", "archive"),
        (".download-", ".lock", "lock"),
        (".partial-", "", "partial"),
    ];
    KINDS.iter().find_map(|(head, tail, kind)| {
        Some((*kind, name.strip_prefix(head)?.strip_suffix(tail)?))
    })
}

/// Remove what a KILLED download left: the archive, the partial folder and the owner lock of another
/// process's attempt, when that attempt is over — its owner lock is free (found-defects 1250: a download
/// that stands still, on a slow mirror, holds its lock and keeps its files whatever their age) — and its
/// lock file (made before its first byte; an entry's own time when there is none, from an earlier Kinetren)
/// was untouched for a while. A live download writes its lock never; a fresh one is still starting. An attempt is
/// judged once, before anything of it goes: its lock file is the witness of its age, and it may be the first entry
/// of the attempt the sweep meets.
fn remove_stale(root: &std::path::Path) {
    let me = std::process::id().to_string();
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let untouched = |p: &std::path::Path| {
        std::fs::symlink_metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > STALE_AFTER)
    };
    let mut entries = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some((_kind, pid)) = attempt_of(&name)
            && pid != me
        {
            entries.push((pid.to_string(), e.path()));
        }
    }
    // per attempt with a lock file: (old, its lock free)
    let mut judged: std::collections::HashMap<String, (bool, bool)> = std::collections::HashMap::new();
    for (pid, p) in entries {
        let lock = root.join(format!(".download-{pid}.lock"));
        let (aged, free) = match judged.get(&pid) {
            Some(v) => *v,
            None if std::fs::symlink_metadata(&lock).is_ok() => {
                let v = (untouched(&lock), lock_free(&lock));
                judged.insert(pid, v);
                v
            }
            // no lock file: a leftover of an earlier Kinetren, by its own age
            None => (untouched(&p), true),
        };
        if aged && free {
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }
}

/// Is the owner lock of another attempt free — held by no process? A file that cannot be opened is not known
/// to be free and counts as held. The lock taken here to learn it is let go at once.
fn lock_free(lock: &std::path::Path) -> bool {
    match std::fs::symlink_metadata(lock) {
        // a leftover of an earlier Kinetren made no lock file
        Err(_) => true,
        Ok(_) => std::fs::OpenOptions::new().read(true).write(true).open(lock).is_ok_and(|f| f.try_lock().is_ok()),
    }
}

// ---- the window: View → FFmpeg… (ui-reach) ---------------------------------------------
//
// One place where a person sees whether FFmpeg was found, where, which version, why every
// other candidate was not used — and fixes it with the mouse: Download (Windows), Locate
// folder…, Rescan. At startup without FFmpeg the same window opens once: a notice without
// buttons would be a dead end ("create, but can't manage", rounds 33–40). The source and
// the licence of the download are shown next to its button, before the click.

use crate::i18n::{k, tr};
use eframe::egui;

/// The state of the window.
pub struct FfmpegUi {
    pub open: bool,
    /// Where Locate… saves the choice (a test points it into its own folder).
    pub choice_file: PathBuf,
    /// Where Download installs (a test points it into its own folder).
    pub download_root: PathBuf,
    pub job: Option<crate::bg::BgJob<DownloadProgress, Result<Installed, String>>>,
    /// The outcome of the last action: (is an error, text).
    pub message: Option<(bool, String)>,
    /// A test's answer of the folder picker (the native dialog cannot be driven).
    pub test_pick: Option<PathBuf>,
    /// What the disk says of the folders, asked once and after every search or download, on the disk lane
    /// (the window draws every frame); `None` = not asked yet, or on its way (`facts_asked`).
    facts: Option<Facts>,
    facts_asked: bool,
    /// A download landed: search again (the window's next frame asks the disk lane).
    rescan_wanted: bool,
    /// The last successful download: where it went and what was verified (the success block).
    pub installed: Option<Installed>,
    /// The progress the job reported last — kept after it ends, so a failure still shows the
    /// mirrors that were tried and why.
    pub last: Option<DownloadProgress>,
    /// The window's own samples of the bytes, for the speed and the time left (D2).
    pub samples: Samples,
    /// The OS whose rules the window follows (D6): native; a test sets Windows on any OS.
    pub os: kt_ffmpeg::search::Os,
    /// The sandbox the window's hint follows (flatpak-flathub D8); a test sets Flatpak.
    pub sandbox: kt_dirs::Sandbox,
    /// A test's record of the folders **Open folder** asked to show (D5), like `test_pick`.
    pub test_open: Option<Vec<PathBuf>>,
    /// What **Download** gets: the pin (a test points it at its own servers). Computed once —
    /// the window reads it every frame.
    pub source: DownloadSource,
}

impl Default for FfmpegUi {
    fn default() -> Self {
        FfmpegUi {
            open: false,
            choice_file: user_choice_file(),
            download_root: download_root(),
            job: None,
            message: None,
            test_pick: None,
            facts: None,
            facts_asked: false,
            rescan_wanted: false,
            installed: None,
            last: None,
            samples: Samples::default(),
            // the Windows rules on any OS, for the live scenario (debug builds only, D6)
            os: if cfg!(debug_assertions) && std::env::var("KT_FFMPEG_OS").as_deref() == Ok("windows") {
                kt_ffmpeg::search::Os::Windows
            } else {
                kt_ffmpeg::search::Os::NATIVE
            },
            sandbox: kt_dirs::sandbox(),
            test_open: None,
            source: DownloadSource::pinned(),
        }
    }
}

/// Is **Download FFmpeg <pin>** offered (ffmpeg-9, ui-reach, t867)? On Windows while the pin's
/// folder is absent — whatever is loaded: nothing, an EARLIER download (`8.1.2`) or a folder
/// the person chose. Linux has the distribution's packages and no button. Pure, any OS.
pub fn download_offered(os: kt_ffmpeg::search::Os, pin_present: bool) -> bool {
    os == kt_ffmpeg::search::Os::Windows && !pin_present
}

/// What the window shows of the disk.
#[derive(Debug, Clone, Default, PartialEq)]
struct Facts {
    /// Does the pin's folder (`<download_root>/<PINNED_VERSION>`) exist?
    pin_present: bool,
    /// The folder **Open folder** shows (D5): the installed one after a success, else the folder of the
    /// loaded FFmpeg when it is a folder, else the download root. `None` on Linux with a system FFmpeg —
    /// a SONAME has no folder to open.
    folder: Option<PathBuf>,
}

/// Asked on the disk lane.
fn facts_of(installed: Option<PathBuf>, root: &std::path::Path, os: kt_ffmpeg::search::Os) -> Facts {
    let windows = os == kt_ffmpeg::search::Os::Windows;
    let folder = installed.or_else(|| {
        if let Some(place) = kt_ffmpeg::loaded_place() {
            let p = PathBuf::from(&place);
            if p.is_dir() {
                return Some(p);
            }
            if let Some(dir) = p.parent().filter(|d| d.is_dir() && !d.as_os_str().is_empty()) {
                return Some(dir.to_path_buf());
            }
            if !windows {
                return None;
            }
        }
        windows.then(|| root.to_path_buf())
    });
    Facts { pin_present: root.join(PINNED_VERSION).is_dir(), folder }
}

/// What a search found: the major and the place, or nothing (the window shows the report itself).
type Found = Option<(u32, String)>;

fn read_choice(file: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// Search again with the current folders (on the disk lane: it opens libraries).
fn search(choice: &std::path::Path, root: &std::path::Path) -> Found {
    kt_ffmpeg::set_search_dirs(read_choice(choice), download_root_for_search(root));
    kt_ffmpeg::rescan().ok().map(|info| (info.major, kt_ffmpeg::loaded_place().unwrap_or_default()))
}

/// What Locate… came to.
enum Located {
    Refused(kt_ffmpeg::search::Reject),
    NotSaved(String),
    /// A loaded FFmpeg stays for the process: its function pointers are in use.
    Restart,
    Found(Found),
}

impl crate::app::KtApp {
    fn ffmpeg_found(&mut self, found: Found) {
        self.ffmpeg_ui.forget_facts();
        self.ffmpeg_ui.message = found.map(|(major, place)| (false, crate::tf!(k::ffmpeg::INSTALLED, major, place)));
    }

    /// Search again; the message says it is on, then what happened.
    pub(crate) fn ffmpeg_rescan(&mut self) {
        #[cfg(test)]
        crate::ffmpeg_setup::tests::RESCANS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.ffmpeg_ui.message = Some((false, tr(k::ffmpeg::SEARCHING).to_string()));
        let (choice, root) = (self.ffmpeg_ui.choice_file.clone(), self.ffmpeg_ui.download_root.clone());
        self.disk_program(move || search(&choice, &root), |app, found| app.ffmpeg_found(found));
    }

    /// The folder picked with Locate…: refused with the reason, or saved and searched.
    pub(crate) fn ffmpeg_locate(&mut self, dir: &std::path::Path) {
        self.ffmpeg_ui.message = Some((false, tr(k::ffmpeg::SEARCHING).to_string()));
        let d = dir.to_string_lossy().into_owned();
        let (choice, root, shown) =
            (self.ffmpeg_ui.choice_file.clone(), self.ffmpeg_ui.download_root.clone(), d.clone());
        // the folder is the person's, and what is written is asked by the person
        self.disk_write(
            move || match kt_ffmpeg::check_folder(&d) {
                Err(r) => Located::Refused(r),
                Ok(_) => match kt_otio::write_atomic(&choice, &format!("{d}\n")) {
                    Err(e) => Located::NotSaved(format!("{}: {e}", choice.display())),
                    Ok(_) if kt_ffmpeg::backend_info().is_some() => Located::Restart,
                    Ok(_) => Located::Found(search(&choice, &root)),
                },
            },
            move |app, done| match done {
                Located::Refused(r) => {
                    app.ffmpeg_ui.message = Some((true, crate::tf!(k::ffmpeg::REFUSED, shown, reject_text(&r))));
                }
                Located::NotSaved(e) => app.ffmpeg_ui.message = Some((true, e)),
                Located::Restart => app.ffmpeg_ui.message = Some((false, tr(k::ffmpeg::RESTART).to_string())),
                Located::Found(f) => app.ffmpeg_found(f),
            },
        );
    }

    /// **Open folder**: the test records it, the program asks the file manager (D5); the root is
    /// created when missing, so the person sees where a download will go.
    fn ffmpeg_open_folder(&mut self) {
        let Some(dir) = self.ffmpeg_ui.facts.as_ref().and_then(|f| f.folder.clone()) else { return };
        let make = dir == self.ffmpeg_ui.download_root;
        if let Some(rec) = self.ffmpeg_ui.test_open.as_mut() {
            rec.push(dir.clone());
            if make {
                self.disk_program(move || std::fs::create_dir_all(dir), |_, _| {});
            }
            return;
        }
        self.disk_paths(
            move || {
                if make {
                    let _ = std::fs::create_dir_all(&dir);
                }
                crate::util::open_in_file_manager(&dir)
            },
            |app, done| {
                if let Err(e) = done {
                    app.ffmpeg_ui.message = Some((true, e));
                }
            },
        );
    }
}

impl FfmpegUi {
    /// What the disk said may have changed: asked again by the window's next frame.
    fn forget_facts(&mut self) {
        (self.facts, self.facts_asked) = (None, false);
    }

    pub fn start_download(&mut self) {
        if self.job.is_some() {
            return;
        }
        let root = self.download_root.clone();
        let src = self.source.clone();
        self.message = None;
        self.installed = None;
        self.last = None;
        self.samples = Samples::default();
        self.job = Some(crate::bg::BgJob::spawn("ffmpeg-download", move |ctl, send| {
            download_and_install(&src, &root, &|| ctl.should_stop(), &|st| send.send(st))
        }));
    }

    /// Collect the job; `true` — something changed (a reason to repaint).
    pub fn poll(&mut self) -> bool {
        let Some(job) = self.job.as_mut() else { return false };
        let changed = job.poll();
        if let Some(p) = &job.progress {
            if p.phase == Phase::Receiving {
                self.samples.push(std::time::Instant::now(), p.done, p.mirror);
            }
            self.last = Some(p.clone());
        }
        if let Some(done) = job.done.take() {
            self.job = None;
            match done {
                // a download over an already loaded FFmpeg (an earlier download, a chosen
                // folder): the loaded set stays for the process, so the new one is used after
                // a restart — "installed FFmpeg 8" would be a lie (ffmpeg-9)
                Ok(inst) if kt_ffmpeg::is_loaded() => {
                    self.forget_facts();
                    self.installed = Some(inst);
                    self.message = Some((false, tr(k::ffmpeg::RESTART).to_string()));
                }
                Ok(inst) => {
                    self.installed = Some(inst);
                    self.rescan_wanted = true;
                }
                // the folder of the pin's name appeared meanwhile and is kept (found-defects 1047; design D2):
                // nothing is installed, so nothing is shown as installed and the program rescans nothing —
                // the person reads, then presses Rescan. The mirrors tried were not the reason: the list goes
                Err(e) if e == KEPT => {
                    self.forget_facts();
                    self.last = None;
                    self.message = Some((true, crate::tf!(k::ffmpeg::KEPT, &self.source.version)));
                }
                Err(e) if e == "cancelled" => self.message = None,
                Err(e) => self.message = Some((true, crate::tf!(k::ffmpeg::FAILED, e))),
            }
            return true;
        }
        changed
    }
}

/// The host of a URL, without the scheme, the port and the path (www.gyan.dev).
pub fn url_host(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let host = rest.split('/').next().unwrap_or(rest);
    host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map(|(h, _)| h).unwrap_or(host)
}

/// The whole hash as a label's galley that breaks ANYWHERE: the 64 characters are one word, and a
/// word cannot wrap — a plain monospace label would grow the window's least width to their length
/// (item 29; found at the apply of dot-memo-popups D3). Selectable as any label: the style decides
/// (`i18n::set_lang_ctx` — in Arabic the labels are not selectable, the button copies).
fn hash_label(ui: &egui::Ui, sha: &str) -> egui::WidgetText {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let mut job = egui::text::LayoutJob::single_section(
        sha.to_string(),
        egui::TextFormat {
            font_id: font,
            color: ui.style().visuals.text_color(),
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: ui.available_width(),
        break_anywhere: true,
        ..Default::default()
    };
    egui::WidgetText::Galley(ui.fonts_mut(|f| f.layout_job(job)))
}

/// The first 16 hex digits of a SHA-256 and an ellipsis — the whole value stands under the
/// sentence in monospace, beside **Copy** (dot-memo-popups D3), so the body does not widen the
/// 560 px window (D7).
pub fn short_hash(sha: &str) -> String {
    format!("{}…", &sha[..sha.len().min(16)])
}

/// "about 11 s left" / "about 3 min left".
fn time_left(d: std::time::Duration) -> String {
    let s = d.as_secs().max(1);
    if s < 90 {
        crate::tf!(k::ffmpeg::LEFT_SECS, s)
    } else {
        crate::tf!(k::ffmpeg::LEFT_MINS, s.div_ceil(60))
    }
}

/// The text of the progress bar for a snapshot: the bytes, the speed (a dash when there is none)
/// and the time left (absent without a speed), or the phase.
pub fn progress_text(p: &DownloadProgress, rate: Option<f64>) -> (f32, String) {
    let mb = 1024 * 1024;
    match p.phase {
        Phase::Connecting => (0.0, crate::tf!(k::ffmpeg::CONNECTING_TO, url_host(&p.url), p.mirror, p.mirrors)),
        Phase::Receiving => {
            let total = p.announced.or(p.expected).unwrap_or(PINNED_SIZE).max(1);
            let speed = match rate {
                Some(r) => crate::tf!(k::ffmpeg::SPEED, format!("{:.1}", r / mb as f64)),
                None => "—".to_string(),
            };
            let mut text = format!(
                "{} · {speed}",
                crate::tf!(k::ffmpeg::PROGRESS, p.done / mb, total.div_ceil(mb))
            );
            if let Some(left) = eta(p.done, Some(total), rate) {
                text.push_str(" · ");
                text.push_str(&time_left(left));
            }
            (p.done as f32 / total as f32, text)
        }
        Phase::Verifying => (1.0, tr(k::ffmpeg::VERIFYING).to_string()),
        Phase::Unpacking => (
            p.unpacked as f32 / p.to_unpack.max(1) as f32,
            crate::tf!(k::ffmpeg::UNPACKING, p.unpacked, p.to_unpack),
        ),
    }
}

/// A rejection in the person's language (the loader's own text is English).
pub fn reject_text(r: &kt_ffmpeg::search::Reject) -> String {
    use kt_ffmpeg::search::Reject;
    match r {
        Reject::Unreadable => tr(k::ffmpeg::R_UNREADABLE).to_string(),
        Reject::NoAvcodec => tr(k::ffmpeg::R_NO_AVCODEC).to_string(),
        Reject::StaticBuild => tr(k::ffmpeg::R_STATIC).to_string(),
        Reject::Unsupported { avcodec } => {
            let ffmpeg = if *avcodec >= 63 { (avcodec - 54).to_string() } else { format!("avcodec {avcodec}") };
            crate::tf!(k::ffmpeg::R_UNSUPPORTED, ffmpeg)
        }
        Reject::Missing { ffmpeg, file } => crate::tf!(k::ffmpeg::R_MISSING, ffmpeg, file),
        Reject::Load(e) => crate::tf!(k::ffmpeg::R_LOAD, e),
    }
}

impl crate::app::KtApp {
    /// Startup: without FFmpeg the window opens once, with one notice (ui-reach).
    pub(crate) fn ffmpeg_startup_check(&mut self) {
        if kt_ffmpeg::backend_info().is_none() {
            self.ffmpeg_ui.open = true;
            self.warn(tr(k::ffmpeg::NOT_FOUND));
        }
    }

    pub(crate) fn draw_ffmpeg_window(&mut self, ctx: &egui::Context) {
        // a detached window's pass sends its news to the main window, which repaints the bar by its stamp
        if self.ffmpeg_ui.poll() {
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
        if std::mem::take(&mut self.ffmpeg_ui.rescan_wanted) {
            self.ffmpeg_rescan();
        }
        if self.ffmpeg_ui.job.is_some() {
            // the bar moves while bytes arrive; at rest nothing repaints (invariant 12)
            ctx.request_repaint_after_for(std::time::Duration::from_millis(100), egui::ViewportId::ROOT);
        }
        if !self.ffmpeg_ui.open {
            return;
        }
        let mut open = true;
        let mut act: Option<&'static str> = None;
        // the window's hover hints go to the status line (rule 10, dot-memo-popups D3): the
        // closure collects them here, the drain hands them over after the window drew
        let mut hover_out: Option<String> = None;
        let info = kt_ffmpeg::backend_info();
        let report = kt_ffmpeg::search_report_data();
        if self.ffmpeg_ui.facts.is_none() && !std::mem::replace(&mut self.ffmpeg_ui.facts_asked, true) {
            let ui = &self.ffmpeg_ui;
            let (inst, root, os) = (ui.installed.as_ref().map(|i| i.folder.clone()), ui.download_root.clone(), ui.os);
            self.disk_program(move || facts_of(inst, &root, os), |app, f| app.ffmpeg_ui.facts = Some(f));
        }
        // until the disk answers neither is offered: a Download beside a present pin would be a lie
        let facts = self.ffmpeg_ui.facts.clone();
        let offer = facts.as_ref().is_some_and(|f| download_offered(self.ffmpeg_ui.os, f.pin_present));
        let open_dir = facts.and_then(|f| f.folder);
        let rate = self.ffmpeg_ui.samples.rate(std::time::Instant::now());
        let win = crate::window_shell::Shell::new(
            egui::Id::new("kt_ffmpeg"),
            tr(k::ffmpeg::TITLE),
            crate::window_shell::Kind::Tool,
        )
            .detachable("kt_ffmpeg")
            .stamp(self.ffmpeg_ui.last.as_ref().map_or(0, |p| p.done ^ (p.mirror as u64).rotate_left(48)) ^ self.ffmpeg_ui.job.is_some() as u64)
            .width(560.0, [400.0, 120.0])
            .show(ctx, |ui| {
                crate::widgets::window_body(ui, |ui| {
                    match &info {
                        Some(i) => {
                            let (a, b, c) = i.avcodec_version;
                            let place = kt_ffmpeg::loaded_place().unwrap_or_default();
                            ui.strong(crate::tf!(k::ffmpeg::LOADED, i.major, format!("{a}.{b}.{c}"), place));
                        }
                        None => {
                            ui.colored_label(crate::app::HINT_ERROR, tr(k::ffmpeg::NOT_FOUND));
                        }
                    }
                    let rejected: Vec<_> = report
                        .as_ref()
                        .map(|r| r.rejected().cloned().collect())
                        .unwrap_or_default();
                    if !rejected.is_empty() {
                        ui.add_space(4.0);
                        ui.label(tr(k::ffmpeg::REJECTED));
                        for l in rejected {
                            let why = l.reject.as_ref().map(reject_text).unwrap_or_default();
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(&l.place);
                                ui.label(format!("— {why}"));
                            });
                        }
                    }
                    if info.is_none() {
                        ui.add_space(4.0);
                        // inside a Flatpak the host's packages are invisible: the runtime is named
                        let hint = match (self.ffmpeg_ui.os, self.ffmpeg_ui.sandbox) {
                            (kt_ffmpeg::search::Os::Windows, _) => k::ffmpeg::HINT_WINDOWS,
                            (_, kt_dirs::Sandbox::Flatpak) => k::ffmpeg::HINT_FLATPAK,
                            _ => k::ffmpeg::HINT_LINUX,
                        };
                        ui.label(tr(hint));
                    }
                    if let Some((err, text)) = &self.ffmpeg_ui.message {
                        ui.add_space(4.0);
                        if *err {
                            ui.colored_label(crate::app::HINT_ERROR, text);
                        } else {
                            ui.label(text);
                        }
                    }
                    let ui_state = &self.ffmpeg_ui;
                    // BEFORE: what Download will do, where, and how to undo it (D7)
                    if offer && ui_state.job.is_none() && ui_state.installed.is_none() {
                        let src = &ui_state.source;
                        let mb = src.size.unwrap_or(PINNED_SIZE).div_ceil(1024 * 1024);
                        let host = src.urls.first().map(|u| url_host(u)).unwrap_or_default();
                        let mirror = src.urls.get(1).map(|u| url_host(u)).unwrap_or("—");
                        let dest = ui_state.download_root.join(&src.version);
                        ui.add_space(4.0);
                        ui.weak(crate::tf!(k::ffmpeg::DOWNLOAD_NOTE, mb));
                        let r = ui.label(crate::tf!(
                            k::ffmpeg::WHAT_HAPPENS,
                            &src.archive,
                            mb,
                            host,
                            mirror,
                            short_hash(&src.sha256)
                        ));
                        crate::widgets::field_probe::note("ffmpeg.what", r.rect);
                        // the whole hash in the form of Preferences' code row (dot-memo-popups D3):
                        // the label follows the style — selectable in a left-to-right language, not
                        // in Arabic, where labels lie in the visual order — and **Copy** copies
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(hash_label(ui, &src.sha256));
                            let r = ui.button(tr(k::controls::code::COPY));
                            crate::widgets::field_probe::note("ffmpeg.hash_copy", r.rect);
                            if crate::app::hint_into(&mut hover_out, r, tr(k::ffmpeg::COPY_HASH_HINT)).clicked() {
                                ui.ctx().copy_text(src.sha256.clone());
                            }
                        });
                        ui.label(crate::tf!(k::ffmpeg::WHAT_HAPPENS_WHERE, dest.display()));
                    }
                    // the mirrors that did not deliver, each with its reason (while running and
                    // after a failure)
                    if let Some(p) = &ui_state.last
                        && !p.attempts.is_empty()
                        && ui_state.installed.is_none()
                    {
                        ui.add_space(4.0);
                        let r = ui.label(tr(k::ffmpeg::TRIED));
                        crate::widgets::field_probe::note("ffmpeg.tried", r.rect);
                        for a in &p.attempts {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(url_host(&a.url));
                                ui.label(format!("— {}", a.error));
                            });
                        }
                    }
                    // AFTER a success: where it went and what was verified
                    if let Some(i) = &ui_state.installed {
                        ui.add_space(4.0);
                        ui.label(crate::tf!(k::ffmpeg::INSTALLED_INTO, i.folder.display()));
                        ui.label(crate::tf!(k::ffmpeg::SHA_MATCHES, short_hash(&i.sha256)));
                        // the whole verified hash in the same form (dot-memo-popups D3)
                        ui.horizontal_wrapped(|ui| {
                            ui.label(hash_label(ui, &i.sha256));
                            let r = ui.button(tr(k::controls::code::COPY));
                            crate::widgets::field_probe::note("ffmpeg.hash_copy", r.rect);
                            if crate::app::hint_into(&mut hover_out, r, tr(k::ffmpeg::COPY_HASH_HINT)).clicked() {
                                ui.ctx().copy_text(i.sha256.clone());
                            }
                        });
                    }
                });
                crate::widgets::window_actions(ui, |ui| {
                    if self.ffmpeg_ui.job.is_some() {
                        let (frac, text) = match &self.ffmpeg_ui.last {
                            Some(p) => {
                                // the mirror in use, above the bar: which host and which of how many
                                if p.mirror > 0 {
                                    ui.weak(crate::tf!(k::ffmpeg::MIRROR, url_host(&p.url), p.mirror, p.mirrors));
                                }
                                progress_text(p, rate)
                            }
                            None => (0.0, tr(k::ffmpeg::CONNECTING).to_string()),
                        };
                        let w = ui.available_width();
                        let r = ui.add(egui::ProgressBar::new(frac).text(crate::widgets::bar_text(ui, &text, w)).desired_width(w));
                        crate::widgets::field_probe::note("ffmpeg.progress", r.rect);
                    }
                    ui.horizontal(|ui| {
                        if self.ffmpeg_ui.job.is_some() {
                            if ui.button(tr(k::ffmpeg::CANCEL)).clicked() {
                                act = Some("cancel");
                            }
                        } else if offer {
                            let r = ui.button(crate::tf!(k::ffmpeg::DOWNLOAD, PINNED_VERSION));
                            crate::widgets::field_probe::note("ffmpeg.download", r.rect);
                            if r.clicked() {
                                act = Some("download");
                            }
                        }
                        if open_dir.is_some() {
                            let r = ui.button(tr(k::ffmpeg::OPEN_FOLDER));
                            crate::widgets::field_probe::note("ffmpeg.open_folder", r.rect);
                            if r.clicked() {
                                act = Some("open_folder");
                            }
                        }
                        if ui.button(tr(k::ffmpeg::LOCATE)).clicked() {
                            act = Some("locate");
                        }
                        if ui.button(tr(k::ffmpeg::RESCAN)).clicked() {
                            act = Some("rescan");
                        }
                    });
                });
            });
        if win.closed() {
            open = false;
        }
        if let Some(h) = hover_out {
            self.hover_hint = Some(h); // the hint goes to the status line
        }
        if !open {
            self.ffmpeg_ui.open = false;
        }
        match act {
            Some("download") => self.ffmpeg_ui.start_download(),
            Some("cancel") => {
                if let Some(j) = &self.ffmpeg_ui.job {
                    j.cancel();
                }
            }
            Some("locate") => {
                let picked = match self.ffmpeg_ui.test_pick.take() {
                    Some(p) => Some(p),
                    None => rfd::FileDialog::new().set_title(tr(k::ffmpeg::LOCATE)).pick_folder(),
                };
                if let Some(dir) = picked {
                    self.ffmpeg_locate(&dir);
                }
            }
            Some("rescan") => self.ffmpeg_rescan(),
            Some("open_folder") => self.ffmpeg_open_folder(),
            _ => {}
        }
        if act.is_some() {
            // a late load: the placeholders reopen on the next frames (poll_returned_sources)
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicBool, Ordering};

    /// How many times [`crate::app::KtApp::ffmpeg_rescan`] ran in this process (t4802: a download that kept the folder
    /// that appeared makes the program rescan nothing — the count does not move). It stands HERE, in the file's test
    /// module: `font_tests::sources` reads a source to its first `#[cfg(test)]` at column 0, and a test item above the
    /// window's strings cuts them from t125's scan — every `ffmpeg.*` key read "unused" so (2026-12-20).
    pub(crate) static RESCANS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    /// t867 (ffmpeg-9, ui-reach): **Download FFmpeg <pin>** stays offered over an earlier
    /// download and over a chosen folder, and goes away only when the pin's folder exists; the
    /// window's first line names the folder that was loaded. The search plan decides what loads
    /// (Windows rules, on any OS), and the offer is a pure function of the pin's folder.
    #[test]
    fn t867_download_stays_offered_over_an_earlier_download() {
        use kt_ffmpeg::search::{self, Env, LOAD_ORDER, Os};
        use std::collections::HashMap;

        struct Machine {
            dirs: HashMap<String, Vec<String>>,
            choice: Option<String>,
        }
        impl Env for Machine {
            fn var(&self, _: &str) -> Option<String> {
                None
            }
            fn exe_dir(&self) -> Option<String> {
                None
            }
            fn user_choice(&self) -> Option<String> {
                self.choice.clone()
            }
            fn download_root(&self) -> Option<String> {
                Some(ROOT.into())
            }
            fn list(&self, dir: &str) -> Option<Vec<String>> {
                self.dirs.get(dir).cloned()
            }
            fn read_link(&self, _: &str) -> Option<String> {
                None
            }
        }
        const ROOT: &str = r"C:\Users\u\AppData\Local\kinetren\ffmpeg";
        let set = |ffmpeg: u32| -> Vec<String> {
            LOAD_ORDER.iter().map(|l| search::file_name(Os::Windows, *l, ffmpeg)).collect()
        };
        let at = |v: &str| format!(r"{ROOT}\{v}");
        // what the window shows for a machine: (Download offered, the first line)
        let window = |m: &Machine| -> (bool, Option<String>) {
            let pin_present = m.list(ROOT).unwrap_or_default().iter().any(|e| e == PINNED_VERSION);
            let plan = search::plan(Os::Windows, m);
            let line = plan.iter().find(|c| c.verdict.is_ok()).map(|c| {
                let major = *c.verdict.as_ref().unwrap();
                // the avcodec version is not part of this scene (and a dotted literal here
                // would read as a probe name to scripts/live-coverage.py)
                crate::tf!(k::ffmpeg::LOADED, major, "-", c.dir.clone().unwrap())
            });
            (download_offered(Os::Windows, pin_present), line)
        };
        // an earlier pin's folder: older than any pin, so the scene does not depend on the pin
        const EARLIER: &str = "8.0.1";

        // 1. nothing downloaded, nothing found
        let none = Machine { dirs: HashMap::new(), choice: None };
        assert_eq!(window(&none), (true, None));

        // 2. a download from an earlier Kinetren, the current pin not yet
        let earlier = Machine {
            dirs: HashMap::from([(ROOT.into(), vec![EARLIER.into()]), (at(EARLIER), set(8))]),
            choice: None,
        };
        let (offered, line) = window(&earlier);
        assert!(offered, "Download is offered over an earlier download");
        let line = line.expect("FFmpeg 8 is loaded from the earlier download");
        assert!(line.contains(&at(EARLIER)) && line.starts_with("FFmpeg 8"), "{line}");

        // 3. the pin is downloaded: it loads first, and Download goes away
        let current = Machine {
            dirs: HashMap::from([
                (ROOT.into(), vec![EARLIER.into(), PINNED_VERSION.into()]),
                (at(EARLIER), set(8)),
                (at(PINNED_VERSION), set(9)),
            ]),
            choice: None,
        };
        let (offered, line) = window(&current);
        assert!(!offered, "the pin's folder exists — nothing to offer");
        assert!(line.unwrap().contains(&at(PINNED_VERSION)));

        // 4. FFmpeg 9 from a folder the person chose, nothing downloaded
        let chosen = Machine {
            dirs: HashMap::from([(r"D:\ff9\bin".into(), set(9))]),
            choice: Some(r"D:\ff9\bin".into()),
        };
        let (offered, line) = window(&chosen);
        assert!(offered, "a chosen folder does not hide the Download button");
        assert!(line.unwrap().contains(r"D:\ff9\bin"));

        // Linux: the distribution's packages, never a button
        assert!(!download_offered(Os::Linux, false) && !download_offered(Os::Linux, true));
    }

    /// A tiny archive with the structure of gyan.dev's: `<root>/bin/*.dll` (avcodec among
    /// them), `<root>/bin/ffmpeg.exe`, `<root>/include/…`, `<root>/LICENSE`.
    pub(crate) fn make_archive(path: &std::path::Path) -> Vec<u8> {
        let mut w = sevenz_rust2::ArchiveWriter::create(path).unwrap();
        let files: [(&str, &[u8]); 6] = [
            ("ffmpeg-9.0.2-full_build-shared/bin/avcodec-63.dll", b"codec"),
            ("ffmpeg-9.0.2-full_build-shared/bin/avutil-61.dll", b"util"),
            ("ffmpeg-9.0.2-full_build-shared/bin/ffmpeg.exe", b"exe"),
            ("ffmpeg-9.0.2-full_build-shared/include/libavcodec/avcodec.h", b"header"),
            ("ffmpeg-9.0.2-full_build-shared/LICENSE", b"GPLv3"),
            ("ffmpeg-9.0.2-full_build-shared/README.txt", b"readme"),
        ];
        for (name, data) in files {
            w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(data)).unwrap();
        }
        w.finish().unwrap();
        std::fs::read(path).unwrap()
    }

    /// A local HTTP server for one file. `cut` > 0: send only that many bytes, then hang
    /// up; `slow`: send in small pieces with pauses (so a cancel lands mid-way).
    pub(crate) fn serve(body: Vec<u8>, cut: usize, slow: bool) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut req = [0u8; 4096];
                let _ = s.read(&mut req);
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let end = if cut > 0 { cut } else { body.len() };
                for chunk in body[..end].chunks(if slow { 64 } else { 64 * 1024 }) {
                    if s.write_all(chunk).is_err() {
                        break;
                    }
                    if slow {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                }
            }
        });
        format!("http://{addr}/ffmpeg.7z")
    }

    pub(crate) fn sha(bytes: &[u8]) -> String {
        use sha2::Digest;
        sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    pub(crate) fn entries(root: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(root)
            .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    /// t848 (windows-build, media-index): verify, extract only DLLs and the licence,
    /// install atomically; a wrong hash, a cancel and a broken connection leave nothing.
    #[test]
    fn t848_download_verifies_extracts_and_installs_atomically() {
        let dir = std::env::temp_dir().join(format!("kt-t848-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bytes = make_archive(&dir.join("ffmpeg-mini.7z"));
        let root = dir.join("ffmpeg");
        let never = || false;
        let quiet = |_: DownloadProgress| {};
        let src = |url: String, sha256: String| DownloadSource {
            urls: vec![url],
            sha256,
            version: "9.0.2".into(),
            size: None,
            archive: "ffmpeg-mini.7z".into(),
        };

        // wrong hash: named, nothing left
        let wrong = "0".repeat(64);
        let err = download_and_install(&src(serve(bytes.clone(), 0, false), wrong.clone()), &root, &never, &quiet)
            .expect_err("a wrong hash is refused");
        assert!(err.contains(&wrong) && err.contains(&sha(&bytes)), "expected and got are named: {err}");
        assert!(entries(&root).is_empty(), "nothing left: {:?}", entries(&root));

        // the right hash: only DLLs and the licence, no temporaries
        let steps = std::sync::Mutex::new(Vec::new());
        let dest = download_and_install(&src(serve(bytes.clone(), 0, false), sha(&bytes)), &root, &never, &|s| {
            steps.lock().unwrap().push(s)
        })
        .expect("the right hash installs")
        .folder;
        assert_eq!(dest, root.join("9.0.2"));
        assert_eq!(entries(&root), vec!["9.0.2".to_string()], "no temporary entries");
        assert_eq!(entries(&dest), vec!["LICENSE", "avcodec-63.dll", "avutil-61.dll"]);
        assert_eq!(std::fs::read(dest.join("avcodec-63.dll")).unwrap(), b"codec");
        let steps = steps.into_inner().unwrap();
        assert!(steps.iter().any(|s| s.phase == Phase::Verifying) && steps.iter().any(|s| s.phase == Phase::Unpacking));
        assert!(steps.iter().any(|s| s.phase == Phase::Receiving && s.announced == Some(bytes.len() as u64)));

        // cancel mid-way and a broken connection: the installed folder stays, nothing else
        let flag = AtomicBool::new(false);
        let url = serve(bytes.clone(), 0, true);
        let err = download_and_install(&src(url, sha(&bytes)), &root, &|| flag.load(Ordering::Relaxed), &|s| {
            if s.phase == Phase::Receiving && s.done > 128 {
                flag.store(true, Ordering::Relaxed);
            }
        })
        .expect_err("cancelled");
        assert_eq!(err, "cancelled");
        assert_eq!(entries(&root), vec!["9.0.2".to_string()]);

        let err = download_and_install(&src(serve(bytes.clone(), bytes.len() / 2, false), sha(&bytes)), &root, &never, &quiet)
            .expect_err("a broken connection fails");
        assert!(!err.is_empty());
        assert_eq!(entries(&root), vec!["9.0.2".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// t948 (ffmpeg-download-window-info, D2): the speed and the time left come from the window's
    /// own samples — over the last 5 s, none when the bytes stopped for 2 s, reset on a new mirror.
    #[test]
    fn t948_speed_and_time_left_from_samples() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mb = 1024 * 1024;
        let mut s = Samples::default();
        assert_eq!(s.rate(at(0)), None, "no samples, no speed");
        s.push(at(0), 0, 1);
        assert_eq!(s.rate(at(100)), None, "one sample, no speed");
        // 1 MB a second for 8 s: the rate reads the last 5 s
        for i in 1..=8u64 {
            s.push(at(i * 1000), i * mb, 1);
        }
        let r = s.rate(at(8000)).expect("a steady rate");
        assert!((r - mb as f64).abs() < 1.0, "{r}");
        // the same bytes again are not a new sample, and 2 s without bytes is no speed
        s.push(at(9000), 8 * mb, 1);
        assert!(s.rate(at(9500)).is_some());
        assert_eq!(s.rate(at(10_500)), None, "stalled for 2.5 s");
        // a new mirror starts from scratch: the old one's bytes do not count
        s.push(at(11_000), 0, 2);
        assert_eq!(s.rate(at(11_000)), None, "one sample of the new mirror");
        s.push(at(12_000), mb / 2, 2);
        let r = s.rate(at(12_000)).unwrap();
        assert!((r - (mb / 2) as f64).abs() < 1.0, "{r}");
        // the time left: 10 MB to go at 1 MB/s is 10 s; nothing without a rate or a total
        assert_eq!(eta(5 * mb, Some(15 * mb), Some(mb as f64)), Some(Duration::from_secs(10)));
        assert_eq!(eta(5 * mb, None, Some(mb as f64)), None);
        assert_eq!(eta(5 * mb, Some(15 * mb), None), None);
        assert_eq!(eta(5 * mb, Some(15 * mb), Some(0.0)), None);
    }

    /// A local server that answers every request with `status` and an empty body.
    pub(crate) fn serve_status(status: &'static str) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut req = [0u8; 4096];
                let _ = s.read(&mut req);
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        format!("http://{addr}/ffmpeg.7z")
    }

    /// t949 (ffmpeg-download-window-info, D1/D3/D4): every snapshot tells the whole state; a
    /// mirror announcing the wrong size is skipped before its body is read; failed mirrors are
    /// listed with their reasons; unpacking is counted and cancellable.
    #[test]
    fn t949_download_progress_tells_the_whole_state() {
        let dir = std::env::temp_dir().join(format!("kt-t949-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bytes = make_archive(&dir.join("ffmpeg-mini.7z"));
        let never = || false;
        let src = |urls: Vec<String>| DownloadSource {
            urls,
            sha256: sha(&bytes),
            version: "9.0.2".into(),
            size: Some(bytes.len() as u64),
            archive: "ffmpeg-mini.7z".into(),
        };

        // 1) the first mirror announces another size: skipped BEFORE the body, the second installs
        let mut longer = bytes.clone();
        longer.extend_from_slice(&[0u8; 10]);
        let (bad, good) = (serve(longer.clone(), 0, false), serve(bytes.clone(), 0, false));
        let steps = std::sync::Mutex::new(Vec::new());
        let root = dir.join("one");
        let got = download_and_install(&src(vec![bad.clone(), good.clone()]), &root, &never, &|s| {
            steps.lock().unwrap().push(s)
        })
        .expect("the second mirror installs");
        assert_eq!(got.folder, root.join("9.0.2"));
        assert_eq!((got.sha256.as_str(), got.archive.as_str()), (sha(&bytes).as_str(), "ffmpeg-mini.7z"));
        let steps = steps.into_inner().unwrap();
        assert!(
            !steps.iter().any(|s| s.mirror == 1 && s.phase == Phase::Receiving),
            "the wrong-size mirror's body was read"
        );
        let last = steps.last().unwrap();
        assert_eq!((last.mirror, last.mirrors, last.url.as_str()), (2, 2, good.as_str()));
        assert_eq!(last.attempts.len(), 1, "{:?}", last.attempts);
        assert_eq!(last.attempts[0].url, bad);
        let want = format!("announced {} bytes, expected {}", longer.len(), bytes.len());
        assert_eq!(last.attempts[0].error, want);
        // the unpacking is counted: avcodec, avutil and the licence, one by one
        let unpack: Vec<(usize, usize)> =
            steps.iter().filter(|s| s.phase == Phase::Unpacking).map(|s| (s.unpacked, s.to_unpack)).collect();
        assert_eq!(unpack.last(), Some(&(3, 3)), "{unpack:?}");
        assert!(unpack.contains(&(0, 3)) && unpack.contains(&(1, 3)), "{unpack:?}");

        // 2) a 404 and a broken connection: both listed with their reasons, nothing installed
        let (missing, broken) = (serve_status("404 Not Found"), serve(bytes.clone(), bytes.len() / 2, false));
        let last = std::sync::Mutex::new(DownloadProgress::default());
        let root = dir.join("two");
        let err = download_and_install(&src(vec![missing.clone(), broken.clone()]), &root, &never, &|s| {
            *last.lock().unwrap() = s
        })
        .expect_err("both mirrors fail");
        let last = last.into_inner().unwrap();
        assert_eq!(last.attempts.iter().map(|a| a.url.clone()).collect::<Vec<_>>(), [missing.clone(), broken]);
        assert!(last.attempts[0].error.contains("404"), "{:?}", last.attempts[0]);
        assert!(err.contains(&missing) && err.lines().count() == 2, "{err}");
        assert!(entries(&root).is_empty(), "nothing left: {:?}", entries(&root));

        // 3) a cancel during unpacking leaves nothing either
        let flag = AtomicBool::new(false);
        let root = dir.join("three");
        let err = download_and_install(&src(vec![serve(bytes.clone(), 0, false)]), &root, &|| {
            flag.load(Ordering::Relaxed)
        }, &|s| {
            if s.phase == Phase::Unpacking {
                flag.store(true, Ordering::Relaxed);
            }
        })
        .expect_err("cancelled while unpacking");
        assert_eq!(err, "cancelled");
        assert!(entries(&root).is_empty(), "nothing left: {:?}", entries(&root));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The child of t4803 is this test again, with `KT_T4803_HOLDER`: it holds the lock file it is named and says
    /// so, then stands until its parent's pipe closes — the parent's end is the life of that download.
    const HOLDER: &str = "KT_T4803_HOLDER";
    const HOLDER_LOCK: &str = "KT_T4803_HOLDER_LOCK";

    fn hold_the_lock() {
        let path = std::env::var_os(HOLDER_LOCK).expect("the lock file's path");
        let f = std::fs::OpenOptions::new().read(true).write(true).open(path).expect("the lock file");
        f.try_lock().expect("the lock is free: the parent took it");
        println!("locked");
        let mut all = Vec::new();
        let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut all);
    }

    /// t4803 (ffmpeg-download-keep-first, found-defects 1250 — the owner lock of 1044 reused for a download):
    /// another copy's download that still lives keeps its files whatever their age; a killed one's are taken with
    /// its lock file; a just-started one's stay; this process's own are never taken; what an earlier Kinetren left,
    /// without a lock file, goes by its own age as before. The other copy is this test in a child process. Red on the
    /// code before: the held attempt's archive went at the first sweep.
    #[test]
    fn t4803_a_live_download_keeps_its_files_whatever_their_age() {
        if std::env::var_os(HOLDER).is_some() {
            hold_the_lock();
            return;
        }
        let dir = std::env::temp_dir().join(format!("kt-t4803-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("ffmpeg");
        std::fs::create_dir_all(&root).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * STALE_AFTER.as_secs());
        let aged = |p: &std::path::Path| {
            std::fs::File::options().write(true).open(p).unwrap().set_modified(old).unwrap();
        };
        // the other copy's attempt: three files, untouched for half an hour
        let other = (std::process::id() + 1_000_000).to_string();
        let (archive, partial, lock) = (
            root.join(format!(".download-{other}.7z")),
            root.join(format!(".partial-{other}")),
            root.join(format!(".download-{other}.lock")),
        );
        std::fs::write(&archive, b"half an archive").unwrap();
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(partial.join("avcodec-63.dll"), b"half").unwrap();
        std::fs::write(&lock, b"").unwrap();
        aged(&archive);
        aged(&lock);

        // 1. the copy still downloads (it has stood still for half an hour): its lock is held, its files stay
        let name = {
            fn here() {}
            let full = std::any::type_name_of_val(&here);
            full.split_once("::").map_or(full, |(_, n)| n).trim_end_matches("::here").to_string()
        };
        // no dot in the name: the live coverage guard reads a literal of the form `word.word` as a place of the program
        let log = dir.join("holder_said");
        let said = std::fs::File::create(&log).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().expect("the test binary"))
            .args(["--exact", &name, "--nocapture"])
            .env(HOLDER, "1")
            .env(HOLDER_LOCK, &lock)
            .stdin(std::process::Stdio::piped())
            .stdout(said.try_clone().expect("the child's log"))
            .stderr(said)
            .spawn()
            .expect("the second copy runs");
        let deadline = kt_time::test_deadline();
        while !std::fs::read_to_string(&log).is_ok_and(|t| t.contains("locked")) {
            assert!(
                child.try_wait().expect("the second copy").is_none(),
                "the second copy ended before it held the lock: {}",
                std::fs::read_to_string(&log).unwrap_or_default()
            );
            assert!(std::time::Instant::now() < deadline, "the second copy never said it holds the lock");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        remove_stale(&root);
        let left = entries(&root);
        assert!(
            [&archive, &partial, &lock].iter().all(|p| p.exists()),
            "a live download's files were taken while its lock was held: {left:?}"
        );

        // 2. the copy is gone: its lock is free, its three files go together
        drop(child.stdin.take());
        loop {
            match child.try_wait().expect("the second copy") {
                Some(status) => {
                    assert!(status.success(), "the second copy: {status}");
                    break;
                }
                None => {
                    assert!(std::time::Instant::now() < deadline, "the second copy did not end");
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        }
        remove_stale(&root);
        assert!(entries(&root).is_empty(), "a killed download's files stayed: {:?}", entries(&root));

        // 3. a copy whose attempt began a moment ago (its lock file is fresh: it was made before the first
        //    byte, and nothing of a live download touches it): nothing of it goes, lock free or not
        std::fs::write(&archive, b"").unwrap();
        std::fs::create_dir_all(&partial).unwrap();
        std::fs::write(&lock, b"").unwrap();
        remove_stale(&root);
        assert_eq!(entries(&root).len(), 3, "a download that just began lost its files: {:?}", entries(&root));

        // 4. this process's own files are never another's to take, old or not
        let me = std::process::id().to_string();
        let mine = [
            root.join(format!(".download-{me}.7z")),
            root.join(format!(".partial-{me}")),
            root.join(format!(".download-{me}.lock")),
        ];
        std::fs::write(&mine[0], b"").unwrap();
        std::fs::create_dir_all(&mine[1]).unwrap();
        std::fs::write(&mine[2], b"").unwrap();
        aged(&mine[0]);
        aged(&mine[2]);
        remove_stale(&root);
        assert!(mine.iter().all(|p| p.exists()), "this process's own files were taken: {:?}", entries(&root));

        // 5. what an earlier Kinetren left has no lock file: its own age decides, as before
        let (earlier, recent) = (root.join(".download-111111.7z"), root.join(".download-222222.7z"));
        std::fs::write(&earlier, b"").unwrap();
        std::fs::write(&recent, b"").unwrap();
        aged(&earlier);
        remove_stale(&root);
        assert!(!earlier.exists() && recent.exists(), "a leftover without a lock file: {:?}", entries(&root));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// windows-build task 5.2: the real pinned archive (cached by `scripts/fetch-ffmpeg-win.sh`)
    /// extracts to the same DLL bytes as 7-Zip. Skipped without the cache.
    #[test]
    fn pinned_archive_extracts_like_7zip() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/ffmpeg-win");
        let archive = base.join(PINNED_ARCHIVE);
        let by_7z = base.join(PINNED_VERSION);
        if !archive.exists() || !by_7z.join("avcodec-63.dll").exists() {
            eprintln!("skipped: no cached pinned archive (scripts/fetch-ffmpeg-win.sh)");
            return;
        }
        let out = std::env::temp_dir().join(format!("kt-pinned-{}", std::process::id()));
        extract_dlls(&archive, &out, &|| false, &mut |_, _| {}).expect("extracts");
        assert_eq!(entries(&out), entries(&by_7z));
        for f in entries(&out) {
            assert!(std::fs::read(out.join(&f)).unwrap() == std::fs::read(by_7z.join(&f)).unwrap(), "{f} differs");
        }
        let _ = std::fs::remove_dir_all(&out);
    }
}
