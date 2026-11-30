//! A picture decoded on the device, laid out as the processor's decoder lays the same stream out
//! (device-decode-sources D1, D2). H.264, HEVC, VP9 and AV1 define their samples exactly, so the two decodes
//! differ only in where the samples lie: NV12 interleaves the chroma, P010 keeps ten bits in the high end
//! of a word. The copy is ours and exact; from there the picture is indistinguishable.

/// The processor's layout of a stream a device may decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// 4:2:0 of 8 bits: from NV12.
    Yuv420p,
    /// The same, tagged full range by its format.
    Yuvj420p,
    /// 4:2:0 of 10 bits in 16-bit words: from P010.
    Yuv420p10,
}

impl Layout {
    pub fn ten_bit(self) -> bool {
        self == Layout::Yuv420p10
    }
}

/// What a stream is, as far as a device's decode of it is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
    Vp9,
    Av1,
    /// Their standards allow the transforms of two decoders to differ.
    Mpeg2,
    Mpeg4,
    Vc1,
    Other,
}

/// May a device decode the stream (D2, 1–3)? `format` — the processor's decoder's pixel format, as the closed
/// set knows it; `None` — another. `cropped` — at its top or left, which libavcodec cannot apply to a
/// device's picture.
pub fn eligible(codec: Codec, format: Option<Layout>, cropped: bool) -> Result<Layout, String> {
    match codec {
        Codec::H264 | Codec::Hevc | Codec::Vp9 | Codec::Av1 => {}
        Codec::Mpeg2 | Codec::Mpeg4 | Codec::Vc1 => return Err("its codec does not define exact samples".into()),
        Codec::Other => return Err("no device decodes its codec".into()),
    }
    let Some(layout) = format else {
        return Err("its flavour is not 4:2:0 of 8 or 10 bits".into());
    };
    if cropped {
        return Err("it is cropped at its top or left".into());
    }
    Ok(layout)
}

/// A plane's bytes and its line, in bytes.
pub struct Plane<'a> {
    pub data: &'a [u8],
    pub line: usize,
}

pub struct PlaneMut<'a> {
    pub data: &'a mut [u8],
    pub line: usize,
}

/// An NV12 picture as planar 4:2:0; the padding of a line is neither read nor written.
pub fn split_nv12(w: usize, h: usize, y: Plane<'_>, uv: Plane<'_>, mut out: [PlaneMut<'_>; 3]) {
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    for row in 0..h {
        out[0].data[row * out[0].line..][..w].copy_from_slice(&y.data[row * y.line..][..w]);
    }
    let [_, u, v] = &mut out;
    for row in 0..ch {
        let src = &uv.data[row * uv.line..][..cw * 2];
        let u = &mut u.data[row * u.line..][..cw];
        let v = &mut v.data[row * v.line..][..cw];
        for ((s, u), v) in src.chunks_exact(2).zip(u).zip(v) {
            (*u, *v) = (s[0], s[1]);
        }
    }
}

/// A P010 picture (ten bits at the high end of little-endian words) as planar 4:2:0 of 10 bits.
pub fn split_p010(w: usize, h: usize, y: Plane<'_>, uv: Plane<'_>, mut out: [PlaneMut<'_>; 3]) {
    let word = |s: &[u8]| (u16::from_le_bytes([s[0], s[1]]) >> 6).to_le_bytes();
    let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
    for row in 0..h {
        let src = &y.data[row * y.line..][..w * 2];
        let dst = &mut out[0].data[row * out[0].line..][..w * 2];
        for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(2)) {
            d.copy_from_slice(&word(s));
        }
    }
    let [_, u, v] = &mut out;
    for row in 0..ch {
        let src = &uv.data[row * uv.line..][..cw * 4];
        let u = &mut u.data[row * u.line..][..cw * 2];
        let v = &mut v.data[row * v.line..][..cw * 2];
        for ((s, u), v) in src.chunks_exact(4).zip(u.chunks_exact_mut(2)).zip(v.chunks_exact_mut(2)) {
            u.copy_from_slice(&word(&s[..2]));
            v.copy_from_slice(&word(&s[2..]));
        }
    }
}
