//! The magic wand (magic-wand-mask D2): from a picture and a wand's seeds to closed contours in the picture's
//! normalized coordinates, which the one mask rasterizer (`mask.rs`) then draws with the mask's feather, falloff and
//! expansion. Integers until the contour; the contour runs where the colour crosses the tolerance BETWEEN pixel centres
//! (a linear interpolation of the field, IEEE-exact operations only), so the edge is anti-aliased and the same bits come
//! out on every run of one machine.
//!
//! 1. The picture is reduced by a box mean to at most `ANALYSIS_W` wide (an integer factor).
//! 2. A seed's colour is the mean of the 3×3 analysis pixels around it, read from the picture every frame.
//! 3. A pixel's distance to a colour: the largest channel difference (RGB), `|ΔY|` (luma) or `max(|ΔCb|, |ΔCr|)`
//!    (chroma), Rec.709 integers, on the 0..255 scale; within the tolerance when `d·100 ≤ tol·255`.
//! 4. Each add seed grows a 4-connected region of pixels within the tolerance of ITS colour (or, `range`, takes every
//!    such pixel); their union, minus the regions of the subtract seeds.
//! 5. `fill` joins every hole; without it holes and islands under `SPECK` pixels go (sensor noise is not a shape).
//! 6. The field `tol − distance` to the nearest add colour, its sign forced by the region (half a unit at least),
//!    traced by marching squares; a saddle takes the side of the cell's mean. Contours are wound with the region on one
//!    side, so a hole runs the other way and the rasterizer's non-zero rule cuts it.

use std::sync::{Arc, Mutex};

use kt_model::{MaskShape, Seed, WandSpace};

/// The widest the picture is analysed at (a wider one is reduced by an integer box mean).
pub const ANALYSIS_W: u32 = 960;
/// Regions and holes smaller than this many analysis pixels are dropped without `fill`.
pub const SPECK: usize = 16;

/// Where a wand's picture bytes live: a decoded frame the plan already holds, or a sub-composite read back. Shared, never
/// copied (the owner: shared memory, no copies).
pub trait WandBytes: Send + Sync {
    /// Tightly packed RGBA of the picture.
    fn rgba(&self) -> &[u8];
}

impl WandBytes for Vec<u8> {
    fn rgba(&self) -> &[u8] {
        self
    }
}

/// A picture a wand reads: tightly packed RGBA, `w × h`, and the identity of its content (the memo's key; two pictures
/// with one `id` are the same bytes). A picture known by identity alone carries no bytes but the contours its check
/// found (`known`, by shape): a memo shared by preview, export and thumbnails may evict them between the check and
/// the use, and an empty mask must never be drawn for that (spec-features' review).
#[derive(Clone)]
pub struct WandPicture {
    pub w: u32,
    pub h: u32,
    pub rgba: Arc<dyn WandBytes>,
    pub id: u64,
    pub known: Arc<Vec<(String, Arc<Contours>)>>,
}

impl WandPicture {
    /// A picture of its bytes.
    pub fn new(w: u32, h: u32, rgba: Arc<dyn WandBytes>, id: u64) -> WandPicture {
        WandPicture { w, h, rgba, id, known: Arc::new(Vec::new()) }
    }
    /// A picture known by its identity alone, with the contours of each shape the check found (`shape_key` → contours):
    /// a sub-composite not read back again.
    pub fn known(id: u64, w: u32, h: u32, known: Vec<(String, Arc<Contours>)>) -> WandPicture {
        WandPicture { w, h, rgba: Arc::new(Vec::new()), id, known: Arc::new(known) }
    }
}

/// The key a shape is known by in a picture's `known` list.
pub fn shape_key(shape: &MaskShape) -> String {
    format!("{shape:?}")
}

/// The size a picture of `w × h` is analysed at: the same aspect, at most `ANALYSIS_W` wide.
pub fn analysis_size(w: u32, h: u32) -> (u32, u32) {
    if w <= ANALYSIS_W {
        return (w.max(1), h.max(1));
    }
    let ah = ((h as u64 * ANALYSIS_W as u64 + w as u64 / 2) / w as u64).max(1) as u32;
    (ANALYSIS_W, ah)
}

impl std::fmt::Debug for WandPicture {
    /// The identity only: the bytes are not part of a description.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WandPicture({}x{} #{:016x})", self.w, self.h, self.id)
    }
}

/// Closed contours in the picture's normalized coordinates (x across its width, y down its height).
pub type Contours = Vec<Vec<(f64, f64)>>;

/// The reduced picture: `aw × ah` pixels, each the mean of a `step × step` block (fewer at the right and bottom).
pub(crate) struct Reduced {
    pub(crate) aw: usize,
    pub(crate) ah: usize,
    pub(crate) step: usize,
    pub(crate) px: Vec<[u8; 3]>,
}

pub(crate) fn reduce(pic: &WandPicture) -> Reduced {
    let (w, h) = (pic.w as usize, pic.h as usize);
    let step = (w.div_ceil(ANALYSIS_W as usize)).max(1);
    let (aw, ah) = (w.div_ceil(step), h.div_ceil(step));
    let mut px = vec![[0u8; 3]; aw * ah];
    for by in 0..ah {
        for bx in 0..aw {
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for y in by * step..((by + 1) * step).min(h) {
                let row = y * w * 4;
                for x in bx * step..((bx + 1) * step).min(w) {
                    let i = row + x * 4;
                    if let Some(p) = pic.rgba.rgba().get(i..i + 3) {
                        sum[0] += p[0] as u32;
                        sum[1] += p[1] as u32;
                        sum[2] += p[2] as u32;
                        n += 1;
                    }
                }
            }
            let n = n.max(1);
            px[by * aw + bx] = [((sum[0] + n / 2) / n) as u8, ((sum[1] + n / 2) / n) as u8, ((sum[2] + n / 2) / n) as u8];
        }
    }
    Reduced { aw, ah, step, px }
}

/// The components a space compares: RGB as it is, luma alone, or the two chroma differences (Rec.709, integers).
pub(crate) fn comps(p: [u8; 3], space: WandSpace) -> [i32; 3] {
    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
    match space {
        WandSpace::Rgb => [r, g, b],
        WandSpace::Luma => [(13_933 * r + 46_871 * g + 4_732 * b) >> 16, 0, 0],
        WandSpace::Chroma => [(-7_511 * r - 25_257 * g + 32_768 * b) >> 16, (32_768 * r - 29_763 * g - 3_005 * b) >> 16, 0],
    }
}

/// The distance of two component triples on the 0..255 scale: the largest difference.
pub(crate) fn dist(a: [i32; 3], b: [i32; 3]) -> i32 {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs())
}

/// Within the tolerance (hundredths of the range): `d·100 ≤ tol·255`, exact for the integers involved.
pub(crate) fn within(d: i32, tol: f64) -> bool {
    (d as f64) * 100.0 <= tol * 255.0
}

/// The analysis pixel of a normalized point, clamped into the picture.
pub(crate) fn at(r: &Reduced, x: f64, y: f64) -> (usize, usize) {
    let fx = (x * r.aw as f64).floor();
    let fy = (y * r.ah as f64).floor();
    (fx.clamp(0.0, (r.aw - 1) as f64) as usize, fy.clamp(0.0, (r.ah - 1) as f64) as usize)
}

/// A seed's colour: the mean of the 3×3 around it.
pub(crate) fn seed_colour(r: &Reduced, s: &Seed, space: WandSpace) -> [i32; 3] {
    let (cx, cy) = at(r, s.x, s.y);
    let mut sum = [0i32; 3];
    let mut n = 0;
    for y in cy.saturating_sub(1)..=(cy + 1).min(r.ah - 1) {
        for x in cx.saturating_sub(1)..=(cx + 1).min(r.aw - 1) {
            let c = r.px[y * r.aw + x];
            for k in 0..3 {
                sum[k] += c[k] as i32;
            }
            n += 1;
        }
    }
    let mean = [((sum[0] + n / 2) / n) as u8, ((sum[1] + n / 2) / n) as u8, ((sum[2] + n / 2) / n) as u8];
    comps(mean, space)
}

/// The region one seed takes: contiguous (4-connected) from the seed, or every pixel within the tolerance.
pub(crate) fn region_of(r: &Reduced, cs: &[[i32; 3]], colour: [i32; 3], start: (usize, usize), tol: f64, range: bool) -> Vec<bool> {
    let n = r.aw * r.ah;
    let ok = |i: usize| within(dist(cs[i], colour), tol);
    let mut reg = vec![false; n];
    if range {
        for (i, v) in reg.iter_mut().enumerate() {
            *v = ok(i);
        }
        return reg;
    }
    let s = start.1 * r.aw + start.0;
    if !ok(s) {
        return reg;
    }
    let mut stack = vec![s];
    reg[s] = true;
    while let Some(i) = stack.pop() {
        let (x, y) = (i % r.aw, i / r.aw);
        let mut push = |j: usize, reg: &mut Vec<bool>| {
            if !reg[j] && ok(j) {
                reg[j] = true;
                stack.push(j);
            }
        };
        if x > 0 {
            push(i - 1, &mut reg);
        }
        if x + 1 < r.aw {
            push(i + 1, &mut reg);
        }
        if y > 0 {
            push(i - r.aw, &mut reg);
        }
        if y + 1 < r.ah {
            push(i + r.aw, &mut reg);
        }
    }
    reg
}

/// The 4-connected components of the cells equal to `value`: (cells, touches the border).
fn components(reg: &[bool], aw: usize, ah: usize, value: bool) -> Vec<(Vec<usize>, bool)> {
    let mut seen = vec![false; reg.len()];
    let mut out = Vec::new();
    for s in 0..reg.len() {
        if seen[s] || reg[s] != value {
            continue;
        }
        let mut cells = Vec::new();
        let mut border = false;
        let mut stack = vec![s];
        seen[s] = true;
        while let Some(i) = stack.pop() {
            cells.push(i);
            let (x, y) = (i % aw, i / aw);
            if x == 0 || y == 0 || x + 1 == aw || y + 1 == ah {
                border = true;
            }
            let mut next = |j: usize| {
                if !seen[j] && reg[j] == value {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                next(i - 1);
            }
            if x + 1 < aw {
                next(i + 1);
            }
            if y > 0 {
                next(i - aw);
            }
            if y + 1 < ah {
                next(i + aw);
            }
        }
        out.push((cells, border));
    }
    out
}

/// The contours of a wand on a picture, with the follow's per-seed fact (wand-rework D1): a seed named not found in
/// `found` gives NO region at this frame — the mask absent, never a region of the colour now under the held point.
/// A seed not named in the table reads at the frame as today (a seed at its key, follow off, a track's seed).
pub fn contours_with(pic: &WandPicture, shape: &MaskShape, found: &[(u32, bool)]) -> Contours {
    let blocked = |s: &Seed| found.iter().any(|(id, f)| *id == s.id && !f);
    contours_body(pic, shape, &blocked)
}

/// The contours of a wand on a picture (the shape evaluated at the frame); empty for any other shape or no region.
pub fn contours(pic: &WandPicture, shape: &MaskShape) -> Contours {
    contours_body(pic, shape, &|_| false)
}

fn contours_body(pic: &WandPicture, shape: &MaskShape, blocked: &impl Fn(&Seed) -> bool) -> Contours {
    let MaskShape::Wand { seeds, tol, range, space, fill } = shape else { return Vec::new() };
    if pic.w == 0 || pic.h == 0 || (pic.rgba.rgba().len() as u64) < pic.w as u64 * pic.h as u64 * 4 {
        return Vec::new();
    }
    let r = reduce(pic);
    let (aw, ah) = (r.aw, r.ah);
    let cs: Vec<[i32; 3]> = r.px.iter().map(|p| comps(*p, *space)).collect();
    let adds: Vec<(&Seed, [i32; 3])> = seeds.iter().filter(|s| !s.sub && !blocked(s)).map(|s| (s, seed_colour(&r, s, *space))).collect();
    let subs: Vec<(&Seed, [i32; 3])> = seeds.iter().filter(|s| s.sub && !blocked(s)).map(|s| (s, seed_colour(&r, s, *space))).collect();
    let mut reg = vec![false; aw * ah];
    for (s, c) in &adds {
        for (v, a) in reg.iter_mut().zip(region_of(&r, &cs, *c, at(&r, s.x, s.y), *tol, *range)) {
            *v |= a;
        }
    }
    // a subtract seed takes its own contiguous region away whatever `range` says: "every matching pixel" widens what
    // is selected, and a subtract seed put in one object must not empty every object of its colour
    for (s, c) in &subs {
        for (v, a) in reg.iter_mut().zip(region_of(&r, &cs, *c, at(&r, s.x, s.y), *tol, false)) {
            if a {
                *v = false;
            }
        }
    }
    // holes: the outside's components that do not reach the border; specks: the region's small components
    for (cells, border) in components(&reg, aw, ah, false) {
        if !border && (*fill || cells.len() < SPECK) {
            for i in cells {
                reg[i] = true;
            }
        }
    }
    if !*fill {
        let seeded: Vec<usize> = adds.iter().map(|(s, _)| {
            let (x, y) = at(&r, s.x, s.y);
            y * aw + x
        }).collect();
        for (cells, _) in components(&reg, aw, ah, true) {
            if cells.len() < SPECK && !cells.iter().any(|i| seeded.contains(i)) {
                for i in cells {
                    reg[i] = false;
                }
            }
        }
    }
    if !reg.iter().any(|v| *v) {
        return Vec::new();
    }
    // the field: the tolerance minus the distance to the nearest add colour, its sign the region's
    let tol255 = *tol * 255.0 / 100.0;
    let mut field = vec![-1.0f64; (aw + 2) * (ah + 2)];
    for y in 0..ah {
        for x in 0..aw {
            let i = y * aw + x;
            let d = adds.iter().map(|(_, c)| dist(cs[i], *c)).min().unwrap_or(255) as f64;
            let v = tol255 - d;
            let v = if reg[i] { v.max(0.5) } else { v.min(-0.5) };
            field[(y + 1) * (aw + 2) + (x + 1)] = v;
        }
    }
    let loops = march(&field, aw + 2, ah + 2);
    // a padded corner (gx, gy) is the analysis pixel (gx − 1, gy − 1), its centre at +0.5; to the picture's
    // normalized coordinates through the block size
    let (sx, sy) = (r.step as f64 / pic.w as f64, r.step as f64 / pic.h as f64);
    loops
        .into_iter()
        .map(|l| l.into_iter().map(|(gx, gy)| ((gx - 0.5) * sx, (gy - 0.5) * sy)).collect())
        .collect()
}

/// An edge of the corner grid: horizontal (between (x, y) and (x + 1, y)) or vertical (between (x, y) and (x, y + 1)).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Edge {
    H(usize, usize),
    V(usize, usize),
}

/// Marching squares over a field on a `gw × gh` grid of corners (the region where it is positive), the padding
/// negative: closed loops in corner coordinates, each wound with the region on the same side.
fn march(f: &[f64], gw: usize, gh: usize) -> Vec<Vec<(f64, f64)>> {
    let v = |x: usize, y: usize| f[y * gw + x];
    // where the zero crosses an edge: interpolated from its first corner, the same bits from either cell
    let point = |e: Edge| -> (f64, f64) {
        let ((x0, y0), (x1, y1)) = match e {
            Edge::H(x, y) => ((x, y), (x + 1, y)),
            Edge::V(x, y) => ((x, y), (x, y + 1)),
        };
        let (a, b) = (v(x0, y0), v(x1, y1));
        let t = a / (a - b);
        (x0 as f64 + (x1 as f64 - x0 as f64) * t, y0 as f64 + (y1 as f64 - y0 as f64) * t)
    };
    // each cell's segments, entry edge → exit edge (clockwise around the cell: top, right, bottom, left)
    let mut next: std::collections::BTreeMap<Edge, Edge> = std::collections::BTreeMap::new();
    for y in 0..gh - 1 {
        for x in 0..gw - 1 {
            let c = [v(x, y), v(x + 1, y), v(x + 1, y + 1), v(x, y + 1)];
            let inside = c.map(|q| q > 0.0);
            if inside.iter().all(|b| *b) || inside.iter().all(|b| !*b) {
                continue;
            }
            let edges = [Edge::H(x, y), Edge::V(x + 1, y), Edge::H(x, y + 1), Edge::V(x, y)];
            // edge k runs from corner k to corner k+1: in→out is an exit, out→in an entry
            let mut kinds = [0i8; 4];
            for k in 0..4 {
                let (a, b) = (inside[k], inside[(k + 1) % 4]);
                kinds[k] = if a && !b { 1 } else if !a && b { -1 } else { 0 };
            }
            let saddle = inside[0] == inside[2] && inside[1] == inside[3] && inside[0] != inside[1];
            let joined = saddle && (c[0] + c[1] + c[2] + c[3]) > 0.0;
            for k in 0..4 {
                if kinds[k] != -1 {
                    continue;
                }
                // the exit next clockwise; a joined saddle takes the one counter-clockwise
                let exit = (1..4)
                    .map(|d| if joined { (k + 4 - d) % 4 } else { (k + d) % 4 })
                    .find(|&j| kinds[j] == 1)
                    .expect("a cell with an entry has an exit");
                next.insert(edges[k], edges[exit]);
            }
        }
    }
    let mut loops = Vec::new();
    while let Some((&start, _)) = next.iter().next() {
        let mut l = Vec::new();
        let mut e = start;
        while let Some(n) = next.remove(&e) {
            l.push(point(e));
            e = n;
            if e == start {
                break;
            }
        }
        if l.len() >= 3 {
            loops.push(l);
        }
    }
    loops
}

/// The last contours computed (D4): keyed by the picture's identity, the shape at the frame and the picture's size; a
/// paused frame, a static seed and the overlay share an entry. Bounded by BYTES (a detailed picture under "every
/// matching pixel" keeps many regions: an entry can be megabytes), oldest first, on the memory ledger — a looped range
/// of a wand on a sub-composite keeps its frames, so its second lap reads nothing back (the orchestrator's condition,
/// 2026-12-01).
pub const MEMO_BYTES: u64 = 64 << 20;
type MemoEntry = (String, Arc<Contours>);

struct Memo {
    entries: std::collections::VecDeque<(String, Arc<Contours>, u64)>,
    bytes: u64,
    account: Option<kt_time::mem::Account>,
}

static MEMO: Mutex<Memo> = Mutex::new(Memo { entries: std::collections::VecDeque::new(), bytes: 0, account: None });
static COMPUTED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What a set of contours holds in memory.
fn contour_bytes(c: &Contours) -> u64 {
    c.iter().map(|l| 32 + l.len() as u64 * 16).sum::<u64>() + 32
}

impl Memo {
    fn get(&mut self, key: &str) -> Option<Arc<Contours>> {
        let i = self.entries.iter().position(|(k, ..)| k == key)?;
        let e = self.entries.remove(i)?;
        let c = e.1.clone();
        self.entries.push_back(e);
        Some(c)
    }
    fn put(&mut self, key: String, c: Arc<Contours>) {
        let b = contour_bytes(&c);
        self.entries.push_back((key, c, b));
        self.bytes += b;
        while self.bytes > MEMO_BYTES && self.entries.len() > 1 {
            if let Some((_, _, b)) = self.entries.pop_front() {
                self.bytes -= b;
            }
        }
        self.account.get_or_insert_with(|| kt_time::mem::open(kt_time::mem::Tenant::Contours, 0)).set(self.bytes);
    }
}

/// Drop every remembered contour (a test's eviction between a check and its use).
#[doc(hidden)]
pub fn forget_all() {
    if let Ok(mut m) = MEMO.lock() {
        m.entries.clear();
        m.bytes = 0;
        if let Some(a) = &m.account {
            a.set(0);
        }
    }
}

/// The bytes the memo holds now.
pub fn memo_bytes() -> u64 {
    MEMO.lock().map(|m| m.bytes).unwrap_or(0)
}

/// The contours last drawn for a shape, whatever picture (D5): the overlay over the paused frame draws what the composite
/// drew, without a picture of its own; bounded, a convenience only (nothing renders from it).
const SHOWN_CAP: usize = 64;
static SHOWN: Mutex<Vec<MemoEntry>> = Mutex::new(Vec::new());

fn shown(shape: &MaskShape, c: &Arc<Contours>) {
    let key = format!("{shape:?}");
    if let Ok(mut s) = SHOWN.lock() {
        s.retain(|(k, _)| *k != key);
        if s.len() >= SHOWN_CAP {
            s.remove(0);
        }
        s.push((key, c.clone()));
    }
}

/// The contours the last composite drew for this shape (the overlay's), if any.
pub fn contours_shown(shape: &MaskShape) -> Option<Arc<Contours>> {
    let key = format!("{shape:?}");
    SHOWN.lock().ok()?.iter().rev().find(|(k, _)| *k == key).map(|(_, c)| c.clone())
}

/// `contours` through the memo.
pub fn contours_cached(pic: &WandPicture, shape: &MaskShape) -> Arc<Contours> {
    // the contours a known picture's check found: never the memo again, which another thread may have emptied
    let sk = shape_key(shape);
    if let Some((_, c)) = pic.known.iter().find(|(k, _)| *k == sk) {
        shown(shape, c);
        return c.clone();
    }
    let key = format!("{:016x}|{}x{}|{sk}", pic.id, pic.w, pic.h);
    let hit = MEMO.lock().ok().and_then(|mut m| m.get(&key));
    if let Some(c) = hit {
        shown(shape, &c);
        return c;
    }
    // a picture known by identity alone, evicted meanwhile: nothing to compute from, and nothing kept under its key
    if pic.rgba.rgba().is_empty() {
        return Arc::new(Vec::new());
    }
    COMPUTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let c = Arc::new(contours(pic, shape));
    if let Ok(mut memo) = MEMO.lock() {
        memo.put(key, c.clone());
    }
    shown(shape, &c);
    c
}

/// `contours_with` through the memo: the seeds named not found are part of the key (their absence changes the
/// region), packed as their ids. When no seed is blocked the contours are `contours`'s own, and the entry is
/// shared with `contours_cached` — a following seed on a good frame costs the same memo slot it cost before.
pub fn contours_found_cached(pic: &WandPicture, shape: &MaskShape, found: &[(u32, bool)]) -> Arc<Contours> {
    let blocked: Vec<u32> = found.iter().filter(|(_, f)| !*f).map(|(id, _)| *id).collect();
    if blocked.is_empty() {
        return contours_cached(pic, shape);
    }
    let sk = shape_key(shape);
    let mix = blocked.iter().fold(0u64, |a, id| (a << 3) ^ (*id as u64).wrapping_mul(0x9E37_79B1));
    let key = format!("{:016x}|{}x{}|{sk}|b{mix:x}", pic.id, pic.w, pic.h);
    let hit = MEMO.lock().ok().and_then(|mut m| m.get(&key));
    if let Some(c) = hit {
        shown(shape, &c);
        return c;
    }
    if pic.rgba.rgba().is_empty() {
        return Arc::new(Vec::new());
    }
    COMPUTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let c = Arc::new(contours_with(pic, shape, &blocked.iter().map(|id| (*id, false)).collect::<Vec<_>>()));
    if let Ok(mut memo) = MEMO.lock() {
        memo.put(key, c.clone());
    }
    shown(shape, &c);
    c
}

/// How many times contours were computed rather than found in the memo (tests: a paused frame computes once).
pub fn computed() -> u64 {
    COMPUTED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The memo's contours of a picture and a shape, if computed (the overlay draws them without computing).
pub fn contours_known(pic_id: u64, w: u32, h: u32, shape: &MaskShape) -> Option<Arc<Contours>> {
    let key = format!("{pic_id:016x}|{w}x{h}|{}", shape_key(shape));
    MEMO.lock().ok()?.get(&key)
}

impl PartialEq for WandPicture {
    /// The same identity and size: the same bytes.
    fn eq(&self, o: &WandPicture) -> bool {
        self.id == o.id && self.w == o.w && self.h == o.h
    }
}
