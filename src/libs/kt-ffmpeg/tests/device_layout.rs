//! device-decode-sources D1, D2: a device's picture laid out as the processor's, and which streams a device may
//! decode at all. No FFmpeg and no driver: the copy and the table alone.

use kt_ffmpeg::layout::{Codec, Layout, Plane, PlaneMut, eligible, split_nv12, split_p010};

/// Sample `i` of a pattern that repeats in no line.
fn sample(i: usize) -> u16 {
    ((i * 7919 + i / 13) % 1021) as u16
}

/// A plane of `rows` lines of `row` bytes, each followed by `pad` bytes of poison.
fn padded(rows: usize, row: usize, pad: usize, mut byte: impl FnMut(usize, usize) -> u8) -> (Vec<u8>, usize) {
    let line = row + pad;
    let mut v = vec![0xee; line * rows];
    for y in 0..rows {
        for x in 0..row {
            v[y * line + x] = byte(y, x);
        }
    }
    (v, line)
}

/// Test t3301: NV12 and P010 pictures of odd widths and heights, with line padding on both sides, become planar
/// with every sample the source's (P010 shifted right by six), and nothing is written past a line's samples.
/// The last line of a plane may end at its last sample: the padding after it is not read.
#[test]
fn t3301_the_layout_copy_is_exact() {
    for (w, h) in [(16usize, 16usize), (17, 9), (1, 1), (1919, 3), (64, 5)] {
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        // 8 bits
        let luma = |y: usize, x: usize| sample(y * w + x) as u8;
        let chroma = |y: usize, x: usize, v: usize| sample(40_000 + (y * cw + x) * 2 + v) as u8;
        let (mut y, yl) = padded(h, w, 11, luma);
        let (mut uv, uvl) = padded(ch, cw * 2, 5, |r, x| chroma(r, x / 2, x % 2));
        y.truncate(yl * (h - 1) + w);
        uv.truncate(uvl * (ch - 1) + cw * 2);
        let (mut a, al) = (vec![0x55; (w + 3) * h], w + 3);
        let (mut b, mut c, cl) = (vec![0x55; (cw + 2) * ch], vec![0x55; (cw + 2) * ch], cw + 2);
        let out = [PlaneMut { data: &mut a, line: al }, PlaneMut { data: &mut b, line: cl }, PlaneMut { data: &mut c, line: cl }];
        split_nv12(w, h, Plane { data: &y, line: yl }, Plane { data: &uv, line: uvl }, out);
        for r in 0..h {
            for x in 0..al {
                assert_eq!(a[r * al + x], if x < w { luma(r, x) } else { 0x55 }, "{w}x{h} luma {r},{x}");
            }
        }
        for r in 0..ch {
            for x in 0..cl {
                let want = |v| if x < cw { chroma(r, x, v) } else { 0x55 };
                assert_eq!((b[r * cl + x], c[r * cl + x]), (want(0), want(1)), "{w}x{h} chroma {r},{x}");
            }
        }
        // 10 bits: ten at the high end of a word, the rest is the driver's
        let word = |s: u16| ((s << 6) | 0x2a).to_le_bytes();
        let luma = |y: usize, x: usize| sample(y * w + x);
        let chroma = |y: usize, x: usize, v: usize| sample(40_000 + (y * cw + x) * 2 + v);
        let (y, yl) = padded(h, w * 2, 6, |r, x| word(luma(r, x / 2))[x % 2]);
        let (uv, uvl) = padded(ch, cw * 4, 2, |r, x| word(chroma(r, x / 4, (x / 2) % 2))[x % 2]);
        let (mut a, al) = (vec![0x55; (w * 2 + 4) * h], w * 2 + 4);
        let (mut b, mut c, cl) = (vec![0x55; cw * 2 * ch], vec![0x55; cw * 2 * ch], cw * 2);
        let out = [PlaneMut { data: &mut a, line: al }, PlaneMut { data: &mut b, line: cl }, PlaneMut { data: &mut c, line: cl }];
        split_p010(w, h, Plane { data: &y, line: yl }, Plane { data: &uv, line: uvl }, out);
        let at = |p: &[u8], i: usize| u16::from_le_bytes([p[i], p[i + 1]]);
        for r in 0..h {
            for x in 0..w {
                assert_eq!(at(&a, r * al + x * 2), luma(r, x), "{w}x{h} 10-bit luma {r},{x}");
            }
            assert!(a[r * al + w * 2..][..4].iter().all(|b| *b == 0x55));
        }
        for r in 0..ch {
            for x in 0..cw {
                let i = r * cl + x * 2;
                assert_eq!((at(&b, i), at(&c, i)), (chroma(r, x, 0), chroma(r, x, 1)), "{w}x{h} 10-bit chroma {r},{x}");
            }
        }
    }
}

/// Test t3302: H.264 4:2:0 of 8 bits and HEVC Main 10 may decode on a device; a flavour, an inexact codec, a
/// codec no device decodes and a top crop are each refused with their reason.
#[test]
fn t3302_the_eligibility_table() {
    assert_eq!(eligible(Codec::H264, Some(Layout::Yuv420p), false), Ok(Layout::Yuv420p));
    assert_eq!(eligible(Codec::H264, Some(Layout::Yuvj420p), false), Ok(Layout::Yuvj420p));
    assert_eq!(eligible(Codec::Hevc, Some(Layout::Yuv420p10), false), Ok(Layout::Yuv420p10));
    assert!(eligible(Codec::Vp9, Some(Layout::Yuv420p), false).is_ok() && eligible(Codec::Av1, Some(Layout::Yuv420p10), false).is_ok());
    let why = |c, f, crop| eligible(c, f, crop).unwrap_err();
    // 4:2:2 is not in the closed set of the processor's layouts
    assert_eq!(why(Codec::H264, None, false), "its flavour is not 4:2:0 of 8 or 10 bits");
    assert_eq!(why(Codec::Mpeg2, Some(Layout::Yuv420p), false), "its codec does not define exact samples");
    assert_eq!(why(Codec::Mpeg4, Some(Layout::Yuv420p), false), "its codec does not define exact samples");
    assert_eq!(why(Codec::Other, None, false), "no device decodes its codec");
    assert_eq!(why(Codec::H264, Some(Layout::Yuv420p), true), "it is cropped at its top or left");
}
