//! The index a cached render writes inside its video (cached-final-render D3, D5): per GOP an SEI with its first
//! frame, each frame's id and a hash of its packets, and in the first GOP the fingerprint's text. Pure over bytes: the
//! [`GopWriter`] holds one GOP and hands its packets to a sink (the muxer's write in the product, a vector in t4140).

use crate::nal::{self, Codec};
use xxhash_rust::xxh3::Xxh3;

/// Our SEI's UUID (user data unregistered, payload type 5). x264's own SEI has another and is never touched.
pub const UUID: [u8; 16] = *b"KinetrenCachedR1";
/// The SEI's layout version.
pub const VERSION: u8 = 1;
/// SEI payload type of user data unregistered.
const USER_DATA: u32 = 5;

/// What names one frame of a cached render: its picture key and the salt of what makes its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FrameId {
    pub picture: u64,
    pub salt: u64,
}

impl FrameId {
    /// A frame with no picture key (a placeholder, a leaf with no name): its GOP is never copied.
    pub const NONE: FrameId = FrameId { picture: 0, salt: 0 };
}

/// One GOP's index, as written and as read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GopIndex {
    /// The file's frame number of the GOP's first frame.
    pub first: u32,
    pub ids: Vec<FrameId>,
    /// [`gop_hash`] of its access units.
    pub hash: u64,
    /// The fingerprint's text (D3), in the file's first GOP only.
    pub fingerprint: Option<String>,
}

/// A packet of the video stream: an Annex B access unit with its stamps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub data: Vec<u8>,
    pub pts: i64,
    pub dts: i64,
    pub key: bool,
}

/// The fingerprint's text (D3): one `key=value` line per fact that decides the bitstream, in the order given. It is
/// kept in the file's first SEI, so a mismatch names its line.
pub fn fingerprint_text<K: AsRef<str>>(facts: &[(K, String)]) -> String {
    facts.iter().map(|(k, v)| format!("{}={v}\n", k.as_ref())).collect()
}

/// The fingerprint: xxh3 of its text.
pub fn fingerprint(text: &str) -> u64 {
    xxhash_rust::xxh3::xxh3_64(text.as_bytes())
}

/// Why two fingerprints differ: the first line of `theirs` that `ours` lacks or has another value for ("other bitrate:
/// 8000 / 12000" in the window), `None` when they are equal.
pub fn fingerprint_differs(ours: &str, theirs: &str) -> Option<(String, String, String)> {
    let get = |t: &str, k: &str| t.lines().find_map(|l| l.split_once('=').filter(|(a, _)| *a == k).map(|(_, v)| v.to_string()));
    let keys = ours.lines().chain(theirs.lines()).filter_map(|l| l.split_once('=').map(|(k, _)| k.to_string()));
    for k in keys {
        let (a, b) = (get(ours, &k), get(theirs, &k));
        if a != b {
            return Some((k, a.unwrap_or_default(), b.unwrap_or_default()));
        }
    }
    None
}

/// A file's cached-render index as read from its own key frames (D6): each GOP's index with the time of its key frame
/// (the video stream's time base), how many packets the read took, and whether the container's own index led it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileGops {
    pub gops: Vec<(i64, GopIndex)>,
    pub packets_read: usize,
    pub by_index: bool,
}

impl FileGops {
    /// The fingerprint's text, from the file's first GOP.
    pub fn fingerprint(&self) -> Option<&str> {
        self.gops.first().and_then(|(_, g)| g.fingerprint.as_deref())
    }
}

/// An access unit in Annex B, whether the container stored it so or length-prefixed (4 bytes).
pub fn as_annexb(data: &[u8]) -> Vec<u8> {
    if data.starts_with(&[0, 0, 0, 1]) || data.starts_with(&[0, 0, 1]) {
        data.to_vec()
    } else {
        nal::to_annexb(nal::split_prefixed(data, 4).unwrap_or_default())
    }
}

/// One GOP of an earlier file, read whole for a copy (D7): its index and its packets in decode order, their pts and dts
/// in FRAMES from the GOP's first frame (a B-frame's dts may be below 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopiedGop {
    pub index: GopIndex,
    pub packets: Vec<Packet>,
}

impl CopiedGop {
    /// The packets still are what the index says (D7's verification).
    pub fn verifies(&self, codec: Codec) -> bool {
        gop_hash_annexb(codec, self.packets.iter().map(|p| p.data.as_slice())) == self.index.hash
    }
}

/// `au` with our SEI replaced by `idx`'s (a copied GOP gets its NEW first frame, and the fingerprint only as the file's
/// first GOP); every other unit stays byte for byte, so the GOP's hash holds.
pub fn restamp(codec: Codec, au: &[u8], idx: &GopIndex) -> Vec<u8> {
    let sei = sei_unit(codec, idx);
    nal::to_annexb(nal::split_annexb(au).into_iter().map(|u| if is_ours(codec, u) { sei.as_slice() } else { u }))
}

/// What a cached render asks of its muxer (D4): the codec, each planned GOP as (first frame, frames), every frame's id
/// and the fingerprint's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GopPlan {
    pub codec: Codec,
    pub gops: Vec<(u32, u32)>,
    pub ids: Vec<FrameId>,
    pub fingerprint: String,
}

impl GopPlan {
    /// The planned GOP that starts at frame `i`: its length.
    pub fn starting_at(&self, i: u32) -> Option<u32> {
        self.gops.binary_search_by_key(&i, |g| g.0).ok().map(|k| self.gops[k].1)
    }

    /// The longest planned GOP: the encoder's own keyframe interval, so it never places one inside a GOP.
    pub fn longest(&self) -> u32 {
        self.gops.iter().map(|g| g.1).max().unwrap_or(1)
    }
}

/// Why a GOP could not be written in this mode.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GopError {
    #[error("the encoder gave no IDR at a planned GOP start (frame {0})")]
    NotIdr(u32),
    #[error("a planned GOP of {planned} frames got {got} packets")]
    Count { planned: usize, got: usize },
    #[error("no parameter sets for the GOP at frame {0}")]
    NoParamSets(u32),
}

/// The hash of a GOP: its units in decode order, our SEI left out, each with its length (so the framing, Annex B or
/// length-prefixed, does not enter it).
pub fn gop_hash<'a>(codec: Codec, units: impl IntoIterator<Item = &'a [u8]>) -> u64 {
    let mut h = Xxh3::new();
    for u in units {
        if is_ours(codec, u) {
            continue;
        }
        h.update(&(u.len() as u32).to_le_bytes());
        h.update(u);
    }
    h.digest()
}

/// The hash of a GOP given as Annex B access units.
pub fn gop_hash_annexb<'a>(codec: Codec, aus: impl IntoIterator<Item = &'a [u8]>) -> u64 {
    let units: Vec<&[u8]> = aus.into_iter().flat_map(nal::split_annexb).collect();
    gop_hash(codec, units)
}

/// Our SEI unit for an index.
pub fn sei_unit(codec: Codec, idx: &GopIndex) -> Vec<u8> {
    let mut payload = Vec::with_capacity(16 + 15 + idx.ids.len() * 16);
    payload.extend_from_slice(&UUID);
    payload.push(VERSION);
    payload.extend_from_slice(&idx.first.to_le_bytes());
    payload.extend_from_slice(&(idx.ids.len() as u16).to_le_bytes());
    for id in &idx.ids {
        payload.extend_from_slice(&id.picture.to_le_bytes());
        payload.extend_from_slice(&id.salt.to_le_bytes());
    }
    payload.extend_from_slice(&idx.hash.to_le_bytes());
    if let Some(f) = &idx.fingerprint {
        payload.extend_from_slice(f.as_bytes());
    }
    let mut rbsp = Vec::with_capacity(payload.len() + 8);
    put_ff(&mut rbsp, USER_DATA as usize);
    put_ff(&mut rbsp, payload.len());
    rbsp.extend_from_slice(&payload);
    rbsp.push(0x80);
    let mut unit = match codec {
        Codec::H264 => vec![0x06],
        Codec::Hevc => vec![39 << 1, 0x01],
    };
    unit.extend_from_slice(&nal::escape(&rbsp));
    unit
}

fn put_ff(out: &mut Vec<u8>, mut v: usize) {
    while v >= 255 {
        out.push(0xff);
        v -= 255;
    }
    out.push(v as u8);
}

fn get_ff(b: &[u8], i: &mut usize) -> Option<usize> {
    let mut v = 0;
    loop {
        let x = *b.get(*i)?;
        *i += 1;
        v += x as usize;
        if x != 0xff {
            return Some(v);
        }
    }
}

/// The user-data payloads of an SEI unit.
fn user_data(codec: Codec, unit: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    if !nal::is_sei(codec, unit) {
        return out;
    }
    let b = nal::unescape(&unit[nal::header_len(codec).min(unit.len())..]);
    let mut i = 0;
    // a message is at least its type and size; the last byte is the trailing bits
    while i + 2 < b.len() {
        let (Some(t), Some(n)) = (get_ff(&b, &mut i), get_ff(&b, &mut i)) else { break };
        let Some(p) = b.get(i..i + n) else { break };
        if t == USER_DATA as usize {
            out.push(p.to_vec());
        }
        i += n;
    }
    out
}

/// Whether a unit is our SEI.
pub fn is_ours(codec: Codec, unit: &[u8]) -> bool {
    user_data(codec, unit).iter().any(|p| p.starts_with(&UUID))
}

/// The index in an access unit (a GOP's first), if it carries ours.
pub fn read_index(codec: Codec, au: &[u8]) -> Option<GopIndex> {
    for u in nal::split_annexb(au) {
        for p in user_data(codec, u) {
            if let Some(i) = parse(&p) {
                return Some(i);
            }
        }
    }
    None
}

fn parse(p: &[u8]) -> Option<GopIndex> {
    if !p.starts_with(&UUID) || *p.get(16)? != VERSION {
        return None;
    }
    let mut i = 17;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = p.get(i..i + n)?;
        i += n;
        Some(s)
    };
    let first = u32::from_le_bytes(take(4)?.try_into().ok()?);
    let n = u16::from_le_bytes(take(2)?.try_into().ok()?) as usize;
    let mut ids = Vec::with_capacity(n);
    for _ in 0..n {
        let picture = u64::from_le_bytes(take(8)?.try_into().ok()?);
        let salt = u64::from_le_bytes(take(8)?.try_into().ok()?);
        ids.push(FrameId { picture, salt });
    }
    let hash = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let rest = &p[i..];
    let fingerprint = (!rest.is_empty()).then(|| String::from_utf8_lossy(rest).into_owned());
    Some(GopIndex { first, ids, hash, fingerprint })
}

/// An access unit with our SEI units dropped: what "Remove the render index" re-muxes, the encoder's units byte for
/// byte.
pub fn strip(codec: Codec, au: &[u8]) -> Vec<u8> {
    nal::to_annexb(nal::split_annexb(au).into_iter().filter(|u| !is_ours(codec, u)))
}

/// `au` with `params` before its first slice when it has none of its own (D5 step 2), and our `sei` after the parameter
/// sets (and the delimiter): the order a decoder starting at this IDR reads.
fn first_au(codec: Codec, au: &[u8], params: &[Vec<u8>], sei: &[u8]) -> Vec<u8> {
    let units = nal::split_annexb(au);
    let has_params = units.iter().any(|u| nal::is_param_set(codec, u));
    let mut out: Vec<&[u8]> = Vec::with_capacity(units.len() + params.len() + 1);
    let mut placed = false;
    for u in &units {
        if !placed && !nal::is_delimiter(codec, u) && !nal::is_param_set(codec, u) {
            if !has_params {
                out.extend(params.iter().map(Vec::as_slice));
            }
            out.push(sei);
            placed = true;
        }
        out.push(u);
    }
    if !placed {
        out.push(sei);
    }
    nal::to_annexb(out)
}

/// The writer of a cached render's video: GOPs, not packets (D5). The muxer hands it every video packet; at a planned
/// start it closes the GOP it holds — the parameter sets added to its IDR where missing, the hash taken, our SEI put in
/// — and hands the packets on. At most one GOP is held.
pub struct GopWriter {
    codec: Codec,
    params: Vec<Vec<u8>>,
    fingerprint: Option<String>,
    first: u32,
    ids: Vec<FrameId>,
    held: Vec<Packet>,
    open: bool,
}

impl GopWriter {
    /// `fingerprint`: the text written into the file's first GOP.
    pub fn new(codec: Codec, fingerprint: String) -> GopWriter {
        GopWriter { codec, params: Vec::new(), fingerprint: Some(fingerprint), first: 0, ids: Vec::new(), held: Vec::new(), open: false }
    }

    /// The encoder's current parameter sets (its extradata, Annex B): what an IDR without its own gets.
    pub fn set_params(&mut self, extradata: &[u8]) {
        self.params =
            nal::split_annexb(extradata).into_iter().filter(|u| nal::is_param_set(self.codec, u)).map(<[u8]>::to_vec).collect();
    }

    /// The fingerprint went with a copied GOP that stands first in the file: no GOP of this writer carries it.
    pub fn fingerprint_written(&mut self) {
        self.fingerprint = None;
    }

    /// A planned GOP starts: the one held is closed and handed to `sink` first.
    pub fn begin(&mut self, first: u32, ids: Vec<FrameId>, sink: &mut dyn FnMut(Packet)) -> Result<(), GopError> {
        self.close(sink)?;
        (self.first, self.ids, self.open) = (first, ids, true);
        Ok(())
    }

    /// A packet of the GOP begun last, in decode order.
    pub fn push(&mut self, p: Packet) -> Result<(), GopError> {
        if self.held.is_empty() && !nal::split_annexb(&p.data).iter().any(|u| nal::is_idr(self.codec, u)) {
            return Err(GopError::NotIdr(self.first));
        }
        self.held.push(p);
        Ok(())
    }

    /// Close the GOP held (the end of the file, or before a copied span).
    pub fn close(&mut self, sink: &mut dyn FnMut(Packet)) -> Result<(), GopError> {
        if !self.open {
            return Ok(());
        }
        self.open = false;
        let mut held = std::mem::take(&mut self.held);
        // a GOP that cannot be indexed is still written, as the encoder gave it: the mode ends, never the render
        let raw = |held: Vec<Packet>, sink: &mut dyn FnMut(Packet)| held.into_iter().for_each(&mut *sink);
        if held.len() != self.ids.len() {
            let e = GopError::Count { planned: self.ids.len(), got: held.len() };
            raw(held, sink);
            return Err(e);
        }
        let Some(head) = held.first_mut() else { return Ok(()) };
        let own = nal::split_annexb(&head.data).iter().any(|u| nal::is_param_set(self.codec, u));
        if !own && self.params.is_empty() {
            raw(held, sink);
            return Err(GopError::NoParamSets(self.first));
        }
        // the parameter sets first, so the hash covers the GOP as written
        let placeholder = sei_unit(self.codec, &GopIndex { first: 0, ids: Vec::new(), hash: 0, fingerprint: None });
        head.data = first_au(self.codec, &head.data, &self.params, &placeholder);
        let hash = gop_hash_annexb(self.codec, held.iter().map(|p| p.data.as_slice()));
        let idx = GopIndex { first: self.first, ids: std::mem::take(&mut self.ids), hash, fingerprint: self.fingerprint.take() };
        let sei = sei_unit(self.codec, &idx);
        let head = &mut held[0];
        head.data = nal::to_annexb(
            nal::split_annexb(&head.data).into_iter().map(|u| if is_ours(self.codec, u) { sei.as_slice() } else { u }),
        );
        for p in held {
            sink(p);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h264_gop(params: bool) -> Vec<Vec<u8>> {
        // the encoder's own SEI: x264's UUID and its options text
        let mut x264 = vec![0x06, 5, 16 + 9];
        x264.extend_from_slice(&[0xdc, 0x45, 0xe9, 0xbd, 0xe6, 0xd9, 0x48, 0xb7, 0x96, 0x2c, 0xd8, 0x20, 0xd9, 0x23, 0xee, 0xef]);
        x264.extend_from_slice(b"x264 core");
        x264.push(0x80);
        let mut idr: Vec<Vec<u8>> = vec![x264, vec![0x65, 0x88, 0x84, 0x00, 0x00, 0x03, 0x01, 0x21]];
        if params {
            idr.splice(0..0, [vec![0x67, 0x64, 0x00, 0x1f, 0xac], vec![0x68, 0xeb, 0xe3, 0xcb]]);
        }
        let au = |units: &[Vec<u8>]| nal::to_annexb(units.iter().map(Vec::as_slice));
        vec![au(&idr), au(&[vec![0x41, 0x9a, 0x02, 0x00, 0x00, 0x03]]), au(&[vec![0x41, 0x9a, 0x04]])]
    }

    fn hevc_gop() -> Vec<Vec<u8>> {
        let au = |units: &[&[u8]]| nal::to_annexb(units.iter().copied());
        vec![
            au(&[&[0x46, 0x01, 0x10], &[0x40, 0x01, 0x0c], &[0x42, 0x01, 0x01], &[0x44, 0x01, 0xc1], &[0x4e, 0x01, 0x05, 0x02, 0xaa, 0xbb, 0x80], &[0x26, 0x01, 0xaf, 0x00, 0x00, 0x03]]),
            au(&[&[0x02, 0x01, 0xd0, 0x80]]),
        ]
    }

    /// Ids that hold runs of zeros: their SEI payload needs emulation prevention.
    fn ids(n: usize) -> Vec<FrameId> {
        (0..n).map(|i| FrameId { picture: 0x0000_0001_0000_0300 + i as u64, salt: 0x0300_0000_0000_0000 }).collect()
    }

    fn write(codec: Codec, gop: &[Vec<u8>], extradata: &[u8]) -> Vec<Packet> {
        let mut w = GopWriter::new(codec, "codec=h264\nwidth=64".into());
        w.set_params(extradata);
        let mut out = Vec::new();
        let mut sink = |p: Packet| out.push(p);
        w.begin(7, ids(gop.len()), &mut sink).unwrap();
        for (i, au) in gop.iter().enumerate() {
            w.push(Packet { data: au.clone(), pts: i as i64, dts: i as i64, key: i == 0 }).unwrap();
        }
        w.close(&mut sink).unwrap();
        out
    }

    /// Test t4140 (cached-final-render D5): Annex B and length-prefixed H.264 and HEVC access units, with and without
    /// parameter sets, with emulation prevention in the SEI's payload and with the encoder's own SEI, go through the GOP
    /// writer, the reader and the strip: the index read equals the index written, the hash does not depend on our SEI or
    /// the framing, the encoder's SEI stays, and the stripped units are the encoder's byte for byte. A changed byte of a
    /// GOP does not verify; a GOP that does not start at an IDR is refused.
    #[test]
    fn t4140_the_bytes_of_a_gop() {
        let extradata = nal::to_annexb([&[0x67u8, 0x64, 0x00, 0x1f, 0xac][..], &[0x68, 0xeb, 0xe3, 0xcb]]);
        for (codec, gop, extra) in [
            (Codec::H264, h264_gop(true), Vec::new()),
            (Codec::H264, h264_gop(false), extradata.clone()),
            (Codec::Hevc, hevc_gop(), Vec::new()),
        ] {
            let out = write(codec, &gop, &extra);
            assert_eq!(out.len(), gop.len());
            let idx = read_index(codec, &out[0].data).expect("the index is read back");
            assert_eq!((idx.first, idx.ids.clone()), (7, ids(gop.len())), "{codec:?}: the index read is the index written");
            assert_eq!(idx.fingerprint.as_deref(), Some("codec=h264\nwidth=64"));
            // the escape was needed and is undone
            let sei = nal::split_annexb(&out[0].data).into_iter().find(|u| is_ours(codec, u)).unwrap().to_vec();
            assert!(sei.windows(3).any(|w| w == [0, 0, 3]), "{codec:?}: scene guard: the payload needed emulation prevention");
            // the hash, recomputed by a reader, with our SEI and in the other framing
            let aus: Vec<&[u8]> = out.iter().map(|p| p.data.as_slice()).collect();
            assert_eq!(gop_hash_annexb(codec, aus.iter().copied()), idx.hash, "{codec:?}: the hash verifies");
            let prefixed: Vec<Vec<u8>> = aus.iter().map(|a| nal::to_prefixed(nal::split_annexb(a), 4)).collect();
            let units: Vec<&[u8]> = prefixed.iter().flat_map(|a| nal::split_prefixed(a, 4).unwrap()).collect();
            assert_eq!(gop_hash(codec, units), idx.hash, "{codec:?}: the framing is not in the hash");
            // the encoder's SEI stays; the strip gives the encoder's units (with the parameter sets the writer added)
            let encoder_sei = nal::split_annexb(&gop[0]).into_iter().find(|u| nal::is_sei(codec, u)).map(<[u8]>::to_vec);
            if let Some(e) = &encoder_sei {
                assert!(nal::split_annexb(&out[0].data).contains(&e.as_slice()), "{codec:?}: the encoder's SEI stays");
            }
            let stripped = strip(codec, &out[0].data);
            let mut want: Vec<Vec<u8>> = nal::split_annexb(&gop[0]).into_iter().map(<[u8]>::to_vec).collect();
            if extra.is_empty() {
                assert_eq!(nal::split_annexb(&stripped), want.iter().map(Vec::as_slice).collect::<Vec<_>>(), "{codec:?}: stripped");
            } else {
                want.splice(0..0, nal::split_annexb(&extra).into_iter().map(<[u8]>::to_vec));
                assert_eq!(nal::split_annexb(&stripped), want.iter().map(Vec::as_slice).collect::<Vec<_>>(), "{codec:?}: stripped, the sets added");
            }
            for later in &out[1..] {
                assert_eq!(strip(codec, &later.data), later.data, "{codec:?}: only the GOP's first unit carries the SEI");
            }
            // one changed byte inside the GOP's second access unit does not verify
            let mut bad: Vec<Vec<u8>> = out.iter().map(|p| p.data.clone()).collect();
            let n = bad[1].len();
            bad[1][n - 1] ^= 0x10;
            assert_ne!(gop_hash_annexb(codec, bad.iter().map(Vec::as_slice)), idx.hash, "{codec:?}: a changed byte verifies");
        }
        // a planned start that is not an IDR ends the mode with its frame
        let mut w = GopWriter::new(Codec::H264, String::new());
        w.begin(3, ids(1), &mut |_| {}).unwrap();
        let p = h264_gop(true).remove(1);
        assert_eq!(w.push(Packet { data: p, pts: 0, dts: 0, key: false }), Err(GopError::NotIdr(3)));
        // a GOP with no parameter sets and none from the encoder is refused
        let mut w = GopWriter::new(Codec::H264, String::new());
        let gop = h264_gop(false);
        w.begin(0, ids(gop.len()), &mut |_| {}).unwrap();
        for au in &gop {
            w.push(Packet { data: au.clone(), pts: 0, dts: 0, key: false }).unwrap();
        }
        assert_eq!(w.close(&mut |_| {}), Err(GopError::NoParamSets(0)));
    }

    #[test]
    fn escape_round_trips() {
        for v in [vec![0u8, 0, 0], vec![0, 0, 1, 0, 0, 2, 0, 0, 3, 0, 0, 4], vec![1, 2, 3], vec![0; 9]] {
            let e = escape_check(&v);
            assert_eq!(nal::unescape(&e), v);
        }
    }

    fn escape_check(v: &[u8]) -> Vec<u8> {
        let e = nal::escape(v);
        assert!(!e.windows(3).any(|w| w[0] == 0 && w[1] == 0 && w[2] <= 2), "{e:?} reads as a start code");
        e
    }
}
