//! NAL units of H.264 and HEVC, pure over bytes (cached-final-render D5): split an access unit in Annex B or
//! length-prefixed form, write it back, the emulation prevention of a payload, a unit's type. What a cached render's
//! GOP writer, its reader and "Remove the render index" share; nothing here calls FFmpeg.

/// The two codecs a cached render is offered for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    Hevc,
}

/// The units of an Annex B access unit, without their start codes (3 or 4 bytes; a unit's trailing zeros are the next
/// start code's).
pub fn split_annexb(au: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut i = 0;
    while i + 3 <= au.len() {
        if au[i] == 0 && au[i + 1] == 0 && au[i + 2] == 1 {
            starts.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut out = Vec::with_capacity(starts.len());
    for (k, &s) in starts.iter().enumerate() {
        let mut e = starts.get(k + 1).map_or(au.len(), |&n| n - 3);
        while e > s && au[e - 1] == 0 {
            e -= 1;
        }
        if e > s {
            out.push(&au[s..e]);
        }
    }
    out
}

/// An access unit in Annex B with a 4-byte start code before each unit.
pub fn to_annexb<'a>(units: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut out = Vec::new();
    for u in units {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(u);
    }
    out
}

/// The units of a length-prefixed access unit (MP4's form), `len_size` bytes of big-endian length each; `None` if a
/// length runs past the end.
pub fn split_prefixed(au: &[u8], len_size: usize) -> Option<Vec<&[u8]>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < au.len() {
        let n = au.get(i..i + len_size)?.iter().fold(0usize, |a, &b| a << 8 | b as usize);
        i += len_size;
        out.push(au.get(i..i + n)?);
        i += n;
    }
    Some(out)
}

/// An access unit in the length-prefixed form.
pub fn to_prefixed<'a>(units: impl IntoIterator<Item = &'a [u8]>, len_size: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for u in units {
        out.extend_from_slice(&(u.len() as u64).to_be_bytes()[8 - len_size..]);
        out.extend_from_slice(u);
    }
    out
}

/// The emulation prevention of a payload (H.264 7.4.1, HEVC 7.4.2): a `0x03` after every two zeros a byte of 0..=3
/// follows, so the payload never reads as a start code.
pub fn escape(rbsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rbsp.len() + rbsp.len() / 64);
    let mut zeros = 0;
    for &b in rbsp {
        if zeros >= 2 && b <= 3 {
            out.push(3);
            zeros = 0;
        }
        out.push(b);
        zeros = if b == 0 { zeros + 1 } else { 0 };
    }
    out
}

/// The payload of an escaped unit body: every `0x03` after two zeros dropped.
pub fn unescape(ebsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(ebsp.len());
    let mut zeros = 0;
    for &b in ebsp {
        if zeros >= 2 && b == 3 {
            zeros = 0;
            continue;
        }
        out.push(b);
        zeros = if b == 0 { zeros + 1 } else { 0 };
    }
    out
}

/// A unit's type: H.264 the low five bits of its header byte, HEVC bits 1..7 of the first of its two.
pub fn unit_type(codec: Codec, unit: &[u8]) -> u8 {
    match (codec, unit.first()) {
        (_, None) => 0xff,
        (Codec::H264, Some(b)) => b & 0x1f,
        (Codec::Hevc, Some(b)) => (b >> 1) & 0x3f,
    }
}

/// The header length of a unit: one byte for H.264, two for HEVC.
pub fn header_len(codec: Codec) -> usize {
    match codec {
        Codec::H264 => 1,
        Codec::Hevc => 2,
    }
}

/// A parameter set: H.264 SPS (7) and PPS (8); HEVC VPS (32), SPS (33) and PPS (34).
pub fn is_param_set(codec: Codec, unit: &[u8]) -> bool {
    let t = unit_type(codec, unit);
    match codec {
        Codec::H264 => t == 7 || t == 8,
        Codec::Hevc => (32..=34).contains(&t),
    }
}

/// An SEI unit: H.264 6; HEVC prefix 39 (the suffix SEI, 40, never carries ours).
pub fn is_sei(codec: Codec, unit: &[u8]) -> bool {
    let t = unit_type(codec, unit);
    match codec {
        Codec::H264 => t == 6,
        Codec::Hevc => t == 39,
    }
}

/// An IDR picture's slice: H.264 5; HEVC IDR_W_RADL (19) and IDR_N_LP (20).
pub fn is_idr(codec: Codec, unit: &[u8]) -> bool {
    let t = unit_type(codec, unit);
    match codec {
        Codec::H264 => t == 5,
        Codec::Hevc => t == 19 || t == 20,
    }
}

/// An access unit delimiter (H.264 9, HEVC 35): it stands first in its access unit.
pub fn is_delimiter(codec: Codec, unit: &[u8]) -> bool {
    let t = unit_type(codec, unit);
    match codec {
        Codec::H264 => t == 9,
        Codec::Hevc => t == 35,
    }
}
