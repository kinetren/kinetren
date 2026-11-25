//! An HDR or wide-gamut picture into the 8-bit working space: BT.709 primaries, the SDR encoding, RGBA8
//! (hdr-sources-to-sdr D3). Integers throughout; the curves are tables of the frozen math, so the bytes are
//! the same on every processor, thread count and size of work.
//!
//! The picture comes at 16 bits a channel (swscale scaled it and placed its chroma, as for every source):
//! matrix → linear light (Q24, 1.0 = 203 cd/m², or SDR white) → tone map on the largest channel → gamut →
//! into range toward the luminance → the 8-bit code.

use std::sync::{Arc, Mutex};

use kt_plugin_api::math::{exp, pow};

use crate::colour::{Curve, Gamut, Path, SourceMatrix};

/// The map's version: it is in the name of every picture that went through it (D5). Move it when a byte moves.
pub const HDR_MAP_VERSION: u32 = 1;

/// Linear 1.0.
pub const ONE: u32 = 1 << 24;
/// SDR reference white of an HDR picture, cd/m² (BT.2408).
pub const WHITE: f64 = 203.0;
/// HLG's nominal peak, cd/m².
pub const HLG_PEAK: u32 = 1000;

/// A YUV matrix as Q15 integers over 16-bit samples: `R = (ky·Y + rv·Cr) >> 15` and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Yuv {
    pub ky: i64,
    pub rv: i64,
    pub gu: i64,
    pub gv: i64,
    pub bu: i64,
    pub y0: i64,
    /// Full range: swscale widens a sample by shifting it, which leaves white short of 65535; the sample's
    /// own top bits fill the rest. 16 — nothing to fill.
    pub fill: u32,
}

impl Yuv {
    /// From the matrix's `(Kr, Kb)`; limited range spreads 219 and 224 steps of 256 over the whole.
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
        let q = |v: f64| (v * 32768.0).round() as i64;
        Yuv {
            ky: q(ly),
            rv: q(2.0 * (1.0 - kr) * lc),
            gu: q(2.0 * (1.0 - kb) * kb / kg * lc),
            gv: q(2.0 * (1.0 - kr) * kr / kg * lc),
            bu: q(2.0 * (1.0 - kb) * lc),
            y0: if full { 0 } else { 4096 },
            fill: if full { depth.min(16) } else { 16 },
        }
    }

    fn rgb(&self, y: u16, cb: u16, cr: u16) -> [u16; 3] {
        let fill = |v: i64| v + (v >> self.fill);
        let y = self.ky * (fill(y as i64) - self.y0);
        let (u, v) = (fill(cb as i64 - 32768), fill(cr as i64 - 32768));
        let c = |x: i64| ((x + 16384) >> 15).clamp(0, 65535) as u16;
        [c(y + self.rv * v), c(y - self.gu * u - self.gv * v), c(y + self.bu * u)]
    }
}

/// BT.2020 and P3-D65 linear light into BT.709's, Q14; each row sums to 16384.
pub const FROM_2020: [[i64; 3]; 3] = [[27206, -9628, -1194], [-2041, 18562, -137], [-297, -1648, 18329]];
pub const FROM_P3: [[i64; 3]; 3] = [[20069, -3685, 0], [-689, 17073, 0], [-322, -1288, 17994]];
/// BT.709's luminance, Q14.
pub const LUMA: [i64; 3] = [3483, 11718, 1183];
/// A gamut's luminance, Q15 (HLG's scene light).
fn luma_of(g: Gamut) -> [u64; 3] {
    match g {
        Gamut::Bt2020 => [8608, 22217, 1943],
        Gamut::P3 => [7504, 22666, 2598],
        Gamut::Bt709 => [6966, 23436, 2366],
    }
}

/// The working space's own.
const FROM_709: [[i64; 3]; 3] = [[16384, 0, 0], [0, 16384, 0], [0, 0, 16384]];

/// A function of a linear value read between 128 steps an octave: a plain table over Q24 has no steps left for
/// the darks. Values below 128 are their own index.
struct Curved(Vec<u32>);

const OCTAVES: usize = 24;

impl Curved {
    fn new(f: impl Fn(f64) -> f64) -> Curved {
        let at = |i: usize| -> f64 {
            if i < 128 {
                return i as f64;
            }
            let (sh, m) = ((i - 128) / 128, 128 + (i - 128) % 128);
            ((m as u64) << sh) as f64
        };
        Curved((0..=128 + OCTAVES * 128).map(|i| f(at(i)).round().clamp(0.0, u32::MAX as f64) as u32).collect())
    }

    fn at(&self, x: u32) -> u32 {
        if x < 128 {
            return self.0[x as usize];
        }
        let sh = 24 - x.leading_zeros();
        let i = 128 + (sh as usize) * 128 + ((x >> sh) as usize - 128);
        let (a, b) = (self.0[i] as i64, self.0[i + 1] as i64);
        let part = (x & ((1 << sh) - 1)) as i64;
        (a + (((b - a) * part + ((1i64 << sh) >> 1)) >> sh)) as u32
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
    /// 4097 codes of 16 apart to linear light.
    linear: Vec<u32>,
    /// HLG's OOTF gain by scene luminance, Q20.
    ootf: Option<Curved>,
    /// The tone map's ratio by the largest channel, Q24: at 10000 cd/m² it is a fiftieth, and Q16 stepped down there.
    ratio: Option<Curved>,
    gamut: [[i64; 3]; 3],
    luma: [u64; 3],
    /// Linear light to the 8-bit code, Q8.
    encode: Curved,
}

/// What the 16-bit picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Yuv(Yuv),
    Rgb,
}

impl Map {
    fn new(path: Path) -> Map {
        let one = ONE as f64;
        let signal = |i: usize| (i * 16) as f64 / 65535.0;
        let table = |f: &dyn Fn(f64) -> f64| (0..=4096).map(|i| (f(signal(i)) * one).round().min(u32::MAX as f64) as u32).collect();
        let srgb_in = |e: f64| if e <= 0.04045 { e / 12.92 } else { pow((e + 0.055) / 1.055, 2.4) };
        let srgb_out = |l: f64| if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * pow(l, 1.0 / 2.4) - 0.055 };
        let linear = match path {
            Path::Pq { .. } => table(&|e| pq_to_nits(e) / WHITE),
            Path::Hlg { .. } => table(&hlg_to_scene),
            Path::Wide { curve: Curve::Srgb, .. } => table(&srgb_in),
            Path::Wide { curve: Curve::Video, .. } | Path::Sdr => table(&|e| pow(e, 2.4)),
        };
        let ootf = matches!(path, Path::Hlg { .. })
            .then(|| Curved::new(|y| pow(y / one, 0.2) * HLG_PEAK as f64 / WHITE * (1u32 << 20) as f64));
        let peak = match path {
            Path::Pq { peak, .. } => peak,
            Path::Hlg { .. } => HLG_PEAK,
            _ => 0,
        };
        let ratio = (peak as f64 > WHITE).then(|| {
            Curved::new(|m| if m == 0.0 { one } else { eetf(m / one * WHITE, peak as f64) / (m / one * WHITE) * one })
        });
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
            Path::Wide { curve: Curve::Srgb, .. } => Curved::new(|x| srgb_out(x / one) * 255.0 * 256.0),
            _ => Curved::new(|x| pow(x / one, 1.0 / 2.4) * 255.0 * 256.0),
        };
        Map { linear, ootf, ratio, gamut, luma: luma_of(from), encode }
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

    fn to_linear(&self, v: u16) -> u32 {
        let (i, part) = ((v >> 4) as usize, (v & 15) as i64);
        let (a, b) = (self.linear[i] as i64, self.linear[i + 1] as i64);
        (a + (((b - a) * part + 8) >> 4)) as u32
    }

    /// One pixel of 16-bit RGB as 8-bit codes.
    pub fn rgb(&self, rgb: [u16; 3]) -> [u8; 3] {
        let mut l = rgb.map(|v| self.to_linear(v));
        if let Some(ootf) = &self.ootf {
            let ys = l.iter().zip(self.luma).map(|(c, k)| *c as u64 * k).sum::<u64>() + (1 << 14);
            let gain = ootf.at((ys >> 15) as u32) as u64;
            l = l.map(|c| ((c as u64 * gain + (1 << 19)) >> 20).min(u32::MAX as u64) as u32);
        }
        if let Some(ratio) = &self.ratio {
            let m = l[0].max(l[1]).max(l[2]).min((1 << 31) - 1);
            let r = ratio.at(m) as u64;
            l = l.map(|c| ((c as u64 * r + (1 << 23)) >> 24) as u32);
        }
        let c = l.map(|v| v as i64);
        let mix = |k: &[i64; 3]| (k[0] * c[0] + k[1] * c[1] + k[2] * c[2] + (1 << 13)) >> 14;
        let out = into_range(self.gamut.each_ref().map(mix));
        out.map(|v| match v >= ONE {
            true => 255,
            false => ((self.encode.at(v) + 128) >> 8).min(255) as u8,
        })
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
        match from {
            From::Yuv(m) => {
                let [y, u, v, a] = planes;
                for (i, px) in out.chunks_exact_mut(4).enumerate() {
                    let c = self.rgb(m.rgb(y[i], u[i], v[i]));
                    px[..3].copy_from_slice(&c);
                    px[3] = a.get(i).map_or(255, |a| alpha(*a, depth));
                }
            }
            From::Rgb => {
                for (px, s) in out.chunks_exact_mut(4).zip(planes[0].chunks_exact(4)) {
                    px[..3].copy_from_slice(&self.rgb([s[0], s[1], s[2]]));
                    px[3] = alpha(s[3], depth);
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
pub fn into_range(c: [i64; 3]) -> [u32; 3] {
    let one = ONE as i64;
    if c.iter().all(|v| (0..=one).contains(v)) {
        return c.map(|v| v as u32);
    }
    let y = ((LUMA[0] * c[0] + LUMA[1] * c[1] + LUMA[2] * c[2] + (1 << 13)) >> 14).clamp(0, one);
    // the least t, Q16, rounded up
    let mut t = 0i64;
    for v in c {
        let (over, all) = if v < 0 { (-v, y - v) } else { (v - one, v - y) };
        if over > 0 {
            t = t.max(((over << 16) + all - 1) / all);
        }
    }
    let t = t.min(1 << 16);
    c.map(|v| (v + (((y - v) * t) >> 16)).clamp(0, one) as u32)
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
            (SourceMatrix::Bt2020, false, [38304, 55222, 6162, 21396, 70456]),
            (SourceMatrix::Bt2020, true, [32768, 48320, 5392, 18722, 61650]),
            (SourceMatrix::Bt709, false, [38304, 58974, 7015, 17531, 69490]),
            (SourceMatrix::Bt709, true, [32768, 51603, 6138, 15339, 60804]),
            (SourceMatrix::Bt601, false, [38304, 52503, 12887, 26743, 66359]),
            (SourceMatrix::Bt601, true, [32768, 45941, 11277, 23401, 58065]),
        ];
        for (m, full, want) in table {
            let y = Yuv::of(m, full, 10);
            assert_eq!([y.ky, y.rv, y.gu, y.gv, y.bu], want, "{m:?} full={full}");
        }
        let bt709 = inverse(to_xyz([(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)]));
        for (name, primaries, ours) in [
            ("BT.2020", [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)], FROM_2020),
            ("P3", [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)], FROM_P3),
        ] {
            let from = to_xyz(primaries);
            for r in 0..3 {
                assert_eq!(ours[r].iter().sum::<i64>(), 16384, "{name} row {r}");
                for c in 0..3 {
                    let v: f64 = (0..3).map(|k| bt709[r][k] * from[k][c]).sum::<f64>() * 16384.0;
                    assert!((v - ours[r][c] as f64).abs() <= 1.0, "{name} [{r}][{c}]: {v}");
                }
            }
        }
        assert_eq!(LUMA.iter().sum::<i64>(), 16384);
        for (g, primaries) in [
            (Gamut::Bt2020, [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)]),
            (Gamut::P3, [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)]),
            (Gamut::Bt709, [(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)]),
        ] {
            let (ours, y) = (luma_of(g), to_xyz(primaries)[1]);
            assert_eq!(ours.iter().sum::<u64>(), 32768, "{g:?}");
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
            for i in 0..1_000_000u32 {
                let n = next();
                let s = [n as u16, (n >> 16) as u16, (n >> 32) as u16];
                map.rgb(if i % 2 == 0 { s } else { yuv[(n >> 48) as usize % yuv.len()].rgb(s[0], s[1], s[2]) });
            }
        }
        // whatever linear light comes out of the gamut step: every channel inside, moved with the others
        for _ in 0..1_000_000 {
            let c: [i64; 3] = core::array::from_fn(|_| (next() as i64 >> 36) % (6 * ONE as i64));
            let out = into_range(c);
            assert!(out.iter().all(|v| *v <= ONE), "{c:?} → {out:?}");
            if c.iter().all(|v| (0..=ONE as i64).contains(v)) {
                assert_eq!(out.map(|v| v as i64), c);
                continue;
            }
            let y = ((LUMA[0] * c[0] + LUMA[1] * c[1] + LUMA[2] * c[2] + 8192) >> 14).clamp(0, ONE as i64);
            // one `t` for all three: (out − y) is (c − y) scaled
            let d = c.map(|v| (v - y) as f64);
            let o = out.map(|v| v as f64 - y as f64);
            let k = (0..3).max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs())).unwrap();
            let t = o[k] / d[k];
            for i in 0..3 {
                assert!((o[i] - d[i] * t).abs() < 4096.0, "{c:?} → {out:?}: a channel moved alone");
            }
        }
    }
}
