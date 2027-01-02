//! The disk tier of preview composites (render-cache-disk; the owner, kkt-26.11.17 S5 "By itself in the background";
//! review R3). A slow moment, once composed, is kept on disk and played from it later — the next lap,
//! after an eviction, after a restart — with no decode, no stream stage and no chain.
//!
//! - **The key** (durable-moment-key D2; project-cache-folder D1b): [`DiskKey`] — the moment's one key
//!   (`moment_key`, the memory's too), and the rows as the curves gave them. Its salt is what made the
//!   pixels ([`Made`]): the decoder's major, the plugins that ran, the composite code outside them. Not
//!   the build: an update keeps what it did not change. A plan with a frame whose name does not outlive
//!   the process (a placeholder's) has no key here: its picture is neither written nor asked.
//! - **The store** (D2): [`DiskStore`], segments of up to [`SEGMENT_FRAMES`] moments, each a video
//!   written by the host's [`SegmentCodec`] (a hardware encoder) with a manifest beside it, in the
//!   project's cache folder under `results/v<FORMAT>/<device class>/frames/`, written in that folder's
//!   cycle. A frame of another salt is a miss, and its segment goes when it is met.
//! - **The reads** (D3) are the player's (`PreviewParts::restore_from_disk`), before anything composes.
//! - **The prerender** (D4) is the player's `render-cache` thread ([`run_prerender`]): at rest, after
//!   [`QUIET`] with no input, the moments the cost map measured at least half a frame period
//!   ([`candidates`]), stopped by any input, Play, an export or the close.
//!
//! No export reads or writes it (D5): the export's bytes never depend on what the preview kept.

use crate::video_plan::{FramePlan, LayerInput, LayerSrc, PlanLayer};
use kt_media::cache_folder::{Folder, Tenant};
pub use kt_media::segment::{RawSegments, SegmentCodec, SegmentReader, SegmentWriter};
use kt_plugin_api::Family;
use kt_time::sched::{Class, Lane, LaneRef};
use kt_time::trace::{self, render_cache as rc, Ev};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use xxhash_rust::xxh3::Xxh3;

/// The layout's version: a change of the manifest, the folders or the key's fields moves it.
pub const FORMAT: u32 = 3;
/// How long no input must have come before the prerender works (D4: FCP's trigger, shorter).
pub const QUIET: Duration = Duration::from_millis(1500);
/// The most frames one segment holds (ten seconds at 25 fps): the eviction's grain. A small folder's
/// segments are shorter (`DiskStore::segment_frames`).
pub const SEGMENT_FRAMES: usize = 250;
/// Readers kept open by the reader thread.
const READERS: usize = 4;
/// Offers the writer holds at most: two segments' worth (disk-cache-during-play D1).
const OFFERS_MAX: usize = 2 * SEGMENT_FRAMES;
/// How soon the writer looks again at a device that still compiles pipelines.
const WARMING_LOOK: Duration = Duration::from_millis(50);
/// How long the writer's open segment waits for the next offer before it closes.
const SEGMENT_IDLE: Duration = Duration::from_secs(1);
/// Reads of one frame back the store's read cost is the median of.
const READ_COSTS: usize = 32;
const MANIFEST: &str = "idx";
const MANIFEST_HEAD: &str = "kinetren render cache segment";

/// `KT_RENDER_CACHE=off`: no tier whatever the host set (an A/B).
pub fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("KT_RENDER_CACHE").as_deref() != Ok("off"))
}

/// `KT_RENDER_CACHE_MB`: a cap of the frames alone (tests, the live check); without it the cache
/// folder's room bounds them.
pub fn cap_from_env() -> Option<u64> {
    std::env::var("KT_RENDER_CACHE_MB").ok().and_then(|v| v.parse::<u64>().ok()).map(|mb| mb << 20)
}

/// Delete `<data>/render-cache`, where the former builds kept the frames of every project
/// (project-cache-folder D5).
pub fn remove_former(data: &Path) {
    let dir = data.join("render-cache");
    if dir.is_dir() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A composite: tightly packed straight RGBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

fn hex(v: u64) -> String {
    format!("{v:016x}")
}

/// The store's folder inside the cache folder, of one layout and one device class.
fn frames_rel(device: &str) -> String {
    format!("results/v{FORMAT}/{}/frames", hex(xxhash_rust::xxh3::xxh3_64(device.as_bytes())))
}

/// A segment's manifest (D2, D7): a text file beside the video, the codec and the encoder that wrote
/// it, the frame size and rate, and the durable key and salt of every frame in order — serializable on its
/// own, so a later reader (the cached final render, F-EXP-003) can tell what a file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub codec: String,
    pub encoder: String,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    pub keys: Vec<DiskKey>,
}

impl Manifest {
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "{MANIFEST_HEAD} v{FORMAT}\ncodec {}\nencoder {}\nsize {} {}\nfps {}\n",
            self.codec, self.encoder, self.w, self.h, self.fps
        );
        for k in &self.keys {
            s.push_str(&format!("key {} {}\n", hex(k.key), hex(k.salt)));
        }
        s
    }

    pub fn parse(text: &str) -> Option<Manifest> {
        let mut lines = text.lines();
        if lines.next()? != format!("{MANIFEST_HEAD} v{FORMAT}") {
            return None;
        }
        let mut m = Manifest { codec: String::new(), encoder: String::new(), w: 0, h: 0, fps: 0, keys: Vec::new() };
        for l in lines {
            let (k, v) = l.split_once(' ')?;
            match k {
                "codec" => m.codec = v.into(),
                "encoder" => m.encoder = v.into(),
                "size" => {
                    let (a, b) = v.split_once(' ')?;
                    m.w = a.parse().ok()?;
                    m.h = b.parse().ok()?;
                }
                "fps" => m.fps = v.parse().ok()?,
                "key" => {
                    let (a, b) = v.split_once(' ')?;
                    m.keys.push(DiskKey { key: u64::from_str_radix(a, 16).ok()?, salt: u64::from_str_radix(b, 16).ok()? });
                }
                _ => {}
            }
        }
        (m.w > 0 && m.h > 0 && !m.keys.is_empty()).then_some(m)
    }
}

struct Seg {
    bytes: u64,
    /// The use order: larger is newer; segments found at open are numbered by their file times,
    /// all below `session`.
    last: u64,
    w: u32,
    h: u32,
    fps: u32,
    keys: Vec<DiskKey>,
}

#[derive(Default)]
struct Index {
    segs: HashMap<u64, Seg>,
    /// Key → (segment, frame, salt).
    keys: HashMap<u64, (u64, u32, u64)>,
    used: u64,
    seq: u64,
    /// Uses above this were made by this process.
    session: u64,
    /// Bytes a frame took in the segments written so far (the room a moment needs).
    frame_bytes: (u64, u64),
}

impl Index {
    fn insert(&mut self, id: u64, seg: Seg) {
        for (i, k) in seg.keys.iter().enumerate() {
            self.keys.insert(k.key, (id, i as u32, k.salt));
        }
        self.used += seg.bytes;
        self.frame_bytes.0 += seg.bytes;
        self.frame_bytes.1 += seg.keys.len() as u64;
        self.segs.insert(id, seg);
    }

    fn remove(&mut self, id: u64) -> Option<Seg> {
        let seg = self.segs.remove(&id)?;
        for k in &seg.keys {
            if self.keys.get(&k.key).is_some_and(|(s, ..)| *s == id) {
                self.keys.remove(&k.key);
            }
        }
        self.used -= seg.bytes;
        Some(seg)
    }
}

/// A request of the reader thread.
enum ReadAsk {
    /// The segment, its frame, its size, where to answer.
    Read { path: PathBuf, frame: u32, w: u32, h: u32, fps: u32, reply: std::sync::mpsc::Sender<Option<Vec<u8>>> },
    /// Let the open reader of the video go first — on Windows an open handle keeps a file from being removed
    /// (found-defects 1194) — then remove the two files when `manifest` is given, and answer `reply` when there is one.
    /// A thread that removes the files itself right after waits for the answer ([`DiskStore::forget`]); a lookup only
    /// forgets the index and hands the rest over, answering nobody ([`DiskStore::hand_over`], the review's F1).
    Forget { video: PathBuf, manifest: Option<PathBuf>, reply: Option<std::sync::mpsc::Sender<()>> },
}

/// The disk tier's segments of one device class (D2): videos written by the host's [`SegmentCodec`]
/// and their manifests, the frames of the project's cache folder.
pub struct DiskStore {
    folder: Arc<Folder>,
    /// `dir` inside the folder, with `/`.
    rel: String,
    dir: PathBuf,
    /// A cap of the frames alone (`KT_RENDER_CACHE_MB`).
    cap: Option<u64>,
    /// Moves when segments went away: what the bars drew of them is no more.
    gone: Arc<AtomicU64>,
    codec: Arc<dyn SegmentCodec>,
    ix: Mutex<Index>,
    /// The thread that owns every open segment reader (invariant 5: a decoder has one owner).
    reader: Mutex<Option<Reader>>,
    /// The last reads of one frame back, in ns (disk-cache-during-play D1: a moment pays when it costs at least
    /// their median).
    read_ns: Arc<Mutex<VecDeque<u64>>>,
}

/// The disk tiers' work so far, as counts that only grow (cache-graphs D2): Diagnostics graphs their deltas a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiskCounts {
    /// Frames written to disk, restored from it, and moments asked of it that it did not hold.
    pub f_stored: u64,
    pub f_hit: u64,
    pub f_miss: u64,
    /// The prerender's time in the encoder, ns (V-enc: over `f_stored`, per frame).
    pub enc_ns: u64,
    /// Mix bursts restored, and blocks asked that were not on disk.
    pub m_hit: u64,
    pub m_miss: u64,
    /// Bytes read from and written to the cache folder by both tiers.
    pub read_bytes: u64,
    pub write_bytes: u64,
}

/// Why a write kept nothing.
#[derive(Debug, PartialEq, Eq)]
pub enum PutError {
    /// No room without evicting what this process used (the prerender's rule).
    Full,
    /// No encoder of the codec opens on this machine: the reason (D2 — no hardware encoder, no tier).
    NoEncoder(String),
    Io(String),
}

/// A segment writer's layout in the exact conversion's terms.
fn yuv_of(p: kt_media::segment::SegmentPlanes) -> crate::yuv::YuvLayout {
    use crate::yuv::{YuvLayout, YuvMatrix, YuvPix};
    YuvLayout {
        pix: match p.code {
            0 => YuvPix::Yuv420p,
            1 => YuvPix::Nv12,
            2 => YuvPix::Yuv420p10,
            3 => YuvPix::P010,
            _ => YuvPix::Yuv422p10,
        },
        matrix: if p.bt709 { YuvMatrix::Bt709 } else { YuvMatrix::Bt601 },
        full: p.full,
    }
}

/// A segment being written by the prerender's thread: frames go to the encoder as they come, the
/// manifest is written when it is committed.
pub struct SegmentBuild {
    id: u64,
    writer: Box<dyn SegmentWriter>,
    manifest: Manifest,
    /// The device time its moments took, ns.
    cost: u64,
}

impl SegmentBuild {
    /// A moment of it took the device `ns` to compose: what a read of it saves.
    pub fn cost(&mut self, ns: u64) {
        self.cost += ns;
    }

    pub fn push(&mut self, key: DiskKey, rgba: &[u8]) -> Result<(), String> {
        self.writer.push(rgba)?;
        self.manifest.keys.push(key);
        Ok(())
    }

    /// The planes the segment's encoder takes, as the exact conversion names them (export-host-copy
    /// D4); `None` — it takes RGBA.
    pub fn planes(&self) -> Option<crate::yuv::YuvLayout> {
        self.writer.planes().map(yuv_of)
    }

    /// The next frame drawn into a surface of the segment's own encoder (export-into-surface D8).
    pub fn push_surface(&mut self, key: DiskKey, s: crate::surface::Held) -> Result<(), String> {
        self.writer.push_surface(s)?;
        self.manifest.keys.push(key);
        Ok(())
    }

    /// The next frame as the `planes` layout's packed planes, made on the composing device.
    pub fn push_planes(&mut self, key: DiskKey, planes: &[u8]) -> Result<(), String> {
        self.writer.push_planes(planes)?;
        self.manifest.keys.push(key);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.manifest.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.manifest.keys.is_empty()
    }

    pub fn encoder(&self) -> &str {
        &self.manifest.encoder
    }

    pub fn size(&self) -> (u32, u32) {
        (self.manifest.w, self.manifest.h)
    }
}

impl DiskStore {
    /// Open (create) the frames of `device` in the cache folder and read their manifests (a video with
    /// none, or of another codec, is removed).
    pub fn open(folder: Arc<Folder>, device: &str, cap: Option<u64>, codec: Arc<dyn SegmentCodec>) -> std::io::Result<DiskStore> {
        let rel = frames_rel(device);
        let dir = folder.root().join(&rel);
        std::fs::create_dir_all(&dir)?;
        let ext = codec.extension().to_string();
        let mut found: Vec<(std::time::SystemTime, u64, Manifest, u64)> = Vec::new();
        let mut videos: Vec<PathBuf> = Vec::new();
        for e in std::fs::read_dir(&dir)?.flatten() {
            let p = e.path();
            let x = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_string();
            if x == ext {
                videos.push(p);
                continue;
            }
            let Some(id) = p.file_stem().and_then(|s| s.to_str()).and_then(|s| u64::from_str_radix(s, 16).ok()) else {
                let _ = std::fs::remove_file(&p);
                continue;
            };
            if x != MANIFEST {
                // a temporary file a crash left, a format of another layout
                let _ = std::fs::remove_file(&p);
                continue;
            }
            let video = dir.join(format!("{}.{ext}", hex(id)));
            let m = std::fs::read_to_string(&p).ok().and_then(|t| Manifest::parse(&t)).filter(|m| m.codec == codec.codec());
            match (m, std::fs::metadata(&video)) {
                (Some(m), Ok(md)) => {
                    let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    found.push((t, id, m, md.len()));
                }
                _ => {
                    let _ = std::fs::remove_file(&p);
                    let _ = std::fs::remove_file(&video);
                }
            }
        }
        found.sort_by_key(|f| (f.0, f.1));
        let mut ix = Index::default();
        for (_, id, m, bytes) in found {
            ix.seq += 1;
            let seg = Seg { bytes, last: ix.seq, w: m.w, h: m.h, fps: m.fps, keys: m.keys };
            ix.insert(id, seg);
        }
        ix.session = ix.seq;
        // a video whose manifest never came (a segment the process died writing)
        for v in videos {
            let id = v.file_stem().and_then(|s| s.to_str()).and_then(|s| u64::from_str_radix(s, 16).ok());
            if id.is_none_or(|id| !ix.segs.contains_key(&id)) {
                let _ = std::fs::remove_file(&v);
            }
        }
        // what the cycle dropped before the index was read is not in it
        let _ = folder.take_dropped(&rel);
        let store = DiskStore { folder, rel, dir, cap, gone: Arc::default(), codec, ix: Mutex::new(ix), reader: Mutex::new(None), read_ns: Arc::default() };
        // a smaller cap than the store holds: the oldest go now
        store.make_room(0, true);
        Ok(store)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The median of the last reads of one frame back, in ns; `None` — none measured yet (cache-graphs' figure).
    pub fn read_median(&self) -> Option<u64> {
        let mut v: Vec<u64> = self.read_ns.lock().unwrap().iter().copied().collect();
        if v.is_empty() {
            return None;
        }
        v.sort_unstable();
        Some(v[v.len() / 2])
    }


    pub fn codec(&self) -> &str {
        self.codec.codec()
    }

    /// The entry of a segment in the folder.
    fn entry(&self, id: u64) -> String {
        format!("{}/{}.{}", self.rel, hex(id), self.codec.extension())
    }

    /// Forget the segments the folder's cycle dropped, and hand the rest to the reader thread: the folder removed
    /// their files without asking the store, and on Windows an open reader's handle refused it, so the thread lets the
    /// reader go and finishes the removal (found-defects 1194). A lookup waits for nobody and touches no file: `sync`
    /// runs on the displayed frame's thread (`may_hold`) and the interface's (`disk_moments`); the form that waits
    /// before its own removal is `drop_segment`'s and `make_room`'s (the callers are walked in the change's design D5).
    fn sync(&self) {
        let dropped = self.folder.take_dropped(&self.rel);
        if dropped.is_empty() {
            return;
        }
        let mut rest = Vec::new();
        {
            let mut ix = self.ix.lock().unwrap();
            for e in dropped {
                let id = e.rsplit('/').next().and_then(|s| u64::from_str_radix(s, 16).ok());
                if let Some(seg) = id.and_then(|id| ix.remove(id)) {
                    trace::ev(Ev::RenderCache).aux(rc::EVICT).a(seg.keys.len() as u64).b(seg.bytes).c(id.unwrap()).emit();
                    rest.push(id.unwrap());
                }
            }
        }
        for id in rest {
            self.hand_over(self.video(id), self.manifest_path(id));
        }
        self.gone.fetch_add(1, Ordering::Relaxed);
    }

    fn video(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{}.{}", hex(id), self.codec.extension()))
    }

    fn manifest_path(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{}.{MANIFEST}", hex(id)))
    }

    /// Is the picture's plan in the store at all (made by these sources or by others)? The index alone: no file is
    /// touched. What the folder dropped since the last ask is forgotten here (`sync`), and the rest is the reader
    /// thread's.
    fn indexed(&self, key: DiskKey) -> bool {
        self.sync();
        self.ix.lock().unwrap().keys.contains_key(&key.key)
    }

    /// Does the store hold the picture? A frame that others made than what makes it now is a miss, and
    /// its segment goes (project-cache-folder D1b).
    pub fn contains(&self, key: DiskKey) -> bool {
        self.sync();
        self.find(key).is_some()
    }

    /// The same with nothing dropped, for the bars.
    fn holds(&self, key: DiskKey) -> bool {
        self.sync();
        self.ix.lock().unwrap().keys.get(&key.key).is_some_and(|k| k.2 == key.salt)
    }

    fn find(&self, key: DiskKey) -> Option<(u64, u32)> {
        let (id, frame, salt) = *self.ix.lock().unwrap().keys.get(&key.key)?;
        if salt != key.salt {
            self.drop_segment(id);
            return None;
        }
        Some((id, frame))
    }

    /// The bytes the store holds, and the frames.
    pub fn used(&self) -> (u64, usize) {
        let ix = self.ix.lock().unwrap();
        (ix.used, ix.keys.len())
    }


    /// The manifest of the segment that holds `key` (tests, diagnostics).
    pub fn manifest_of(&self, key: DiskKey) -> Option<Manifest> {
        let id = self.find(key)?.0;
        std::fs::read_to_string(self.manifest_path(id)).ok().and_then(|t| Manifest::parse(&t))
    }

    /// The picture under `key`, decoded by the reader thread; a segment that does not read back is
    /// removed and is a miss.
    pub fn get(&self, key: DiskKey) -> Option<Picture> {
        self.sync();
        let Some((id, frame)) = self.find(key) else {
            self.folder.missed(Tenant::Frames);
            return None;
        };
        let (w, h, fps) = {
            let mut ix = self.ix.lock().unwrap();
            ix.seq += 1;
            let s = ix.seq;
            let seg = ix.segs.get_mut(&id)?;
            seg.last = s;
            (seg.w, seg.h, seg.fps)
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.ask(ReadAsk::Read { path: self.video(id), frame, w, h, fps, reply: tx })?;
        match rx.recv().ok().flatten() {
            Some(rgba) => {
                self.folder.used(&self.entry(id));
                Some(Picture { w, h, rgba })
            }
            None => {
                self.drop_segment(id);
                None
            }
        }
    }

    fn ask(&self, a: ReadAsk) -> Option<()> {
        let mut g = self.reader.lock().unwrap();
        if g.is_none() {
            let (tx, rx) = std::sync::mpsc::channel::<ReadAsk>();
            let codec = self.codec.clone();
            // rest-is-said D1: made here, so an ask hands over to it before it ever ran
            let me = kt_time::rest::Actor::new("render-cache-read");
            let hand = me.hand();
            let asks = Arc::new(AtomicU64::new(0));
            let left = asks.clone();
            let costs = self.read_ns.clone();
            let t = std::thread::Builder::new()
                .name("render-cache-read".into())
                .spawn(move || read_loop(codec, rx, me, left, costs))
                .ok()?;
            *g = Some(Reader { tx, thread: t, hand, asks });
        }
        let r = g.as_ref()?;
        // counted and handed over before the send: the reader parks only with nothing left to read (the review's
        // finding 1)
        r.asks.fetch_add(1, Ordering::SeqCst);
        r.hand.hand("a read");
        r.tx.send(a).ok()
    }

    /// The form that waits: the reader thread lets go of the video's reader and answers, and the caller removes the
    /// files right after — on Windows an open handle keeps a file from being removed (found-defects 1194). Nothing to
    /// wait for where no reader was ever made. Its callers remove the files themselves: `drop_segment`, `make_room`.
    fn forget(&self, path: &Path) {
        let mut g = self.reader.lock().unwrap();
        let Some(r) = g.as_mut() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        r.asks.fetch_add(1, Ordering::SeqCst);
        r.hand.hand("a read");
        let sent = r.tx.send(ReadAsk::Forget { video: path.to_path_buf(), manifest: None, reply: Some(tx) }).is_ok();
        drop(g);
        if sent {
            let _ = rx.recv();
        }
    }

    /// The lookup's half (the review's F1): tell the reader thread to let the segment's reader go and to finish the
    /// removal the folder began — and wait for nobody. Counted and handed over before the send, as every ask, so the
    /// thread does not park on it. Nothing to hand over where no reader was ever made: no handle of ours could have
    /// refused the folder's removal.
    fn hand_over(&self, video: PathBuf, manifest: PathBuf) {
        let tx = {
            let g = self.reader.lock().unwrap();
            let Some(r) = g.as_ref() else { return };
            r.asks.fetch_add(1, Ordering::SeqCst);
            r.hand.hand("a read");
            r.tx.clone()
        };
        let _ = tx.send(ReadAsk::Forget { video, manifest: Some(manifest), reply: None });
    }

    fn drop_segment(&self, id: u64) {
        let gone = self.ix.lock().unwrap().remove(id);
        if gone.is_some() {
            self.forget(&self.video(id));
            let _ = std::fs::remove_file(self.manifest_path(id));
            let _ = std::fs::remove_file(self.video(id));
            self.folder.gone(&self.entry(id));
            self.gone.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Room for `bytes` more, in the frames' own cap and then in the folder's cycle; `any` — this
    /// process's segments may go too. `false` — no room.
    fn make_room(&self, bytes: u64, any: bool) -> bool {
        let mut gone = Vec::new();
        let ok = match self.cap {
            None => true,
            Some(cap) => {
                let mut ix = self.ix.lock().unwrap();
                while ix.used + bytes > cap {
                    let session = ix.session;
                    let oldest = ix.segs.iter().filter(|(_, s)| any || s.last <= session).min_by_key(|(_, s)| s.last).map(|(k, _)| *k);
                    let Some(id) = oldest else { break };
                    let s = ix.remove(id).unwrap();
                    gone.push((id, s.bytes, s.keys.len()));
                }
                ix.used + bytes <= cap
            }
        };
        if !gone.is_empty() {
            self.gone.fetch_add(1, Ordering::Relaxed);
        }
        for (id, b, n) in gone {
            // the least recently used segment may still be one of the readers kept open
            self.forget(&self.video(id));
            let _ = std::fs::remove_file(self.manifest_path(id));
            let _ = std::fs::remove_file(self.video(id));
            self.folder.gone(&self.entry(id));
            trace::ev(Ev::RenderCache).aux(rc::EVICT).a(n as u64).b(b).c(id).emit();
        }
        if !ok || bytes == 0 {
            return ok;
        }
        let ok = self.folder.ask_room(bytes);
        self.sync();
        ok
    }

    /// The bytes a frame took on average so far (a guess of `w`×`h`/8 before anything was written).
    pub fn frame_bytes(&self, w: u32, h: u32) -> u64 {
        let ix = self.ix.lock().unwrap();
        match ix.frame_bytes {
            (b, n) if n > 0 => b / n,
            _ => w as u64 * h as u64 / 8,
        }
    }

    /// How many frames a segment takes: an eighth of all the store may hold at most, so a small folder
    /// is written in a cycle too, a segment in another's place.
    fn segment_frames(&self, w: u32, h: u32) -> usize {
        let all = self.cap.unwrap_or(u64::MAX).min(self.folder.cap());
        ((all / 8 / self.frame_bytes(w, h).max(1)) as usize).clamp(1, SEGMENT_FRAMES)
    }

    /// Room for `frames` of the segment being written, whose file no count holds yet: what it replaces
    /// goes before the bytes come, not after.
    fn room_for(&self, frames: usize, w: u32, h: u32) -> bool {
        self.make_room(frames as u64 * self.frame_bytes(w, h), false)
    }

    /// Would `bytes` more fit without evicting what this process used?
    pub fn has_room(&self, bytes: u64) -> bool {
        let mine = self.cap.is_none_or(|cap| {
            let ix = self.ix.lock().unwrap();
            let stale: u64 = ix.segs.values().filter(|s| s.last <= ix.session).map(|s| s.bytes).sum();
            ix.used - stale + bytes <= cap
        });
        mine && self.folder.has_room(bytes)
    }

    /// Start a segment of `w`×`h` at `fps`: `NoEncoder` when the codec opens no encoder here.
    pub fn begin(&self, w: u32, h: u32, fps: u32) -> Result<SegmentBuild, PutError> {
        let id = {
            let mut ix = self.ix.lock().unwrap();
            ix.seq += 1;
            // a new name for every segment of this folder: the time and the sequence
            xxhash_rust::xxh3::xxh3_64(format!("{}|{}|{:?}", ix.seq, std::process::id(), std::time::SystemTime::now()).as_bytes())
        };
        // the person may have deleted the folder while the program runs
        std::fs::create_dir_all(&self.dir).map_err(|e| PutError::Io(e.to_string()))?;
        let writer = self.codec.writer(&self.video(id), w, h, fps).map_err(PutError::NoEncoder)?;
        let manifest = Manifest { codec: self.codec.codec().into(), encoder: writer.encoder().into(), w, h, fps, keys: Vec::new() };
        Ok(SegmentBuild { id, writer, manifest, cost: 0 })
    }

    /// Close a segment and keep it: its frames read from now. `evict_session` — what this process
    /// used may be evicted for it (the prerender passes `false`: past the cap the segment is dropped).
    /// The bytes on disk.
    pub fn commit(&self, b: SegmentBuild, evict_session: bool) -> Result<u64, PutError> {
        let SegmentBuild { id, writer, manifest, cost } = b;
        // an empty segment (the encoder's probe among them) is dropped unfinished: its encoder took no frame, and a
        // device encoder's flush is not driven for nothing (found-defects 1152)
        if manifest.keys.is_empty() {
            drop(writer);
            let _ = std::fs::remove_file(self.video(id));
            return Ok(0);
        }
        let video = match writer.finish() {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_file(self.video(id));
                return Err(PutError::Io(e));
            }
        };
        let text = manifest.to_text();
        let bytes = video + text.len() as u64;
        if !self.make_room(bytes, evict_session) {
            let _ = std::fs::remove_file(self.video(id));
            // what a frame takes here is known from now: the next segment is cut to the room
            let mut ix = self.ix.lock().unwrap();
            ix.frame_bytes.0 += bytes;
            ix.frame_bytes.1 += manifest.keys.len() as u64;
            return Err(PutError::Full);
        }
        let tmp = self.dir.join(format!("{}.tmp", hex(id)));
        std::fs::write(&tmp, &text).map_err(|e| PutError::Io(e.to_string()))?;
        std::fs::rename(&tmp, self.manifest_path(id)).map_err(|e| PutError::Io(e.to_string()))?;
        let mut ix = self.ix.lock().unwrap();
        ix.seq += 1;
        let last = ix.seq;
        let mean = cost / 1000 / manifest.keys.len() as u64;
        ix.insert(id, Seg { bytes, last, w: manifest.w, h: manifest.h, fps: manifest.fps, keys: manifest.keys });
        drop(ix);
        self.folder.wrote(&self.entry(id), bytes, mean);
        Ok(bytes)
    }
}

/// The reader thread's side of the store: its channel, its thread, its address and the asks it has not yet taken.
struct Reader {
    tx: std::sync::mpsc::Sender<ReadAsk>,
    thread: std::thread::JoinHandle<()>,
    hand: kt_time::rest::Hand,
    asks: Arc<AtomicU64>,
}

impl Drop for DiskStore {
    fn drop(&mut self) {
        if let Some(r) = self.reader.lock().unwrap().take() {
            drop(r.tx);
            kt_time::shutdown::join("render-cache-read", r.thread, kt_time::shutdown::deadline());
        }
    }
}

/// The reader thread: the open segment readers, the most recently used kept.
fn read_loop(
    codec: Arc<dyn SegmentCodec>,
    rx: std::sync::mpsc::Receiver<ReadAsk>,
    me: kt_time::rest::Actor,
    asks: Arc<AtomicU64>,
    costs: Arc<Mutex<VecDeque<u64>>>,
) {
    let mut open: Vec<(PathBuf, Box<dyn SegmentReader>)> = Vec::new();
    loop {
        me.park_unless(&asks);
        let Ok(ask) = rx.recv() else { break };
        me.working("a read");
        asks.fetch_sub(1, Ordering::SeqCst);
        let (path, frame, w, h, fps, reply) = match ask {
            ReadAsk::Read { path, frame, w, h, fps, reply } => (path, frame, w, h, fps, reply),
            ReadAsk::Forget { video, manifest, reply } => {
                open.retain(|(p, _)| *p != video);
                // the folder dropped the segment and the reader's handle may have refused its removal: the one that let
                // the handle go finishes it (found-defects 1194)
                if let Some(manifest) = manifest {
                    let _ = std::fs::remove_file(manifest);
                    let _ = std::fs::remove_file(&video);
                }
                if let Some(reply) = reply {
                    let _ = reply.send(());
                }
                continue;
            }
        };
        let i = match open.iter().position(|(p, _)| *p == path) {
            Some(i) => i,
            None => match codec.reader(&path, fps) {
                Ok(r) => {
                    // which decoder reads the tier (row 775: the device's, the processor only where
                    // none opens) — once per reader, not per moment
                    let (hw, what) = match r.decoder() {
                        Ok(d) => (1, d),
                        Err(why) => (0, why),
                    };
                    trace::ev(Ev::RenderCache).aux(rc::READER).b(hw).id(trace::name(&what) as u64).emit();
                    if open.len() >= READERS {
                        open.remove(0);
                    }
                    open.push((path.clone(), r));
                    open.len() - 1
                }
                Err(_) => {
                    let _ = reply.send(None);
                    continue;
                }
            },
        };
        let r = open.remove(i);
        let mut out = Vec::new();
        let got = {
            let (p, mut rd) = r;
            let at = std::time::Instant::now();
            let ok = rd.frame(frame, w, h, &mut out).is_ok();
            if ok {
                let mut c = costs.lock().unwrap();
                if c.len() >= READ_COSTS {
                    c.pop_front();
                }
                c.push_back(at.elapsed().as_nanos() as u64);
                open.push((p, rd));
            }
            // a reader whose frame did not read back is not kept: its segment goes right after (`DiskStore::get`), and on
            // Windows an open handle kept the file from being removed (found-defects 1194). It is dropped here, before the
            // miss is answered
            ok
        };
        let _ = reply.send(got.then_some(out));
    }
}

// ---- the key on disk -----------------------------------------------------------------------------

/// The rows of every chain of the plan as the curves gave them: a changed curve arithmetic is another
/// picture under the same chain (in one process it cannot change, so the memory's key leaves it out).
fn put_rows(h: &mut Xxh3, plan: &FramePlan<'_>) {
    fn src(h: &mut Xxh3, s: &LayerSrc<'_>) {
        crate::moment_key::put_debug(h, &&*s.fx);
        for (_, r) in &s.reads {
            src(h, r);
        }
        if let LayerInput::Nest(n) = s.input.base() {
            put_rows(h, &n.plan);
        }
    }
    for layer in &plan.layers {
        match layer {
            PlanLayer::One { src: s, .. } => src(h, s),
            PlanLayer::Dissolve { a, b, .. } => {
                src(h, a);
                src(h, b);
            }
        }
    }
}

/// What a moment's picture is kept under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct DiskKey {
    /// What the picture is OF: the plan and its frames, at the size it was asked at.
    pub key: u64,
    /// What MAKES it ([`Made`]).
    pub salt: u64,
}

impl DiskKey {
    /// Both, as one number of the process's own tables.
    pub fn id(self) -> u64 {
        self.key ^ self.salt.rotate_left(29)
    }
}

/// What makes pixels outside the plan (project-cache-folder D1b).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made {
    /// The decoder's major (`avcodec_version()`).
    pub decoder: u32,
    /// The composite code outside the plugins' kernels.
    pub composite: u64,
    /// The decode's own conversion of the same file.
    pub pixels: u32,
}

include!(concat!(env!("OUT_DIR"), "/composite_path.rs"));

impl Made {
    /// What this build makes with the decoder of `major`.
    pub fn of(major: u32) -> Made {
        Made { decoder: major, composite: COMPOSITE_PATH_VERSION, pixels: kt_media::index::DECODE_PIXELS_VERSION }
    }

    /// The salt of a plan: with the versions of the plugins whose kernels run in it.
    pub fn salt(&self, plan: &FramePlan<'_>) -> u64 {
        let mut used: BTreeSet<(u8, &str)> = BTreeSet::new();
        // (a procedural source drew, a stream stage ran)
        let mut drew = (false, false);
        plugins_of(plan, &mut used, &mut drew);
        let reg = kt_model::plugin_slot::registry();
        let mut h = Xxh3::new();
        h.update(&self.decoder.to_le_bytes());
        h.update(&self.composite.to_le_bytes());
        // the deep leaves' twin of the decode's conversion (hdr-sources-to-sdr D8): a
        // 16-bit plan's pictures are another conversion of the same file, so its salt
        // moves with the deep conversion, never with the 8-bit one
        h.update(&if plan.deep { kt_media::index::DEEP_PIXELS_VERSION } else { self.pixels }.to_le_bytes());
        for (f, id) in used {
            let family = if f == 0 { Family::Fx } else { Family::Transition };
            h.update(id.as_bytes());
            h.update(&kernel_version(reg, family, id).to_le_bytes());
        }
        // what drew a leaf is not in the plan: every generator, every stream kernel
        for p in reg.plugins() {
            let m = p.manifest();
            let ran = (drew.0 && m.media.family() == Family::Generator) || (drew.1 && p.stream().is_some());
            if ran {
                h.update(m.id.as_bytes());
                h.update(&kernel_version(reg, m.media.family(), &m.id).to_le_bytes());
            }
        }
        h.digest()
    }
}

/// A plugin's version: the source it was built from and the WGSL text it runs.
pub(crate) fn kernel_version(reg: &kt_plugin_api::Registry, family: Family, id: &str) -> u64 {
    type Known = Mutex<HashMap<(Family, String, u64), u64>>;
    static WGSL: std::sync::OnceLock<Known> = std::sync::OnceLock::new();
    let source = reg.source(family, id);
    let Some(p) = reg.get(family, id) else { return source };
    let of = std::sync::Arc::as_ptr(p) as *const () as u64;
    let mut known = WGSL.get_or_init(Default::default).lock().unwrap();
    let wgsl = *known.entry((family, id.to_string(), of)).or_insert_with(|| {
        let mut h = Xxh3::new();
        match p.manifest().decl.gpu {
            kt_plugin_api::Gpu::Wgsl(t) | kt_plugin_api::Gpu::Warp(t) => h.update(t.as_bytes()),
            _ => {}
        }
        for t in p.barrier().map(|b| b.shaders()).unwrap_or_default() {
            h.update(t.as_bytes());
        }
        for s in p.compute_shaders() {
            h.update(s.text.as_bytes());
        }
        h.digest()
    });
    source.rotate_left(1) ^ wgsl
}

/// The plugins whose kernels run in a plan.
fn plugins_of<'p>(plan: &'p FramePlan<'_>, out: &mut BTreeSet<(u8, &'p str)>, drew: &mut (bool, bool)) {
    fn src<'p>(s: &'p LayerSrc<'_>, out: &mut BTreeSet<(u8, &'p str)>, drew: &mut (bool, bool)) {
        drew.0 |= s.leaf.drawn;
        drew.1 |= s.leaf.stream;
        for f in s.fx.iter() {
            if let kt_model::FxInstance::Plugin(p) = f {
                out.insert((0, &p.id));
            }
        }
        for (_, r) in &s.reads {
            src(r, out, drew);
        }
        if let LayerInput::Nest(n) = s.input.base() {
            plugins_of(&n.plan, out, drew);
        }
    }
    let mix = |m: &crate::TransMix, out: &mut BTreeSet<(u8, &'p str)>| {
        if let Some(id) = crate::transitions::plugin_id(m.mode) {
            out.insert((1, id));
        }
    };
    for layer in &plan.layers {
        match layer {
            PlanLayer::One { src: s, fade, .. } => {
                if let Some(f) = fade {
                    mix(&f.mix, out);
                }
                src(s, out, drew);
            }
            PlanLayer::Dissolve { a, b, mix: m, .. } => {
                mix(m, out);
                src(a, out, drew);
                src(b, out, drew);
            }
        }
    }
}

/// The key on disk of a plan's picture; `None` — a frame of it has no name outside this process.
pub fn disk_key(plan: &FramePlan<'_>, made: &Made) -> Option<DiskKey> {
    if !plan.durable() {
        return None;
    }
    let mut h = Xxh3::new();
    h.update(&FORMAT.to_le_bytes());
    h.update(&crate::moment_key::moment_key(plan).to_le_bytes());
    put_rows(&mut h, plan);
    Some(DiskKey { key: h.digest(), salt: made.salt(plan) })
}

// ---- what to prerender (D4) --------------------------------------------------------------------

/// The moments the prerender should compose, in order (D4): the moments measured at least `heavy_ns`
/// and not `done`, and the unmeasured neighbours of such moments that have a picture (`has_layer`) and
/// are not `done`; those inside the loop `region` first, then by their distance to `head`.
/// How far on each side of a heavy moment the prerender takes its unmeasured neighbours (found-defects
/// 826): a light one is composed once and ends the run, a heavy one goes into the run's segment.
pub const RUN_REACH: i64 = 8;

#[allow(clippy::too_many_arguments)]
pub fn candidates(
    costs: &BTreeMap<i64, u64>,
    step: i64,
    heavy_ns: u64,
    (kept, only_kept): (&BTreeSet<i64>, bool),
    done: impl Fn(i64) -> bool,
    has_layer: impl Fn(i64) -> bool,
    region: Option<(i64, i64)>,
    head: i64,
) -> Vec<i64> {
    let step = step.max(1);
    // what the display keeps is written whatever it cost, read back from where it is kept (found-defects 1153, the
    // owner's H11; disk-cache-during-play D1): the bars draw it bright, and a restart finds it so. While playing or
    // touched (`only_kept`) nothing else: composing is the rest's
    let mut out: BTreeSet<i64> = kept.iter().copied().filter(|&t| !done(t)).collect();
    for (&t, &ns) in costs.iter().filter(|_| !only_kept) {
        if ns < heavy_ns {
            continue;
        }
        if !done(t) {
            out.insert(t);
        }
        // the unmeasured moments around it, up to `RUN_REACH` on each side (found-defects 826): with one
        // neighbour, a run whose costs arrived one at a time (the playhead stepping, a scrub) grew a
        // moment a pass, each a segment of its own — a segment goes on only forward. A measured moment
        // (the preview's heavy: its own entry; any light one: the run's end) or one with no picture ends the reach; one
        // done already is passed over: the prerender's heavy measurements are not in the costs, so the reach stays within
        // `RUN_REACH` of what the person saw (found-defects 1019)
        for dir in [-1i64, 1] {
            for k in 1..=RUN_REACH {
                let n = t + dir * k * step;
                if n < 0 || costs.contains_key(&n) || !has_layer(n) {
                    break;
                }
                if !done(n) {
                    out.insert(n);
                }
            }
        }
    }
    // a run of consecutive moments is taken from its START (found-defects 776): a segment goes on
    // only forward, and taking each moment by its distance to the head, both sides alternating, cut
    // the part of a run behind the head into a segment per moment — 54 moments in 14–16 files.
    // Runs go by the loop region first, then by their distance to the head.
    let mut runs: Vec<Vec<i64>> = Vec::new();
    for t in out {
        match runs.last_mut() {
            Some(r) if r.last().is_some_and(|&l| l + step == t) => r.push(t),
            _ => runs.push(vec![t]),
        }
    }
    let inside = |r: &[i64]| region.is_some_and(|(s, e)| r.iter().any(|&t| s <= t && t < e));
    let dist = |r: &[i64]| {
        let (a, b) = (r[0], r[r.len() - 1]);
        if (a..=b).contains(&head) { 0 } else { (a - head).abs().min((b - head).abs()) }
    };
    runs.sort_by_key(|r| (!inside(r), dist(r), r[0]));
    runs.concat()
}

// ---- the player's tier ---------------------------------------------------------------------------

/// A moment the store holds: its durable key and the state it was computed at (the quality with it: a
/// moment on disk at another quality is not on disk at this one).
type OnDisk = (DiskKey, (u64, u64));

/// What the host sets (D7).
#[derive(Clone)]
pub struct Config {
    /// What writes and reads the segments: the host's hardware video codec (kt-media
    /// `segment::ffmpeg::FfmpegSegments`), a test's `RawSegments`.
    pub codec: Arc<dyn SegmentCodec>,
    /// The project's cache folder (kt-media `cache_folder::beside`).
    pub root: PathBuf,
    /// What makes the pixels outside the plan.
    pub made: Made,
    /// A cap of the frames alone ([`cap_from_env`]).
    pub cap: Option<u64>,
}

/// The player's disk tier: its configuration, the store of the display's device, the files'
/// moments on disk for the bars, the input stamp and the prerender's wake.
#[derive(Default)]
pub struct RenderCache {
    cfg: Mutex<Option<Config>>,
    store: Mutex<Option<(String, Arc<DiskStore>)>>,
    /// Held while a store is opened.
    opening: Mutex<()>,
    /// Moments the store holds: tick → (durable key, the state it was computed at).
    on_disk: Mutex<BTreeMap<i64, OnDisk>>,
    pub(crate) disk_gen: Arc<AtomicU64>,
    /// The last input's trace clock (ns); 0 — none yet.
    last_input: AtomicU64,
    /// The prerender's park and its quiet wait.
    pub(crate) wake: crate::player::Wake,
    /// A moment is being composed and waits for its frames: input wakes it (rest-is-said D9).
    composing: std::sync::atomic::AtomicBool,
    /// A heavy moment was measured since the prerender last looked.
    pub(crate) news: AtomicBool,
    /// Told when what lies on disk for the bars moved.
    notify: Mutex<Option<fn()>>,
    /// Writes and restores so far (tests, the bench).
    pub(crate) stores: AtomicU64,
    pub(crate) restores: AtomicU64,
    /// Moments the tier should hold and did not, asked (cache-graphs D2); `missed` names each once per state.
    misses: AtomicU64,
    missed: Mutex<((u64, u64), std::collections::HashSet<i64>)>,
    /// The prerender's time in the encoder, ns: each frame's push and a segment's finish (cache-graphs D2). The clock
    /// only measures here, it steers nothing.
    enc_ns: AtomicU64,
    /// Bytes read from and written to the cache folder by the frames tier (cache-graphs D2).
    read_bytes: AtomicU64,
    write_bytes: AtomicU64,
    /// The prerender is working on a moment now (tests).
    pub(crate) busy: AtomicBool,
    /// The writer has work (the Persistent cache's "writing", disk-cache-during-play D5).
    writing: AtomicBool,
    /// The kept moments offered to the writer, in order.
    offers: Mutex<VecDeque<Offer>>,
    /// The writer parks on it; an offer wakes it.
    pub(crate) write_wake: crate::player::Wake,
    /// A test's threshold of "heavy" in ns over the rule's half period (0 — the rule).
    /// The quiet a test sets (ns, 0 — `QUIET`): a stimulus of input a test thread paces with its own
    /// sleeps, which a loaded machine stretches past 1.5 s (found-defects 828).
    quiet_for_tests: AtomicU64,
    /// The wait for a read a test sets (ns, 0 — `read_wait`): a moment it expects from disk while the
    /// machine is loaded, or a disk that stands.
    read_wait_for_tests: AtomicU64,
    /// Tests: a read's wait counts from the moment it reaches the disk (or ends), not from its post (found-defects 1033).
    /// On a loaded machine the read began, or opened the store, after the displayed frame had composed and kept its
    /// moment; it then rightly asked no disk, and a test that needed the disk asked never saw it.
    read_from_start_for_tests: AtomicBool,
    /// Reads that reached the disk or ended, and their condvar (the seam above waits on it).
    read_events: Arc<(Mutex<u64>, std::sync::Condvar)>,
    heavy_for_tests: AtomicU64,
    /// The prerender parked with nothing left to do (or the cap full) since it last looked.
    settled: AtomicBool,
    /// Why the tier writes nothing on this machine (no encoder of the codec opens), once found.
    unavailable: Mutex<Option<String>>,
    /// Moments of a segment that found no room, to be taken again.
    lost: Mutex<Vec<i64>>,
    /// Kept moments the display no longer holds, with the key they were kept under: read back, they gave nothing
    /// (found-defects 1175: handed back as lost, they were offered again at once, and the writer read the same gone
    /// composites ~930 times a second for minutes after an edit).
    gone: Mutex<Vec<(i64, u64)>>,
    /// The encoder the last segment was written with.
    encoder: Mutex<Option<String>>,
    /// Moves when the encoder or the reason it writes nothing changes: what the interface says of the tier is made again
    /// only then (cache-graphs D3).
    said_gen: AtomicU64,
    /// The displayed frame's reads (gpu-waits-named): its thread waits for an answer, never for the disk.
    reads: OnceLock<LaneRef>,
    /// The writer's reads of kept composites: on a scheduler worker, never on the lowered writer itself (found-defects
    /// 1165: a lowered thread holding the device's gate and lock under load held up every frame for 28 s).
    write_reads: OnceLock<LaneRef>,
    /// Reads asked, ended, and the newest one its frame went on without.
    read_asked: AtomicU64,
    read_done: Arc<AtomicU64>,
    read_left: AtomicU64,
    /// A store that goes joins its reader, which may stand on the disk: never on the UI thread.
    closes: OnceLock<LaneRef>,
    /// The moments being read from disk now, by their disk key: a second asker of one waits for that read and takes
    /// its result (found-defects 1160: the displayed frame and the render-ahead producer each read the same moment).
    restoring: Mutex<std::collections::HashSet<u64>>,
    /// Under which present key the display was given each moment read from disk, by its disk key (found-defects 1162):
    /// the same moment planned another way (the opening's frame before its sources decoded, then while playing) is
    /// copied in the display's memo, not read from disk again. Bounded: past `RESTORED_KEYS` the memory starts again.
    restored_as: Mutex<HashMap<u64, u64>>,
    restored_one: std::sync::Condvar,
}

/// A read of one moment from disk claimed by [`RenderCache::claim_restore`]; dropped, it lets the waiters look.
pub(crate) struct RestoreClaim<'a> {
    rc: &'a RenderCache,
    disk: u64,
}

impl Drop for RestoreClaim<'_> {
    fn drop(&mut self) {
        self.rc.restoring.lock().unwrap().remove(&self.disk);
        self.rc.restored_one.notify_all();
    }
}

/// The device class a store is of.
pub(crate) fn device_id(device: &crate::video_plan::GpuBackendInfo) -> String {
    format!("{}|{}|{}", device.name, device.backend, device.driver)
}

/// How long the displayed frame waits for the disk tier's picture instead of composing it: a read and
/// its decode, and no more while playing (gpu-waits-named, found-defects 835). At rest a late picture is
/// still sooner than a composite whose sources come off the same disk.
const READ_WAIT_PLAYING: Duration = Duration::from_millis(250);
const READ_WAIT_AT_REST: Duration = Duration::from_secs(2);

/// How many disk keys the tier remembers the present key of (a few minutes of a loop at 60 fps).
const RESTORED_KEYS: usize = 16_384;

impl RenderCache {
    /// The present key the display was given the moment `disk` under, if it was read from disk.
    pub(crate) fn restored_as(&self, disk: u64) -> Option<u64> {
        self.restored_as.lock().unwrap().get(&disk).copied()
    }

    /// The moment `disk` is in the display's memo under `key`.
    pub(crate) fn note_restored(&self, disk: u64, key: u64) {
        let mut m = self.restored_as.lock().unwrap();
        if m.len() >= RESTORED_KEYS {
            m.clear();
        }
        m.insert(disk, key);
    }

    /// Claim the read of the moment `disk` from disk: `Some` — this caller reads it; `None` — another read of it stood,
    /// and it has ended now (the caller looks at what it left in the display's memo).
    pub(crate) fn claim_restore(&self, disk: u64) -> Option<RestoreClaim<'_>> {
        let mut r = self.restoring.lock().unwrap();
        if r.insert(disk) {
            return Some(RestoreClaim { rc: self, disk });
        }
        while r.contains(&disk) {
            r = self.restored_one.wait(r).unwrap();
        }
        None
    }

    pub(crate) fn read_wait(&self, playing: bool) -> Duration {
        match self.read_wait_for_tests.load(Ordering::Acquire) {
            0 if playing => READ_WAIT_PLAYING,
            0 => READ_WAIT_AT_REST,
            ns => Duration::from_nanos(ns),
        }
    }

    pub fn set_config(&self, cfg: Option<Config>) {
        *self.cfg.lock().unwrap() = cfg.filter(|_| enabled());
        let old = self.store.lock().unwrap().take();
        if let Some(old) = old {
            self.closes.get_or_init(|| Lane::open("render-cache-close", Class::Answer)).post(move |_| drop(old));
        }
        *self.unavailable.lock().unwrap() = None;
        self.said_gen.fetch_add(1, Ordering::Relaxed);
        self.on_disk.lock().unwrap().clear();
        self.disk_gen.fetch_add(1, Ordering::Relaxed);
        self.news.store(true, Ordering::Release);
        self.wake.notify();
    }

    pub fn is_on(&self) -> bool {
        self.cfg.lock().unwrap().is_some()
    }

    /// The project's cache folder and the decoder's major, for the kept mix's runs (the render-cache thread:
    /// opening it may touch the disk).
    pub(crate) fn mix_folder(&self) -> Option<(Arc<Folder>, u32)> {
        let cfg = self.cfg.lock().unwrap().clone()?;
        Some((Folder::open(&cfg.root).ok()?, cfg.made.decoder))
    }

    /// The store for the display's device, opened at the first ask.
    pub fn store(&self, device: &crate::video_plan::GpuBackendInfo) -> Option<Arc<DiskStore>> {
        let cfg = self.cfg.lock().unwrap().clone()?;
        // the device class: video is byte-equal on one device and one driver only
        let id = device_id(device);
        let open = || self.store.lock().unwrap().as_ref().filter(|(d, _)| *d == id).map(|(_, s)| s.clone());
        if let Some(s) = open() {
            return Some(s);
        }
        // one thread reads the manifests, outside the lock the bars ask under
        let _one = self.opening.lock().unwrap();
        if let Some(s) = open() {
            return Some(s);
        }
        let mut s = Folder::open(&cfg.root).and_then(|f| DiskStore::open(f, &id, cfg.cap, cfg.codec.clone())).ok()?;
        s.gone = self.disk_gen.clone();
        let s = Arc::new(s);
        *self.store.lock().unwrap() = Some((id, s.clone()));
        Some(s)
    }

    /// `false` — the store is open and knows no such picture, or a read given up on has not come back yet
    /// (a disk that stands): the displayed frame asks nothing. No file is touched.
    pub(crate) fn may_hold(&self, device: &crate::video_plan::GpuBackendInfo, key: DiskKey) -> bool {
        if self.read_done.load(Ordering::Acquire) < self.read_left.load(Ordering::Acquire) {
            return false;
        }
        let id = device_id(device);
        let store = self.store.lock().unwrap().as_ref().filter(|(d, _)| *d == id).map(|(_, s)| s.clone());
        store.is_none_or(|s| s.indexed(key))
    }

    /// Run `read` on the reads' lane and wait for it at most `bound`; a read that takes longer ends by
    /// itself and keeps what it brought.
    pub(crate) fn read_within<T: Send + 'static>(&self, bound: Duration, read: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
        let lane = self.reads.get_or_init(|| Lane::open("render-cache-restore", Class::Now));
        let (answer, reply) = kt_time::sched::Answer::new();
        struct Done(Arc<AtomicU64>);
        impl Drop for Done {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::AcqRel);
            }
        }
        let done = Done(self.read_done.clone());
        let n = self.read_asked.fetch_add(1, Ordering::AcqRel) + 1;
        let events = self.read_events.clone();
        let seen = *events.0.lock().unwrap();
        let ended = events.clone();
        lane.post(move |_| {
            let got = read();
            *ended.0.lock().unwrap() += 1;
            ended.1.notify_all();
            drop(done);
            reply.send(got);
        });
        let mut span = trace::span(Ev::FrameWait);
        if self.read_from_start_for_tests.load(Ordering::Acquire) {
            let deadline = kt_time::test_deadline();
            let mut g = events.0.lock().unwrap();
            while *g == seen && std::time::Instant::now() < deadline {
                g = events.1.wait_timeout(g, deadline.saturating_duration_since(std::time::Instant::now())).unwrap().0;
            }
        }
        let taken = answer.take_within(bound);
        if taken.is_none() {
            self.read_left.fetch_max(n, Ordering::AcqRel);
        }
        let got = taken.flatten();
        span.id(trace::cause()).aux(trace::wait::DISK).a(got.is_some() as u64);
        got
    }

    /// The key of a plan's picture as the tier keeps it.
    pub(crate) fn key(&self, plan: &FramePlan<'_>) -> Option<DiskKey> {
        let made = self.cfg.lock().unwrap().as_ref().map_or(Made::of(0), |c| c.made);
        disk_key(plan, &made)
    }

    /// Told (with no lock held) when the bars may draw otherwise: a segment written, a scan done.
    pub fn set_notify(&self, f: fn()) {
        *self.notify.lock().unwrap() = Some(f);
    }

    fn tell(&self) {
        let f = *self.notify.lock().unwrap();
        if let Some(f) = f {
            f();
        }
    }

    /// The person acted (D4): an atomic stamp, no notify.
    pub fn note_input(&self) {
        self.last_input.store(trace::now_ns().max(1), Ordering::Release);
        // a moment waiting for its frames hears it at once; at rest this stays the atomic it is
        if self.composing.load(Ordering::Acquire) {
            self.wake.notify();
        }
    }

    /// How long until the quiet is reached; `None` — it is.
    pub fn quiet_left(&self) -> Option<Duration> {
        let last = self.last_input.load(Ordering::Acquire);
        if last == 0 {
            return None;
        }
        let since = trace::now_ns().saturating_sub(last);
        let q = match self.quiet_for_tests.load(Ordering::Acquire) {
            0 => QUIET.as_nanos() as u64,
            ns => ns,
        };
        (since < q).then(|| Duration::from_nanos(q - since))
    }

    pub(crate) fn input_stamp(&self) -> u64 {
        self.last_input.load(Ordering::Acquire)
    }

    /// The moment `t` is on disk under `key` for `versions`.
    pub(crate) fn note_on_disk(&self, t: i64, key: DiskKey, versions: (u64, u64)) {
        if self.on_disk.lock().unwrap().insert(t, (key, versions)) != Some((key, versions)) {
            self.disk_gen.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The moments on disk for `versions`.
    pub(crate) fn disk_moments(&self, versions: (u64, u64)) -> Vec<i64> {
        let held = |k: &DiskKey| self.holds(*k);
        self.on_disk.lock().unwrap().iter().filter(|(_, (k, v))| *v == versions && held(k)).map(|(t, _)| *t).collect()
    }

    pub(crate) fn knows(&self, t: i64, versions: (u64, u64)) -> bool {
        let known = self.on_disk.lock().unwrap().get(&t).filter(|(_, v)| *v == versions).map(|(k, _)| *k);
        known.is_some_and(|k| self.holds(k))
    }

    /// The folder's stamps, once the prerender came to rest or ends.
    fn flush(&self) {
        let store = self.store.lock().unwrap().as_ref().map(|(_, s)| s.clone());
        if let Some(s) = store {
            s.folder.flush();
        }
    }

    /// Does the open store still hold it? The cycle may have dropped its segment since.
    fn holds(&self, key: DiskKey) -> bool {
        self.store.lock().unwrap().as_ref().is_some_and(|(_, s)| s.holds(key))
    }

    /// Writes and restores so far.
    pub fn counts(&self) -> (u64, u64) {
        (self.stores.load(Ordering::Relaxed), self.restores.load(Ordering::Relaxed))
    }

    /// The frames tier's part of [`DiskCounts`] (cache-graphs D2); the player adds the mix's.
    pub fn disk_counts(&self) -> DiskCounts {
        let l = |a: &AtomicU64| a.load(Ordering::Relaxed);
        DiskCounts {
            f_stored: l(&self.stores),
            f_hit: l(&self.restores),
            f_miss: l(&self.misses),
            enc_ns: l(&self.enc_ns),
            read_bytes: l(&self.read_bytes),
            write_bytes: l(&self.write_bytes),
            ..DiskCounts::default()
        }
    }

    /// A miss of the moment `t` in `state`, counted once (spec-engine's F1); a new state starts the set again, and it is
    /// bounded as `restored_as` is.
    pub(crate) fn note_miss_once(&self, t: i64, state: (u64, u64)) {
        let mut m = self.missed.lock().unwrap();
        if m.0 != state || m.1.len() >= RESTORED_KEYS {
            *m = (state, Default::default());
        }
        if m.1.insert(t) {
            self.misses.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A frame read back from disk: `bytes` of its segment's (the segment's mean per frame).
    pub(crate) fn note_read(&self, bytes: u64) {
        self.read_bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    /// What the tier does on this machine, for the person (Diagnostics) and the bench: `None` — off
    /// (no folder set); `Some(Err(why))` — it reads but writes nothing (no encoder of the cascade opens);
    /// `Some(Ok(encoder))` — the encoder of the segment being written or of the last one, empty before the first.
    pub fn status(&self) -> Option<Result<String, String>> {
        if !self.is_on() {
            return None;
        }
        if let Some(why) = self.unavailable.lock().unwrap().clone() {
            return Some(Err(why));
        }
        Some(Ok(self.encoder.lock().unwrap().clone().unwrap_or_default()))
    }

    /// Whether the writer has a segment open now (the Diagnostics window says "writing").
    pub fn writing(&self) -> bool {
        self.writing.load(Ordering::Acquire)
    }

    /// Whether the prerender is working on a moment now.
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    /// The prerender has nothing left to do at rest (or its cap is full) and works on nothing: the
    /// bench waits for it. A kick clears it until the thread looked again.
    pub fn settled(&self) -> bool {
        self.settled.load(Ordering::Acquire) && !self.busy()
    }

    /// Look for work now (a test that measured its moments by hand; the host after a setting).
    pub fn kick(&self) {
        self.settled.store(false, Ordering::Release);
        self.news.store(true, Ordering::Release);
        self.wake.notify();
    }

    /// A read is about to ask the disk (the seam below waits for it).
    pub(crate) fn note_disk_read(&self) {
        *self.read_events.0.lock().unwrap() += 1;
        self.read_events.1.notify_all();
    }

    /// Tests: a read's wait counts from the moment it reaches the disk or ends (found-defects 1033).
    pub fn set_read_from_start_for_tests(&self, on: bool) {
        self.read_from_start_for_tests.store(on, Ordering::Release);
    }

    /// Set the wait for a read (`None` — `read_wait`), for tests.
    pub fn set_read_wait_for_tests(&self, wait: Option<Duration>) {
        self.read_wait_for_tests.store(wait.map_or(0, |w| (w.as_nanos() as u64).max(1)), Ordering::Release);
    }

    /// Tests: "heavy" is `ns` and more instead of half a frame period (`None` — the rule). A software
    /// rasterizer composes a test's small picture far under any period.
    /// Set the quiet (`None` — `QUIET`), for tests.
    pub fn set_quiet_for_tests(&self, quiet: Option<Duration>) {
        self.quiet_for_tests.store(quiet.map_or(0, |q| (q.as_nanos() as u64).max(1)), Ordering::Release);
    }

    /// What the tier says of itself, set by a test (cache-graphs t4522): writing or not, the encoder of the last segment,
    /// why no encoder opens. The interface's control reads only these.
    pub fn set_state_for_tests(&self, writing: bool, encoder: Option<&str>, unavailable: Option<&str>) {
        self.writing.store(writing, Ordering::Release);
        *self.encoder.lock().unwrap() = encoder.map(str::to_string);
        self.said_gen.fetch_add(1, Ordering::Relaxed);
        *self.unavailable.lock().unwrap() = unavailable.map(str::to_string);
        self.said_gen.fetch_add(1, Ordering::Relaxed);
    }

    /// A generation of what the tier says of itself (its encoder, why it writes nothing): an atomic the interface reads
    /// per frame, the strings only when it moved.
    pub fn said_gen(&self) -> u64 {
        self.said_gen.load(Ordering::Relaxed)
    }

    pub fn set_heavy_for_tests(&self, ns: Option<u64>) {
        self.heavy_for_tests.store(ns.unwrap_or(0), Ordering::Release);
    }

    /// The threshold of a heavy moment for a grid step (D4).
    pub(crate) fn heavy(&self, step_ticks: i64) -> u64 {
        match self.heavy_for_tests.load(Ordering::Acquire) {
            0 => heavy_ns(step_ticks),
            ns => ns,
        }
    }
}

/// Half a frame period of a grid step in ticks, in ns: a moment that takes the device that long cannot
/// keep real time beside the display, the stream history and the decode (D4).
pub fn heavy_ns(step_ticks: i64) -> u64 {
    step_ticks.max(1) as u64 * 1_000_000_000 / kt_time::TICK_HZ as u64 / 2
}

/// An export holds the pausable classes (its vote): the prerender waits it out.
fn export_runs() -> bool {
    kt_time::sched::paused() & kt_time::sched::why::EXPORT != 0
}

/// What became of a moment the prerender took.
enum Outcome {
    /// Composed and measured heavy: its key, size and picture go into the open segment.
    Heavy(DiskKey, u32, u32, Content, u64),
    Light,
    OnDisk,
    Full,
    Stopped(u64),
    Incomplete,
    NoExec,
    /// The picture has no name outside this process.
    Unnamed,
}

/// A moment's picture on its way to the encoder: RGBA or planes as the segment takes them, or its own surface with the
/// moment in it.
enum Content {
    Bytes(Vec<u8>),
    Surface(crate::surface::Held),
}

/// The state the prerender's knowledge belongs to: the build, the versions, the quality, the region.
type StateKey = (u64, (u64, u64), kt_media::Quality, Option<(i64, i64)>);

/// The segment the prerender writes: its moments in order, the moment that would continue it, the
/// state it belongs to.
struct OpenSeg {
    /// Its encoder's surfaces as this executor draws into them, released before the encoder.
    way: Option<(crate::surface::Way, Arc<dyn crate::video_plan::VideoGpuExec>)>,
    build: SegmentBuild,
    moments: Vec<(i64, DiskKey)>,
    /// Of them, taken while the play ran (disk-cache-during-play D5).
    playing: u64,
    /// When the last moment went in: a play that keeps nothing new for [`SEGMENT_IDLE`] closes it.
    last: std::time::Instant,
    next: i64,
    state: StateKey,
    store: Arc<DiskStore>,
}

impl crate::surface::Opened for SegmentBuild {
    fn surfaces(&self) -> Result<Box<dyn crate::surface::Surfaces>, String> {
        self.writer.surfaces()
    }
    fn layout(&self) -> Option<crate::yuv::YuvLayout> {
        self.planes()
    }
}

/// Close the open segment and keep it (D2): its moments are on disk from now.
fn commit(rc: &RenderCache, seg: &mut Option<OpenSeg>) {
    let Some(s) = seg.take() else { return };
    drop(s.way);
    let encoder = s.build.encoder().to_string();
    let n = s.moments.len();
    // the encoder's flush is part of its cost: timed with the commit's write, spread over the segment's frames by V-enc
    let t0 = std::time::Instant::now();
    let done = s.store.commit(s.build, false);
    rc.enc_ns.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
    match done {
        Ok(bytes) if n > 0 => {
            rc.write_bytes.fetch_add(bytes, Ordering::Relaxed);
            let id = trace::name(&encoder) as u64;
            trace::ev(Ev::RenderCache).aux(rc::STORE).id(id).a(n as u64).b(bytes).c(s.moments[0].0 as u64).emit();
            if s.playing > 0 {
                trace::ev(Ev::RenderCache).aux(rc::DURING_PLAY).a(s.playing).c(s.moments[0].0 as u64).emit();
            }
            rc.stores.fetch_add(n as u64, Ordering::Relaxed);
            for (t, k) in &s.moments {
                rc.note_on_disk(*t, *k, s.state.1);
            }
            rc.tell();
            *rc.encoder.lock().unwrap() = Some(encoder);
            rc.said_gen.fetch_add(1, Ordering::Relaxed);
        }
        Ok(_) => {}
        Err(e) => {
            // a segment longer than the room: its moments are taken again, in shorter ones
            if e == PutError::Full && n > 1 {
                rc.lost.lock().unwrap().extend(s.moments.iter().map(|(t, _)| *t));
            }
            trace::ev(Ev::RenderCache).aux(rc::STOPPED).b(rc::why::CAP).emit();
        }
    }
}

/// The process ends under an open segment: it is left as it is, with no call to the disk and none to the
/// encoder (found-defects 972). Its file has no manifest, and the next open removes it; what its moments
/// cost is in the trace.
fn leave(seg: Option<OpenSeg>) {
    let Some(s) = seg else { return };
    let (n, first) = (s.moments.len() as u64, s.moments.first().map_or(0, |m| m.0));
    trace::ev(Ev::RenderCache).aux(rc::ABANDON).a(first as u64).b(rc::why::CLOSED).c(n).lasted(s.build.cost).emit();
    // the imports and the pool's reference call neither; what the encoder still writes is the build's
    drop(s.way);
    std::mem::forget(s.build);
}

/// Open a segment; with an executor, its encoder's surfaces as that executor draws into them.
fn open_seg(
    store: &Arc<DiskStore>,
    (w, h): (u32, u32),
    (t, step): (i64, i64),
    state: StateKey,
    exec: Option<&Arc<dyn crate::video_plan::VideoGpuExec>>,
) -> Result<OpenSeg, PutError> {
    let fps = (kt_time::TICK_HZ / step).max(1) as u32;
    let engines: Vec<_> = exec.into_iter().collect();
    let (build, way) = crate::surface::open(&engines, crate::surface::Ask::Once, || store.begin(w, h, fps));
    let way = way.ok().zip(exec.cloned());
    Ok(OpenSeg { way, build: build?, moments: Vec::new(), playing: 0, last: std::time::Instant::now(), next: t, state, store: store.clone() })
}

/// The player's `render-cache` thread (D4): parks with no clock while there is nothing to do; at rest,
/// after the quiet, composes the moments [`candidates`] names one at a time and writes the heavy ones
/// into a segment, a run of consecutive moments one video file holds.
pub(crate) fn run_prerender(parts: crate::player::PreviewParts, stop: Arc<std::sync::atomic::AtomicBool>, me: kt_time::rest::Actor) {
    use std::collections::HashSet;
    let rc = parts.rc.clone();
    let mut done: HashSet<i64> = HashSet::new();
    let mut tries: HashMap<i64, u32> = HashMap::new();
    let mut state: Option<StateKey> = None;
    let mut scanned: Option<(StateKey, i64)> = None;
    let mut worked = false;
    // it played since the stamps were last written: what it read is known to the folder at the next rest
    let mut played = false;
    let mut full = false;
    // the size an encoder was seen to open at (found-defects 813): asked before any moment composes
    let mut opens: Option<(u32, u32)> = None;
    // the planes the segments' encoder takes, learnt from the same probe: a moment is converted on the
    // composing device and the encoder gets planes (export-host-copy D4)
    let mut layout: Option<crate::yuv::YuvLayout> = None;
    let mut surfaces = false;
    let mut seg: Option<OpenSeg> = None;
    // an export's end is nobody's input (found-defects 915): parked under its vote, the thread slept on
    // until the person played or edited
    let heard = rc.clone();
    let _end = kt_time::sched::when_down(kt_time::sched::why::EXPORT, move || heard.wake.notify());
    loop {
        let seen = rc.wake.seen();
        if stop.load(Ordering::Acquire) {
            // no stamps here (found-defects 831): they are conveniences, and a rename on a saturated disk
            // stood 20 s in the kernel, where a process cannot end. Nor the open segment, when the process
            // ends with the player: the encoder's rest, the trailer and the manifest
            if kt_time::shutdown::ending() {
                leave(seg.take());
            } else {
                commit(&rc, &mut seg);
            }
            return;
        }
        rc.news.store(false, Ordering::Release);
        for t in std::mem::take(&mut *rc.lost.lock().unwrap()) {
            done.remove(&t);
        }
        // a kept moment the display let go leaves the kept set: it is offered again only once the display keeps it again
        // (`note_kept`), never at once (found-defects 1175)
        for (t, key) in std::mem::take(&mut *rc.gone.lock().unwrap()) {
            parts.forget_kept(t, key);
            done.remove(&t);
        }
        let playing = parts.transport.is_playing();
        played |= playing;
        // a play no longer stops the tier: what the play keeps is written while it plays (disk-cache-during-play D1,
        // the owner's kkt-26.12.06 I2); an export holds the device, and the tier waits it out
        if !rc.is_on() || export_runs() {
            commit(&rc, &mut seg);
            if worked {
                trace::ev(Ev::RenderCache).aux(rc::STOPPED).b(rc::why::EXPORT).emit();
                worked = false;
            }
            {
            rc.wake.park_since(&me, seen);
            me.working("a notify");
        }
            continue;
        }
        // the kept mix goes to disk first, under the same quiet (durable-history-and-mix D5): a machine with
        // no hardware encoder, or no device, keeps its mix too
        // the folder first, written or not: a restart's player restores from it before it keeps anything
        if !parts.mix.disk.has_folder()
            && let Some((folder, decoder)) = rc.mix_folder()
        {
            parts.mix.disk.set_folder(folder, decoder);
            parts.wake.notify();
        }
        let Some(display) = parts.display_exec() else {
            {
            rc.wake.park_since(&me, seen);
            me.working("a notify");
        }
            continue;
        };
        let Some(store) = rc.store(display.info()) else {
            {
            rc.wake.park_since(&me, seen);
            me.working("a notify");
        }
            continue;
        };
        // the versions before the build, and the build of them: what is looked up with an older build is
        // not known of a newer version (found-defects 979)
        let q = parts.quality();
        let versions = parts.kept_state(q);
        let built = parts.builds.latest();
        if built.seq < parts.builds.want_seq() || built.version != versions.0 {
            // a build in flight: its version's moments are the ones to make (it lands within a quiet)
            commit(&rc, &mut seg);
            {
            let d = QUIET;
            rc.wake.due_for(&me, d);
            me.working("its time");
        }
            continue;
        }
        let video = built.video.clone();
        let region = parts
            .loop_region
            .lock()
            .unwrap()
            .map(|(s, e)| (kt_time::Tick::from_audio_frames(s).0, kt_time::Tick::from_audio_frames(e).0));
        let sk = (built.seq, versions, q, region);
        if state != Some(sk) {
            commit(&rc, &mut seg);
            state = Some(sk);
            done.clear();
            tries.clear();
            full = false;
        }
        let step = video.grid.frame_step().max(1);
        let head = parts.transport.playhead().0;
        // the bars' scan: once per state and per five seconds of the playhead's place (no device)
        let bucket = head.div_euclid(5 * kt_time::TICK_HZ);
        // touched or playing, only what the play keeps is written: the scan for the bars waits for the rest
        let busy = playing || rc.quiet_left().is_some();
        if !busy && scanned != Some((sk, bucket)) {
            scanned = scan(&parts, &rc, &store, &display, &video, versions, q, region, head).then_some((sk, bucket));
            if scanned.is_none() {
                // broken off by the person: again at their rest
                {
            let d = rc.quiet_left().unwrap_or(QUIET);
            rc.wake.due_for(&me, d);
            me.working("its time");
        }
                continue;
            }
        }
        let unavailable = rc.unavailable.lock().unwrap().is_some();
        if full || unavailable {
            if std::mem::take(&mut played) {
                rc.flush();
            }
            rc.settled.store(true, Ordering::Release);
            {
            rc.wake.park_since(&me, seen);
            me.working("a notify");
        }
            continue;
        }
        // planned from what the person's preview measured and what the prerender measured light: the prerender's own
        // heavy measurements seed no reach (found-defects 1019); a light one still ends it (826, spec-engine's F1)
        let costs = parts.preview_costs.lock().unwrap().planned_at_size((q.width, q.height), rc.heavy(step));
        let kept = parts.kept_moments(q);
        let list = candidates(
            &costs,
            step,
            rc.heavy(step),
            (&kept, busy),
            |t| done.contains(&t) || rc.knows(t, versions),
            |t| !video.layers_at(kt_time::Tick(t), q).is_empty(),
            region,
            head,
        );
        // the moment that continues the open segment first: a run stays one file
        let next = seg.as_ref().map(|s| s.next).filter(|n| list.contains(n));
        let Some(t) = next.or_else(|| list.first().copied()) else {
            // touched and not playing: what only the rest composes is looked for when the quiet comes
            if !playing && let Some(left) = rc.quiet_left() {
                commit(&rc, &mut seg);
                rc.wake.due_for(&me, left);
                me.working("its time");
                continue;
            }
            commit(&rc, &mut seg);
            if worked {
                trace::ev(Ev::RenderCache).aux(rc::STOPPED).b(rc::why::DONE).emit();
            }
            // the stamps are the rest's: a play that keeps nothing new writes none
            if !busy && (std::mem::take(&mut worked) | std::mem::take(&mut played)) {
                rc.flush();
            }
            rc.settled.store(!busy, Ordering::Release);
            {
            rc.wake.park_since(&me, seen);
            me.working("a notify");
        }
            continue;
        };
        rc.settled.store(false, Ordering::Release);
        if kept.contains(&t) {
            // what the display keeps goes to the writer: it reads the composite back and encodes it on its own
            // lowered thread (disk-cache-during-play D1); this thread composes and opens the segment readers
            match offer(&parts, &rc, &store, &display, &video, t, q, versions, sk, playing) {
                Offered::Yes | Offered::Gone => {
                    done.insert(t);
                }
                // the writer holds two segments' worth: it wakes this thread when it has room
                Offered::Full => {
                    rc.wake.park_since(&me, seen);
                    me.working("a notify");
                }
            }
            continue;
        }
        if let Some(left) = rc.quiet_left() {
            commit(&rc, &mut seg);
            {
            let d = left;
            rc.wake.due_for(&me, d);
            me.working("its time");
        }
            continue;
        }
        if seg.as_ref().is_some_and(|s| (s.next != t && !s.build.is_empty()) || s.build.len() >= s.store.segment_frames(q.width, q.height)) {
            commit(&rc, &mut seg);
        }
        // an encoder at this size, asked BEFORE a moment composes (found-defects 813): the tier learnt
        // there was none only at its first heavy frame, and on a machine without one every quiet
        // composed and measured moments it could never write — the rest after a pause was not at rest
        if opens != Some((q.width, q.height)) {
            let fps = (kt_time::TICK_HZ / step).max(1) as u32;
            // where the display's own card encodes, a moment is drawn into the encoder's surface
            // (export-into-surface D8): asked here once, the verdict stands for the process
            let exec = parts.ahead.exec_for(&display);
            let (probe, way) = crate::surface::open(&exec.iter().collect::<Vec<_>>(), crate::surface::Ask::Once, || {
                store.begin(q.width, q.height, fps)
            });
            match probe {
                Ok(probe) => {
                    layout = probe.planes();
                    surfaces = way.is_ok();
                    drop(way);
                    // an empty segment leaves no file
                    let _ = store.commit(probe, false);
                    opens = Some((q.width, q.height));
                }
                Err(PutError::NoEncoder(why)) => {
                    trace::ev(Ev::RenderCache).aux(rc::STOPPED).id(trace::name(&why) as u64).b(rc::why::NO_ENCODER).emit();
                    *rc.unavailable.lock().unwrap() = Some(why);
                    rc.said_gen.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                Err(_) => {}
            }
        }
        worked = true;
        rc.busy.store(true, Ordering::Release);
        // the surface is its segment's encoder's: that is open before the moment composes
        let exec = parts.ahead.exec_for(&display);
        if surfaces && let Some(exec) = &exec {
            if seg.as_ref().is_some_and(|s| s.way.as_ref().is_some_and(|(_, e)| !Arc::ptr_eq(e, exec))) {
                commit(&rc, &mut seg);
            }
            // not for a moment nobody measured heavy: it may be light, and an encoder is not opened for it
            let heavy = costs.get(&t).is_some_and(|ns| *ns >= rc.heavy(step));
            if seg.is_none() && heavy {
                seg = open_seg(&store, (q.width, q.height), (t, step), sk, Some(exec)).ok();
            }
        }
        let way = seg.as_ref().and_then(|s| s.way.as_ref()).map(|(w, _)| w);
        let out = one(&parts, &rc, &store, &display, &video, (t, false), q, versions, layout, way, &stop);
        rc.busy.store(false, Ordering::Release);
        match out {
            Outcome::Heavy(dk, w, h, content, ns) => {
                done.insert(t);
                if seg.as_ref().is_some_and(|s| s.build.size() != (w, h)) {
                    commit(&rc, &mut seg);
                }
                if seg.is_none() {
                    match open_seg(&store, (w, h), (t, step), sk, exec.as_ref().filter(|_| surfaces)) {
                        Ok(open) => seg = Some(open),
                        Err(PutError::NoEncoder(why)) => {
                            // not even the cascade's processor steps open: the tier writes nothing here, and says why
                            trace::ev(Ev::RenderCache).aux(rc::STOPPED).id(trace::name(&why) as u64).b(rc::why::NO_ENCODER).emit();
                            *rc.unavailable.lock().unwrap() = Some(why);
                            rc.said_gen.fetch_add(1, Ordering::Relaxed);
                            worked = false;
                            continue;
                        }
                        Err(_) => continue,
                    }
                }
                let s = seg.as_mut().unwrap();
                if !s.store.room_for(s.build.len() + 1, w, h) {
                    commit(&rc, &mut seg);
                    full = true;
                    worked = false;
                    trace::ev(Ev::RenderCache).aux(rc::STOPPED).b(rc::why::CAP).emit();
                    continue;
                }
                let t0 = std::time::Instant::now();
                let pushed = match (content, layout) {
                    (Content::Surface(held), _) => s.build.push_surface(dk, held),
                    (Content::Bytes(planes), Some(_)) => s.build.push_planes(dk, &planes),
                    (Content::Bytes(rgba), None) => s.build.push(dk, &rgba),
                };
                rc.enc_ns.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                if pushed.is_ok() {
                    s.build.cost(ns);
                    s.moments.push((t, dk));
                    s.next = t + step;
                } else {
                    // a frame the encoder refused: the segment ends there, and with it the frames before (a failed
                    // encoder is not flushed, found-defects 1152); they are not taken again this run, or an encoder that
                    // fails the same way would loop at rest
                    commit(&rc, &mut seg);
                }
            }
            Outcome::Light | Outcome::OnDisk | Outcome::NoExec | Outcome::Unnamed => {
                done.insert(t);
            }
            Outcome::Full => {
                commit(&rc, &mut seg);
                full = true;
                trace::ev(Ev::RenderCache).aux(rc::STOPPED).b(rc::why::CAP).emit();
                worked = false;
            }
            Outcome::Stopped(why) => {
                commit(&rc, &mut seg);
                trace::ev(Ev::RenderCache).aux(rc::ABANDON).a(t as u64).b(why).emit();
            }
            Outcome::Incomplete => {
                let n = tries.entry(t).or_insert(0);
                *n += 1;
                if *n >= 3 {
                    trace::ev(Ev::RenderCache).aux(rc::ABANDON).a(t as u64).b(rc::why::INCOMPLETE).emit();
                    done.insert(t);
                }
            }
        }
    }
}

/// The disk moments of the loop region (or five seconds round the playhead) for the bars (D3): durable
/// keys asked of the index, no device and no decode; only when the store holds anything. `false` — the
/// person broke it off.
#[allow(clippy::too_many_arguments)]
fn scan(
    parts: &crate::player::PreviewParts,
    rc: &RenderCache,
    store: &DiskStore,
    display: &Arc<dyn crate::video_plan::VideoGpuExec>,
    video: &crate::video::VideoRenderer,
    versions: (u64, u64),
    q: kt_media::Quality,
    region: Option<(i64, i64)>,
    head: i64,
) -> bool {
    const MAX: usize = 1200;
    if store.used().1 == 0 {
        return true;
    }
    let step = video.grid.frame_step().max(1);
    let (a, b) = region.unwrap_or((head - 5 * kt_time::TICK_HZ, head + 5 * kt_time::TICK_HZ));
    let mut t = video.grid.align_floor(kt_time::Tick(a.max(0))).0;
    let (mut looked, mut found) = (0u64, 0u64);
    let input = rc.input_stamp();
    let mut whole = true;
    while t < b && (looked as usize) < MAX {
        if parts.transport.is_playing() || rc.input_stamp() != input {
            whole = false;
            break;
        }
        if !video.layers_at(kt_time::Tick(t), q).is_empty() {
            looked += 1;
            let plan = video.probe_plan(&parts.cache, kt_time::Tick(t), q);
            if display.present_key(&plan).is_some()
                && let Some(dk) = rc.key(&plan)
                && store.contains(dk)
            {
                rc.note_on_disk(t, dk, versions);
                found += 1;
            }
        }
        t += step;
    }
    trace::ev(Ev::RenderCache).aux(rc::SCAN).a(looked).b(found).emit();
    if found > 0 {
        rc.tell();
    }
    whole
}

/// A moment the display keeps, offered to the writer (disk-cache-during-play D1): what it needs to read the composite
/// back from the display's executor and to place it in a segment. No picture is copied at the offer.
pub(crate) struct Offer {
    t: i64,
    dk: DiskKey,
    /// The display executor's key of the kept composite.
    key: u64,
    step: i64,
    state: StateKey,
    store: Arc<DiskStore>,
    display: Arc<dyn crate::video_plan::VideoGpuExec>,
    playing: bool,
}

/// What became of an offer.
enum Offered {
    Yes,
    /// Nothing to write: on disk already, no name outside the process, or not presentable.
    Gone,
    /// The writer holds two segments' worth: offered again when it has room.
    Full,
}

/// Offer the kept moment `t` to the writer: every moment the display keeps is written (the owner's kkt-26.12.06 I2,
/// "encode the preview always"; H11: what the bars draw bright survives a restart), the store's cap bounds it.
#[allow(clippy::too_many_arguments)]
fn offer(
    parts: &crate::player::PreviewParts,
    rc: &Arc<RenderCache>,
    store: &Arc<DiskStore>,
    display: &Arc<dyn crate::video_plan::VideoGpuExec>,
    video: &Arc<crate::video::VideoRenderer>,
    t: i64,
    q: kt_media::Quality,
    versions: (u64, u64),
    state: StateKey,
    playing: bool,
) -> Offered {
    let plan = video.probe_plan(&parts.cache, kt_time::Tick(t), q);
    let Some(dk) = rc.key(&plan) else { return Offered::Gone };
    if store.contains(dk) {
        rc.note_on_disk(t, dk, versions);
        return Offered::Gone;
    }
    let Some(key) = display.present_key(&plan) else { return Offered::Gone };
    let step = video.grid.frame_step().max(1);
    let mut q = rc.offers.lock().unwrap();
    if q.len() >= OFFERS_MAX {
        return Offered::Full;
    }
    q.push_back(Offer { t, dk, key, step, state, store: store.clone(), display: display.clone(), playing });
    drop(q);
    rc.write_wake.notify();
    Offered::Yes
}

/// Read the composite kept under `key` back, on a worker of normal priority while the caller waits: the device's gate
/// and lock are never held by the lowered writer, whom a loaded machine starves while every frame waits for them
/// (found-defects 1165). The lane is not one a play pauses (the writer writes while playing); the read back itself goes
/// behind every present and every preview piece (the rings admit by class).
fn read_kept_aside(rc: &RenderCache, display: &Arc<dyn crate::video_plan::VideoGpuExec>, key: u64, buf: &mut Vec<u8>) -> Option<(u32, u32)> {
    let lane = rc.write_reads.get_or_init(|| Lane::open("render-cache-write-read", Class::Near));
    let (tx, rx) = std::sync::mpsc::channel();
    let (display, mut out) = (display.clone(), std::mem::take(buf));
    lane.post(move |_| {
        let _class = kt_time::sched::with_class(Class::Background);
        let got = display.read_kept(key, &mut out);
        let _ = tx.send((got, out));
    });
    let (got, out) = rx.recv().ok()?;
    *buf = out;
    got
}

/// The player's `render-cache-write` thread (disk-cache-during-play D1): a lowered leaf (it starts no thread). It takes
/// the offers in order, reads each kept composite back from the display's executor at class `background`, and feeds the
/// segment's muxer; consecutive moments of one state form a segment, which closes at a gap, at its length, at a new
/// state, or after [`SEGMENT_IDLE`] with no offer. A composite gone before it is read is reported gone: it leaves the
/// kept set until the display keeps it again (found-defects 1175). With nothing offered it parks with no clock; the
/// display, the render thread and the device callback never wait on it. The process's end leaves its open segment (found-defects 972).
pub(crate) fn run_writer(rc: Arc<RenderCache>, stop: Arc<std::sync::atomic::AtomicBool>, me: kt_time::rest::Actor) {
    let _ = kt_time::prio::ask(kt_time::prio::Want::Background);
    let mut seg: Option<OpenSeg> = None;
    let mut buf = Vec::new();
    loop {
        let seen = rc.write_wake.seen();
        if stop.load(Ordering::Acquire) || kt_time::shutdown::ending() {
            leave(seg.take());
            rc.writing.store(false, Ordering::Release);
            return;
        }
        let (o, left) = {
            let mut q = rc.offers.lock().unwrap();
            let o = q.pop_front();
            (o, q.len())
        };
        // room again: the composer may offer more
        if left + 1 == OFFERS_MAX / 2 {
            rc.wake.notify();
        }
        let Some(o) = o else {
            match seg.as_ref().map(|s| s.last.elapsed()) {
                Some(idle) if idle < SEGMENT_IDLE => {
                    rc.write_wake.due_for(&me, SEGMENT_IDLE - idle);
                    me.working("its time");
                }
                _ => {
                    commit(&rc, &mut seg);
                    rc.writing.store(false, Ordering::Release);
                    rc.write_wake.park_since(&me, seen);
                    me.working("a notify");
                }
            }
            continue;
        };
        if seg.as_ref().is_some_and(|s| {
            s.state != o.state || !Arc::ptr_eq(&s.store, &o.store) || s.next != o.t || s.build.len() >= s.store.segment_frames(s.build.size().0, s.build.size().1)
        }) {
            commit(&rc, &mut seg);
        }
        if o.store.contains(o.dk) {
            continue;
        }
        // a device that still compiles pipelines: a read now would wait behind a frame whose pipeline is still being
        // compiled (the class of 1151's poster); the offer waits at the queue's head. This only saves a worker's wait:
        // the fix of found-defects 1165 is that the read runs on a worker of normal priority (`read_kept_aside`), never
        // on this lowered thread. `read_kept` opens no decoder (invariant 5 holds)
        if o.display.warming() {
            rc.offers.lock().unwrap().push_front(o);
            rc.write_wake.due_for(&me, WARMING_LOOK);
            me.working("the device warms");
            continue;
        }
        let at = std::time::Instant::now();
        let got = read_kept_aside(&rc, &o.display, o.key, &mut buf);
        let Some((w, h)) = got else {
            // not held any more: no longer a kept moment, until the display keeps it again (found-defects 1175)
            rc.gone.lock().unwrap().push((o.t, o.key));
            rc.wake.notify();
            continue;
        };
        if seg.as_ref().is_some_and(|s| s.build.size() != (w, h)) {
            commit(&rc, &mut seg);
        }
        if seg.is_none() {
            match open_seg(&o.store, (w, h), (o.t, o.step), o.state, None) {
                Ok(s) => seg = Some(s),
                Err(PutError::NoEncoder(why)) => {
                    trace::ev(Ev::RenderCache).aux(rc::STOPPED).id(trace::name(&why) as u64).b(rc::why::NO_ENCODER).emit();
                    *rc.unavailable.lock().unwrap() = Some(why);
                    rc.said_gen.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                Err(_) => continue,
            }
        }
        let s = seg.as_mut().unwrap();
        // "writing" is said with the encoder of the segment being written, never before it opened (found-defects 1156:
        // the first segment of a run said "Writing to disk (…)", its encoder named only once it was finished)
        *rc.encoder.lock().unwrap() = Some(s.build.encoder().to_string());
        rc.said_gen.fetch_add(1, Ordering::Relaxed);
        rc.writing.store(true, Ordering::Release);
        if !s.store.room_for(s.build.len() + 1, w, h) {
            commit(&rc, &mut seg);
            trace::ev(Ev::RenderCache).aux(rc::STOPPED).b(rc::why::CAP).emit();
            continue;
        }
        let t0 = std::time::Instant::now();
        let pushed = s.build.push(o.dk, &buf);
        rc.enc_ns.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        if pushed.is_err() {
            // a frame the encoder refused: the segment ends there (found-defects 1152)
            commit(&rc, &mut seg);
            continue;
        }
        s.moments.push((o.t, o.dk));
        s.playing += u64::from(o.playing);
        s.last = std::time::Instant::now();
        s.next = o.t + o.step;
        trace::ev(Ev::RenderCache).aux(rc::KEPT).a(o.t as u64).c(o.dk.id()).id(u64::from(o.playing)).lasted(at.elapsed().as_nanos() as u64).emit();
    }
}

/// Prerender the moment `t` (D4): decode its layers at the lowest priority, advance its stream stages,
/// compose it at class `background`, measure it, write it when heavy. Stops at any input, Play, an
/// export or the close.
#[allow(clippy::too_many_arguments)]
fn one(
    parts: &crate::player::PreviewParts,
    rc: &Arc<RenderCache>,
    store: &DiskStore,
    display: &Arc<dyn crate::video_plan::VideoGpuExec>,
    video: &Arc<crate::video::VideoRenderer>,
    (t, kept): (i64, bool),
    q: kt_media::Quality,
    versions: (u64, u64),
    layout: Option<crate::yuv::YuvLayout>,
    way: Option<&crate::surface::Way>,
    stop: &Arc<std::sync::atomic::AtomicBool>,
) -> Outcome {
    use kt_time::Tick;
    let (dk, w, h) = {
        let plan = video.probe_plan(&parts.cache, Tick(t), q);
        (rc.key(&plan), plan.out_w, plan.out_h)
    };
    // a placeholder's picture, or a source whose name dies with the process: never written
    let Some(dk) = dk else { return Outcome::Unnamed };
    if store.contains(dk) {
        rc.note_on_disk(t, dk, versions);
        return Outcome::OnDisk;
    }
    if !store.has_room(store.frame_bytes(w, h)) {
        return Outcome::Full;
    }
    let Some(exec) = parts.ahead.exec_for(display) else { return Outcome::NoExec };
    let stamp = rc.input_stamp();
    let check = {
        let (stop, transport, rc) = (stop.clone(), parts.transport.clone(), rc.clone());
        move || stop.load(Ordering::Acquire) || transport.is_playing() || rc.input_stamp() != stamp || export_runs()
    };
    let why = || {
        if stop.load(Ordering::Acquire) {
            rc::why::CLOSED
        } else if parts.transport.is_playing() {
            rc::why::PLAY
        } else if export_runs() {
            rc::why::EXPORT
        } else {
            rc::why::INPUT
        }
    };
    // its device work goes behind every present and every preview piece (the rings admit by class)
    let _class = kt_time::sched::with_class(kt_time::sched::Class::Background);
    let id = trace::next_id();
    let _cause = trace::with_cause(id);
    let mut span = trace::span(Ev::Job);
    span.aux(trace::job::PRERENDER).id(id).a(t as u64);
    let at = std::time::Instant::now();
    let mut buf = Vec::new();
    let mut moved = (kt_plugin_api::stream::positions_walked(), parts.cache.video_inserted());
    // asked once; asked again once if every request came back without the frame (rest-is-said D9: no clock decides
    // that a source will not answer, row 839)
    let mut asked = 0u32;
    struct Composing<'a>(&'a RenderCache);
    impl Drop for Composing<'_> {
        fn drop(&mut self) {
            self.0.composing.store(false, Ordering::Release);
        }
    }
    rc.composing.store(true, Ordering::Release);
    let _composing = Composing(rc);
    let (dk, w, h, held) = loop {
        if check() {
            span.c(2);
            return Outcome::Stopped(why());
        }
        let missing = parts.layers_missing(video, Tick(t), q);
        if asked == 0 && missing > 0 {
            parts.request_layers(video, Tick(t), q, crate::Priority::Thumbnail);
            asked = 1;
        }
        if missing == 0 {
            if video.has_stream_stages() {
                crate::video::stop_when(trace::stop::PRERENDER, check.clone(), || video.stream_advance(&parts.cache, Tick(t), q));
            }
            // the segment's planes made on the composing device (export-host-copy D4), else RGBA
            let out = crate::video::stop_when(trace::stop::PRERENDER, check.clone(), || {
                let plan = video.frame_plan(&parts.cache, Tick(t), q);
                // into the segment's own surface (export-into-surface D8); one the encoder keeps is not waited for
                let drawn = way.zip(layout.as_ref()).and_then(|(w, l)| into_surface(&*exec, w, l, &plan));
                let (r, held) = match drawn {
                    Some((r, held)) => (r, Some(held)),
                    None => match &layout {
                        Some(l) => (exec.execute_once_yuv(&plan, l, &mut buf), None),
                        None => (exec.execute_into(&plan, &mut buf), None),
                    },
                };
                // the name of what was COMPOSED: a retune applied since the probe is another picture
                (r, rc.key(&plan), plan.out_w, plan.out_h, held)
            });
            let want = |w: u32, h: u32| layout.map_or(w as usize * h as usize * 4, |l| l.frame_bytes(w, h));
            match out {
                (Ok(true), Some(dk), w, h, held) if held.is_some() || buf.len() == want(w, h) => break (dk, w, h, held),
                (Ok(_), ..) => {}
                (Err(_), ..) => {
                    span.c(2);
                    return Outcome::Incomplete;
                }
            }
        }
        // waiting for a decode or a walk: while something moved, look again at once
        let now = (kt_plugin_api::stream::positions_walked(), parts.cache.video_inserted());
        if now != moved {
            moved = now;
            continue;
        }
        // nothing outstanding and the frame not there: the source answered without it. Asked once more; a second
        // answer without it is incomplete (three such and the moment is done for the state, as before). Only while no
        // decoder works: a stream stage's history decodes frames the moment's own layers do not name, and its compose
        // is short while they come (the review of 666d2620, finding 2: a Datamosh moment was given up in microseconds)
        if parts.layers_outstanding(video, Tick(t), q) == 0 && !parts.decoders_busy() {
            if asked >= 2 {
                span.c(2);
                return Outcome::Incomplete;
            }
            asked += 1;
            parts.request_layers(video, Tick(t), q, crate::Priority::Thumbnail);
            continue;
        }
        // parked on the next frame or any input; the bound is only the check's own step: four looks a second
        let w = rc.clone();
        parts.cache.on_next_insert("prerender", Box::new(move || w.wake.notify()));
        let seen = rc.wake.seen();
        if parts.cache.video_inserted() == moved.1 {
            rc.wake.wait_timeout_since(seen, Duration::from_millis(250));
        }
    };
    let dev = exec.last_device_ns();
    let ns = if dev > 0 { dev } else { at.elapsed().as_nanos() as u64 };
    parts.preview_costs.lock().unwrap().note_composed(Tick(t), ns, (w, h));
    span.b(ns);
    let step = video.grid.frame_step();
    let light = ns < rc.heavy(step);
    if light && !kept {
        span.c(0);
        trace::ev(Ev::RenderCache).aux(rc::LIGHT).a(t as u64).b(ns).c(dk.id()).emit();
        return Outcome::Light;
    }
    trace::ev(Ev::RenderCache).aux(if light { rc::KEPT } else { rc::HEAVY }).a(t as u64).b(ns).c(dk.id()).emit();
    span.c(1);
    Outcome::Heavy(dk, w, h, held.map_or_else(|| Content::Bytes(buf), Content::Surface), ns)
}

/// A moment drawn into a free surface of the open segment's encoder and waited for; `None` — there is none,
/// or it is not drawn into: the planes go through memory.
fn into_surface(
    exec: &dyn crate::video_plan::VideoGpuExec,
    way: &crate::surface::Way,
    layout: &crate::yuv::YuvLayout,
    plan: &crate::video_plan::FramePlan<'_>,
) -> Option<(Result<bool, crate::video_plan::GpuExecError>, crate::surface::Held)> {
    if way.size() != (plan.out_w, plan.out_h) {
        return None;
    }
    let held = way.acquire().ok().flatten()?;
    let target = way.target(exec, &held).ok()?;
    let ticket = exec.submit_surface(plan, layout, &target).ok()?;
    Some((exec.collect(ticket, &mut Vec::new()), held))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic(seed: u8, w: u32, h: u32) -> Vec<u8> {
        (0..w * h * 4).map(|i| (i as u8).wrapping_mul(seed).wrapping_add(seed)).collect()
    }

    /// Test t2980 (render-cache-disk D2, project-cache-folder D1b): the store keeps segments within its
    /// cap, least recently used out, a touched one stays; each frame reads back as written; the manifest
    /// names the codec, the encoder, the size and every key; a frame of another salt is a miss and its
    /// segment goes, nothing else; a truncated segment is a miss and removed; this process's segments
    /// are not evicted for the prerender; a codec with no encoder refuses the segment.
    #[test]
    fn t2980_the_store_keeps_segments_within_its_cap() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
        let open = |device: &str, cap: Option<u64>, codec: Arc<dyn SegmentCodec>| DiskStore::open(folder.clone(), device, cap, codec).unwrap();
        let (w, h) = (32, 16);
        let frame = (w * h * 4) as u64;
        let codec: Arc<dyn SegmentCodec> = Arc::new(RawSegments);
        let key = |key: u64| DiskKey { key, salt: 7 };
        // three segments of two frames fit, a fourth does not
        let cap = 3 * (2 * frame + 300) + frame;
        let s = open("llvmpipe|vulkan", Some(cap), codec.clone());
        let write = |s: &DiskStore, k: u64, evict: bool| {
            let mut b = s.begin(w, h, 25).unwrap();
            b.push(key(k), &pic(k as u8, w, h)).unwrap();
            b.push(key(k + 100), &pic(k as u8 + 1, w, h)).unwrap();
            s.commit(b, evict)
        };
        for k in 1..=3u64 {
            write(&s, k, true).unwrap();
        }
        assert_eq!(s.get(key(103)).unwrap(), Picture { w, h, rgba: pic(4, w, h) }, "the second frame of a segment");
        assert_eq!(s.get(key(1)).unwrap().rgba, pic(1, w, h));
        let m = s.manifest_of(key(2)).unwrap();
        assert_eq!(
            (m.codec.as_str(), m.encoder.as_str(), m.w, m.h, m.fps, m.keys.clone()),
            ("raw", "raw", w, h, 25, vec![key(2), key(102)])
        );
        assert_eq!(Manifest::parse(&m.to_text()), Some(m), "the manifest is its own text");
        // segments 3 and 1 were read: 2 is the least recently used
        write(&s, 4, true).unwrap();
        assert!(!s.contains(key(2)) && !s.contains(key(102)), "the least recently used segment goes first");
        assert!(s.contains(key(1)) && s.contains(key(3)) && s.contains(key(4)));
        assert!(s.used().0 <= cap);
        // the prerender never evicts what this process used
        assert_eq!(write(&s, 5, false), Err(PutError::Full));
        assert!(!s.contains(key(5)));
        drop(s);
        // a second process: the segments are there; what makes frame 1 changed: a miss, and its segment
        // goes with nothing else touched
        let s = open("llvmpipe|vulkan", Some(cap), codec.clone());
        assert_eq!(s.used().1, 6);
        assert!(s.has_room(2 * frame + 300), "the previous process's segments may go for the prerender");
        let id = s.ix.lock().unwrap().keys[&1].0;
        assert!(!s.contains(DiskKey { key: 1, salt: 8 }), "a frame of another salt is a miss");
        assert!(!s.video(id).exists() && !s.manifest_path(id).exists() && !s.contains(key(101)), "its segment goes");
        assert!(s.contains(key(3)) && s.contains(key(4)));
        // a truncated segment is a miss and removed
        let id = s.ix.lock().unwrap().keys[&4].0;
        let v = s.video(id);
        std::fs::write(&v, b"short").unwrap();
        assert!(s.get(key(104)).is_none() && !v.exists() && !s.contains(key(4)), "a truncated segment is a miss and removed");
        assert_eq!(s.get(key(3)).unwrap().rgba, pic(3, w, h));
        // another device has its own folder
        assert_eq!(open("radv|vulkan", Some(cap), codec).used().1, 0);
        // no encoder: no segment
        struct NoEncoder;
        impl SegmentCodec for NoEncoder {
            fn codec(&self) -> &str {
                "h264"
            }
            fn writer(&self, _: &Path, _: u32, _: u32, _: u32) -> Result<Box<dyn SegmentWriter>, String> {
                Err("no hardware encoder opens".into())
            }
            fn reader(&self, _: &Path, _: u32) -> Result<Box<dyn SegmentReader>, String> {
                Err("none".into())
            }
        }
        let n = open("x", None, Arc::new(NoEncoder));
        assert!(matches!(n.begin(w, h, 25), Err(PutError::NoEncoder(_))));
    }

    /// t3687's codec: writes raw segments, reads them through a reader that fails every frame and says in its `Drop`
    /// that it is gone.
    struct Failing(Arc<AtomicBool>);
    impl SegmentCodec for Failing {
        fn codec(&self) -> &str {
            "raw"
        }
        fn writer(&self, path: &Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn SegmentWriter>, String> {
            RawSegments.writer(path, w, h, fps)
        }
        fn reader(&self, _: &Path, _: u32) -> Result<Box<dyn SegmentReader>, String> {
            Ok(Box::new(Fail(self.0.clone())))
        }
    }
    struct Fail(Arc<AtomicBool>);
    impl SegmentReader for Fail {
        fn frame(&mut self, _: u32, _: u32, _: u32, _: &mut Vec<u8>) -> Result<(), String> {
            Err("a segment that does not read back".into())
        }
    }
    impl Drop for Fail {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// Test t3687 (found-defects 1194): a reader whose frame does not read back is dropped before the miss is answered.
    /// Its segment goes right after (`DiskStore::get`), and on Windows an open handle kept the file from being removed —
    /// under wine t2980 found the truncated segment still on disk.
    #[test]
    fn t3687_a_reader_that_failed_is_dropped_before_the_miss_is_answered() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
        let gone = Arc::new(AtomicBool::new(false));
        let s = DiskStore::open(folder, "llvmpipe|vulkan", None, Arc::new(Failing(gone.clone()))).unwrap();
        let (w, h) = (32, 16);
        let key = DiskKey { key: 1, salt: 7 };
        let mut b = s.begin(w, h, 25).unwrap();
        b.push(key, &pic(1, w, h)).unwrap();
        s.commit(b, true).unwrap();
        let video = s.video(s.ix.lock().unwrap().keys[&1].0);
        assert!(video.exists(), "the segment was written");
        assert!(s.get(key).is_none(), "a segment that does not read back is a miss");
        assert!(gone.load(Ordering::SeqCst), "the reader that failed is still open: on Windows it keeps its file");
        assert!(!video.exists() && !s.contains(key), "its segment goes");
    }

    /// t3688's codec: raw segments, every reader saying in its `Drop` that it is gone.
    struct Noting(Arc<AtomicBool>);
    impl SegmentCodec for Noting {
        fn codec(&self) -> &str {
            "raw"
        }
        fn writer(&self, path: &Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn SegmentWriter>, String> {
            RawSegments.writer(path, w, h, fps)
        }
        fn reader(&self, path: &Path, fps: u32) -> Result<Box<dyn SegmentReader>, String> {
            Ok(Box::new(Note(self.0.clone(), RawSegments.reader(path, fps)?)))
        }
    }
    struct Note(Arc<AtomicBool>, Box<dyn SegmentReader>);
    impl SegmentReader for Note {
        fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String> {
            self.1.frame(index, w, h, out)
        }
    }
    impl Drop for Note {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// Test t3688 (found-defects 1194, the class of t3687): a segment that goes while the reader thread still holds its
    /// reader — evicted for room, or a miss of another salt after a read — takes the reader with it BEFORE its file is
    /// removed: on Windows an open handle kept the file, and its bytes were counted free while it stayed.
    #[test]
    fn t3688_a_segment_that_goes_takes_its_open_reader_with_it() {
        let (w, h) = (64, 64);
        let frame = (w * h * 4) as u64;
        for by_eviction in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
            let gone = Arc::new(AtomicBool::new(false));
            // room for one segment and no more: the second evicts the first, just read and still open
            let s = DiskStore::open(folder, "llvmpipe|vulkan", Some(frame + 1000), Arc::new(Noting(gone.clone()))).unwrap();
            let key = |key: u64| DiskKey { key, salt: 7 };
            let mut b = s.begin(w, h, 25).unwrap();
            b.push(key(1), &pic(1, w, h)).unwrap();
            s.commit(b, true).unwrap();
            let first = s.video(s.ix.lock().unwrap().keys[&1].0);
            assert_eq!(s.get(key(1)).unwrap().rgba, pic(1, w, h));
            assert!(!gone.load(Ordering::SeqCst), "the reader of a segment just read was dropped");
            if by_eviction {
                let mut b = s.begin(w, h, 25).unwrap();
                b.push(key(2), &pic(2, w, h)).unwrap();
                s.commit(b, true).unwrap();
            } else {
                assert!(!s.contains(DiskKey { key: 1, salt: 8 }), "a frame of another salt is a miss");
            }
            assert!(!first.exists() && !s.contains(key(1)), "eviction {by_eviction}: the segment goes");
            assert!(gone.load(Ordering::SeqCst), "eviction {by_eviction}: the segment's reader is still open; on Windows its file stays");
        }
    }

    /// Test t3689 (found-defects 1194, the class of t3688): a segment the FOLDER dropped — Delete, `cache clear`, or
    /// the cycle out of room — while the reader thread still held its reader. The folder removes the files itself
    /// and tells the store by its list; on Windows the reader's handle refused the removal, and the file stayed,
    /// counted by nobody. The store forgets the index and hands the segment to the reader thread when it takes the
    /// list; the thread lets the reader go and finishes the removal. The lookup waits for nobody (t4901): here the
    /// test takes the thread's turn — an ask of the waiting form, answered after the hand-over — before it looks.
    #[test]
    fn t3689_a_segment_the_folder_dropped_takes_its_reader_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
        let gone = Arc::new(AtomicBool::new(false));
        let s = DiskStore::open(folder.clone(), "llvmpipe|vulkan", None, Arc::new(Noting(gone.clone()))).unwrap();
        let (w, h) = (64, 64);
        let key = DiskKey { key: 1, salt: 7 };
        let mut b = s.begin(w, h, 25).unwrap();
        b.push(key, &pic(1, w, h)).unwrap();
        s.commit(b, true).unwrap();
        let id = s.ix.lock().unwrap().keys[&1].0;
        let (video, manifest) = (s.video(id), s.manifest_path(id));
        assert_eq!(s.get(key).unwrap().rgba, pic(1, w, h), "the segment reads");
        assert!(!gone.load(Ordering::SeqCst), "its reader is open, as after any read");
        // Delete, or the cycle out of room: the folder removes the files itself and names the entry in its list
        folder.clear(Some(Tenant::Frames));
        assert!(s.get(key).is_none(), "a segment the folder dropped is a miss");
        assert!(!s.indexed(key), "and is held no more");
        s.forget(&video);
        assert!(gone.load(Ordering::SeqCst), "the reader of a segment the folder dropped is still open; on Windows its file stays");
        assert!(!video.exists() && !manifest.exists(), "its files are gone");
    }

    /// t4901's codec: raw segments, every reader standing on a latch in its `Drop` — as a decoder stands on a file of
    /// Windows — and saying, once it went, that it is gone.
    struct Latching(Arc<(Mutex<bool>, std::sync::Condvar)>, Arc<AtomicBool>);
    impl SegmentCodec for Latching {
        fn codec(&self) -> &str {
            "raw"
        }
        fn writer(&self, path: &Path, w: u32, h: u32, fps: u32) -> Result<Box<dyn SegmentWriter>, String> {
            RawSegments.writer(path, w, h, fps)
        }
        fn reader(&self, path: &Path, fps: u32) -> Result<Box<dyn SegmentReader>, String> {
            Ok(Box::new(Stand(self.0.clone(), self.1.clone(), RawSegments.reader(path, fps)?)))
        }
    }
    struct Stand(Arc<(Mutex<bool>, std::sync::Condvar)>, Arc<AtomicBool>, Box<dyn SegmentReader>);
    impl SegmentReader for Stand {
        fn frame(&mut self, index: u32, w: u32, h: u32, out: &mut Vec<u8>) -> Result<(), String> {
            self.2.frame(index, w, h, out)
        }
    }
    impl Drop for Stand {
        fn drop(&mut self) {
            let (shut, open) = &*self.0;
            let mut open_now = shut.lock().unwrap();
            while !*open_now {
                open_now = open.wait(open_now).unwrap();
            }
            self.1.store(true, Ordering::SeqCst);
        }
    }

    /// Test t4901 (the review's F1 on found-defects 1194): a lookup on the displayed frame's thread — `may_hold` —
    /// forgets a segment the cache folder dropped and hands the rest to the reader thread: it waits for nobody and
    /// touches no file. Here the reader stands on a latch in its `Drop`, and the two files the folder's removal left
    /// behind stand too (Windows: an open handle refused the removal). Before the fix the lookup waited for the reader
    /// to go, once per dropped segment, on the one thread the design keeps off the disk.
    #[test]
    fn t4901_a_lookup_hands_a_dropped_segment_over_and_waits_for_nobody() {
        use crate::video_plan::GpuBackendInfo;
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
        let latch = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        let gone = Arc::new(AtomicBool::new(false));
        let info = GpuBackendInfo { name: "latch".into(), backend: "test".into(), software: true, driver: "0".into() };
        let store = Arc::new(DiskStore::open(folder.clone(), &device_id(&info), None, Arc::new(Latching(latch.clone(), gone.clone()))).unwrap());
        let rc = Arc::new(RenderCache::default());
        *rc.store.lock().unwrap() = Some((device_id(&info), store.clone()));
        let (w, h) = (32, 16);
        let key = DiskKey { key: 1, salt: 7 };
        let mut b = store.begin(w, h, 25).unwrap();
        b.push(key, &pic(1, w, h)).unwrap();
        store.commit(b, true).unwrap();
        let id = store.ix.lock().unwrap().keys[&1].0;
        let (video, manifest) = (store.video(id), store.manifest_path(id));
        assert_eq!(store.get(key).unwrap().rgba, pic(1, w, h), "the segment reads: its reader is open");
        // Delete, or the cycle out of room: the folder drops the entry — and, as on Windows, its two files stay
        folder.clear(Some(Tenant::Frames));
        std::fs::write(&video, b"left").unwrap();
        std::fs::write(&manifest, b"left").unwrap();
        // the displayed frame's thread asks whether the moment may still be held
        let answered = Arc::new(AtomicBool::new(false));
        let (asker, device, said) = (rc.clone(), info.clone(), answered.clone());
        let frame = std::thread::spawn(move || {
            let held = asker.may_hold(&device, key);
            said.store(true, Ordering::SeqCst);
            held
        });
        // the hang guard only (t1671's rule): what is checked is the order — the answer while the reader still
        // stands — and a lookup that waited for the reader would never come back before the latch opens
        let deadline = kt_time::test_deadline();
        while !answered.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let answered_while_the_reader_stood = answered.load(Ordering::SeqCst);
        // the reader may go (the lookup of the code before the fix came back only now)
        *latch.0.lock().unwrap() = true;
        latch.1.notify_all();
        let held = frame.join().unwrap();
        assert!(answered_while_the_reader_stood, "the lookup waited for the reader thread: on the displayed frame's thread, until the reader's Drop let go");
        assert!(!held, "a segment the folder dropped is not held");
        // and the reader thread finished what the folder began, once the reader was let go
        let deadline = kt_time::test_deadline();
        while (video.exists() || manifest.exists()) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(gone.load(Ordering::SeqCst), "the reader is let go");
        assert!(!video.exists() && !manifest.exists(), "the files the folder's removal left are removed by the reader thread");
    }

    /// Test t2983 (render-cache-disk D4): the candidates are the heavy moments not done and their
    /// unmeasured neighbours with a picture, in runs of consecutive moments — the loop region's first,
    /// then by distance to the head, each from its start (found-defects 776); a light moment and what
    /// lies past it are not candidates.
    #[test]
    fn t2983_the_prerender_picks_what_was_measured_slow() {
        let step = 10;
        let heavy = 1000;
        // heavy 100, 110; light 120; unmeasured before 100; heavy 300 (done); heavy 500
        let costs: BTreeMap<i64, u64> = [(100, 2000), (110, 1500), (120, 10), (300, 5000), (500, 1000)].into();
        let done = |t: i64| t == 300;
        let has = |t: i64| t != 510;
        let none = BTreeSet::new();
        let v = candidates(&costs, step, heavy, (&none, false), done, has, None, 480);
        // 300 is on disk, its unmeasured neighbours are still measured; 120 is light, 130 lies past it,
        // 510 has no picture
        let range = |a: i64, b: i64| (a / step..=b / step).map(|i| i * step).collect::<Vec<_>>();
        let want = [range(420, 500), range(310, 380), range(220, 290), range(20, 110)].concat();
        assert_eq!(v, want, "runs nearest the head, each from its start, reaching RUN_REACH unmeasured moments");
        let v = candidates(&costs, step, heavy, (&none, false), done, has, Some((90, 115)), 480);
        assert_eq!(&v[..3], &[20, 30, 40], "the loop region's run first, from its start");
        // the head inside a run (found-defects 776): the whole run from its start, not outward from
        // the head, so it goes into one segment
        let run: BTreeMap<i64, u64> = (0..12).map(|i| (1000 + i * step, 5000)).collect();
        let v = candidates(&run, step, heavy, (&none, false), |_| false, |_| true, None, 1060);
        assert_eq!(v, (92..=119).map(|i| i * step).collect::<Vec<_>>(), "one run, its start first");
        assert!(candidates(&costs, step, 1_000_000, (&none, false), done, has, None, 0).is_empty(), "nothing heavy: nothing");
    }

    /// Test t3656 (found-defects 1165): the writer's read of a kept composite runs on a worker of normal priority, at the
    /// device class `background`, never on the lowered writer itself; its answer comes back.
    #[test]
    fn t3656_the_writer_never_holds_the_device() {
        use crate::video_plan::{FramePlan, GpuBackendInfo, GpuExecError, VideoGpuExec};
        struct Reads(GpuBackendInfo, Mutex<Vec<(String, kt_time::sched::Class)>>);
        impl VideoGpuExec for Reads {
            fn execute_into(&self, _: &FramePlan<'_>, _: &mut Vec<u8>) -> Result<bool, GpuExecError> {
                Ok(false)
            }
            fn info(&self) -> &GpuBackendInfo {
                &self.0
            }
            fn read_kept(&self, key: u64, out: &mut Vec<u8>) -> Option<(u32, u32)> {
                let me = std::thread::current().name().unwrap_or("").to_string();
                self.1.lock().unwrap().push((me, kt_time::sched::current_class()));
                out.clear();
                out.extend_from_slice(&[key as u8; 4]);
                Some((1, 1))
            }
        }
        let info = GpuBackendInfo { name: "reads".into(), backend: "test".into(), software: true, driver: "0".into() };
        let reads = Arc::new(Reads(info, Mutex::new(Vec::new())));
        let display: Arc<dyn VideoGpuExec> = reads.clone();
        let rc = Arc::new(RenderCache::default());
        let got = {
            let (rc, display) = (rc.clone(), display.clone());
            std::thread::Builder::new()
                .name("render-cache-write".into())
                .spawn(move || {
                    let mut buf = Vec::new();
                    (read_kept_aside(&rc, &display, 7, &mut buf), buf)
                })
                .unwrap()
                .join()
                .unwrap()
        };
        assert_eq!(got, (Some((1, 1)), vec![7u8; 4]), "the read's answer did not come back");
        let seen = reads.1.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert_ne!(seen[0].0, "render-cache-write", "the lowered writer held the device itself");
        assert_eq!(seen[0].1, kt_time::sched::Class::Background, "the read did not go behind the presents");
    }

    /// Test t3661 (found-defects 1162): the tier remembers under which present key each moment read from disk went into
    /// the display's memo, the newest key of a moment replacing the older, bounded.
    #[test]
    fn t3661_a_restored_moment_is_found_under_its_former_key() {
        let rc = RenderCache::default();
        assert_eq!(rc.restored_as(7), None);
        rc.note_restored(7, 70);
        assert_eq!(rc.restored_as(7), Some(70), "the moment read from disk is not remembered");
        rc.note_restored(7, 71);
        assert_eq!(rc.restored_as(7), Some(71), "the newer key does not replace the older");
        for d in 0..RESTORED_KEYS as u64 + 10 {
            rc.note_restored(1000 + d, d);
        }
        assert!(rc.restored_as.lock().unwrap().len() <= RESTORED_KEYS, "the memory is not bounded");
    }

    /// Test t3659 (found-defects 1165, spec-engine's T2): while the device still compiles pipelines the writer reads
    /// nothing: the offer waits at the queue's head, and once the device has warmed the moment is read once and written.
    #[test]
    fn t3659_the_writer_waits_out_a_warming_device() {
        use crate::video_plan::{FramePlan, GpuBackendInfo, GpuExecError, VideoGpuExec};
        use std::sync::atomic::AtomicUsize;
        const LOOKS: usize = 4;
        let (w, h) = (32u32, 16u32);
        struct Warm(GpuBackendInfo, AtomicUsize, Mutex<Vec<bool>>, (u32, u32));
        impl VideoGpuExec for Warm {
            fn execute_into(&self, _: &FramePlan<'_>, _: &mut Vec<u8>) -> Result<bool, GpuExecError> {
                Ok(false)
            }
            fn info(&self) -> &GpuBackendInfo {
                &self.0
            }
            fn warming(&self) -> bool {
                // warming for the first LOOKS looks
                self.1.fetch_add(1, Ordering::AcqRel) < LOOKS
            }
            fn read_kept(&self, _: u64, out: &mut Vec<u8>) -> Option<(u32, u32)> {
                self.2.lock().unwrap().push(self.1.load(Ordering::Acquire) <= LOOKS);
                *out = pic(9, self.3.0, self.3.1);
                Some(self.3)
            }
        }
        let info = GpuBackendInfo { name: "warm".into(), backend: "test".into(), software: true, driver: "0".into() };
        let warm = Arc::new(Warm(info, AtomicUsize::new(0), Mutex::new(Vec::new()), (w, h)));
        let display: Arc<dyn VideoGpuExec> = warm.clone();
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
        let store = Arc::new(DiskStore::open(folder, "warm|test", None, Arc::new(RawSegments)).unwrap());
        let rc = Arc::new(RenderCache::default());
        let dk = DiskKey { key: 5, salt: 7 };
        let state: StateKey = (1, (1, 1), kt_media::Quality::new(w, h), None);
        rc.offers.lock().unwrap().push_back(Offer { t: 0, dk, key: 5, step: 3600, state, store: store.clone(), display, playing: true });
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer = {
            let (rc, stop) = (rc.clone(), stop.clone());
            std::thread::spawn(move || run_writer(rc, stop, kt_time::rest::Actor::new("t3659-writer")))
        };
        rc.write_wake.notify();
        let deadline = kt_time::test_deadline();
        while !store.contains(dk) {
            assert!(std::time::Instant::now() < deadline, "the moment never reached the disk after the device warmed");
            std::thread::sleep(Duration::from_millis(10));
        }
        stop.store(true, Ordering::Release);
        rc.write_wake.notify();
        writer.join().unwrap();
        let reads = warm.2.lock().unwrap().clone();
        assert_eq!(reads, vec![false], "read while the device warmed, or more than once: {reads:?}");
        assert!(warm.1.load(Ordering::Acquire) > LOOKS, "the writer did not look at the device until it warmed");
    }

    /// Test t3662 (found-defects 1019): the disk prerender's reach comes from what the person's preview measured. Each
    /// moment it composes is measured heavy (a heavy project); with its own measurements seeding the reach it walked the
    /// whole timeline at rest for minutes after an edit. Now one seen heavy moment brings at most `RUN_REACH` moments on
    /// each side, and the passes end.
    #[test]
    fn t3662_the_prerender_reach_comes_from_the_preview_only() {
        use crate::preview_cost::PreviewCosts;
        let (step, heavy, size) = (3600i64, 1_000_000u64, (160u32, 90u32));
        let walk = |seed_composed: bool| {
            let mut costs = PreviewCosts::default();
            costs.note(kt_time::Tick(100 * step), 2 * heavy, size);
            let mut done: BTreeSet<i64> = BTreeSet::new();
            let none = BTreeSet::new();
            for _ in 0..10_000 {
                let plan = if seed_composed { costs.at_size(size) } else { costs.planned_at_size(size, heavy) };
                let list = candidates(&plan, step, heavy, (&none, false), |t| done.contains(&t), |t| t >= 0 && t < 10_000 * step, None, 0);
                let Some(&t) = list.first() else { break };
                done.insert(t);
                if seed_composed {
                    costs.note(kt_time::Tick(t), 2 * heavy, size);
                } else {
                    costs.note_composed(kt_time::Tick(t), 2 * heavy, size);
                }
            }
            done.len()
        };
        assert!(walk(true) > 1000, "the former recording no longer walks: the test would prove nothing");
        assert_eq!(walk(false), 1 + 2 * RUN_REACH as usize, "the prerender's own measurements seeded its reach");
        // spec-engine's F1: neighbours the prerender measures LIGHT end the reach (found-defects 826). A run is taken from
        // its start (776), so before the seed the far end comes first and the run is composed whole; after it the first
        // light neighbour ends it: RUN_REACH + 1, as before 1019. Once the knowledge of what it did is gone (an edit), the
        // light ones end the reach on both sides and none is composed again
        let mut costs = PreviewCosts::default();
        costs.note(kt_time::Tick(100 * step), 2 * heavy, size);
        let none = BTreeSet::new();
        let mut done: BTreeSet<i64> = BTreeSet::new();
        for _ in 0..100 {
            let list = candidates(&costs.planned_at_size(size, heavy), step, heavy, (&none, false), |t| done.contains(&t), |t| t >= 0, None, 0);
            let Some(&t) = list.iter().find(|t| **t != 100 * step) else { break };
            done.insert(t);
            costs.note_composed(kt_time::Tick(t), heavy / 2, size);
        }
        assert_eq!(done.len(), RUN_REACH as usize + 1, "light neighbours did not end the reach: {done:?}");
        done.clear();
        let again = candidates(&costs.planned_at_size(size, heavy), step, heavy, (&none, false), |t| done.contains(&t), |t| t >= 0, None, 0);
        assert!(again.iter().all(|t| *t == 100 * step), "light neighbours were composed again after the edit: {again:?}");
    }

    /// Test t3667 (found-defects 1175): a kept moment whose composite the display no longer holds is reported gone, with
    /// the key it was kept under, so the prerender takes it out of the kept set; it is not handed back as lost, which
    /// offered it again at once and spun the writer for minutes.
    #[test]
    fn t3667_a_composite_the_display_let_go_is_gone_not_lost() {
        use crate::video_plan::{FramePlan, GpuBackendInfo, GpuExecError, VideoGpuExec};
        struct Empty(GpuBackendInfo, std::sync::atomic::AtomicUsize);
        impl VideoGpuExec for Empty {
            fn execute_into(&self, _: &FramePlan<'_>, _: &mut Vec<u8>) -> Result<bool, GpuExecError> {
                Ok(false)
            }
            fn info(&self) -> &GpuBackendInfo {
                &self.0
            }
            fn read_kept(&self, _: u64, _: &mut Vec<u8>) -> Option<(u32, u32)> {
                self.1.fetch_add(1, Ordering::AcqRel);
                None
            }
        }
        let info = GpuBackendInfo { name: "empty".into(), backend: "test".into(), software: true, driver: "0".into() };
        let empty = Arc::new(Empty(info, std::sync::atomic::AtomicUsize::new(0)));
        let display: Arc<dyn VideoGpuExec> = empty.clone();
        let dir = tempfile::tempdir().unwrap();
        let folder = Folder::open(&dir.path().join("kinetren-cache")).unwrap();
        let store = Arc::new(DiskStore::open(folder, "empty|test", None, Arc::new(RawSegments)).unwrap());
        let rc = Arc::new(RenderCache::default());
        let state: StateKey = (1, (1, 1), kt_media::Quality::new(32, 16), None);
        rc.offers.lock().unwrap().push_back(Offer { t: 7200, dk: DiskKey { key: 9, salt: 7 }, key: 90, step: 3600, state, store, display, playing: true });
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer = {
            let (rc, stop) = (rc.clone(), stop.clone());
            std::thread::spawn(move || run_writer(rc, stop, kt_time::rest::Actor::new("t3667-writer")))
        };
        rc.write_wake.notify();
        let deadline = kt_time::test_deadline();
        while rc.gone.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < deadline, "the gone composite was never reported");
            std::thread::sleep(Duration::from_millis(5));
        }
        stop.store(true, Ordering::Release);
        rc.write_wake.notify();
        writer.join().unwrap();
        assert_eq!(*rc.gone.lock().unwrap(), vec![(7200, 90)], "not reported gone with its key");
        assert!(rc.lost.lock().unwrap().is_empty(), "handed back as lost: it would be offered again at once");
        assert_eq!(empty.1.load(Ordering::Acquire), 1, "read more than once");
    }

    /// Test t3653 (found-defects 1160): one read of a moment from disk at a time — a second asker waits for the first
    /// read and does not read it again; another moment is read alongside.
    #[test]
    fn t3653_one_read_of_a_moment_at_a_time() {
        // found-defects 1160: the displayed frame and the render-ahead producer read the same moment from disk at once
        let rc = std::sync::Arc::new(RenderCache::default());
        let first = rc.claim_restore(7).expect("the first asker reads");
        assert!(rc.claim_restore(8).is_some(), "another moment is read alongside");
        let (tx, rx) = std::sync::mpsc::channel();
        let second = {
            let rc = rc.clone();
            std::thread::spawn(move || {
                let got = rc.claim_restore(7).is_some();
                tx.send(()).unwrap();
                got
            })
        };
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "the second asker did not wait for the read");
        drop(first);
        rx.recv_timeout(kt_time::TEST_WAIT).expect("the second asker never saw the read end");
        assert!(!second.join().unwrap(), "the second asker read the moment again");
        assert!(rc.claim_restore(7).is_some(), "a later lap may read it again");
    }

    /// Test t3647 (found-defects 1153, the owner's H11): the moments the display keeps are candidates whatever they
    /// cost — a light played loop is written and survives a restart; one already on disk is not.
    #[test]
    fn t3647_the_kept_moments_are_written_whatever_they_cost() {
        let step = 10;
        let light: BTreeMap<i64, u64> = (0..5).map(|i| (100 + i * step, 10)).collect();
        let kept: BTreeSet<i64> = light.keys().copied().collect();
        let v = candidates(&light, step, 1000, (&kept, false), |t| t == 120, |_| true, Some((100, 150)), 0);
        assert_eq!(v, vec![100, 110, 130, 140], "the kept light moments, those on disk left out");
        let none = BTreeSet::new();
        assert!(candidates(&light, step, 1000, (&none, false), |_| false, |_| true, None, 0).is_empty(), "light, not kept: nothing");
    }

    /// Test t4530 (disk-cache-during-play D1, spec-engine's ruling of 2026-12-06): a light moment the play kept is a
    /// candidate, as a heavy one is — the store's cap bounds what is written, not its cost; while playing or touched only
    /// kept moments are candidates (composing an unkept heavy one is the rest's), at rest the heavy rule adds the
    /// measured slow ones.
    #[test]
    fn t4530_every_kept_moment_is_written_and_composing_is_the_rests() {
        let step = 10;
        let costs: BTreeMap<i64, u64> = [(100, 50), (200, 5_000)].into_iter().collect();
        let kept: BTreeSet<i64> = [100].into_iter().collect();
        let all = candidates(&costs, step, 1000, (&kept, false), |_| false, |_| false, None, 0);
        assert!(all.contains(&100) && all.contains(&200), "at rest, the kept light one and the heavy one: {all:?}");
        let playing = candidates(&costs, step, 1000, (&kept, true), |_| false, |_| false, None, 0);
        assert_eq!(playing, vec![100], "while playing, only what the play kept");
    }
}
