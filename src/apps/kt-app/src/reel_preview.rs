//! Preview of a NESTED REEL: frames and envelope (R.56, item 452).
//!
//! **Owner's claim, verbatim:** “there are no previews for compositions for some reason” —
//! and, to be precise, “there is no preview on the timeline as for ordinary events - frames and
//! audio peaks.”
//!
//! Before R.56, an event-attachment on the timeline had a mini-map instead of
//! a filmstrip, and its audio half drew NOTHING: peaks are looked up by
//! the FILE's `MediaId`, while the reel has no `MediaRef` on purpose (item 378) — give it
//! a path, and the watchdog would paint it offline, and the index service would start
//! building peaks with ffmpeg. This was recorded as “a reel has no filmstrip and
//! cannot have one”, but only ONE solution was impossible — a thumbnail by
//! file. The reel has another option: its content can be RENDERED by the same
//! composition code as everything else (invariant 7).
//!
//! **Shape: a SERVICE modeled on `analysis`**, not a task: queue, dedup,
//! negative cache, one job at a time.
//!
//! **Key — (reel, `content_hash`)**, not a path. The reel's edit hash already
//! is computed by the engine (`kt_engine::content_hash`), and it also invalidates:
//! an edit inside the reel changes the hash, and the old strip simply stops
//! being requested. In memory — LRU by this key.
//!
//! **Disk tier — in the project's cache folder, `reels/` (R.58, item 463).**
//! Owner's claim: “Composition previews on the timeline, it seems, are not
//! cached, and every project open rebuilds them anew.” The R.56 note “not in the
//! sidecar — it is keyed by file identity” was a property of the
//! `ensure_media` API: a preview is keyed by CONTENT — (reel, edit, media fingerprint). The edit
//! does not see a file swap (`content_hash` hashes events, not source
//! bytes), so the third part of the key is `media_fingerprint`: path,
//! size and mtime of each file in the reel's tree. It is computed ON THE TASK THREAD
//! (where the folder is opened too); the UI thread touches neither `fs::metadata` nor the folder
//! (invariants 8/12). A hit — the strip and peaks come from disk without
//! a single decode; a miss — render and write. An error of the folder —
//! a cache error: the preview still arrives.
//!
//! **Invariant 5 is respected by the shape of the offline path:** its own short-lived
//! sources, not shared with anyone; the job is finite and cancelable; and no one
//! waits for real time. **Invariant 8 — drawing only POSTS A REQUEST
//! by key**, and the key depends on neither zoom nor scrolling.
//!
//! **A pause is mandatory, not merely desirable:** the reel's audio is rendered offline and
//! on a long reel it takes seconds of CPU; if it ran during playback it would take
//! that time from real time (invariant 6).

use eframe::egui;
use kt_media::Quality;
use kt_model::{MediaId, Project};
use kt_time::Tick;
use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// The frame size of the strip is the same as for an ordinary thumbnail: they are drawn side by side
/// by one piece of code.
pub const REEL_THUMB_W: u32 = crate::thumbs::THUMB_W;
pub const REEL_THUMB_H: u32 = crate::thumbs::THUMB_H;

/// Frame cap per reel. This is not a “memory budget” but a promise about cost: for
/// an hour-long reel the step simply becomes larger, and the job stays finite.
pub const MAX_FRAMES_PER_REEL: usize = 48;

/// How many reels we keep ready (LRU). A 320×180 RGBA frame is 230 KiB. Only what no event of the
/// current view shows counts against it: a preview an event is waiting for is never evicted, or
/// the seventh release sends the service round in a circle on a pause (idle-cpu, t1830).
pub const MAX_REELS_READY: usize = 6;

/// Negative cache cap (overflow means a full clear, as with thumbnails).
pub const MAX_FAILED: usize = 64;

/// Where the ready preview came from: computed, or read from the sidecar.
/// The service counts real renders by this — test t640 requires zero on the second
/// project open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReelOrigin {
    Rendered,
    Disk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReelKey {
    pub seq: MediaId,
    /// Edit of the reel content (`kt_engine::content_hash`).
    pub hash: u64,
}

/// Reel frames by the reel's OWN time: `frames[i]` is the moment `i * step`.
#[derive(Debug, Clone)]
pub struct ReelStrip {
    pub step: i64,
    pub frames: Vec<Option<Arc<egui::ColorImage>>>,
    /// The end of the reel content at render time. Drawing does NOT use it ON PURPOSE:
    /// a frame past the end must not be blanked — an instance's window can be longer
    /// than the content, and there the last frame is drawn, as for a file (t600).
    /// The field is stored because the disk tier writes and reads it
    /// (`reel_strip.end_ticks`, R.58 item 463): it shows the length the strip was
    /// computed for.
    #[allow(dead_code)]
    pub end: Tick,
}

impl ReelStrip {
    /// The frame at reel time `t` is the nearest one to the LEFT, as for a file's filmstrip.
    pub fn at(&self, t: i64) -> Option<&Arc<egui::ColorImage>> {
        if self.step <= 0 {
            return None;
        }
        let i = (t.max(0) / self.step) as usize;
        self.frames.get(i)?.as_ref()
    }

    /// Frame index — the texture is keyed by it too.
    pub fn index(&self, t: i64) -> usize {
        if self.step <= 0 { 0 } else { (t.max(0) / self.step) as usize }
    }
}

/// Ready reel preview. Peaks arrive LATER than frames: frames are cheap and visible
/// immediately, while the reel's audio is computed by offline rendering and takes seconds on a long reel.
/// Until then the waveform is honestly empty, not made up.
#[derive(Debug, Clone, Default)]
pub struct ReelPreview {
    pub strip: Option<ReelStrip>,
    pub peaks: Option<crate::util::Peaks>,
}

/// What the task sends along the way: first frames, then the result.
pub type ReelPartial = ReelStrip;

/// Task result: the peaks and where they came from.
pub type ReelDone = Result<(crate::util::Peaks, ReelOrigin), String>;

/// Cancelling a task is NOT a failure: the service distinguishes this from a render error
/// and does not put it into the negative cache (R.67).
pub const CANCELLED: &str = "cancelled";

type Job = crate::bg::BgJob<ReelPartial, ReelDone>;

/// Reel preview service.
#[derive(Default)]
pub struct ReelPreviews {
    running: Option<(ReelKey, Job)>,
    queue: VecDeque<(ReelKey, Box<ReelBody>)>,
    /// Ready + a last-access mark: `get` is called from drawing via `&self`, so the LRU is kept via
    /// `Cell`, not via `&mut`.
    ready: HashMap<ReelKey, (Arc<ReelPreview>, Cell<u64>)>,
    clock: Cell<u64>,
    failed: HashMap<ReelKey, String>,
    /// How many previews were ACTUALLY rendered (not taken from disk).
    renders: usize,
    /// What the current view shows: each live key and its row in the sidecar (`set_live`).
    live: HashMap<ReelKey, i64>,
    /// Every row the document still uses, for `prune_reels`.
    keep_rows: Arc<Vec<i64>>,
    /// The project file, which names its reels' versions in the folder it shares.
    project: Option<std::path::PathBuf>,
}

type ReelBody = dyn FnOnce(crate::bg::BgCtl, crate::bg::BgSend<ReelPartial>) -> ReelDone + Send;

/// The reel strips' lane (one-scheduler): class `Visible`, paused while playing or exporting by
/// the scheduler's votes; one job at a time.
pub fn lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("reel-preview", kt_time::sched::Class::Visible))
}

impl ReelPreviews {
    /// Strip step: the smallest rung of the thumbnail ladder at which the frame count
    /// does not exceed the cap. The ladder is the same as the file's filmstrip ladder — so the keys
    /// sit in the same places.
    pub fn strip_step(len: Tick) -> i64 {
        let n = MAX_FRAMES_PER_REEL as i64;
        *crate::thumbs::THUMB_STEP_LADDER
            .iter()
            .find(|&&s| len.0 <= s * n)
            .unwrap_or(crate::thumbs::THUMB_STEP_LADDER.last().unwrap())
    }

    fn touch(&self, stamp: &Cell<u64>) {
        let c = self.clock.get() + 1;
        self.clock.set(c);
        stamp.set(c);
    }

    /// Ready preview; access refreshes the LRU entry.
    pub fn get(&self, key: &ReelKey) -> Option<Arc<ReelPreview>> {
        let (e, stamp) = self.ready.get(key)?;
        self.touch(stamp);
        Some(e.clone())
    }

    pub fn peaks(&self, key: &ReelKey) -> Option<&crate::util::Peaks> {
        let (e, stamp) = self.ready.get(key)?;
        self.touch(stamp);
        e.peaks.as_ref()
    }

    /// Number of real renders over the service's lifetime (disk hits
    /// are not counted).
    pub fn renders(&self) -> usize {
        self.renders
    }

    #[cfg(test)]
    pub fn ready_keys(&self) -> Vec<ReelKey> {
        self.ready.keys().copied().collect()
    }

    #[cfg(test)]
    pub fn failed_len(&self) -> usize {
        self.failed.len()
    }

    pub fn failure(&self, key: &ReelKey) -> Option<&str> {
        self.failed.get(key).map(|s| s.as_str())
    }

    pub fn is_running(&self) -> bool {
        self.running.as_ref().is_some_and(|(_, j)| j.is_running())
    }

    pub fn pending(&self) -> usize {
        self.queue.len() + usize::from(self.running.is_some())
    }

    /// What the current view shows, from `KtApp::reel_keys`: a key here is never evicted.
    /// `keep_rows` — the sidecar rows of the whole document.
    pub fn set_live(&mut self, live: HashMap<ReelKey, i64>, keep_rows: Arc<Vec<i64>>) {
        self.live = live;
        self.keep_rows = keep_rows;
    }

    /// The project file the next requests are of (`None` — an untitled one).
    pub fn set_project(&mut self, project: Option<std::path::PathBuf>) {
        self.project = project;
    }

    /// Does this key still need a job? Asked per frame, BEFORE a request has to clone the
    /// document for its body: a reel being rendered or a reel that failed answers here, for free.
    pub fn wants(&self, key: &ReelKey) -> bool {
        !(self.ready.get(key).is_some_and(|(e, _)| e.peaks.is_some())
            || self.failed.contains_key(key)
            || self.running.as_ref().is_some_and(|(k, _)| k == key)
            || self.queue.iter().any(|(k, _)| k == key))
    }

    /// Reel request. Returns `false` if there is nothing to do: already
    /// ready, already being computed, already queued, or already failed.
    ///
    /// It is called FROM DRAWING, so it must be cheap and idempotent:
    /// the key depends on neither zoom nor scrolling (invariant 8).
    pub fn request(
        &mut self,
        key: ReelKey,
        project: Project,
        index_db: Option<std::path::PathBuf>,
        base: Option<std::path::PathBuf>,
    ) -> bool {
        // A FULL entry (frames AND envelope) — nothing to do; a strip without
        // peaks (the job was cancelled at the audio stage, R.67) is SKIPPED by the request;
        // otherwise the envelope would not appear until the next edit of the reel
        if !self.wants(&key) {
            return false;
        }
        let row = self.live.get(&key).copied().unwrap_or(key.seq.0 as i64);
        let keep_rows = self.keep_rows.clone();
        let file = self.project.clone();
        let body = move |ctl: crate::bg::BgCtl, send: crate::bg::BgSend<ReelPartial>| {
            let disk = ReelRow { row, keep: &keep_rows, project: file.as_deref() };
            render_reel_preview(ctl, send, key, &project, base.as_deref(), index_db.as_deref(), disk)
        };
        self.queue.push_back((key, Box::new(body)));
        true
    }

    /// An edit inside the reel: old editions are no longer needed, and unfinished
    /// work on them even less so. The reel's negative cache is cleared ENTIRELY:
    /// invalidation is the only reason to try again (t69 for thumbnails).
    ///
    /// `keep` — the LIVE editions of this reel, not just one (R.59, stage 3):
    /// with overrides, one reel has as many editions as there are differing instances,
    /// and “keep one” would mean that two
    /// cuts would forever throw out each other's work.
    pub fn invalidate_seq(&mut self, seq: MediaId, keep: &std::collections::HashSet<u64>) {
        let stale = |k: &ReelKey| k.seq == seq && !keep.contains(&k.hash);
        self.ready.retain(|k, _| !stale(k));
        self.failed.retain(|k, _| k.seq != seq);
        self.queue.retain(|(k, _)| !stale(k));
        if let Some((k, j)) = &self.running
            && stale(k)
        {
            j.cancel();
            self.running = None;
        }
    }

    pub fn cancel_all(&mut self) {
        if let Some((_, j)) = &self.running {
            j.cancel();
        }
        self.queue.clear();
        self.running = None;
    }

    /// Advance the service: take the ready result, start the next one. `true` means something
    /// changed (a reason to redraw).
    pub fn poll(&mut self) -> bool {
        let mut any = false;
        // take EVERYTHING from the job and release the borrow: putting it into the cache is already
        // work with `self`
        let taken = self.running.as_mut().map(|(key, job)| {
            let changed = job.poll();
            (*key, changed, job.progress.take(), job.done.take())
        });
        if let Some((key, changed, strip, done)) = taken {
            any |= changed;
            if let Some(strip) = strip {
                let mut e = self.get(&key).map(|a| (*a).clone()).unwrap_or_default();
                e.strip = Some(strip);
                self.put(key, e);
            }
            if let Some(done) = done {
                self.finish(key, done);
                self.running = None;
                any = true;
            } else if self.running.as_ref().is_some_and(|(_, j)| !j.is_running()) {
                // ended without a result (it panicked): the next one may start
                self.running = None;
                any = true;
            }
        }
        // one job at a time: offline reel rendering decodes files, and three
        // at once would take the disk away from playback.
        if self.running.is_none()
            && let Some((key, body)) = self.queue.pop_front()
        {
            kt_time::work::bump(kt_time::work::Work::ReelJob);
            // paused for the time of playback and rendering by the scheduler's votes: real time
            // matters more than the picture on the strip (invariant 6)
            let job = crate::bg::BgJob::on_lane(lane(), body);
            self.running = Some((key, job));
            any = true;
        }
        any
    }

    /// Put the ready result; over the cap, the reel that has gone longest without access is evicted
    /// (honest LRU, not an insertion queue).
    /// The task result as `poll` sees it (for test t795: a real background task
    /// cannot be cancelled precisely in the harness).
    #[cfg(test)]
    pub(crate) fn note_done_for_test(&mut self, key: ReelKey, done: ReelDone) {
        // the task has finished: it has already left the queue
        self.queue.retain(|(k, _)| *k != key);
        self.finish(key, done);
    }

    /// Ready (or half-ready) record — for test t795.
    #[cfg(test)]
    pub(crate) fn put_for_test(
        &mut self,
        key: ReelKey,
        strip: Option<ReelStrip>,
        peaks: Option<crate::util::Peaks>,
    ) {
        self.queue.retain(|(k, _)| *k != key);
        self.put(key, ReelPreview { strip, peaks });
    }

    /// Task result — ONE place (it is also called by test t795).
    ///
    /// CANCEL is not a failure (R.67): the task was cancelled by a pause, an edit or
    /// closing, and retrying it is legitimate. Only a render ERROR goes into the
    /// negative cache — otherwise the key would stay “failed” until the next
    /// edit of the reel, and the envelope would never appear.
    fn finish(&mut self, key: ReelKey, done: ReelDone) {
        match done {
            Ok((peaks, origin)) => {
                let mut e = self.get(&key).map(|a| (*a).clone()).unwrap_or_default();
                e.peaks = Some(peaks);
                self.put(key, e);
                if origin == ReelOrigin::Rendered {
                    self.renders += 1;
                }
            }
            Err(e) if e == CANCELLED => {}
            Err(e) => {
                if self.failed.len() >= MAX_FAILED {
                    self.failed.clear();
                }
                self.failed.insert(key, e);
            }
        }
    }

    pub(crate) fn put(&mut self, key: ReelKey, e: ReelPreview) {
        let stamp = Cell::new(0);
        self.touch(&stamp);
        self.ready.insert(key, (Arc::new(e), stamp));
        let live = self.ready.keys().filter(|k| self.live.contains_key(k)).count();
        while self.ready.len() - live > MAX_REELS_READY.saturating_sub(live) {
            let oldest = self
                .ready
                .iter()
                .filter(|(k, _)| !self.live.contains_key(k))
                .min_by_key(|(_, (_, s))| s.get())
                .map(|(k, _)| *k);
            let Some(oldest) = oldest else { break };
            self.ready.remove(&oldest);
        }
    }
}

/// The sidecar row of a release of a reel. An instance without overrides is the reel's own row. A
/// set of overrides has a row of its own: one row per reel let the releases overwrite each other,
/// and all but the last rendered again on every opening (idle-cpu, t1831). The row depends on the
/// set and not on the reel's content, so an edit inside the reel replaces it.
pub fn reel_row(seq: MediaId, overrides: &[kt_model::Override]) -> i64 {
    if overrides.is_empty() {
        return seq.0 as i64;
    }
    let h = xxhash_rust::xxh3::xxh3_64(format!("{} {overrides:?}", seq.0).as_bytes());
    -((h >> 1) as i64) - 1
}

/// Where a job's preview lives in the cache folder, and what its project keeps there.
pub struct ReelRow<'a> {
    pub row: i64,
    pub keep: &'a [i64],
    /// The project file (`None` — an untitled one).
    pub project: Option<&'a std::path::Path>,
}

/// Media the reel reads — including the reels nested within it.
fn used_media(p: &Project) -> Vec<MediaId> {
    let mut out: Vec<MediaId> = p
        .clips
        .iter()
        .map(|c| c.media)
        .chain(p.sequences.iter().flat_map(|s| s.clips.iter().map(|c| c.media)))
        .collect();
    out.sort_unstable();
    out.dedup();
    out.retain(|m| p.media.iter().any(|r| r.id == *m));
    out
}

/// Fingerprint of the reel tree's MEDIA (R.58): for each file — path, size and
/// mtime; for a pseudo-path — just a string. The reel's edit (`content_hash`)
/// does not see a file swap, and without this number a swapped source would show
/// the strip from before. One `fs::metadata` per media — called from the task
/// thread, not from the UI (invariant 8).
pub fn media_fingerprint(p: &Project, base: Option<&std::path::Path>) -> u64 {
    use xxhash_rust::xxh3::Xxh3;
    let mut h = Xxh3::new();
    for m in used_media(p) {
        let Some(r) = p.media.iter().find(|r| r.id == m) else { continue };
        let path = crate::util::resolve_media_path(base, &r.path);
        h.update(&m.0.to_le_bytes());
        h.update(path.as_bytes());
        h.update(&[0]);
        if kt_model::is_pseudo_path(&path) {
            continue;
        }
        match std::fs::metadata(&path) {
            Ok(md) => {
                let ns = md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos() as i64)
                    .unwrap_or(0);
                h.update(&md.len().to_le_bytes());
                h.update(&ns.to_le_bytes());
            }
            Err(_) => h.update(b"missing"),
        }
    }
    // a title's frame is also the face its family came to here (found-defects 837): a strip drawn with the
    // substitute is not the one of the font installed since. The vendored face adds nothing
    for clips in std::iter::once(&p.clips).chain(p.sequences.iter().map(|s| &s.clips)) {
        for c in clips {
            if let Some(kt_model::GeneratorKind::Text { family, bold, .. }) = &c.r#gen {
                match kt_text::face_key(family, *bold) {
                    0 => {}
                    key => h.update(&key.to_le_bytes()),
                }
            }
        }
    }
    h.digest()
}

/// The version of what a strip row holds (gpu-leftovers D6, found-defects 524): builds between
/// catch-up-shows-loading D6 and t2455's fix wrote rows whose generator cells were empty, and the key
/// (reel, edit, media) never moves for them. A row written under another version is a miss, rendered
/// again once. Move it whenever what a strip's cell holds changes for the same edit and media.
/// 3: the decode converts with the source's own colour matrix (source-colour-matrix). 4: the last columns of
/// a decoded picture (found-defects 4). 5: HDR and wide-gamut media mapped into SDR (hdr-sources-to-sdr).
pub const STRIP_ROW_VERSION: u64 = 5;

/// The third part of a strip row's key: the media fingerprint and the row version.
pub fn strip_key(p: &Project, base: Option<&std::path::Path>) -> u64 {
    if STRIP_ROW_VERSION == 1 {
        return media_fingerprint(p, base);
    }
    media_fingerprint(p, base) ^ STRIP_ROW_VERSION.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// A write error to the sidecar is a CACHE error: the preview still arrives, and the
/// log gets one line, not one line per reel.
fn warn_db_once(what: &str, e: &dyn std::fmt::Display) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        eprintln!("reel preview: sidecar {what} failed: {e}");
    }
}

/// Job body: FRAMES first (cheap and visible at once), then the envelope.
///
/// Its own short-lived sources — exactly the three conditions of invariant 5: not
/// shared with anyone, no promised pace, the job is finite and cancelable.
///
/// Disk tier (R.58): before any decode the sidecar is asked by key
/// (reel, edit, media fingerprint); a hit returns the strip and peaks from
/// disk, a miss renders and stores the result in one transaction. Frames in both
/// cases pass through the JPEG sidecar quality — display does not depend on
/// where the frame came from.
pub fn render_reel_preview(
    ctl: crate::bg::BgCtl,
    send: crate::bg::BgSend<ReelPartial>,
    key: ReelKey,
    p: &Project,
    base: Option<&std::path::Path>,
    index_db: Option<&std::path::Path>,
    disk: ReelRow<'_>,
) -> ReelDone {
    let seq_row = disk.row;
    let fp = strip_key(p, base);
    // an opening that fails is a cache miss (the reel renders anew) — but not a SILENT one:
    // a lost disk tier must be visible in the log (t640/t795 under load showed a re-render
    // with no word on why)
    let mut db = index_db.and_then(|d| match kt_media::index::ReelStore::open(d, disk.project) {
        Ok(db) => Some(db),
        Err(e) => {
            warn_db_once("open", &e);
            None
        }
    });
    // frames have already come from disk — we skip this stage, computing only the peaks
    let mut disk_frames = false;
    if let Some(db) = &db {
        match db.reel_preview(seq_row, key.hash, fp) {
            Ok(Some(row)) => {
                let frames = row
                    .frames
                    .iter()
                    .map(|j| j.as_deref().and_then(crate::thumbs::decode_thumb_jpeg).map(Arc::new))
                    .collect();
                let (step_disk, end_disk, has_peaks) = (row.step, row.end_ticks, row.has_peaks);
                send.send(ReelStrip { step: step_disk, frames, end: Tick(end_disk) });
                if has_peaks {
                    return Ok((crate::util::pyramid_to_peaks(row.peaks), ReelOrigin::Disk));
                }
                // FRAMES are on disk, PEAKS are not yet (the job was cancelled at the
                // audio stage): the frames have already been delivered, and we finish the envelope
                // here — there will be no second render of the frames.
                disk_frames = true;
            }
            Ok(None) => {}
            Err(e) => warn_db_once("read", &e),
        }
    }

    // sources are opened TWICE — once per pass: video and audio
    // read them differently, and sharing one source between passes would mean
    // sharing the read position too (invariant 5: exactly one owner).
    let open = || -> Vec<(MediaId, Box<dyn kt_media::MediaSource>)> {
        used_media(p)
            .into_iter()
            .filter_map(|m| {
                let r = p.media.iter().find(|r| r.id == m)?;
                let path = crate::util::resolve_media_path(base, &r.path);
                // a missing file is its placeholder, as in the editor: the frame is the one the
                // preview shows, and complete (catch-up-shows-loading D6)
                Some((m, crate::util::open_source_or_placeholder(&path, index_db, &crate::util::media_label(&path), crate::util::Purpose::Preview).0))
            })
            .collect()
    };

    let end = kt_engine::export::project_range(p);
    let step = ReelPreviews::strip_step(end);
    let q = Quality { width: REEL_THUMB_W, height: REEL_THUMB_H };

    // --- frames -------------------------------------------------------
    let mut facts = kt_engine::video::SourceFacts::default();
    let mut src: HashMap<MediaId, Box<dyn kt_media::MediaSource>> = HashMap::new();
    for (m, s) in open() {
        facts.observe(m, s.info());
        src.insert(m, s);
    }
    // the generators' per-event sources, as the poster raises them (not in `open`: the audio pass
    // opens them itself). Without them a cell a generator shows was incomplete, and since only a
    // complete composite is kept (catch-up-shows-loading D6) it stayed empty (class-walk-revision)
    for (addr, state) in kt_engine::gen_sources(p) {
        let s = kt_media::factory::open_gen(&state);
        facts.observe(addr, s.info());
        src.insert(addr, s);
    }
    let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig {
        max_audio_bytes: 1,
        max_video_bytes: 64 << 20,
    }));
    let mut video = offline_renderer(p, &facts);
    kt_engine::export::adopt_sources(&cache, &mut video, src.iter().map(|(m, s)| (*m, s.as_ref())));
    let n = ((end.0 + step - 1) / step).max(1) as usize;
    let mut frames: Vec<Option<Arc<egui::ColorImage>>> = vec![None; n.min(MAX_FRAMES_PER_REEL)];
    let mut jpegs: Vec<Option<Vec<u8>>> = vec![None; frames.len()];
    let mut buf = Vec::new();
    for i in 0..frames.len() {
        // frames have already been delivered from disk — we compute only the envelope (R.67)
        if disk_frames {
            break;
        }
        if ctl.should_stop() {
            return Err(CANCELLED.into());
        }
        let t = video.grid.align_floor(Tick(i as i64 * step));
        compose_offline_frame(&ctl, &mut video, &mut src, &cache, t, q, &mut buf);
        if buf.len() == (q.width * q.height * 4) as usize
            && let Some(j) = crate::thumbs::encode_thumb_jpeg(q.width, q.height, buf.clone())
        {
            frames[i] = crate::thumbs::decode_thumb_jpeg(&j).map(Arc::new);
            jpegs[i] = Some(j);
        }
    }
    // frames go out IMMEDIATELY: audio takes longer, and there is no point waiting for it
    // (they were already delivered from disk above — we do not hit the screen with an empty strip a second time)
    if !disk_frames {
        send.send(ReelStrip { step, frames, end });
    }
    drop(src);

    // ...and IMMEDIATELY to disk (R.67): a strip that has reached the screen must
    // survive to disk even if the audio stage is cancelled. Previously the write went
    // as one piece and only after the peaks — a cancelled task left nothing behind,
    // and the reel was re-rendered on every project open.
    if let Some(db) = db.as_mut()
        && !disk_frames
    {
        let refs: Vec<Option<&[u8]>> = jpegs.iter().map(|j| j.as_deref()).collect();
        if let Err(e) = db.put_reel_frames(seq_row, key.hash, fp, step, end.0, &refs) {
            warn_db_once("write frames", &e);
        } else {
            let keep: Vec<i64> = std::iter::once(seq_row)
                .chain(p.sequences.iter().map(|s| s.id.0 as i64))
                .chain(disk.keep.iter().copied())
                .collect();
            if let Err(e) = db.prune_reels(&keep) {
                warn_db_once("prune", &e);
            }
        }
    }

    // --- envelope ---------------------------------------------------
    if ctl.should_stop() {
        return Err(CANCELLED.into());
    }
    let pyramid = reel_envelope(&ctl, p, open(), |_| {})?;

    // --- ENVELOPE to disk --------------------------------------------
    // In its own transaction, to the row with the same key: the frames are already there.
    if let Some(db) = db.as_mut()
        && let Err(e) = db.put_reel_peaks(seq_row, key.hash, fp, &pyramid)
    {
        warn_db_once("write peaks", &e);
    }
    Ok((crate::util::pyramid_to_peaks(pyramid), ReelOrigin::Rendered))
}

/// The reel's envelope: an offline audio render of the whole reel into a peak pyramid. Per chunk it
/// asks `should_stop`, so a player that starts playing pauses it as it pauses the frames (one-scheduler's
/// vote; it ran to its end on a pool worker before, class-walk-revision); `chunk` sees each chunk's
/// frame count after that wait.
pub(crate) fn reel_envelope(
    ctl: &crate::bg::BgCtl,
    p: &Project,
    sources: Vec<(MediaId, Box<dyn kt_media::MediaSource>)>,
    mut chunk: impl FnMut(u64),
) -> Result<kt_media::index::PeakPyramid, String> {
    let mut acc = kt_media::index::PeakAcc::default();
    let cancel = ctl.cancel_flag().clone();
    kt_engine::export::render_raw_audio_range(
        p,
        sources,
        None,
        None,
        &cancel,
        |n| {
            let _ = ctl.should_stop();
            chunk(n);
        },
        |c| {
            acc.push(c);
            Ok(())
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(acc.finish())
}

/// The renderer of an offline frame job (the reel strip, the poster): its stream stages keep their
/// history in a memo of their own, as an export's do (stream-memo-budget, found-defects 519) — the
/// preview's is sized for the player's loop and does not count them, so they evicted its history.
pub(crate) fn offline_renderer(p: &Project, facts: &kt_engine::video::SourceFacts) -> kt_engine::VideoRenderer {
    let mut video = kt_engine::VideoRenderer::new_with_facts(p, facts);
    video.set_stream_memo(Arc::new(kt_plugin_api::stream::StreamMemo::new(kt_engine::export::EXPORT_STREAM_MEMO_BYTES)));
    video
}

/// Run `run`, an offline job's stream pre-roll, under a stop check that answers its cancel AND its
/// hold (found-defects 514): a held job's stages stop between history positions, keeping what they
/// computed, the job waits out the vote here — between the pre-roll's batches, not inside a device
/// job — and runs it again from the memo.
pub(crate) fn preroll_under(ctl: &crate::bg::BgCtl, mut run: impl FnMut()) {
    loop {
        let held = ctl.clone();
        kt_engine::stop_when(kt_time::trace::stop::JOB, move || held.is_cancelled() || held.is_held(), &mut run);
        if !ctl.is_held() || ctl.should_stop() {
            return;
        }
    }
}

/// One frame of the offline path at `t`: decode what the plan wants into the job's own cache,
/// then compose. Shared by the reel strip and the project poster — one body (rule 17).
pub(crate) fn compose_offline_frame(
    ctl: &crate::bg::BgCtl,
    video: &mut kt_engine::VideoRenderer,
    src: &mut HashMap<MediaId, Box<dyn kt_media::MediaSource>>,
    cache: &kt_cache::BurstCache,
    t: Tick,
    q: Quality,
    buf: &mut Vec<u8>,
) {
    // a stream stage's history is read in batches the job's small cache keeps, the codec advanced
    // over each, every other layer with it (decode-request-storm): read at once, the history lost
    // its front before the composite came, and the poster stayed black
    if video.has_stream_stages() {
        // a cancelled job's history stops between positions (gpu-arbiter, row 147), and so does a held
        // one (found-defects 514): the stages keep what they computed, the job waits out the vote here,
        // between the pre-roll's batches and not inside a device job, and goes on from the memo
        preroll_under(ctl, || kt_engine::stream_preroll(video, cache, src, t, q));
        if ctl.is_cancelled() {
            buf.clear();
            return;
        }
    }
    let mut per_src: HashMap<(MediaId, Quality), Vec<Tick>> = HashMap::new();
    for (media, pts, dq) in
        video.wanted_frames(kt_time::TickRange::new(t, Tick(t.0 + video.grid.frame_step())), q)
    {
        per_src.entry((media, dq)).or_default().push(pts);
    }
    for ((media, dq), keys) in per_src {
        let Some(s) = src.get_mut(&media) else { continue };
        let sid = kt_engine::source_id(media);
        let missing: Vec<Tick> = keys
            .into_iter()
            .filter(|k| cache.get_video(sid, Some(dq), kt_engine::video_cache_idx(*k)).is_none())
            .collect();
        if missing.is_empty() {
            continue;
        }
        let _ = s.read_video_span(&missing, Some(dq), &mut |k, frame| {
            cache.insert_video(sid, Some(dq), kt_engine::video_cache_idx(k), frame.into());
        });
    }
    // either the frame is there or not: an incomplete composite ran the track's and the reel's
    // stages over the layers that were there, and the strip kept it on disk (catch-up-shows-loading
    // D6, kkt-26.11.10b K5 "либо есть кадр либо нет"); on the offline device's side engine, beside
    // the preview's slow route (scheduler-followups D6)
    let composed = kt_gpu::side_engine().map(|e| video.compose_on(&*e, cache, t, q, buf));
    if !matches!(composed, Some(Ok(true))) {
        buf.clear();
    }
}

/// The size of a project poster in the welcome window's recent list (welcome-window-and-tour D5).
pub const POSTER_W: u32 = 320;
pub const POSTER_H: u32 = 180;

/// The moment of a poster: the playhead, or a tenth of the project's length when the playhead
/// is at zero (a frame at zero is usually black).
pub fn poster_moment(p: &Project, playhead: Tick) -> Tick {
    if playhead.0 > 0 {
        return playhead;
    }
    Tick(kt_engine::export::project_range(p).0 / 10)
}

/// The POSTER of a project (welcome-window-and-tour D5): one 320×180 frame by the same offline
/// path as the reel strip — its own short-lived sources (invariant 5: not shared, no promised
/// pace, finite and cancellable), the `frame_plan` composite. RGBA bytes, or `None` when the
/// job was cancelled or nothing composed.
pub fn render_poster(
    ctl: &crate::bg::BgCtl,
    p: &Project,
    base: Option<&std::path::Path>,
    at: Tick,
    wand: Option<Arc<kt_engine::wand_paths::WandPaths>>,
) -> Option<Vec<u8>> {
    let mut facts = kt_engine::video::SourceFacts::default();
    let mut src: HashMap<MediaId, Box<dyn kt_media::MediaSource>> = HashMap::new();
    for m in used_media(p) {
        if ctl.should_stop() {
            return None;
        }
        let Some(r) = p.media.iter().find(|r| r.id == m) else { continue };
        let path = crate::util::resolve_media_path(base, &r.path);
        // a missing file is its placeholder, as in the editor (catch-up-shows-loading D6)
        let (s, _) = crate::util::open_source_or_placeholder(&path, None, &crate::util::media_label(&path), crate::util::Purpose::Facts);
        facts.observe(m, s.info());
        src.insert(m, s);
    }
    // a generator's values live on its EVENT: the plan asks for per-event generator sources
    // (`GEN_TAG` addresses), which export raises itself from `gen_sources` — so does the poster.
    // Without them every generator frame of a poster was black (probe 1.2 caught it)
    for (addr, state) in kt_engine::gen_sources(p) {
        let s = kt_media::factory::open_gen(&state);
        facts.observe(addr, s.info());
        src.insert(addr, s);
    }
    if ctl.should_stop() {
        return None;
    }
    let cache = Arc::new(kt_cache::BurstCache::new(kt_cache::CacheConfig {
        max_audio_bytes: 1,
        max_video_bytes: 16 << 20,
    }));
    let mut video = offline_renderer(p, &facts);
    kt_engine::export::adopt_sources(&cache, &mut video, src.iter().map(|(m, s)| (*m, s.as_ref())));
    // a following wand seed reads the player's path, as the preview does (wand-follow D4's walk)
    video.set_wand_paths(wand);
    let q = Quality { width: POSTER_W, height: POSTER_H };
    let t = video.grid.align_floor(at);
    let mut buf = Vec::new();
    compose_offline_frame(ctl, &mut video, &mut src, &cache, t, q, &mut buf);
    (buf.len() == (q.width * q.height * 4) as usize).then_some(buf)
}

#[cfg(test)]
mod tests {
    use kt_model::*;
    use kt_time::Tick;

    fn one_clip(path: &str) -> Project {
        let mut p = Project::new(ProjectSettings {
            fps: 30,
            width: 320,
            height: 180,
            sample_rate: 48000,
            pitch_engine: Default::default(),
            default_shape: Default::default(),
            conform: Default::default(),
            settings_explicit: true,
        });
        p.media.push(MediaRef::new(MediaId(1), path));
        p.clips.push(ClipEvent { holds: Vec::new(),
            r#gen: None,
            gen_auto: Vec::new(),
            gen_source: None,
            overrides: Vec::new(),
            geometry: Default::default(),
            geometry_pos: 0,
            geometry_auto: Vec::new(),
            masks: Default::default(),
            id: ClipId(1),
            link_group: None,
            kind: ClipKind::Video,
            lane: 0,
            start: Tick(0),
            duration: Tick(2 * 90_000),
            source_in: Tick(0),
            media: MediaId(1),
            gain_db: 0.0,
            reversed: false,
            fx_bypass: vec![],
            fx_auto: vec![],
            fx: vec![FxInstance::plugin("vhs_tape").unwrap()],
            opacity: 1.0,
            fx_off: false,
            fx_in: Vec::new(),
        });
        p.validate().unwrap();
        p
    }

    /// Test t2419 (catch-up-shows-loading D6): the reel strip's and the poster's offline frame keeps
    /// only a complete composite — a layer whose source is absent leaves no picture, not the track's
    /// and the event's stages run over what was there — and a poster of a project whose file is
    /// missing is the frame with the placeholder, as the preview shows it.
    #[test]
    fn t2419_an_offline_frame_keeps_only_a_complete_composite() {
        crate::plugins::install();
        if kt_gpu::offline_engine().is_none() {
            eprintln!("skipped: no offline device");
            return;
        }
        let ctl = crate::bg::BgCtl::from_flags(kt_time::sched::Token::new(), Default::default());
        let q = kt_media::Quality { width: 160, height: 90 };
        let p = one_clip("synth:1");
        let mut video = kt_engine::VideoRenderer::new(&p);
        let cache = kt_cache::BurstCache::new(kt_cache::CacheConfig { max_audio_bytes: 1, max_video_bytes: 16 << 20 });
        let mut src = std::collections::HashMap::new();
        let mut buf = Vec::new();
        super::compose_offline_frame(&ctl, &mut video, &mut src, &cache, Tick(45_000), q, &mut buf);
        assert!(buf.is_empty(), "a frame lacking its layer left a picture ({} bytes)", buf.len());

        let missing = one_clip("/nonexistent/kt-t2419/missing.mp4");
        let px = super::render_poster(&ctl, &missing, None, Tick(45_000), None).expect("a poster of a project with a missing file");
        let colours = px.chunks(4).map(|c| (c[0], c[1], c[2])).collect::<std::collections::HashSet<_>>().len();
        assert!(colours > 2, "the poster is flat ({colours} colours): the placeholder was not composed");
    }

    /// Test t2455 (class-walk-revision): a reel strip's cell a generator shows has its picture — the
    /// strip raises the generators' per-event sources, as the poster does. Since only a complete
    /// offline composite is kept (catch-up-shows-loading D6) such a cell was empty: the plan's
    /// generator layer had no source.
    #[test]
    fn t2455_a_strip_cell_a_generator_shows_has_its_picture() {
        crate::plugins::install();
        if kt_gpu::offline_engine().is_none() {
            eprintln!("skipped: no offline device");
            return;
        }
        let mut p = one_clip("synth:1");
        p.media[0].path = "gen:solid".into();
        p.clips[0].r#gen = Some(GeneratorKind::solid(255, 136, 0));
        p.clips[0].fx.clear();
        p.validate().unwrap();
        let key = super::ReelKey { seq: MediaId(77), hash: 1 };
        let mut job: crate::bg::BgJob<super::ReelPartial, super::ReelDone> =
            crate::bg::BgJob::spawn("t2455", move |ctl, send| {
                super::render_reel_preview(ctl, send, key, &p, None, None, super::ReelRow { row: 77, keep: &[], project: None })
            });
        let deadline = kt_time::test_deadline();
        while job.done.is_none() {
            assert!(std::time::Instant::now() < deadline, "the strip job never ended");
            job.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let strip = job.progress.take().expect("the frames went out");
        let cell = strip.frames.first().and_then(|f| f.clone()).expect("the first cell is empty");
        let lit = cell.pixels.iter().filter(|c| c.r() > 200 && c.g() > 100 && c.b() < 60).count();
        assert!(lit * 2 > cell.pixels.len(), "the cell is not the generator's orange ({lit} of {})", cell.pixels.len());
    }

    /// Test t2493 (stream-memo-budget, found-defects 519): the reel strip's and the poster's renderer
    /// keeps its stream history in a memo of its own, as an export does: the preview's is sized for
    /// the player's loop, and a strip of a Datamosh filled it, evicting the player's history.
    #[test]
    fn t2493_an_offline_frame_job_has_its_own_stream_memo() {
        crate::plugins::install();
        let p = one_clip("synth:1");
        let preview = kt_engine::VideoRenderer::new(&p);
        assert!(preview.shares_stream_memo(kt_engine::video::stream_memo()), "scene guard: a plain renderer shares the preview's");
        let job = super::offline_renderer(&p, &Default::default());
        assert!(!job.shares_stream_memo(kt_engine::video::stream_memo()), "the job's renderer fills the preview's memo");
        assert_eq!(job.stream_memo_cap(), kt_engine::export::EXPORT_STREAM_MEMO_BYTES);
    }

    /// Test t2494 (stream-memo-budget, found-defects 514): the stream pre-roll of a reel strip or a
    /// poster stops when its job is held, not only when it is cancelled, waits out the hold between
    /// batches, and goes on after it. Its stop check answered only the cancel, so the batches inside
    /// one frame ran on through playback.
    #[test]
    fn t2494_the_offline_preroll_waits_while_its_job_is_held() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let pause = std::sync::Arc::new(AtomicBool::new(false));
        let ctl = crate::bg::BgCtl::from_flags(kt_time::sched::Token::new(), pause.clone());
        let mut runs = Vec::new();
        let mut releaser = None;
        super::preroll_under(&ctl, || {
            // what the run sees when it starts, then what its stages' stop check says once held
            let started_held = pause.load(Ordering::SeqCst);
            if runs.is_empty() {
                pause.store(true, Ordering::SeqCst);
                let pause = pause.clone();
                releaser = Some(std::thread::spawn(move || {
                    pause.store(false, Ordering::SeqCst);
                    kt_time::sched::notify_gate();
                }));
            }
            runs.push((started_held, kt_engine::video::stopping()));
        });
        releaser.unwrap().join().unwrap();
        assert_eq!(runs.len(), 2, "the pre-roll did not run again after the hold: {runs:?}");
        assert_eq!(runs[0], (false, true), "the stages' stop check did not answer the hold: {runs:?}");
        assert!(!runs[1].0, "the pre-roll ran again while still held: {runs:?}");
        // a cancel while held ends it without another run
        let token = kt_time::sched::Token::new();
        let ctl = crate::bg::BgCtl::from_flags(token.clone(), pause.clone());
        let mut n = 0;
        super::preroll_under(&ctl, || {
            n += 1;
            pause.store(true, Ordering::SeqCst);
            token.cancel(0);
        });
        assert_eq!(n, 1, "a cancelled job's pre-roll ran again");
    }

    /// Test t2454 (class-walk-revision): the reel's envelope waits at each chunk while its job is
    /// held — a player that starts playing pauses it as it pauses the frames. Its offline audio render
    /// checked only the cancel, so it ran to its end on a pool worker during playback.
    #[test]
    fn t2454_the_envelope_waits_while_its_job_is_held() {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        crate::plugins::install();
        let pause = std::sync::Arc::new(AtomicBool::new(false));
        let ctl = crate::bg::BgCtl::from_flags(kt_time::sched::Token::new(), pause.clone());
        let p = one_clip("synth:1");
        let sources: Vec<(MediaId, Box<dyn kt_media::MediaSource>)> =
            vec![(MediaId(1), crate::util::open_source_or_placeholder("synth:1", None, "synth", crate::util::Purpose::Facts).0)];
        let (calls, released) = (std::sync::Arc::new(AtomicU32::new(0)), std::sync::Arc::new(AtomicBool::new(false)));
        let worker = {
            let (calls, released, pause) = (calls.clone(), released.clone(), pause.clone());
            std::thread::spawn(move || {
                let mut late = false;
                super::reel_envelope(&ctl, &p, sources, |_| {
                    match calls.fetch_add(1, Ordering::SeqCst) {
                        // the first chunk: the job is held from here on
                        0 => pause.store(true, Ordering::SeqCst),
                        1 => late = !released.load(Ordering::SeqCst),
                        _ => {}
                    }
                })
                .expect("the envelope rendered");
                late
            })
        };
        let deadline = kt_time::test_deadline();
        while calls.load(Ordering::SeqCst) == 0 {
            assert!(std::time::Instant::now() < deadline, "the envelope never started");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        released.store(true, Ordering::SeqCst);
        pause.store(false, Ordering::SeqCst);
        kt_time::sched::notify_gate();
        assert!(!worker.join().unwrap(), "a chunk ran while the job was held");
        assert!(calls.load(Ordering::SeqCst) > 2, "scene guard: the reel is several chunks long");
    }
}

#[cfg(test)]
mod strip_key_tests {
    /// Test t2519 (gpu-leftovers D6, found-defects 524): a strip row written under the key before
    /// `STRIP_ROW_VERSION` (its generator cells empty) is a miss, so the reel renders again once; a row
    /// written under the current key is a hit.
    #[test]
    fn t2519_a_strip_row_of_an_older_version_is_a_miss() {
        use kt_model::*;
        let p = Project::new(ProjectSettings {
            fps: 30,
            width: 320,
            height: 180,
            sample_rate: 48000,
            pitch_engine: Default::default(),
            default_shape: Default::default(),
            conform: Default::default(),
            settings_explicit: false,
        });
        let dir = std::env::temp_dir().join(format!("kt-t2519-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut db = kt_media::index::ReelStore::open(&dir.join("kinetren-cache"), None).unwrap();
        let old = super::media_fingerprint(&p, None);
        let now = super::strip_key(&p, None);
        assert_ne!(old, now, "the row version is part of the key");
        db.put_reel_frames(9, 77, old, 90_000, 90_000, &[None]).unwrap();
        assert!(db.reel_preview(9, 77, now).unwrap().is_none(), "a row of the older version was read back");
        db.put_reel_frames(9, 77, now, 90_000, 90_000, &[Some(&[1u8, 2, 3][..])]).unwrap();
        assert!(db.reel_preview(9, 77, now).unwrap().is_some(), "a row of this version is a hit");
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
