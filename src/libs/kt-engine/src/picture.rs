//! The picture beside the loudness (picture-check D2, the owner's T15: "is there no such score for video?"): black
//! spans, frozen footage, highlights past the legal white and flashing, measured on the frames the export already
//! has on the host — the RGBA a sink converts or the luma plane the device converted — and never steering anything.
//!
//! A frame is reduced to a few numbers where it is converted ([`FrameStats::of_rgba`], [`FrameStats::of_planes`]),
//! in any order; the writer feeds them in frame order to a [`Reducer`]. Every 2nd row and column is sampled, the luma
//! is Rec.709 on the 0–255 scale. The numbers depend on the frames alone (invariant 11: the same report every run).

use crate::yuv::{YuvLayout, YuvPix};

/// What a span of frames says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureFinding {
    /// Nearly every sample below the black level, at least half a second.
    Black,
    /// Consecutive identical frames while the footage under them moves, at least half a second.
    Frozen,
    /// More than 1 % of the samples above the legal white (235): a composite's black is the legal black once
    /// encoded, its highlights past 235 are what a broadcaster's check flags.
    Levels,
    /// More than three large luminance flashes within one second (the photosensitivity rule, a warning).
    Flashing,
}

impl PictureFinding {
    pub const ALL: [PictureFinding; 4] =
        [PictureFinding::Black, PictureFinding::Frozen, PictureFinding::Levels, PictureFinding::Flashing];

    /// The check's id: its Check markers carry it, the person's switch is stored by it.
    pub fn id(self) -> &'static str {
        match self {
            PictureFinding::Black => "black",
            PictureFinding::Frozen => "frozen",
            PictureFinding::Levels => "levels",
            PictureFinding::Flashing => "flashing",
        }
    }
}

/// Which picture checks run (picture-check D6): one that is off is not computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureChecks {
    pub black: bool,
    pub frozen: bool,
    pub levels: bool,
    pub flashing: bool,
}

impl Default for PictureChecks {
    fn default() -> PictureChecks {
        PictureChecks { black: true, frozen: true, levels: true, flashing: true }
    }
}

impl PictureChecks {
    pub fn on(&self, f: PictureFinding) -> bool {
        match f {
            PictureFinding::Black => self.black,
            PictureFinding::Frozen => self.frozen,
            PictureFinding::Levels => self.levels,
            PictureFinding::Flashing => self.flashing,
        }
    }
    pub fn any(&self) -> bool {
        PictureFinding::ALL.iter().any(|f| self.on(*f))
    }
}

/// A span in frames from the range's start, `[from, to)`; `value` is the finding's own number: the share of
/// samples out of range at its worst, the flashes in its busiest second, 0 otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureSpan {
    pub what: PictureFinding,
    pub from: u64,
    pub to: u64,
    pub value: f64,
}

/// What the export says of its picture. `measured` is false when its frames never came to the host (a device
/// encoder took them straight from the card): then nothing is said rather than "clean".
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PictureReport {
    pub measured: bool,
    pub spans: Vec<PictureSpan>,
}

/// The luma levels (0–255 scale).
const BLACK_Y: u32 = 20;
const LEGAL_HI: u32 = 235;
/// A grid of blocks for flashes.
const GRID: usize = 4;
/// Spans shorter than this are not black or frozen footage, seconds.
const MIN_SECS: f64 = 0.5;
/// A block's mean moving by more than this (10 % of the range) is a flash's step.
const FLASH_STEP: u32 = 26;
/// Findings kept of one export.
const KEPT: usize = 200;

/// The width a frame drawn into an encoder's surface is reduced to on the device for the checks
/// (picture-check D6): 128×72 at 16:9, 36 KB a frame.
pub const REDUCED_W: u32 = 128;

/// The size of that reduction for a `w`×`h` frame: the aspect kept, never wider than the frame.
pub fn reduced_size(w: u32, h: u32) -> (u32, u32) {
    let rw = REDUCED_W.min(w.max(1));
    let rh = ((h as u64 * rw as u64 + w.max(1) as u64 / 2) / w.max(1) as u64).clamp(1, h.max(1) as u64) as u32;
    (rw, rh)
}

/// One frame, reduced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameStats {
    pub samples: u32,
    pub black: u32,
    pub outside: u32,
    /// A hash of the sampled luma: two equal frames hash equal.
    pub hash: u64,
    /// The mean luma of each block of a 4×4 grid.
    pub blocks: [u8; GRID * GRID],
    /// A hash of the footage's moments under the frame (`VideoRenderer::moving_at`).
    pub moving: u64,
}

struct Acc {
    st: FrameStats,
    sum: [u64; GRID * GRID],
    cnt: [u32; GRID * GRID],
}

impl Acc {
    fn new() -> Acc {
        Acc { st: FrameStats { hash: 0xcbf2_9ce4_8422_2325, ..Default::default() }, sum: [0; GRID * GRID], cnt: [0; GRID * GRID] }
    }
    #[inline]
    fn add(&mut self, l: u32, x: u32, y: u32, w: u32, h: u32) {
        let s = &mut self.st;
        s.samples += 1;
        s.black += u32::from(l < BLACK_Y);
        s.outside += u32::from(l > LEGAL_HI);
        s.hash = (s.hash ^ l as u64).wrapping_mul(0x0100_0000_01b3);
        let b = (y as usize * GRID / h.max(1) as usize) * GRID + x as usize * GRID / w.max(1) as usize;
        self.sum[b] += l as u64;
        self.cnt[b] += 1;
    }
    fn done(mut self, moving: u64) -> FrameStats {
        for (i, b) in self.st.blocks.iter_mut().enumerate() {
            *b = if self.cnt[i] == 0 { 0 } else { (self.sum[i] / self.cnt[i] as u64) as u8 };
        }
        self.st.moving = moving;
        self.st
    }
}

impl FrameStats {
    /// From the composite's RGBA (`w × h × 4`).
    pub fn of_rgba(rgba: &[u8], w: u32, h: u32, moving: u64) -> FrameStats {
        Self::sampled(rgba, w, h, 2, moving)
    }

    /// From a frame the device reduced to `reduced_size` (a frame drawn into an encoder's surface,
    /// picture-check D6): every pixel is a sample.
    pub fn of_reduced(rgba: &[u8], w: u32, h: u32, moving: u64) -> FrameStats {
        Self::sampled(rgba, w, h, 1, moving)
    }

    fn sampled(rgba: &[u8], w: u32, h: u32, step: usize, moving: u64) -> FrameStats {
        let mut a = Acc::new();
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let i = ((y * w + x) * 4) as usize;
                let Some(p) = rgba.get(i..i + 3) else { continue };
                let l = (13_933 * p[0] as u32 + 46_871 * p[1] as u32 + 4_732 * p[2] as u32) >> 16;
                a.add(l, x, y, w, h);
            }
        }
        a.done(moving)
    }

    /// From the packed planes the device converted: the luma plane leads them.
    pub fn of_planes(planes: &[u8], layout: &YuvLayout, w: u32, h: u32, moving: u64) -> FrameStats {
        let mut a = Acc::new();
        let wide = !matches!(layout.pix, YuvPix::Yuv420p | YuvPix::Nv12);
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                let i = (y * w + x) as usize;
                let y8 = if wide {
                    let Some(b) = planes.get(2 * i..2 * i + 2) else { continue };
                    let v = u16::from_le_bytes([b[0], b[1]]) as u32;
                    // P010 keeps its ten bits at the top, the planar 10-bit layouts at the bottom
                    if layout.pix == YuvPix::P010 { v >> 8 } else { (v & 0x3ff) >> 2 }
                } else {
                    let Some(v) = planes.get(i) else { continue };
                    *v as u32
                };
                // a limited range's 16–235 is the full scale's 0–255
                let l = if layout.full { y8 } else { ((y8.max(16) - 16) * 255 / 219).min(255) };
                a.add(l, x, y, w, h);
            }
        }
        a.done(moving)
    }
}

/// The frames' statistics fed in frame order, the spans out.
pub struct Reducer {
    on: PictureChecks,
    fps: f64,
    n: u64,
    prev: Option<FrameStats>,
    black: Option<u64>,
    frozen: Option<u64>,
    levels: Option<(u64, f64)>,
    /// The last flash step: its frame and its sign.
    step: Option<(u64, i32)>,
    flashes: Vec<u64>,
    spans: Vec<PictureSpan>,
}

impl Reducer {
    pub fn new(on: PictureChecks, fps: u32) -> Reducer {
        Reducer { on, fps: fps.max(1) as f64, n: 0, prev: None, black: None, frozen: None, levels: None, step: None, flashes: Vec::new(), spans: Vec::new() }
    }

    fn min_frames(&self) -> u64 {
        (MIN_SECS * self.fps).ceil() as u64
    }

    fn push(&mut self, s: PictureSpan) {
        if self.spans.len() < KEPT {
            self.spans.push(s);
        }
    }

    pub fn feed(&mut self, f: &FrameStats) {
        let i = self.n;
        self.n += 1;
        let samples = f.samples.max(1) as f64;
        if self.on.black {
            let is = f.black as f64 / samples >= 0.98;
            match (is, self.black) {
                (true, None) => self.black = Some(i),
                (false, Some(from)) => {
                    self.black = None;
                    if i - from >= self.min_frames() {
                        self.push(PictureSpan { what: PictureFinding::Black, from, to: i, value: 0.0 });
                    }
                }
                _ => {}
            }
        }
        if self.on.frozen {
            // a repeat while footage under this frame moves on; a frame with no moving footage (a still, a
            // generator, a gap) intends what it shows
            let is = f.moving != NO_FOOTAGE && self.prev.is_some_and(|p| p.hash == f.hash && p.moving != f.moving);
            match (is, self.frozen) {
                // the span starts at the frame that was repeated
                (true, None) => self.frozen = Some(i - 1),
                (false, Some(from)) => {
                    self.frozen = None;
                    if i - from >= self.min_frames() {
                        self.push(PictureSpan { what: PictureFinding::Frozen, from, to: i, value: 0.0 });
                    }
                }
                _ => {}
            }
        }
        if self.on.levels {
            let share = f.outside as f64 / samples;
            match (share > 0.01, self.levels) {
                (true, None) => self.levels = Some((i, share)),
                (true, Some((from, worst))) => self.levels = Some((from, worst.max(share))),
                (false, Some((from, worst))) => {
                    self.levels = None;
                    self.push(PictureSpan { what: PictureFinding::Levels, from, to: i, value: worst });
                }
                _ => {}
            }
        }
        if self.on.flashing
            && let Some(p) = self.prev
        {
            // a step: a quarter of the blocks move far, the sign of most of them
            let (mut up, mut down) = (0, 0);
            for (a, b) in p.blocks.iter().zip(f.blocks.iter()) {
                let d = *b as i32 - *a as i32;
                if d.unsigned_abs() > FLASH_STEP {
                    if d > 0 { up += 1 } else { down += 1 }
                }
            }
            if up + down >= GRID * GRID / 4 {
                let sign = if up >= down { 1 } else { -1 };
                // a flash is a step and its way back within half a second
                if let Some((at, s)) = self.step
                    && s != sign
                    && (i - at) as f64 <= 0.5 * self.fps
                {
                    self.flashes.push(i);
                    self.step = None;
                } else {
                    self.step = Some((i, sign));
                }
            }
        }
        self.prev = Some(*f);
    }

    /// The spans in time order (a kind's own order at one start).
    pub fn finish(mut self) -> Vec<PictureSpan> {
        let end = self.n;
        if let Some(from) = self.black.take()
            && end - from >= self.min_frames()
        {
            self.push(PictureSpan { what: PictureFinding::Black, from, to: end, value: 0.0 });
        }
        if let Some(from) = self.frozen.take()
            && end - from >= self.min_frames()
        {
            self.push(PictureSpan { what: PictureFinding::Frozen, from, to: end, value: 0.0 });
        }
        if let Some((from, worst)) = self.levels.take() {
            self.push(PictureSpan { what: PictureFinding::Levels, from, to: end, value: worst });
        }
        // more than three flashes in any second: the second's frames, merged
        let second = self.fps.ceil() as u64;
        let mut open: Option<(u64, u64, usize)> = None;
        for (k, &f) in self.flashes.iter().enumerate() {
            let first = self.flashes[..=k].iter().position(|&g| f - g < second).unwrap_or(k);
            let count = k - first + 1;
            if count > 3 {
                let from = self.flashes[first];
                open = match open {
                    Some((a, b, c)) if from <= b => Some((a, f + 1, c.max(count))),
                    Some(span) => {
                        let (a, b, c) = span;
                        self.spans.push(PictureSpan { what: PictureFinding::Flashing, from: a, to: b, value: c as f64 });
                        Some((from, f + 1, count))
                    }
                    None => Some((from, f + 1, count)),
                };
            }
        }
        if let Some((a, b, c)) = open {
            self.push(PictureSpan { what: PictureFinding::Flashing, from: a, to: b, value: c as f64 });
        }
        let order = |w: PictureFinding| PictureFinding::ALL.iter().position(|x| *x == w).unwrap_or(0);
        self.spans.sort_by(|a, b| a.from.cmp(&b.from).then(order(a.what).cmp(&order(b.what))));
        self.spans
    }
}

/// The hash of a frame with no moving footage under it.
const NO_FOOTAGE: u64 = 0xcbf2_9ce4_8422_2325;

/// A hash of the footage's moments under a frame (`VideoRenderer::moving_at`).
pub fn moving_hash(m: &[(kt_model::MediaId, kt_time::Tick)]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (id, t) in m {
        for v in [id.0, t.0 as u64] {
            h = (h ^ v).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}
