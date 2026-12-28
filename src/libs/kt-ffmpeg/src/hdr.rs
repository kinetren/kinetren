//! An HDR or wide-gamut picture into the 8-bit working space: BT.709 primaries, the SDR encoding, RGBA8
//! (hdr-sources-to-sdr D3). Single-precision additions, products and divisions over tables of the frozen math, in one
//! written order: IEEE 754 gives them one result on every processor, so the bytes are the same everywhere, by any
//! number of threads and any size of work.
//!
//! The picture comes at 16 bits a channel (swscale scaled it and placed its chroma, as for every source):
//! matrix → linear light (1.0 = 203 cd/m², or SDR white) → tone map on the largest channel → gamut →
//! into range toward the luminance → the 8-bit code. The stages go over a run of pixels without a branch (a
//! saturated picture's mispredicted ones cost as much as the rest of the map); only the tables are read one by one.

use std::sync::{Arc, Mutex};

use kt_plugin_api::f16;
use kt_plugin_api::math::{exp, pow};

use crate::colour::{Curve, Gamut, Path, SourceMatrix};

/// The map's version: it is in the name of every picture that went through it (D5). Move it when a byte moves.
pub const HDR_MAP_VERSION: u32 = 1;

/// SDR reference white of an HDR picture, cd/m² (BT.2408).
pub const WHITE: f64 = 203.0;
/// HLG's nominal peak, cd/m².
pub const HLG_PEAK: u32 = 1000;

/// A YUV matrix over 16-bit samples: `R = ky·Y + rv·Cr` and so on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Yuv {
    pub ky: f32,
    pub rv: f32,
    pub gu: f32,
    pub gv: f32,
    pub bu: f32,
    pub y0: f32,
    /// Full range: swscale widens a sample by shifting it, which leaves white short of 65535; the sample's
    /// own top bits fill the rest. 16 — nothing to fill.
    pub fill: u32,
}

impl Yuv {
    /// From the matrix's `(Kr, Kb)`, in 32768ths; limited range spreads 219 and 224 steps of 256 over the whole.
    pub fn of(m: SourceMatrix, full: bool, depth: u32) -> Yuv {
        let (kr, kb) = match m {
            SourceMatrix::Bt601 => (0.299, 0.114),
            SourceMatrix::Bt709 => (0.2126, 0.0722),
            SourceMatrix::Fcc => (0.30, 0.11),
            SourceMatrix::Smpte240 => (0.212, 0.087),
            SourceMatrix::Bt2020 => (0.2627, 0.0593),
        };
        let kg = 1.0 - kr - kb;
        let (ly, lc) = if full { (1.0, 1.0) } else { (65535.0 / 56064.0, 65535.0 / 57344.0) };
        let q = |v: f64| ((v * 32768.0).round() / 32768.0) as f32;
        Yuv {
            ky: q(ly),
            rv: q(2.0 * (1.0 - kr) * lc),
            gu: q(2.0 * (1.0 - kb) * kb / kg * lc),
            gv: q(2.0 * (1.0 - kr) * kr / kg * lc),
            bu: q(2.0 * (1.0 - kb) * lc),
            y0: if full { 0.0 } else { 4096.0 },
            fill: if full { depth.min(16) } else { 16 },
        }
    }
}

/// BT.2020 and P3-D65 linear light into BT.709's, in 16384ths; each row sums to 1.
pub const FROM_2020: [[i32; 3]; 3] = [[27206, -9628, -1194], [-2041, 18562, -137], [-297, -1648, 18329]];
pub const FROM_P3: [[i32; 3]; 3] = [[20069, -3685, 0], [-689, 17073, 0], [-322, -1288, 17994]];
/// The working space's own.
const FROM_709: [[i32; 3]; 3] = [[16384, 0, 0], [0, 16384, 0], [0, 0, 16384]];

/// BT.709 and P3-D65 linear light into the DEEP working space's BT.2020 (hdr-sources-to-sdr
/// D10), in 16384ths; each row sums to 16384, so a white stays one. BT.709's is the design's;
/// P3-D65's is derived from the primaries and held by t4142b.
pub const TO_2020_FROM_709: [[i32; 3]; 3] = [[10279, 5395, 710], [1132, 15066, 186], [269, 1442, 14673]];
pub const TO_2020_FROM_P3: [[i32; 3]; 3] = [[12351, 3254, 779], [749, 15431, 204], [-20, 288, 16116]];
/// The working space's own.
const TO_2020_FROM_2020: [[i32; 3]; 3] = [[16384, 0, 0], [0, 16384, 0], [0, 0, 16384]];

/// The conversion's output FORM (hdr-sources-to-sdr D8, D10): the 8-bit working space, or the
/// deep decode of the 16-bit path — every picture, an SDR one too, into linear BT.2020 f16
/// with no tone map and nothing clipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    Sdr,
    Deep,
}

/// The request's form, as the decode reads it.
pub trait OutOf {
    fn into_out(self) -> Out;
}

impl OutOf for bool {
    fn into_out(self) -> Out {
        if self {
            Out::Deep
        } else {
            Out::Sdr
        }
    }
}
/// BT.709's luminance, in 16384ths.
pub const LUMA: [i32; 3] = [3483, 11718, 1183];

/// A gamut's luminance, in 32768ths (HLG's scene light).
fn luma_of(g: Gamut) -> [i32; 3] {
    match g {
        Gamut::Bt2020 => [8608, 22217, 1943],
        Gamut::P3 => [7504, 22666, 2598],
        Gamut::Bt709 => [6966, 23436, 2366],
    }
}

/// A function of a linear value of 2⁻²⁴..2⁸, read between 128 steps an octave by the float's own bits.
struct Curved(Vec<f32>);

const LOW: u32 = (127 - 24) << 23;
const HIGH: u32 = ((127 + 8) << 23) - 1;

impl Curved {
    fn new(f: impl Fn(f64) -> f64) -> Curved {
        let n = (HIGH + 1 - LOW) >> 16;
        Curved((0..=n).map(|i| f(f32::from_bits(LOW + (i << 16)) as f64) as f32).collect())
    }

    #[inline]
    fn at(&self, x: f32) -> f32 {
        let b = x.to_bits().clamp(LOW, HIGH) - LOW;
        let i = (b >> 16) as usize;
        let (a, c) = (self.0[i], self.0[i + 1]);
        a + (c - a) * ((b & 0xffff) as f32 * (1.0 / 65536.0))
    }
}

/// The 8-bit code of a linear value: 2048 steps an octave from 2⁻²⁴ to 1.
struct Codes(Vec<u8>);

impl Codes {
    fn new(f: impl Fn(f64) -> f64) -> Codes {
        let n = ((127 << 23) - LOW) >> 12;
        let at = |i: u32| match i == n {
            // the middle of its step
            false => f32::from_bits(LOW + (i << 12) + (1 << 11)) as f64,
            true => 1.0,
        };
        let code = |x: f64| (f(x) * 255.0).round().clamp(0.0, 255.0) as u8;
        Codes((0..=n).map(|i| if i == 0 { 0 } else { code(at(i)) }).collect())
    }

    #[inline]
    fn at(&self, x: f32) -> u8 {
        self.0[((x.to_bits().clamp(LOW, 127 << 23) - LOW) >> 12) as usize]
    }
}

const M1: f64 = 2610.0 / 16384.0;
const M2: f64 = 2523.0 / 4096.0 * 128.0;
const C1: f64 = 3424.0 / 4096.0;
const C2: f64 = 2413.0 / 4096.0 * 32.0;
const C3: f64 = 2392.0 / 4096.0 * 32.0;

/// ST 2084: a signal of 0..1 to cd/m².
pub fn pq_to_nits(e: f64) -> f64 {
    let p = pow(e.max(0.0), 1.0 / M2);
    10000.0 * pow((p - C1).max(0.0) / (C2 - C3 * p), 1.0 / M1)
}

/// cd/m² to a signal.
pub fn nits_to_pq(l: f64) -> f64 {
    let y = pow((l / 10000.0).max(0.0), M1);
    pow((C1 + C2 * y) / (1.0 + C3 * y), M2)
}

/// HLG's inverse OETF: a signal to scene light of 0..1.
pub fn hlg_to_scene(e: f64) -> f64 {
    const A: f64 = 0.178_832_77;
    const B: f64 = 0.284_668_92;
    const C: f64 = 0.559_910_73;
    if e <= 0.5 { e * e / 3.0 } else { (exp((e - C) / A) + B) / 12.0 }
}

/// BT.2390's EETF from a peak to `WHITE`, as cd/m² out for cd/m² in.
pub fn eetf(nits: f64, peak: f64) -> f64 {
    let top = nits_to_pq(peak);
    let (e, max) = (nits_to_pq(nits) / top, nits_to_pq(WHITE) / top);
    if e >= 1.0 {
        return WHITE;
    }
    let ks = 1.5 * max - 0.5;
    if e < ks {
        return nits;
    }
    let t = (e - ks) / (1.0 - ks);
    let (t2, t3) = (t * t, t * t * t);
    let p = (2.0 * t3 - 3.0 * t2 + 1.0) * ks + (t3 - 2.0 * t2 + t) * (1.0 - ks) + (-2.0 * t3 + 3.0 * t2) * max;
    pq_to_nits(p * top)
}

/// The tables of a path.
pub struct Map {
    /// Every 16-bit code to linear light.
    linear: Box<[f32; 1 << 16]>,
    /// HLG's OOTF gain by scene luminance.
    ootf: Option<Curved>,
    /// The tone map's ratio by the largest channel.
    ratio: Option<Curved>,
    gamut: [[f32; 3]; 3],
    luma: [f32; 3],
    encode: Codes,
}

/// What the 16-bit picture is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum From {
    Yuv(Yuv),
    Rgb,
}

/// Pixels a run of the stages takes.
const RUN: usize = 64;

#[inline]
fn min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

impl Map {
    fn new(path: Path) -> Map {
        let table = |f: &dyn Fn(f64) -> f64| {
            let v: Vec<f32> = (0..1 << 16).map(|i| f(i as f64 / 65535.0) as f32).collect();
            v.into_boxed_slice().try_into().expect("65536 codes")
        };
        let srgb_in = |e: f64| if e <= 0.04045 { e / 12.92 } else { pow((e + 0.055) / 1.055, 2.4) };
        let srgb_out = |l: f64| if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * pow(l, 1.0 / 2.4) - 0.055 };
        let linear = match path {
            Path::Pq { .. } => table(&|e| pq_to_nits(e) / WHITE),
            Path::Hlg { .. } => table(&hlg_to_scene),
            Path::Wide { curve: Curve::Srgb, .. } => table(&srgb_in),
            Path::Wide { curve: Curve::Video, .. } | Path::Sdr => table(&|e| pow(e, 2.4)),
        };
        let ootf = matches!(path, Path::Hlg { .. }).then(|| Curved::new(|y| pow(y, 0.2) * HLG_PEAK as f64 / WHITE));
        let peak = match path {
            Path::Pq { peak, .. } => peak,
            Path::Hlg { .. } => HLG_PEAK,
            _ => 0,
        };
        let ratio = (peak as f64 > WHITE).then(|| Curved::new(|m| eetf(m * WHITE, peak as f64) / (m * WHITE)));
        let from = match path {
            Path::Pq { from, .. } | Path::Hlg { from } | Path::Wide { from, .. } => from,
            Path::Sdr => Gamut::Bt709,
        };
        let gamut = match from {
            Gamut::Bt2020 => FROM_2020,
            Gamut::P3 => FROM_P3,
            Gamut::Bt709 => FROM_709,
        };
        let encode = match path {
            Path::Wide { curve: Curve::Srgb, .. } => Codes::new(srgb_out),
            _ => Codes::new(|x| pow(x, 1.0 / 2.4)),
        };
        Map {
            linear,
            ootf,
            ratio,
            gamut: gamut.map(|r| r.map(|k| k as f32 / 16384.0)),
            luma: luma_of(from).map(|k| k as f32 / 32768.0),
            encode,
        }
    }

    /// The tables of `path`, built once and shared; the eight last used are kept (a person's project has a few
    /// peaks, a fixture sweep many).
    pub fn of(path: Path) -> Arc<Map> {
        static KEPT: Mutex<Vec<(Path, Arc<Map>)>> = Mutex::new(Vec::new());
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|(p, _)| *p == path) {
            let hit = kept.remove(i);
            let m = hit.1.clone();
            kept.push(hit);
            return m;
        }
        let m = Arc::new(Map::new(path));
        if kept.len() == 8 {
            kept.remove(0);
        }
        kept.push((path, m.clone()));
        m
    }

    /// A run of 16-bit RGB as 8-bit codes.
    fn run(&self, rgb: &[[u16; RUN]; 3], n: usize, out: &mut [[u8; RUN]; 3]) {
        let mut l = [[0f32; RUN]; 3];
        for (l, v) in l.iter_mut().zip(rgb) {
            for i in 0..n {
                l[i] = self.linear[v[i] as usize];
            }
        }
        let mut k = [0f32; RUN];
        if let Some(ootf) = &self.ootf {
            let w = self.luma;
            for i in 0..RUN {
                k[i] = l[0][i] * w[0] + l[1][i] * w[1] + l[2][i] * w[2];
            }
            k[..n].iter_mut().for_each(|k| *k = ootf.at(*k));
            for c in &mut l {
                for i in 0..RUN {
                    c[i] *= k[i];
                }
            }
        }
        if let Some(ratio) = &self.ratio {
            for i in 0..RUN {
                k[i] = max(max(l[0][i], l[1][i]), l[2][i]);
            }
            k[..n].iter_mut().for_each(|k| *k = ratio.at(*k));
            for c in &mut l {
                for i in 0..RUN {
                    c[i] *= k[i];
                }
            }
        }
        let g = &self.gamut;
        let [lr, lg, lb] = &mut l;
        for ((r, g0), b) in lr.iter_mut().zip(lg).zip(lb) {
            let (cr, cg, cb) = (*r, *g0, *b);
            // by the differences: a neutral's are nothing, so it stays one whatever the rounding
            *r = cr + g[0][1] * (cg - cr) + g[0][2] * (cb - cr);
            *g0 = cg + g[1][0] * (cr - cg) + g[1][2] * (cb - cg);
            *b = cb + g[2][0] * (cr - cb) + g[2][1] * (cg - cb);
        }
        into_range(&mut l);
        for (l, out) in l.iter().zip(out) {
            for i in 0..n {
                out[i] = self.encode.at(l[i]);
            }
        }
    }

    /// One pixel of 16-bit RGB as 8-bit codes.
    pub fn rgb(&self, rgb: [u16; 3]) -> [u8; 3] {
        let mut out = [[0; RUN]; 3];
        self.run(&rgb.map(|v| [v; RUN]), 1, &mut out);
        out.map(|o| o[0])
    }

    /// A whole picture: `planes` of [`plane`] samples, one after another, from samples of `depth` bits.
    pub fn picture(&self, from: From, depth: u32, deep: &[u16], planes: usize, w: usize, h: usize) -> Vec<u8> {
        let (line, plane) = (line(planes, w), plane(planes, w, h));
        let mut out = vec![0u8; w * h * 4];
        for (y, out) in out.chunks_exact_mut(w * 4).enumerate() {
            let samples = if planes == 1 { w * 4 } else { w };
            let row: [&[u16]; 4] = core::array::from_fn(|p| match p < planes {
                true => &deep[p * plane + y * line..][..samples],
                false => &[][..],
            });
            self.row(from, depth, row, out);
        }
        out
    }

    /// A row: planes of 16-bit samples (`Y Cb Cr [A]` or interleaved RGBA) to RGBA8.
    fn row(&self, from: From, depth: u32, planes: [&[u16]; 4], out: &mut [u8]) {
        let mut rgb = [[0u16; RUN]; 3];
        let mut codes = [[0u8; RUN]; 3];
        for (x, out) in out.chunks_mut(RUN * 4).enumerate().map(|(i, o)| (i * RUN, o)) {
            let n = out.len() / 4;
            match from {
                From::Yuv(m) => m.run([&planes[0][x..][..n], &planes[1][x..][..n], &planes[2][x..][..n]], &mut rgb),
                From::Rgb => {
                    for (i, s) in planes[0][x * 4..][..n * 4].chunks_exact(4).enumerate() {
                        (rgb[0][i], rgb[1][i], rgb[2][i]) = (s[0], s[1], s[2]);
                    }
                }
            }
            self.run(&rgb, n, &mut codes);
            for (i, px) in out.chunks_exact_mut(4).enumerate() {
                let a = match from {
                    From::Yuv(_) => planes[3].get(x + i).copied(),
                    From::Rgb => Some(planes[0][(x + i) * 4 + 3]),
                };
                px.copy_from_slice(&[codes[0][i], codes[1][i], codes[2][i], a.map_or(255, |a| alpha(a, depth))]);
            }
        }
    }
}

impl Yuv {
    fn run(&self, yuv: [&[u16]; 3], rgb: &mut [[u16; RUN]; 3]) {
        let n = yuv[0].len().min(RUN);
        let mut f = [[0f32; RUN]; 3];
        let fill = |v: i32| v + (v >> self.fill);
        for i in 0..n {
            f[0][i] = self.ky * (fill(yuv[0][i] as i32) as f32 - self.y0);
            f[1][i] = fill(yuv[1][i] as i32 - 32768) as f32;
            f[2][i] = fill(yuv[2][i] as i32 - 32768) as f32;
        }
        for i in 0..RUN {
            let (y, u, v) = (f[0][i], f[1][i], f[2][i]);
            let c = |x: f32| min(max(x + 0.5, 0.0), 65535.0) as i32 as u16;
            rgb[0][i] = c(y + self.rv * v);
            rgb[1][i] = c(y - self.gu * u - self.gv * v);
            rgb[2][i] = c(y + self.bu * u);
        }
    }
}

/// The tables of the DEEP decode (hdr-sources-to-sdr D10): the same linear tables as the map's
/// (an SDR source's white and the 203-nit white are 1.0; HLG takes its OOTF), into the working
/// space's BT.2020 — NO tone map and nothing into range, a highlight past white stays past it —
/// and the exact f16 of the result.
pub struct DeepMap {
    linear: Box<[f32; 1 << 16]>,
    ootf: Option<Curved>,
    luma: [f32; 3],
    to_2020: [[f32; 3]; 3],
}

impl DeepMap {
    fn new(path: Path) -> DeepMap {
        let table = |f: &dyn Fn(f64) -> f64| {
            let v: Vec<f32> = (0..1 << 16).map(|i| f(i as f64 / 65535.0) as f32).collect();
            v.into_boxed_slice().try_into().expect("65536 codes")
        };
        let linear = match path {
            Path::Pq { .. } => table(&|e| pq_to_nits(e) / WHITE),
            Path::Hlg { .. } => table(&hlg_to_scene),
            Path::Wide { curve: Curve::Srgb, .. } => {
                table(&|e| if e <= 0.04045 { e / 12.92 } else { pow((e + 0.055) / 1.055, 2.4) })
            }
            Path::Wide { curve: Curve::Video, .. } | Path::Sdr => table(&|e| pow(e, 2.4)),
        };
        let ootf = matches!(path, Path::Hlg { .. }).then(|| Curved::new(|y| pow(y, 0.2) * HLG_PEAK as f64 / WHITE));
        let from = match path {
            Path::Pq { from, .. } | Path::Hlg { from } | Path::Wide { from, .. } => from,
            Path::Sdr => Gamut::Bt709,
        };
        let to = match from {
            Gamut::Bt2020 => TO_2020_FROM_2020,
            Gamut::P3 => TO_2020_FROM_P3,
            Gamut::Bt709 => TO_2020_FROM_709,
        };
        DeepMap {
            linear,
            ootf,
            luma: luma_of(from).map(|k| k as f32 / 32768.0),
            to_2020: to.map(|r| r.map(|k| k as f32 / 16384.0)),
        }
    }

    /// The deep tables of `path`, built once and shared beside the map's.
    pub fn of(path: Path) -> Arc<DeepMap> {
        static KEPT: Mutex<Vec<(Path, Arc<DeepMap>)>> = Mutex::new(Vec::new());
        let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = kept.iter().position(|(p, _)| *p == path) {
            let hit = kept.remove(i);
            let m = hit.1.clone();
            kept.push(hit);
            return m;
        }
        let m = Arc::new(DeepMap::new(path));
        if kept.len() == 8 {
            kept.remove(0);
        }
        kept.push((path, m.clone()));
        m
    }

    /// A run of 16-bit RGB into the working space's linear light, as f16.
    fn run(&self, rgb: &[[u16; RUN]; 3], n: usize, out: &mut [[u16; RUN]; 3]) {
        let mut l = [[0f32; RUN]; 3];
        for (l, v) in l.iter_mut().zip(rgb) {
            for i in 0..n {
                l[i] = self.linear[v[i] as usize];
            }
        }
        if let Some(ootf) = &self.ootf {
            let w = self.luma;
            let mut k = [0f32; RUN];
            for i in 0..RUN {
                k[i] = l[0][i] * w[0] + l[1][i] * w[1] + l[2][i] * w[2];
            }
            k[..n].iter_mut().for_each(|k| *k = ootf.at(*k));
            for c in &mut l {
                for i in 0..RUN {
                    c[i] *= k[i];
                }
            }
        }
        let g = &self.to_2020;
        let [lr, lg, lb] = &mut l;
        for ((r, g0), b) in lr.iter_mut().zip(lg).zip(lb) {
            let (cr, cg, cb) = (*r, *g0, *b);
            // by the differences: a neutral's are nothing, so it stays one whatever the rounding
            *r = cr + g[0][1] * (cg - cr) + g[0][2] * (cb - cr);
            *g0 = cg + g[1][0] * (cr - cg) + g[1][2] * (cb - cg);
            *b = cb + g[2][0] * (cr - cb) + g[2][1] * (cg - cb);
        }
        for (l, out) in l.iter().zip(out) {
            for i in 0..n {
                out[i] = f16::bits(l[i]);
            }
        }
    }

    /// A whole picture into linear BT.2020 f16: `w·h·8` bytes (hdr-sources-to-sdr D10). Alpha
    /// straight, from its sample.
    pub fn picture(&self, from: From, depth: u32, deep: &[u16], planes: usize, w: usize, h: usize) -> Vec<u8> {
        let (line, plane) = (line(planes, w), plane(planes, w, h));
        let mut out = vec![0u8; w * h * 8];
        for (y, out) in out.chunks_exact_mut(w * 8).enumerate() {
            let samples = if planes == 1 { w * 4 } else { w };
            let row: [&[u16]; 4] = core::array::from_fn(|p| match p < planes {
                true => &deep[p * plane + y * line..][..samples],
                false => &[][..],
            });
            self.row(from, depth, row, out);
        }
        out
    }

    /// A row: planes of 16-bit samples to RGBA of f16.
    fn row(&self, from: From, depth: u32, planes: [&[u16]; 4], out: &mut [u8]) {
        let mut rgb = [[0u16; RUN]; 3];
        let mut f16s = [[0u16; RUN]; 3];
        for (x, out) in out.chunks_mut(RUN * 8).enumerate().map(|(i, o)| (i * RUN, o)) {
            let n = out.len() / 8;
            match from {
                From::Yuv(m) => m.run([&planes[0][x..][..n], &planes[1][x..][..n], &planes[2][x..][..n]], &mut rgb),
                From::Rgb => {
                    for (i, s) in planes[0][x * 4..][..n * 4].chunks_exact(4).enumerate() {
                        (rgb[0][i], rgb[1][i], rgb[2][i]) = (s[0], s[1], s[2]);
                    }
                }
            }
            self.run(&rgb, n, &mut f16s);
            for (i, px) in out.chunks_exact_mut(8).enumerate() {
                let a = match from {
                    From::Yuv(_) => planes[3].get(x + i).copied(),
                    From::Rgb => Some(planes[0][(x + i) * 4 + 3]),
                };
                let alpha = match a {
                    None => 65535u16,
                    Some(a) => {
                        let fill = |v: i32| v + (v >> if depth == 8 { 8 } else { 16 });
                        let v = fill(a as i32).clamp(0, 65535);
                        f16::bits(v as f32 / 65535.0)
                    }
                };
                for (c, o) in [f16s[0][i], f16s[1][i], f16s[2][i], alpha].into_iter().enumerate() {
                    px[c * 2..][..2].copy_from_slice(&o.to_le_bytes());
                }
            }
        }
    }
}

/// Samples of a plane: its lines, and the spare ones swscale may write past them (`RGBA_TAIL_PAD`), or a plane's
/// end would be written into the next one's beginning.
pub fn plane(planes: usize, w: usize, h: usize) -> usize {
    line(planes, w) * h + crate::RGBA_TAIL_PAD / 2
}

/// Samples of a plane's line: the width padded to the block of swscale's kernels (`RGBA_BLOCK`).
pub fn line(planes: usize, w: usize) -> usize {
    w.next_multiple_of(crate::RGBA_BLOCK) * if planes == 1 { 4 } else { 1 }
}

/// An 8-bit alpha is widened by swscale by a shift or by its own bits: the top byte is it either way.
fn alpha(a: u16, depth: u32) -> u8 {
    if depth == 8 { (a >> 8) as u8 } else { ((a as u32 + 128) / 257) as u8 }
}

/// Linear BT.709 light into 0..1 without a turn of the hue: where a channel lies outside, all three go toward the
/// luminance by the least step that brings every one in.
fn into_range(c: &mut [[f32; RUN]; 3]) {
    let w = LUMA.map(|k| k as f32 / 16384.0);
    let [cr, cg, cb] = c;
    for ((cr, cg), cb) in cr.iter_mut().zip(cg).zip(cb) {
        let (r, g, b) = (*cr, *cg, *cb);
        let y = min(max(w[0] * r + w[1] * g + w[2] * b, 0.0), 1.0);
        let (low, high) = (min(min(r, g), b), max(max(r, g), b));
        // nothing over the edge — nothing to go; the divisor is then not looked at
        let down = max(-low, 0.0) / max(y - low, 1e-9);
        let up = max(high - 1.0, 0.0) / max(high - y, 1e-9);
        let t = min(max(down, up), 1.0);
        let at = |v: f32| min(max(v + (y - v) * t, 0.0), 1.0);
        (*cr, *cg, *cb) = (at(r), at(g), at(b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [SourceMatrix; 5] =
        [SourceMatrix::Bt601, SourceMatrix::Bt709, SourceMatrix::Fcc, SourceMatrix::Smpte240, SourceMatrix::Bt2020];

    /// RGB → XYZ of primaries with D65.
    fn to_xyz(p: [(f64, f64); 3]) -> [[f64; 3]; 3] {
        let xyz = |(x, y): (f64, f64)| [x / y, 1.0, (1.0 - x - y) / y];
        let cols = p.map(xyz);
        let m: [[f64; 3]; 3] = core::array::from_fn(|r| core::array::from_fn(|c| cols[c][r]));
        let white = xyz((0.3127, 0.3290));
        let s = mul(inverse(m), white);
        core::array::from_fn(|r| core::array::from_fn(|c| m[r][c] * s[c]))
    }

    fn mul(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
        m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
    }

    fn inverse(m: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
        let cof = |r: usize, c: usize| {
            let (a, b, d, e) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3);
            m[a][d] * m[b][e] - m[a][e] * m[b][d]
        };
        let det: f64 = (0..3).map(|c| m[0][c] * cof(0, c)).sum();
        core::array::from_fn(|r| core::array::from_fn(|c| cof(c, r) / det))
    }

    /// t4142: the constants are the standards'; neutrals stay neutral; nothing is clipped alone.
    #[test]
    fn t4142_the_constants_are_the_standards() {
        let table = [
            (SourceMatrix::Bt2020, false, [38304.0, 55222.0, 6162.0, 21396.0, 70456.0]),
            (SourceMatrix::Bt2020, true, [32768.0, 48320.0, 5392.0, 18722.0, 61650.0]),
            (SourceMatrix::Bt709, false, [38304.0, 58974.0, 7015.0, 17531.0, 69490.0]),
            (SourceMatrix::Bt709, true, [32768.0, 51603.0, 6138.0, 15339.0, 60804.0]),
            (SourceMatrix::Bt601, false, [38304.0, 52503.0, 12887.0, 26743.0, 66359.0]),
            (SourceMatrix::Bt601, true, [32768.0, 45941.0, 11277.0, 23401.0, 58065.0]),
        ];
        for (m, full, want) in table {
            let y = Yuv::of(m, full, 10);
            assert_eq!([y.ky, y.rv, y.gu, y.gv, y.bu].map(|v| v * 32768.0), want, "{m:?} full={full}");
        }
        let bt709 = inverse(to_xyz([(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)]));
        for (name, primaries, ours) in [
            ("BT.2020", [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)], FROM_2020),
            ("P3", [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)], FROM_P3),
        ] {
            let from = to_xyz(primaries);
            for r in 0..3 {
                assert_eq!(ours[r].iter().sum::<i32>(), 16384, "{name} row {r}");
                for c in 0..3 {
                    let v: f64 = (0..3).map(|k| bt709[r][k] * from[k][c]).sum::<f64>() * 16384.0;
                    assert!((v - ours[r][c] as f64).abs() <= 1.0, "{name} [{r}][{c}]: {v}");
                }
            }
        }
        assert_eq!(LUMA.iter().sum::<i32>(), 16384);
        for (g, primaries) in [
            (Gamut::Bt2020, [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)]),
            (Gamut::P3, [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)]),
            (Gamut::Bt709, [(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)]),
        ] {
            let (ours, y) = (luma_of(g), to_xyz(primaries)[1]);
            assert_eq!(ours.iter().sum::<i32>(), 32768, "{g:?}");
            for k in 0..3 {
                // (BT.2020's and BT.709's are the standards' rounded to four digits)
                assert!((y[k] * 32768.0 - ours[k] as f64).abs() <= 4.0, "{g:?} {k}: {}", y[k] * 32768.0);
            }
        }

        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let wide = |curve, from| Path::Wide { curve, from };
        for path in [
            Path::Pq { peak: 203, from: Gamut::Bt2020 },
            Path::Pq { peak: 1000, from: Gamut::P3 },
            Path::Pq { peak: 10000, from: Gamut::Bt2020 },
            Path::Hlg { from: Gamut::Bt2020 },
            Path::Hlg { from: Gamut::Bt709 },
            wide(Curve::Video, Gamut::Bt2020),
            wide(Curve::Srgb, Gamut::P3),
        ] {
            let map = Map::of(path);
            let mut last = 0;
            for v in 0..=65535u16 {
                let [r, g, b] = map.rgb([v, v, v]);
                assert!(r == g && g == b, "{path:?}: a neutral {v} is {r} {g} {b}");
                assert!(r >= last, "{path:?}: {v} steps down to {r} from {last}");
                last = r;
            }
            assert_eq!(map.rgb([0; 3]), [0; 3], "{path:?}");
            assert_eq!(map.rgb([65535; 3]), [255; 3], "{path:?}");
            let yuv = ALL.map(|m| Yuv::of(m, false, 10));
            let mut rgb = [[0u16; RUN]; 3];
            for i in 0..1_000_000 / RUN {
                let s: [[u16; RUN]; 3] = core::array::from_fn(|_| core::array::from_fn(|_| (next() >> 24) as u16));
                let mut out = [[0u8; RUN]; 3];
                if i % 2 == 0 {
                    map.run(&s, RUN, &mut out);
                } else {
                    yuv[i % yuv.len()].run([&s[0], &s[1], &s[2]], &mut rgb);
                    map.run(&rgb, RUN, &mut out);
                }
                // a pixel's bytes do not depend on its neighbours, nor on where the run begins
                if i % 100 == 0 {
                    let of = if i % 2 == 0 { &s } else { &rgb };
                    let one = map.rgb([of[0][7], of[1][7], of[2][7]]);
                    assert_eq!(one, [out[0][7], out[1][7], out[2][7]], "{path:?}");
                }
            }
        }
        // whatever linear light comes out of the gamut step: every channel inside, moved with the others
        for _ in 0..1_000_000 / RUN {
            let c: [[f32; RUN]; 3] = core::array::from_fn(|_| core::array::from_fn(|_| ((next() >> 32) as i32 as f32) * 3e-9));
            let mut out = c;
            into_range(&mut out);
            for i in 0..RUN {
                let (c, out) = (c.map(|c| c[i]), out.map(|c| c[i]));
                assert!(out.iter().all(|v| (0.0..=1.0).contains(v)), "{c:?} → {out:?}");
                if c.iter().all(|v| (0.0..=1.0).contains(v)) {
                    assert_eq!(out, c);
                    continue;
                }
                let y = ((LUMA[0] as f32 * c[0] + LUMA[1] as f32 * c[1] + LUMA[2] as f32 * c[2]) / 16384.0).clamp(0.0, 1.0);
                // one `t` for all three: (out − y) is (c − y) scaled
                let (d, o) = (c.map(|v| v - y), out.map(|v| v - y));
                let k = (0..3).max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs())).unwrap();
                let t = o[k] / d[k];
                for i in 0..3 {
                    assert!((o[i] - d[i] * t).abs() < 1e-4, "{c:?} → {out:?}: a channel moved alone");
                }
            }
        }
    }

    /// t4142's deep half (hdr-sources-to-sdr D10): the deep gamut's constants derive from the
    /// primaries, and the deep run keeps a neutral, keeps its order, never clips, and puts an
    /// SDR white and a 203-nit white at 1.0 with a highlight past it (no tone map).
    #[test]
    fn t4142b_the_deep_constants_derive_and_the_deep_run_keeps_the_picture() {
        let x2020 = to_xyz([(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)]);
        let to = inverse(x2020);
        for (name, ours, primaries) in [
            ("709", TO_2020_FROM_709, [(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)]),
            ("P3", TO_2020_FROM_P3, [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)]),
        ] {
            let from = to_xyz(primaries);
            assert_eq!(ours.map(|r| r.iter().sum::<i32>()), [16384; 3], "{name} rows sum to one");
            for r in 0..3 {
                for c in 0..3 {
                    let v: f64 = (0..3).map(|k| to[r][k] * from[k][c]).sum::<f64>() * 16384.0;
                    assert!((v - ours[r][c] as f64).abs() <= 1.0, "{name} [{r}][{c}]: {v}");
                }
            }
        }

        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut out = [[0u16; RUN]; 3];
        for path in [
            Path::Pq { peak: 1000, from: Gamut::Bt2020 },
            Path::Pq { peak: 10000, from: Gamut::P3 },
            Path::Hlg { from: Gamut::Bt2020 },
            Path::Wide { curve: Curve::Video, from: Gamut::Bt2020 },
            Path::Wide { curve: Curve::Srgb, from: Gamut::P3 },
            Path::Sdr,
        ] {
            let dm = DeepMap::of(path);
            let mut last = -1.0f32;
            for v in (0..=65535u16).step_by(17) {
                let rgb = [[v; RUN], [v; RUN], [v; RUN]];
                dm.run(&rgb, 1, &mut out);
                let vals = out.map(|o| f16::f32_of(o[0]));
                assert!(
                    vals.iter().all(|v| v.is_finite() && *v >= 0.0),
                    "{path:?}: a neutral {v} left the form: {vals:?}"
                );
                assert_eq!(vals[0], vals[1], "{path:?}: a neutral split");
                assert_eq!(vals[1], vals[2], "{path:?}: a neutral split");
                assert!(vals[0] >= last, "{path:?}: {v} steps down");
                last = vals[0];
            }
            // random pixels: nothing leaves the form, nothing becomes a NaN
            for _ in 0..512 {
                let s: [[u16; RUN]; 3] =
                    core::array::from_fn(|_| core::array::from_fn(|_| (next() >> 24) as u16));
                dm.run(&s, RUN, &mut out);
                for c in &out {
                    for v in &c[..RUN.min(16)] {
                        assert!(f16::f32_of(*v).is_finite(), "not finite at {path:?}");
                    }
                }
            }
        }
        // landmarks through the run: a FULL-RANGE SDR source's white and black (Y 65535 /
        // 0, chroma neutral — the widest white any SDR source makes)
        let dm = DeepMap::of(Path::Sdr);
        let m = Yuv::of(SourceMatrix::Bt709, true, 10);
        let mut rgb = [[0u16; RUN]; 3];
        let (y, c) = ([65535u16; RUN], [32768u16; RUN]);
        m.run([&y, &c, &c], &mut rgb);
        let mut out = [[0u16; RUN]; 3];
        dm.run(&rgb, 1, &mut out);
        assert_eq!([out[0][0], out[1][0], out[2][0]], [0x3c00; 3], "an SDR white is 1.0 exactly");
        let y = [0u16; RUN];
        m.run([&y, &c, &c], &mut rgb);
        dm.run(&rgb, 1, &mut out);
        assert_eq!([out[0][0], out[1][0], out[2][0]], [0u16; 3], "black is 0.0");

        // a PQ source: 203 cd/m² at 1.0, a 1000 cd/m² highlight past it — no tone map
        let dm = DeepMap::of(Path::Pq { peak: 1000, from: Gamut::Bt2020 });
        for (nits, want, tol) in [(203.0, 1.0, 0.002), (1000.0, 4.926, 0.004)] {
            let code = (nits_to_pq(nits) * 65535.0).round() as u16;
            let rgb = [[code; RUN], [code; RUN], [code; RUN]];
            dm.run(&rgb, 1, &mut out);
            let v = f16::f32_of(out[0][0]);
            assert!((v - want).abs() <= tol, "PQ {nits} cd/m² deep: {v}, want {want}");
        }
    }
}
