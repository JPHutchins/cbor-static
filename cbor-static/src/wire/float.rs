#![forbid(unsafe_code)]
//! Shortest value-preserving float widths (RFC 8949 §4.1), by moving bits only: no float
//! arithmetic, comparison or cast, so no soft-float routine is linked.

pub const HALF: u8 = 25;
pub const SINGLE: u8 = 26;
pub const DOUBLE: u8 = 27;
/// The one NaN a deterministic encoder writes: `f9 7e00` (RFC 8949 §4.2.2).
pub const CANONICAL_NAN: u64 = 0x7e00;

const BINARY64_MANTISSA: u32 = 52;
const BINARY64_FRACTION: u64 = (1 << BINARY64_MANTISSA) - 1;
const BINARY64_SPECIAL: u64 = 0x7ff;
const BINARY64_BIAS: u64 = 1023;

/// An IEEE 754 binary interchange format narrower than binary64, by the widths of its fields.
#[derive(Clone, Copy)]
struct Format {
    exponent: u32,
    mantissa: u32,
}

const BINARY16: Format = Format {
    exponent: 5,
    mantissa: 10,
};
const BINARY32: Format = Format {
    exponent: 8,
    mantissa: 23,
};

/// The additional information and argument of the narrowest encoding of the binary64 `bits`
/// that is exact, NaN payloads included.
pub fn shortest(bits: u64) -> (u8, u64) {
    BINARY16
        .narrow(bits)
        .map(|half| (HALF, half))
        .or_else(|| BINARY32.narrow(bits).map(|single| (SINGLE, single)))
        .unwrap_or((DOUBLE, bits))
}

/// The binary64 bits of a float header's argument.
pub fn value(info: u8, arg: u64) -> Option<u64> {
    match info {
        HALF => Some(BINARY16.widen(arg)),
        SINGLE => Some(BINARY32.widen(arg)),
        DOUBLE => Some(arg),
        _ => None,
    }
}

/// Whether a float head is the one a deterministic encoder writes for its value: the shortest exact
/// width, and for every NaN, [`CANONICAL_NAN`].
pub fn deterministic(info: u8, arg: u64) -> bool {
    value(info, arg).is_some_and(|bits| {
        if nan(bits) {
            (info, arg) == (HALF, CANONICAL_NAN)
        } else {
            shortest(bits) == (info, arg)
        }
    })
}

/// Whether a float head, as [`shortest`] gives it, is a NaN.
pub fn nan_head((info, arg): (u8, u64)) -> bool {
    value(info, arg).is_some_and(nan)
}

/// Whether two float heads are one map key (RFC 8949 §5.6.1): numerically equal, so -0.0 is 0.0;
/// or NaNs whose significands, zero-extended at the right to 64 bits, are equal, whatever their
/// signs.
pub fn equivalent((info, arg): (u8, u64), (other_info, other_arg): (u8, u64)) -> bool {
    value(info, arg)
        .zip(value(other_info, other_arg))
        .is_some_and(|(bits, other)| key(bits) == key(other))
}

/// What [`equivalent`] compares of binary64 `bits`: a NaN's significand alone, and 0 for either
/// zero.
const fn key(bits: u64) -> (bool, u64) {
    if nan(bits) {
        (true, bits & BINARY64_FRACTION)
    } else if bits << 1 == 0 {
        (false, 0)
    } else {
        (false, bits)
    }
}

const fn nan(bits: u64) -> bool {
    bits >> BINARY64_MANTISSA & BINARY64_SPECIAL == BINARY64_SPECIAL
        && bits & BINARY64_FRACTION != 0
}

/// The binary64 bits of the binary32 `bits`.
pub fn from_single(bits: u32) -> u64 {
    BINARY32.widen(bits.into())
}

/// The binary32 bits of the binary64 `bits`, when exact.
pub fn to_single(bits: u64) -> Option<u32> {
    BINARY32
        .narrow(bits)
        .and_then(|single| u32::try_from(single).ok())
}

/// The binary16 bits of the binary64 `bits`, when exact.
pub fn to_half(bits: u64) -> Option<u16> {
    BINARY16
        .narrow(bits)
        .and_then(|half| u16::try_from(half).ok())
}

/// The binary32 bits of the binary16 `bits`. Binary32 holds every binary16 value, so the fallback,
/// a NaN, is never taken.
pub fn half_to_single(bits: u16) -> u32 {
    to_single(BINARY16.widen(bits.into())).unwrap_or(u32::MAX)
}

impl Format {
    const fn bias(self) -> u64 {
        (1 << (self.exponent - 1)) - 1
    }

    const fn special(self) -> u64 {
        (1 << self.exponent) - 1
    }

    /// The low binary64 mantissa bits this format has no room for.
    const fn dropped(self) -> u32 {
        BINARY64_MANTISSA - self.mantissa
    }

    /// The binary64 biased exponent of this format's smallest normal.
    const fn lowest_normal(self) -> u64 {
        BINARY64_BIAS + 1 - self.bias()
    }

    /// `bits` of this format as binary64 bits, exact for every value, NaN payloads included.
    fn widen(self, bits: u64) -> u64 {
        let exponent = bits >> self.mantissa & self.special();
        let mantissa = bits & ((1 << self.mantissa) - 1);
        (bits >> (self.exponent + self.mantissa) & 1) << 63
            | match (exponent, mantissa.checked_ilog2()) {
                (0, None) => 0,
                (0, Some(top)) => {
                    (self.lowest_normal() + u64::from(top) - u64::from(self.mantissa))
                        << BINARY64_MANTISSA
                        | mantissa << (BINARY64_MANTISSA - top) & BINARY64_FRACTION
                }
                (special, _) if special == self.special() => {
                    BINARY64_SPECIAL << BINARY64_MANTISSA | mantissa << self.dropped()
                }
                (normal, _) => {
                    (normal + self.lowest_normal() - 1) << BINARY64_MANTISSA
                        | mantissa << self.dropped()
                }
            }
    }

    /// The binary64 `bits` in this format, when that is exact, NaN payloads included.
    fn narrow(self, bits: u64) -> Option<u64> {
        let sign = bits >> 63 << (self.exponent + self.mantissa);
        let mantissa = bits & BINARY64_FRACTION;
        let fits = mantissa.trailing_zeros() >= self.dropped();
        match bits >> BINARY64_MANTISSA & BINARY64_SPECIAL {
            BINARY64_SPECIAL => {
                fits.then(|| sign | self.special() << self.mantissa | mantissa >> self.dropped())
            }
            0 => (mantissa == 0).then_some(sign),
            normal if normal >= self.lowest_normal() => {
                (fits && normal - self.lowest_normal() + 1 < self.special()).then(|| {
                    sign | (normal - self.lowest_normal() + 1) << self.mantissa
                        | mantissa >> self.dropped()
                })
            }
            subnormal => {
                let shift = u32::try_from(self.lowest_normal() - subnormal).ok()? + self.dropped();
                let significand = 1 << BINARY64_MANTISSA | mantissa;
                (significand.trailing_zeros() >= shift).then(|| sign | significand >> shift)
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod proofs {
    use super::{BINARY16, BINARY32};

    #[kani::proof]
    fn every_binary16_round_trips() {
        let half: u16 = kani::any();
        assert_eq!(
            BINARY16.narrow(BINARY16.widen(half.into())),
            Some(half.into())
        );
    }

    #[kani::proof]
    fn every_binary32_round_trips() {
        let single: u32 = kani::any();
        assert_eq!(
            BINARY32.narrow(BINARY32.widen(single.into())),
            Some(single.into())
        );
    }

    #[kani::proof]
    fn narrowing_happens_only_when_exact() {
        let bits: u64 = kani::any();
        if let Some(half) = BINARY16.narrow(bits) {
            assert_eq!(BINARY16.widen(half), bits);
        }
        if let Some(single) = BINARY32.narrow(bits) {
            assert_eq!(BINARY32.widen(single), bits);
        }
    }

    #[kani::proof]
    fn the_shortest_encoding_decodes_to_the_same_bits() {
        use super::{shortest, value};

        let bits: u64 = kani::any();
        let (info, arg) = shortest(bits);
        assert_eq!(value(info, arg), Some(bits));
    }
}
