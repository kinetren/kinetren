//! IEEE 754 binary16, exactly (hdr-sources-to-sdr D10): the deep decode's f16 bits by an
//! exact integer conversion — leading zeros, round to nearest even — and back. One text for
//! the kernel and every host: the bytes are the same on every processor (invariant 11).
//!
//! No subnormal input of `bits` is lost either way: `f32_of` is exact for every f16 value.
//! `bits` rounds a finite f32; anything past binary16's largest normal becomes its infinity,
//! past its smallest subnormal's half becomes zero (a sign-preserving zero).

/// The bits of the f16 nearest to `x` (round to nearest, ties to even).
pub fn bits(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = (b >> 16) as u16 & 0x8000;
    let abs = b & 0x7fff_ffff;
    if abs >= 0x7f80_0000 {
        // infinity, or a NaN (the decode's stages cannot make one; the bits stay honest)
        return sign | if abs > 0x7f80_0000 { 0x7e00 } else { 0x7c00 };
    }
    // the value is `s · 2^(exp−150)` with `s = 1.man` in 24 bits (exp biased by 127);
    // binary16 wants an 11-bit significand at its own scale. `head` keeps the bits the
    // form holds, `drop` is the rest, rounded nearest even into it.
    let (exp, man) = ((abs >> 23) as i32, abs & 0x7f_ffff);
    let s = (1 << 23) | man;
    if exp >= 143 {
        // 2^16 and up: past binary16's largest normal (65520) even at its smallest —
        // infinity, and a value a step below it rounds there too (nearest even)
        return sign | 0x7c00;
    }
    if exp >= 113 {
        // a normal of binary16: drop 13 bits always; the carry may reach the exponent.
        // `head` is the 11-bit significand (the implicit bit included): the field stores
        // it without the implicit one, so the base is one step of it below.
        let (head, drop) = (s >> 13, s & 0x1fff);
        let head = head + round_up(head, drop, 13) as u32;
        let e = (exp - 112) as u32;
        return sign | (((e << 10) + head - 1024) as u16);
    }
    // a subnormal of binary16 (2^-24 scale, no exponent): what remains is rounding
    if exp < 102 {
        // under half the smallest subnormal (2^-25 and below): zero, sign kept
        return sign;
    }
    let shift = (126 - exp) as u32;
    let head = s >> shift;
    let drop = s & ((1 << shift) - 1);
    return sign | (head + round_up(head, drop, shift) as u32) as u16;
}

/// Round `drop` (of `shift` bits) into `head`: nearest, ties to even.
#[inline]
fn round_up(head: u32, drop: u32, shift: u32) -> bool {
    let half = 1 << (shift - 1);
    drop > half || (drop == half && head & 1 == 1)
}

/// The exact f32 of f16 `bits` (every binary16 value is a binary16→f32 exact conversion).
pub fn f32_of(bits: u16) -> f32 {
    let sign = (bits as u32 & 0x8000) << 16;
    let (exp, man) = ((bits >> 10) & 0x1f, (bits & 0x3ff) as u32);
    let b = match exp {
        0 => {
            if man == 0 {
                sign
            } else {
                // a subnormal: renormalise (the top set bit of the 10-bit man is the implicit 1)
                let e = (man.leading_zeros() - 21) as i32;
                let m = (man << (e + 13)) & 0x7f_ffff;
                sign | (((127 - 15 - e + 1) as u32) << 23) | m
            }
        }
        0x1f => sign | 0x7f80_0000 | (man as u32) << 13,
        e => sign | (((e as i32 - 15 + 127) as u32) << 23) | (man as u32) << 13,
    };
    f32::from_bits(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The round trip of every f16 is exact, and a handful of roundings are the standards'.
    #[test]
    fn t_every_f16_round_trips_and_the_roundings_are_the_standards() {
        for b in 0..=u16::MAX {
            let x = f32_of(b);
            if x.is_nan() {
                continue;
            }
            assert_eq!(bits(x), b, "{b:#06x} → {x} → ");
        }
        // round to nearest even
        assert_eq!(bits(0.0), 0);
        assert_eq!(bits(-0.0), 0x8000);
        assert_eq!(bits(1.0), 0x3c00);
        assert_eq!(bits(2.0), 0x4000);
        assert_eq!(bits(-2.0), 0xc000);
        assert_eq!(bits(203.0 / 16384.0), 0x2258, "203·2⁻¹⁴ is exact in the form");
        assert_eq!(bits(65504.0), 0x7bff, "the largest normal, exactly");
        assert_eq!(bits(65520.0), 0x7c00, "past it: infinity (nearest even)");
        assert_eq!(bits(65519.0), 0x7bff, "just under it: the largest normal");
        assert_eq!(bits(1e-8), 0, "under half the smallest subnormal: zero");
        assert_eq!(bits(2f32.powi(-25)), 0, "exactly half the smallest: even (0)");
        assert_eq!(bits(3e-8), 1, "over half the smallest: rounds up to it");
        assert_eq!(bits(f32::NAN), 0x7e00);
        // values the decode makes: a 10000-nit PQ highlight is about 49.26
        assert_eq!(bits(10000.0 / 203.0), 0x5228);
    }
}
