//! The colour of a decoded source (source-colour-matrix): which matrix and range turn its YUV
//! into RGB. Pure — the numbers are libavutil's `AVColorSpace`/`AVColorRange`/`AVColorPrimaries`,
//! fixed by ITU-T H.273 and the same on every major 6–9 (t2891 compares them with each module).

/// `AVCOL_SPC_UNSPECIFIED`, `AVCOL_RANGE_UNSPECIFIED`, `AVCOL_PRI_UNSPECIFIED`.
pub const MATRIX_UNSPECIFIED: u32 = 2;
pub const RANGE_UNSPECIFIED: u32 = 0;
pub const PRIMARIES_UNSPECIFIED: u32 = 2;
pub const TRANSFER_UNSPECIFIED: u32 = 2;

/// A stream's or a picture's colour tags as libavutil numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourTags {
    pub matrix: u32,
    pub range: u32,
    pub primaries: u32,
    pub transfer: u32,
}

impl Default for ColourTags {
    fn default() -> ColourTags {
        ColourTags {
            matrix: MATRIX_UNSPECIFIED,
            range: RANGE_UNSPECIFIED,
            primaries: PRIMARIES_UNSPECIFIED,
            transfer: TRANSFER_UNSPECIFIED,
        }
    }
}

/// What a picture's samples are: grey and palette ones are neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Yuv,
    Rgb,
}

/// The primaries a mapped picture is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gamut {
    Bt2020,
    P3,
    /// HDR in the working space's own primaries (a screen's capture).
    Bt709,
}

/// The curve of an SDR picture: the same one encodes it again, so a neutral pixel keeps its code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Video,
    Srgb,
}

/// How a picture reaches the 8-bit working space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    /// swscale's conversion, as ever.
    Sdr,
    /// ST 2084 with its content's peak, cd/m².
    Pq { peak: u32, from: Gamut },
    Hlg { from: Gamut },
    /// An SDR curve over wide primaries.
    Wide { curve: Curve, from: Gamut },
}

/// What states a PQ stream's peak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeakFrom {
    MaxCll,
    Mastering,
    Default,
}

/// A PQ stream's peak when it states none.
pub const PEAK_DEFAULT: u32 = 1000;

/// A peak a tone map can start from; what is not above SDR white needs none.
pub fn clamp_peak(p: u32) -> u32 {
    p.clamp(203, 10000)
}

/// The YUV→RGB matrices swscale knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceMatrix {
    Bt601,
    Bt709,
    Fcc,
    Smpte240,
    Bt2020,
}

impl SourceMatrix {
    /// The `SWS_CS_*` number `sws_getCoefficients` takes.
    pub fn sws_cs(self) -> i32 {
        match self {
            SourceMatrix::Bt709 => 1,
            SourceMatrix::Fcc => 4,
            SourceMatrix::Bt601 => 5,
            SourceMatrix::Smpte240 => 7,
            SourceMatrix::Bt2020 => 9,
        }
    }
}

/// How a source's YUV becomes RGB, and whether each half came from a tag or from the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceColour {
    pub matrix: SourceMatrix,
    pub full_range: bool,
    pub matrix_tagged: bool,
    pub range_tagged: bool,
}

impl SourceColour {
    /// What `sws_getContext` converts with when told nothing: BT.601, limited range unless the
    /// pixel format is a `yuvj*` one. A source resolving to this leaves swscale untouched, so its
    /// pictures stay the former bytes.
    pub fn swscale_default(jpeg_format: bool) -> (SourceMatrix, bool) {
        (SourceMatrix::Bt601, jpeg_format)
    }
}

/// A picture is HD by the rule players use for an untagged one (mpv, browsers): 1280 wide or
/// more than 576 lines.
pub fn is_hd(width: u32, height: u32) -> bool {
    width >= 1280 || height > 576
}

impl ColourTags {
    /// Each unspecified field taken from `stream` (the container's or the codec parameters' tag):
    /// the picture's own tag wins.
    pub fn or(self, stream: ColourTags) -> ColourTags {
        ColourTags {
            matrix: if self.matrix == MATRIX_UNSPECIFIED { stream.matrix } else { self.matrix },
            range: if self.range == RANGE_UNSPECIFIED { stream.range } else { self.range },
            primaries: if self.primaries == PRIMARIES_UNSPECIFIED { stream.primaries } else { self.primaries },
            transfer: if self.transfer == TRANSFER_UNSPECIFIED { stream.transfer } else { self.transfer },
        }
    }

    /// What the picture has to be mapped from (hdr-sources-to-sdr D1). `peak` — the PQ stream's, cd/m². Grey and
    /// palette pictures (`kind` `None`) and every curve not named here stay as they are.
    pub fn path(self, kind: Option<Kind>, peak: u32) -> Path {
        if kind.is_none() {
            return Path::Sdr;
        }
        // in PQ or HLG only what a matrix reads: ICtCp, constant luminance, YCgCo and what comes later are not
        if kind == Some(Kind::Yuv) && matches!(self.transfer, 16 | 18) && !self.matrix_read() {
            return Path::Sdr;
        }
        let hdr = match self.primaries {
            1 | 5 | 6 => Gamut::Bt709,
            12 => Gamut::P3,
            _ => Gamut::Bt2020,
        };
        match (self.transfer, self.primaries) {
            (16, _) => Path::Pq { peak: clamp_peak(peak), from: hdr },
            (18, _) => Path::Hlg { from: hdr },
            (1 | 6 | 14 | 15 | TRANSFER_UNSPECIFIED, 9) => Path::Wide { curve: Curve::Video, from: Gamut::Bt2020 },
            (1 | 6 | 14 | 15 | TRANSFER_UNSPECIFIED, 12) => Path::Wide { curve: Curve::Video, from: Gamut::P3 },
            (13, 9) => Path::Wide { curve: Curve::Srgb, from: Gamut::Bt2020 },
            (13, 12) => Path::Wide { curve: Curve::Srgb, from: Gamut::P3 },
            _ => Path::Sdr,
        }
    }

    /// The tags as a mapped picture's: PQ, HLG and BT.2020 with no matrix named are BT.2020's.
    pub fn of_path(self, path: Path) -> ColourTags {
        let wide = matches!(path, Path::Pq { .. } | Path::Hlg { .. } | Path::Wide { from: Gamut::Bt2020, .. });
        ColourTags { matrix: if wide && self.matrix == MATRIX_UNSPECIFIED { 9 } else { self.matrix }, ..self }
    }

    fn matrix_read(self) -> bool {
        matches!(self.matrix, 1 | MATRIX_UNSPECIFIED | 4..=7 | 9)
    }

    /// What of the tags no path maps, by name.
    pub fn unmapped(self) -> Option<&'static str> {
        match self.path(Some(Kind::Yuv), PEAK_DEFAULT) {
            Path::Sdr if matches!(self.transfer, 16 | 18) && !self.matrix_read() => Some("matrix"),
            Path::Sdr if !self.transfer_known() => Some("transfer"),
            Path::Sdr if matches!(self.primaries, 9 | 11 | 12) => Some("primaries"),
            _ => None,
        }
    }

    /// Is the transfer one the table of D1 knows?
    pub fn transfer_known(self) -> bool {
        matches!(self.transfer, 1 | 6 | 13 | 14 | 15 | 16 | 18 | TRANSFER_UNSPECIFIED)
    }

    /// The matrix and range for a `width`×`height` picture. A tag swscale cannot convert
    /// (unspecified, reserved, RGB, YCgCo, ICtCp…) falls to the rule: HD → BT.709, SD → BT.601;
    /// an unspecified range is full only for a `yuvj*` format.
    pub fn resolve(self, width: u32, height: u32, jpeg_format: bool) -> SourceColour {
        let tagged = match self.matrix {
            1 => Some(SourceMatrix::Bt709),
            4 => Some(SourceMatrix::Fcc),
            5 | 6 => Some(SourceMatrix::Bt601),
            7 => Some(SourceMatrix::Smpte240),
            // constant luminance has no swscale matrix: the non-constant one is the nearest
            9 | 10 => Some(SourceMatrix::Bt2020),
            _ => None,
        };
        let matrix = tagged.unwrap_or(if is_hd(width, height) { SourceMatrix::Bt709 } else { SourceMatrix::Bt601 });
        let (full_range, range_tagged) = match self.range {
            1 => (false, true),
            2 => (true, true),
            _ => (jpeg_format, false),
        };
        SourceColour { matrix, full_range, matrix_tagged: tagged.is_some(), range_tagged }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// t2890: the tag wins, an unspecified one falls to HD → 709 / SD → 601, range from the tag
    /// or the `yuvj` format; a picture's unspecified tag takes the stream's.
    #[test]
    fn t2890_resolve_rule() {
        let t = |m, r| ColourTags { matrix: m, range: r, ..Default::default() };
        let un = ColourTags::default();
        assert_eq!(un.resolve(1920, 1080, false).matrix, SourceMatrix::Bt709);
        assert_eq!(un.resolve(1280, 720, false).matrix, SourceMatrix::Bt709);
        assert_eq!(un.resolve(720, 576, false).matrix, SourceMatrix::Bt601);
        assert_eq!(un.resolve(640, 480, false).matrix, SourceMatrix::Bt601);
        assert_eq!(un.resolve(720, 1280, false).matrix, SourceMatrix::Bt709, "a portrait phone video is HD");
        assert!(!un.resolve(1920, 1080, false).full_range);
        assert!(un.resolve(320, 180, true).full_range, "yuvj is full range");
        assert_eq!(t(6, 0).resolve(1920, 1080, false).matrix, SourceMatrix::Bt601, "a tag beats the size");
        assert_eq!(t(1, 0).resolve(320, 180, false).matrix, SourceMatrix::Bt709);
        assert_eq!(t(5, 0).resolve(1920, 1080, false).matrix, SourceMatrix::Bt601);
        assert_eq!(t(9, 0).resolve(3840, 2160, false).matrix, SourceMatrix::Bt2020);
        assert_eq!(t(0, 0).resolve(1920, 1080, false).matrix, SourceMatrix::Bt709, "RGB tag on YUV: the rule");
        assert!(t(1, 2).resolve(320, 180, false).full_range);
        assert!(!t(1, 1).resolve(320, 180, true).full_range, "a limited tag beats the yuvj format");
        let c = t(1, 1).resolve(1920, 1080, false);
        assert!(c.matrix_tagged && c.range_tagged);
        let c = un.resolve(1920, 1080, false);
        assert!(!c.matrix_tagged && !c.range_tagged);
        let stream = ColourTags { matrix: 1, range: 2, primaries: 1, transfer: 16 };
        assert_eq!(un.or(stream), stream);
        assert_eq!(t(6, 1).or(stream), ColourTags { matrix: 6, range: 1, primaries: 1, transfer: 16 });
        let own = ColourTags { transfer: 18, ..Default::default() };
        assert_eq!(own.or(stream).transfer, 18, "a picture's own transfer wins");
        assert_eq!(SourceColour::swscale_default(false), (SourceMatrix::Bt601, false));
        assert_eq!(SourceMatrix::Bt601.sws_cs(), 5);
        assert_eq!(SourceMatrix::Bt709.sws_cs(), 1);
    }

    /// t3801: the path by the tags.
    #[test]
    fn t3801_the_path_is_resolved_by_the_tags() {
        use Gamut::{Bt709, Bt2020, P3};
        let path = |transfer, primaries| {
            let t = ColourTags { transfer, primaries, ..Default::default() };
            (t.path(Some(Kind::Yuv), 400), t.path(Some(Kind::Rgb), 400), t.path(None, 400), t.transfer_known())
        };
        for transfer in 0..=20 {
            for primaries in [0, 1, 2, 5, 6, 9, 11, 12, 22] {
                let want = match (transfer, primaries) {
                    (16, 1 | 5 | 6) => Path::Pq { peak: 400, from: Bt709 },
                    (16, 12) => Path::Pq { peak: 400, from: P3 },
                    (16, _) => Path::Pq { peak: 400, from: Bt2020 },
                    (18, 1 | 5 | 6) => Path::Hlg { from: Bt709 },
                    (18, 12) => Path::Hlg { from: P3 },
                    (18, _) => Path::Hlg { from: Bt2020 },
                    (1 | 2 | 6 | 14 | 15, 9) => Path::Wide { curve: Curve::Video, from: Gamut::Bt2020 },
                    (1 | 2 | 6 | 14 | 15, 12) => Path::Wide { curve: Curve::Video, from: Gamut::P3 },
                    (13, 9) => Path::Wide { curve: Curve::Srgb, from: Gamut::Bt2020 },
                    (13, 12) => Path::Wide { curve: Curve::Srgb, from: Gamut::P3 },
                    _ => Path::Sdr,
                };
                let known = [1, 2, 6, 13, 14, 15, 16, 18].contains(&transfer);
                assert_eq!(path(transfer, primaries), (want, want, Path::Sdr, known), "transfer {transfer} primaries {primaries}");
            }
        }
        let pq = ColourTags { transfer: 16, ..Default::default() };
        assert_eq!(pq.path(Some(Kind::Yuv), 0), Path::Pq { peak: 203, from: Bt2020 });
        assert_eq!(pq.path(Some(Kind::Yuv), 60_000), Path::Pq { peak: 10000, from: Bt2020 });
        // the matrix of a file that names none, and what no matrix reads
        let of = |matrix, transfer, primaries| {
            let t = ColourTags { matrix, transfer, primaries, ..Default::default() };
            t.of_path(t.path(Some(Kind::Yuv), 0)).resolve(1920, 1080, false).matrix
        };
        assert_eq!(of(2, 16, 2), SourceMatrix::Bt2020);
        assert_eq!(of(2, 18, 9), SourceMatrix::Bt2020);
        assert_eq!(of(2, 14, 9), SourceMatrix::Bt2020);
        assert_eq!(of(2, 1, 12), SourceMatrix::Bt709, "P3 says nothing of the matrix");
        assert_eq!(of(1, 16, 9), SourceMatrix::Bt709, "a tag is a tag");
        for (matrix, transfer) in [0, 8, 10, 14, 15, 16, 17].into_iter().flat_map(|m| [(m, 16), (m, 18)]) {
            let t = ColourTags { matrix, transfer, primaries: 9, ..Default::default() };
            assert_eq!((t.path(Some(Kind::Yuv), 400), t.unmapped()), (Path::Sdr, Some("matrix")), "{matrix} {transfer}");
        }
        assert_eq!(ColourTags { transfer: 8, ..Default::default() }.unmapped(), Some("transfer"));
        assert_eq!(ColourTags { transfer: 1, primaries: 11, ..Default::default() }.unmapped(), Some("primaries"));
        assert_eq!((pq.unmapped(), ColourTags::default().unmapped()), (None, None));
    }

    /// t3805: a colour outside BT.709 comes in with its hue, and is not what clipping a channel gives.
    #[test]
    fn t3805_a_colour_outside_keeps_its_hue() {
        // HDR of other primaries is not taken for BT.2020's: below the knee a colour inside BT.709 keeps its own numbers
        let lin = |c: [u8; 3]| c.map(|v| (v as f64 / 255.0).powf(2.4));
        let pq = |from| lin(crate::hdr::Map::of(Path::Pq { peak: 1000, from }).rgb([26000, 20000, 20000]));
        let (own, p3, wide) = (pq(Gamut::Bt709), pq(Gamut::P3), pq(Gamut::Bt2020));
        let chroma = |c: [f64; 3]| c[0] - c[1];
        assert!(chroma(own) < chroma(p3) && chroma(p3) < chroma(wide), "{own:?} {p3:?} {wide:?}");
        for (from, rgb, m) in [
            (Gamut::Bt2020, [0u16, 65535, 0], crate::hdr::FROM_2020),
            (Gamut::Bt2020, [65535, 0, 0], crate::hdr::FROM_2020),
            (Gamut::P3, [65535, 0, 0], crate::hdr::FROM_P3),
            (Gamut::P3, [0, 65535, 6000], crate::hdr::FROM_P3),
        ] {
            let map = crate::hdr::Map::of(Path::Wide { curve: Curve::Video, from });
            let out = map.rgb(rgb);
            let lin = |v: f64| v.powf(2.4);
            let src = rgb.map(|v| lin(v as f64 / 65535.0));
            let c = m.map(|r| (0..3).map(|i| r[i] as f64 / 16384.0 * src[i]).sum::<f64>());
            let o = out.map(|v| lin(v as f64 / 255.0));
            // the difference from the luminance
            let chroma = |c: [f64; 3]| {
                let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                c.map(|v| v - y)
            };
            let (a, b) = (chroma(c), chroma(o));
            let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
            let cos = dot(a, b) / (dot(a, a) * dot(b, b)).sqrt();
            let angle = cos.min(1.0).acos().to_degrees();
            assert!(angle < 3.0, "{from:?} {rgb:?} → {out:?}: the hue turned {angle:.2}°");
            let clipped = c.map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.4) * 255.0).round() as u8);
            assert_ne!(out, clipped, "{from:?} {rgb:?}");
        }
    }

    /// t2891: the numbers above are libavutil's on every major's headers.
    #[test]
    fn t2891_numbers_equal_every_major() {
        macro_rules! check {
            ($m:ident) => {{
                use crate::$m::ffi as f;
                assert_eq!(f::AVCOL_SPC_UNSPECIFIED as u32, MATRIX_UNSPECIFIED);
                assert_eq!(f::AVCOL_RANGE_UNSPECIFIED as u32, RANGE_UNSPECIFIED);
                assert_eq!(f::AVCOL_PRI_UNSPECIFIED as u32, PRIMARIES_UNSPECIFIED);
                assert_eq!(f::AVCOL_RANGE_MPEG as u32, 1);
                assert_eq!(f::AVCOL_RANGE_JPEG as u32, 2);
                assert_eq!(f::AVCOL_SPC_BT709 as u32, 1);
                assert_eq!(f::AVCOL_SPC_FCC as u32, 4);
                assert_eq!(f::AVCOL_SPC_BT470BG as u32, 5);
                assert_eq!(f::AVCOL_SPC_SMPTE170M as u32, 6);
                assert_eq!(f::AVCOL_SPC_SMPTE240M as u32, 7);
                assert_eq!(f::AVCOL_SPC_BT2020_NCL as u32, 9);
                assert_eq!(f::AVCOL_SPC_BT2020_CL as u32, 10);
                assert_eq!(f::AVCOL_TRC_UNSPECIFIED as u32, TRANSFER_UNSPECIFIED);
                assert_eq!(f::AVCOL_TRC_BT709 as u32, 1);
                assert_eq!(f::AVCOL_TRC_SMPTE170M as u32, 6);
                assert_eq!(f::AVCOL_TRC_IEC61966_2_1 as u32, 13);
                assert_eq!(f::AVCOL_TRC_BT2020_10 as u32, 14);
                assert_eq!(f::AVCOL_TRC_BT2020_12 as u32, 15);
                assert_eq!(f::AVCOL_TRC_SMPTE2084 as u32, 16);
                assert_eq!(f::AVCOL_TRC_ARIB_STD_B67 as u32, 18);
                assert_eq!(f::AVCOL_PRI_BT2020 as u32, 9);
                assert_eq!(f::AVCOL_PRI_SMPTE431 as u32, 11);
                assert_eq!(f::AVCOL_PRI_SMPTE432 as u32, 12);
            }};
        }
        check!(v6);
        check!(v7);
        check!(v8);
        check!(v9);
    }

    /// t3882 (hdr-sources-to-sdr D10): an SDR source in the deep form — the f16 bytes are the
    /// stored frame's by one converter and by four (they do not depend on the threads), and
    /// the source's white lands exactly on 1.0. (Black is the kernel's own landmark: t4142b.)
    #[test]
    fn t3882_a_deep_sdr_frame_is_exact_everywhere() {
        // full size, half size
        const STORED_DEEP_SDR709: [u64; 2] = [0xde21_e048_9882_05d6, 0x2bd4_3fbd_41b9_db97];
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let _ = std::process::Command::new("bash").arg(dir.join("gen.sh")).status();
        let path = dir.join("out").join("hdr_sdr709.mp4").to_string_lossy().to_string();
        let mut other = std::collections::BTreeSet::new();
        let mut whites = std::collections::BTreeSet::new();
        for threads in [1u32, 4] {
            let settings = crate::DecodeSettings {
                decode_threads: 1,
                rgba_threads: threads,
                device: false,
                claim: false,
            };
            let mut s = crate::with_decode_settings(settings, || crate::Source::open(&path).unwrap());
            for (w, h, i) in [(256u32, 64u32, 0usize), (128, 32, 1)] {
                let f = s.read_video_frame(kt_time::Tick(0), w, h, true).unwrap();
                assert!(f.deep, "the deep request is answered in the deep form");
                let hash = xxhash_rust::xxh3::xxh3_64(&f.rgba);
                if hash != STORED_DEEP_SDR709[i] {
                    other.insert(format!("{threads} threads {w}×{h}: {hash:#018x}"));
                }
                if i == 0 {
                    whites.insert(f.rgba.clone());
                }
            }
        }
        assert!(other.is_empty(), "not the stored frames: {other:#?}");
        assert_eq!(whites.len(), 1, "the two runs give one frame's bytes");
        // the source's white (a superwhite code in the file) lands exactly on 1.0
        let f = whites.iter().next().unwrap();
        let mut max = [0u16; 3];
        for px in f.chunks_exact(8) {
            for (c, o) in max.iter_mut().enumerate() {
                *o = (*o).max(u16::from_le_bytes([px[c * 2], px[c * 2 + 1]]));
            }
        }
        assert_eq!(max, [0x3c00; 3], "the source's white is 1.0");
    }
}
