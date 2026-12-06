//! The kept final mix on disk (durable-history-and-mix D2, D5): runs of whole bursts in the project's cache
//! folder (`mix/v<FORMAT>/`), written at rest and restored ahead of the playhead after a restart.
//!
//! - **The key** of a burst is its DURABLE scene: the in-process `scene_hash` mixed with the salt of what
//!   makes the sound (the decoder's major, [`crate::mix::AUDIO_PATH_VERSION`], the kernels of the audio
//!   plugins heard, the sound identities of the media heard — `AudioRenderer::sound_salt`). A burst whose
//!   media has no identity is never written.
//! - **The form**: blocks of [`BLOCK`] bursts per context, grid-aligned. `<block>.blk` holds the samples
//!   (raw interleaved f32, a whole burst per slot), `<block>.man` the durable scene of each slot (0 —
//!   none) and is written LAST: a block without its manifest is a miss. Both are one entry of the folder.
//! - **No thread of a picture or of the sound calls the disk**: the writes go on the `mix-disk` lane
//!   (class background), the reads on `mix-restore` (class near: the look-ahead, while playing). A read's
//!   bursts reach the render thread over a bounded ring it drains at the top of a pass, into its store as
//!   first recordings (invariant 2: it opens no file).
//! - **The bars** show what is restored: the window ahead of the playhead and the loop region are read as
//!   soon as the prefetch thread passes, so the kept band is the store's (runs elsewhere on disk show once
//!   the playhead nears them).

use crate::mix::MixCtx;
use kt_media::cache_folder::Folder;
use kt_time::{AUDIO_BURST_FRAMES, AUDIO_CHANNELS};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

/// The layout's version: a change of the files or of the key's fields moves it.
pub const FORMAT: u32 = 1;
/// Bursts per block file (≈1.4 s, 512 KiB of samples).
pub const BLOCK: i64 = 64;
const KIND_BLK: &[u8; 4] = b"KMXB";
const KIND_MAN: &[u8; 4] = b"KMXM";
const UNIT_SAMPLES: usize = AUDIO_BURST_FRAMES * AUDIO_CHANNELS;
/// Whole bursts handed to the writer and not written yet, at most: the store's base in bursts (64 MB,
/// 2.9 minutes). The samples are the store's own `Arc`s, so this holds no copy while the store keeps them;
/// past it the oldest go (a play longer than that between two rests keeps its last 2.9 minutes on disk).
const PENDING_MAX: usize = crate::mix::MIX_BUDGET_BYTES / (UNIT_SAMPLES * 4);
/// Blocks remembered as asked; past it the memory starts again (a block is then asked once more).
const ASKED_MAX: usize = 4096;
/// Restored bursts in flight to the render thread.
const RING: usize = 256;

/// A whole burst the render thread kept: shared with its store, never written to again.
#[derive(Clone)]
pub struct Whole {
    pub ctx: MixCtx,
    pub k: i64,
    pub scene: u64,
    pub data: Arc<[f32]>,
}

/// The durable scene of a burst: its scene under the salt of what made its sound. Never 0 (0 marks an
/// empty slot).
pub fn durable(scene: u64, salt: u64) -> u64 {
    let mut h = xxhash_rust::xxh3::Xxh3::new();
    h.update(&scene.to_le_bytes());
    h.update(&salt.to_le_bytes());
    h.digest().max(1)
}

fn ctx_dir(ctx: MixCtx) -> String {
    match ctx {
        MixCtx::Linear => "lin".to_string(),
        MixCtx::Lap(s, e) => format!("lap-{s}-{e}"),
    }
}

fn rel(ctx: MixCtx, block: i64, ext: &str) -> String {
    format!("mix/v{FORMAT}/{}/{block}.{ext}", ctx_dir(ctx))
}

/// The block a burst lies in, and its slot there.
pub fn block_of(k: i64) -> (i64, usize) {
    (k.div_euclid(BLOCK), k.rem_euclid(BLOCK) as usize)
}

/// The durable scenes of a block's slots (0 — empty), when its manifest is there.
pub fn read_manifest(folder: &Folder, ctx: MixCtx, block: i64) -> Option<Vec<u64>> {
    let b = folder.read(&rel(ctx, block, "man"), KIND_MAN, FORMAT)?;
    (b.len() == BLOCK as usize * 8).then(|| b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
}

fn read_samples(folder: &Folder, ctx: MixCtx, block: i64) -> Option<Vec<f32>> {
    let b = folder.read(&rel(ctx, block, "blk"), KIND_BLK, FORMAT)?;
    (b.len() == BLOCK as usize * UNIT_SAMPLES * 4)
        .then(|| b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
}

/// Write `units` (slot, durable scene, samples) into the block, over what it held: the samples first, the
/// manifest last. `false` — the folder had no room, or the disk refused.
pub fn write_block(folder: &Folder, ctx: MixCtx, block: i64, units: &[(usize, u64, Arc<[f32]>)], cost_us: u64) -> bool {
    let (mut man, mut samples) = match (read_manifest(folder, ctx, block), read_samples(folder, ctx, block)) {
        (Some(m), Some(s)) => (m, s),
        _ => (vec![0u64; BLOCK as usize], vec![0f32; BLOCK as usize * UNIT_SAMPLES]),
    };
    let mut moved = false;
    // the manifest as it stands, the changing slots emptied: written before the samples, so a torn write
    // leaves a block whose manifest names none of what was being replaced
    let mut guard = man.clone();
    for (slot, d, data) in units {
        if man[*slot] == *d || data.len() != UNIT_SAMPLES {
            continue;
        }
        man[*slot] = *d;
        guard[*slot] = 0;
        samples[slot * UNIT_SAMPLES..(slot + 1) * UNIT_SAMPLES].copy_from_slice(data);
        moved = true;
    }
    if !moved {
        return true;
    }
    let blk: Vec<u8> = samples.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mb: Vec<u8> = man.iter().flat_map(|v| v.to_le_bytes()).collect();
    if !folder.ask_room((blk.len() + mb.len()) as u64) {
        return false;
    }
    // never removed: the two files are one entry of the folder, and a removal told to it would take the
    // samples' bytes out of its count too (spec-engine R1). Each write counts its own file's change.
    let gb: Vec<u8> = guard.iter().flat_map(|v| v.to_le_bytes()).collect();
    let ok = folder.write(&rel(ctx, block, "man"), KIND_MAN, FORMAT, &gb).is_ok()
        && folder.write(&rel(ctx, block, "blk"), KIND_BLK, FORMAT, &blk).is_ok()
        && folder.write(&rel(ctx, block, "man"), KIND_MAN, FORMAT, &mb).is_ok();
    // the writes counted their bytes; a render cost would be told with `wrote` and the bytes the file holds
    // (D11 M2: none is carried yet — `wrote(rel, 0, …)` set the entry's bytes to nothing)
    let _ = cost_us;
    ok
}

/// A block's slots to write: (slot, durable scene, samples).
pub type Slots = Vec<(usize, u64, Arc<[f32]>)>;

/// A slot a restore wants: (slot, scene, durable scene).
pub type Want = (usize, u64, u64);

/// What the planner last asked for: (build, the playhead's block, the region).
type Planned = Option<(u64, i64, Option<(i64, i64)>)>;

/// A medium's durable sound identity, `None` — none (a burst it is heard in is not kept on disk).
pub type Ident = Arc<dyn Fn(kt_model::MediaId) -> Option<u64> + Send + Sync>;

/// How far ahead of the playhead the restore looks (8 s).
const AHEAD_BURSTS: i64 = 8 * 48_000 / AUDIO_BURST_FRAMES as i64;

/// What one restore asks: a block of a context, and the slots it wants with their scene and durable
/// scene under the build that asked.
pub struct Ask {
    pub ctx: MixCtx,
    pub block: i64,
    pub want: Vec<Want>,
}

/// The kept mix's disk tier of a player: what the render thread handed over for writing, the ring of
/// restored bursts back to it, the bursts the bars may show as restorable, and the lanes.
pub struct MixDisk {
    pending: Mutex<VecDeque<Whole>>,
    ring_in: Mutex<rtrb::Producer<Whole>>,
    ring_out: Mutex<rtrb::Consumer<Whole>>,
    /// Blocks asked of the disk under a durable scene set already (a miss is not asked again).
    asked: Mutex<HashSet<(MixCtx, i64, u64)>>,
    writes: Mutex<Option<kt_time::sched::LaneRef>>,
    /// The project's cache folder and the salt of this build and decoder, once the writer opened it.
    folder: Mutex<Option<(Arc<Folder>, u64)>>,
    /// A medium's durable sound identity (the player's `MediaParts`).
    ident: Mutex<Option<Ident>>,
    /// What the planner last asked for: (build, playhead block, region).
    planned: Mutex<Planned>,
    reads: Mutex<Option<kt_time::sched::LaneRef>>,
    /// Bursts written and restored so far (tests, the trace).
    pub written: std::sync::atomic::AtomicU64,
    pub restored: std::sync::atomic::AtomicU64,
    /// Read jobs posted and ended (tests wait for the lane by them).
    pub reads_posted: std::sync::atomic::AtomicU64,
    pub reads_done: std::sync::atomic::AtomicU64,
}

impl Default for MixDisk {
    fn default() -> Self {
        let (p, c) = rtrb::RingBuffer::new(RING);
        MixDisk {
            pending: Mutex::new(VecDeque::new()),
            ring_in: Mutex::new(p),
            ring_out: Mutex::new(c),
            asked: Mutex::default(),
            writes: Mutex::default(),
            folder: Mutex::default(),
            ident: Mutex::default(),
            planned: Mutex::default(),
            reads: Mutex::default(),
            written: Default::default(),
            restored: Default::default(),
            reads_posted: Default::default(),
            reads_done: Default::default(),
        }
    }
}

impl std::fmt::Debug for MixDisk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MixDisk").finish_non_exhaustive()
    }
}

impl MixDisk {
    /// The render thread hands over whole bursts it has not handed before (at its publish, ≤ 4 a second).
    pub fn hand(&self, units: impl Iterator<Item = Whole>) {
        let mut p = self.pending.lock().unwrap();
        for u in units {
            if p.len() >= PENDING_MAX {
                p.pop_front();
            }
            p.push_back(u);
        }
    }

    /// What is waiting to be written (the writer's step takes it all).
    pub fn take_pending(&self) -> Vec<Whole> {
        self.pending.lock().unwrap().drain(..).collect()
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.lock().unwrap().is_empty()
    }

    /// The render thread's drain: restored bursts, at most `max`.
    /// `true` — bursts are left in the ring: the caller passes again before it parks (found-defects 1153: a paused
    /// render thread drained one pass of a restart's restore and the rest waited for Play).
    pub fn drain(&self, max: usize, mut f: impl FnMut(Whole)) -> bool {
        let Ok(mut c) = self.ring_out.try_lock() else { return false };
        for _ in 0..max {
            match c.pop() {
                Ok(w) => f(w),
                Err(_) => return false,
            }
        }
        !c.is_empty()
    }

    /// Post the writes of `blocks` (context, block, its slots) on the `mix-disk` lane.
    pub fn post_writes(self: &Arc<Self>, folder: Arc<Folder>, blocks: HashMap<(MixCtx, i64), Slots>, cost_us: u64) {
        if blocks.is_empty() {
            return;
        }
        let me = self.clone();
        let mut lane = self.writes.lock().unwrap();
        let lane = lane.get_or_insert_with(|| kt_time::sched::Lane::open("mix-disk", kt_time::sched::Class::Background));
        lane.post(move |ctx| {
            for ((c, b), units) in blocks {
                if ctx.cancelled() || kt_time::shutdown::ending() {
                    return;
                }
                if write_block(&folder, c, b, &units, cost_us) {
                    me.written.fetch_add(units.len() as u64, std::sync::atomic::Ordering::Relaxed);
                    let mut asked = me.asked.lock().unwrap();
                    asked.retain(|(ac, ab, _)| !(*ac == c && *ab == b));
                }
            }
        });
    }

    /// Post the reads of `asks` on the `mix-restore` lane, each block once per durable set; the matching
    /// bursts go into the ring. `wake` — told when bursts were put in.
    pub fn post_reads(self: &Arc<Self>, folder: Arc<Folder>, asks: Vec<Ask>, wake: impl Fn() + Send + 'static) {
        let asks: Vec<Ask> = {
            let mut asked = self.asked.lock().unwrap();
            if asked.len() > ASKED_MAX {
                asked.clear();
            }
            asks.into_iter()
                .filter(|a| {
                    let set = a.want.iter().fold(0u64, |h, (_, _, d)| h.rotate_left(5) ^ d);
                    asked.insert((a.ctx, a.block, set))
                })
                .collect()
        };
        if asks.is_empty() {
            return;
        }
        let me = self.clone();
        self.reads_posted.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        let mut lane = self.reads.lock().unwrap();
        let lane = lane.get_or_insert_with(|| kt_time::sched::Lane::open("mix-restore", kt_time::sched::Class::Near));
        lane.post(move |ctx| {
            let mut put = 0u64;
            for a in asks {
                if ctx.cancelled() {
                    break;
                }
                let Some(man) = read_manifest(&folder, a.ctx, a.block) else { continue };
                if !a.want.iter().any(|(s, _, d)| man[*s] == *d) {
                    continue;
                }
                let Some(samples) = read_samples(&folder, a.ctx, a.block) else { continue };
                // a block rewritten between the two reads: its manifest moved, and what was read is not it
                if read_manifest(&folder, a.ctx, a.block).as_deref() != Some(&man[..]) {
                    continue;
                }
                for (slot, scene, d) in &a.want {
                    if man[*slot] != *d {
                        continue;
                    }
                    let data: Arc<[f32]> = samples[slot * UNIT_SAMPLES..(slot + 1) * UNIT_SAMPLES].into();
                    let k = a.block * BLOCK + *slot as i64;
                    let mut w = Whole { ctx: a.ctx, k, scene: *scene, data };
                    // the loader waits for room, the render thread never does: a full ring is drained at its
                    // next pass, which the wake asks for
                    loop {
                        match me.ring_in.lock().unwrap().push(w) {
                            Ok(()) => break,
                            Err(rtrb::PushError::Full(back)) => w = back,
                        }
                        if ctx.cancelled() || kt_time::shutdown::ending() {
                            me.reads_done.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
                            return;
                        }
                        wake();
                        std::thread::sleep(std::time::Duration::from_millis(4));
                    }
                    put += 1;
                }
            }
            if put > 0 {
                me.restored.fetch_add(put, std::sync::atomic::Ordering::Relaxed);
                wake();
            }
            me.reads_done.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        });
    }
}

impl MixDisk {
    pub fn set_ident(&self, f: Ident) {
        *self.ident.lock().unwrap() = Some(f);
    }

    /// The folder and the build's salt (the writer, on the render-cache thread: it may touch the disk).
    pub fn set_folder(&self, folder: Arc<Folder>, decoder: u32) {
        let mut h = xxhash_rust::xxh3::Xxh3::new();
        h.update(&decoder.to_le_bytes());
        h.update(&crate::mix::AUDIO_PATH_VERSION.to_le_bytes());
        *self.folder.lock().unwrap() = Some((folder, h.digest()));
    }

    pub fn has_folder(&self) -> bool {
        self.folder.lock().unwrap().is_some()
    }

    fn salted(&self, r: &crate::audio::AudioRenderer, k: i64, scene: u64, reels: &mut HashMap<usize, Option<u64>>) -> Option<u64> {
        let base = self.folder.lock().unwrap().as_ref()?.1;
        let ident = self.ident.lock().unwrap().clone()?;
        let u = AUDIO_BURST_FRAMES as i64;
        let salt = r.sound_salt(k * u..(k + 1) * u, &*ident, reels)?;
        Some(durable(scene, base ^ salt.rotate_left(17)))
    }

    /// The writer's step (the render-cache thread, at rest): the handed bursts still heard at the scene
    /// they were kept at go to their blocks, under their durable scene.
    pub fn write_pending(self: &Arc<Self>, r: &crate::audio::AudioRenderer) -> usize {
        let Some(folder) = self.folder.lock().unwrap().as_ref().map(|f| f.0.clone()) else { return 0 };
        let u = AUDIO_BURST_FRAMES as i64;
        let mut blocks: HashMap<(MixCtx, i64), Slots> = HashMap::new();
        let mut n = 0;
        let mut reels = HashMap::new();
        for w in self.take_pending() {
            if r.scene_hash(w.k * u..(w.k + 1) * u) != w.scene {
                continue;
            }
            let Some(d) = self.salted(r, w.k, w.scene, &mut reels) else { continue };
            let (b, slot) = block_of(w.k);
            blocks.entry((w.ctx, b)).or_default().push((slot, d, w.data));
            n += 1;
        }
        self.post_writes(folder, blocks, 0);
        n
    }

    /// The restore's planner (the prefetch thread): the bursts ahead of the playhead and of the loop
    /// region that the store does not hold, asked of their blocks under the current build. Asks again
    /// only when the build, the playhead's block or the region moved.
    pub fn plan(
        self: &Arc<Self>,
        r: &crate::audio::AudioRenderer,
        build: u64,
        head: i64,
        region: Option<(i64, i64)>,
        held: &crate::mix::MixRuns,
        wake: impl Fn() + Send + 'static,
    ) {
        let Some(folder) = self.folder.lock().unwrap().as_ref().map(|f| f.0.clone()) else { return };
        let u = AUDIO_BURST_FRAMES as i64;
        let k0 = head.div_euclid(u);
        let key = (build, block_of(k0).0, region);
        {
            let mut p = self.planned.lock().unwrap();
            if *p == Some(key) {
                return;
            }
            *p = Some(key);
        }
        let mut want: Vec<(MixCtx, i64)> = (k0..k0 + AHEAD_BURSTS).map(|k| (MixCtx::Linear, k)).collect();
        if let Some((rs, re)) = region.filter(|(s, e)| e > s) {
            want.extend((rs.div_euclid(u)..re.div_euclid(u)).map(|k| (MixCtx::Lap(rs, re), k)));
            want.extend((rs.div_euclid(u)..re.div_euclid(u)).map(|k| (MixCtx::Linear, k)));
        }
        // the window ahead and the region overlap: a burst asked twice came through the ring twice
        want.sort_unstable();
        want.dedup();
        let mut asks: HashMap<(MixCtx, i64), Vec<Want>> = HashMap::new();
        let mut reels = HashMap::new();
        for (ctx, k) in want {
            if held.covers(ctx, k * u..(k + 1) * u) {
                continue;
            }
            let scene = r.scene_hash(k * u..(k + 1) * u);
            let Some(d) = self.salted(r, k, scene, &mut reels) else { continue };
            let (b, slot) = block_of(k);
            asks.entry((ctx, b)).or_default().push((slot, scene, d));
        }
        let asks = asks.into_iter().map(|((ctx, block), want)| Ask { ctx, block, want }).collect();
        self.post_reads(folder, asks, wake);
    }
}
