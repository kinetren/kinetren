//! Analyze of a chroma key (chroma-key-upgrade D7; the owner's B3: "an auto-analyze button … so as not to pick
//! everything by hand"): frames of the key's input in, the key's rows out. Integers and sorted counts: the same
//! frames give the same numbers everywhere.

use kt_plugin_api::barrier::Frame;

/// What the analysis sets. The balance is automatic, the despill restores luma at full strength.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyFound {
    pub key: [u8; 3],
    pub tolerance: u32,
    pub softness: u32,
    /// The screen is blue, not green.
    pub blue: bool,
}

/// A colour is a screen's from this chroma on.
const CHROMA: i32 = 24;
/// The least part of the picture that is a screen.
const PART: f64 = 0.03;
const BINS: usize = 64;

fn chroma(p: &[u8]) -> (i32, i32) {
    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
    ((-43 * r - 84 * g + 127 * b) >> 8, (127 * r - 106 * g - 21 * b) >> 8)
}

fn bin(c: i32) -> usize {
    ((c + 128).clamp(0, 255) / 4) as usize
}

/// The green sector and the blue one of the chroma plane.
fn screen_hue(cb: i32, cr: i32) -> bool {
    (cr < 0 && cb * 2 < -cr) || (cb > 0 && cr * 2 < cb)
}

fn seen(f: &Frame) -> impl Iterator<Item = &[u8]> {
    // a margin is no picture: transparent in a layer, black in a composite over nothing (a letterbox, a
    // picture in picture); a black of the subject says nothing the rest of it does not
    f.rgba.chunks_exact(4).filter(|p| p[3] >= 128 && p[..3] != [0, 0, 0])
}

/// The least value the share `q` of the counted values does not pass (`n` values in 1024 steps of 0..1).
fn percentile(hist: &[u64; 1025], q: f64) -> Option<f64> {
    let n: u64 = hist.iter().sum();
    let want = (n as f64 * q).ceil().max(1.0) as u64;
    let mut at = 0;
    for (i, c) in hist.iter().enumerate() {
        at += c;
        if n > 0 && at >= want {
            return Some(i as f64 / 1024.0);
        }
    }
    None
}

/// The screen of the frames and the numbers of a key for it; `None` — no saturated green or blue area.
pub fn key_analyze(frames: &[Frame]) -> Option<KeyFound> {
    // the fullest neighbourhood of the chroma plane in a screen's hue
    let mut counts = vec![0u64; BINS * BINS];
    let mut all = 0u64;
    for p in frames.iter().flat_map(seen) {
        all += 1;
        let (cb, cr) = chroma(p);
        if cb * cb + cr * cr >= CHROMA * CHROMA && screen_hue(cb, cr) {
            counts[bin(cb) * BINS + bin(cr)] += 1;
        }
    }
    let around = |x: usize, y: usize| -> u64 {
        (x - 1..=x + 1).flat_map(|i| (y - 1..=y + 1).map(move |j| (i, j))).map(|(i, j)| counts[i * BINS + j]).sum()
    };
    let cells = (1..BINS - 1).flat_map(|x| (1..BINS - 1).map(move |y| (x, y)));
    let (x, y) = cells.max_by_key(|(x, y)| (around(*x, *y), std::cmp::Reverse((*x, *y))))?;
    if all == 0 || (around(x, y) as f64) < all as f64 * PART {
        return None;
    }
    let of_screen = |p: &[u8]| {
        let (cb, cr) = chroma(p);
        let (i, j) = (bin(cb), bin(cr));
        i.abs_diff(x) <= 1 && j.abs_diff(y) <= 1 && cb * cb + cr * cr >= CHROMA * CHROMA && screen_hue(cb, cr)
    };
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for p in frames.iter().flat_map(seen).filter(|p| of_screen(p)) {
        for c in 0..3 {
            sum[c] += p[c] as u64;
        }
        n += 1;
    }
    let key: [u8; 3] = std::array::from_fn(|c| ((sum[c] + n / 2) / n.max(1)) as u8);
    // the key's own axis, as the effect takes it
    let blue = key[2] > key[1];
    let (k, a, b, w) = match (blue, key[0] > if blue { key[1] } else { key[2] }) {
        (false, true) => (1, 0, 2, 0.5),
        (false, false) => (1, 2, 0, 0.5),
        (true, true) => (2, 0, 1, 0.95),
        (true, false) => (2, 1, 0, 0.95),
    };
    let excess = |p: &[u8]| p[k] as f64 - (w * p[a] as f64 + (1.0 - w) * p[b] as f64);
    let es = excess(&key);
    if key[k] <= key[a] || es < 8.0 {
        return None;
    }
    // the ramp between the subject's end and the screen's
    let (mut screen, mut subject) = ([0u64; 1025], [0u64; 1025]);
    for p in frames.iter().flat_map(seen) {
        let m = (excess(p) / es).clamp(0.0, 1.0);
        let at = (m * 1024.0) as usize;
        if of_screen(p) {
            screen[at] += 1;
        } else if m < 0.3 {
            subject[at] += 1;
        }
    }
    let cw = percentile(&screen, 0.01).unwrap_or(1.0) * 0.98;
    let cb = (percentile(&subject, 0.99).unwrap_or(0.0) + 0.02).min(cw - 0.05).max(0.0);
    Some(KeyFound {
        key,
        tolerance: (es * (1.0 - cb)).round().clamp(1.0, 255.0) as u32,
        softness: (es * (cw - cb)).round().clamp(0.0, 255.0) as u32,
        blue,
    })
}
