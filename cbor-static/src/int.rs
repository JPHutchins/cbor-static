#![deny(unsafe_code)]
//! CDDL's `int` (RFC 8610 §3.3): every integer a CBOR head carries, -2^64 to 2^64-1.

use core::cmp::Ordering;
use core::num::TryFromIntError;

use crate::engine::{Item, absent_option, dec_option, enc_option, none};
use crate::error::ErrorKind;
use crate::lead::Lead;
use crate::scalar::{Heads, Scalar, scalar};
use crate::schema::{DecKind, Decode, EncKind, Encode, Payload};
use crate::sizes::MaxEncodedLen;
use crate::wire::Major;

/// An integer of major type 0 or 1, whose argument it keeps: exactly CDDL's `int`, wider than `i64`
/// and narrower than `i128`, which also takes the bignum tags 2 and 3.
///
/// ```
/// use cbor_static::Int;
///
/// let mut out = [0u8; 9];
/// let len = cbor_static::to_slice(&Int::Negative(u64::MAX), &mut out)?;
/// assert_eq!(&out[..len], b"\x3b\xff\xff\xff\xff\xff\xff\xff\xff");
/// assert_eq!(i128::from(Int::Negative(u64::MAX)), -(1 << 64));
///
/// assert_eq!(cbor_static::from_slice::<Int>(b"\x1b\xff\xff\xff\xff\xff\xff\xff\xff")?, Int::Unsigned(u64::MAX));
/// assert_eq!(cbor_static::from_slice::<Int>(b"\x26")?, Int::new(-7));
/// assert_eq!(
///     cbor_static::from_slice::<Int>(b"\xc2\x41\x01").map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::TypeMismatch)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Int {
    /// `n`, major type 0.
    Unsigned(u64),
    /// `-1 - n`, major type 1.
    Negative(u64),
}

impl Int {
    /// ```
    /// use cbor_static::Int;
    ///
    /// assert_eq!(
    ///     [Int::new(0), Int::new(-1), Int::new(i64::MIN)],
    ///     [Int::Unsigned(0), Int::Negative(0), Int::Negative(i64::MAX.cast_unsigned())]
    /// );
    /// ```
    #[must_use]
    pub const fn new(value: i64) -> Self {
        if value < 0 {
            Self::Negative((!value).cast_unsigned())
        } else {
            Self::Unsigned(value.cast_unsigned())
        }
    }
}

/// Numeric order.
///
/// ```
/// use cbor_static::Int;
///
/// assert!(Int::Negative(u64::MAX) < Int::Negative(0));
/// assert!(Int::Negative(0) < Int::Unsigned(0));
/// assert!(Int::Unsigned(0) < Int::Unsigned(u64::MAX));
/// ```
impl Ord for Int {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Unsigned(a), Self::Unsigned(b)) => a.cmp(b),
            (Self::Negative(a), Self::Negative(b)) => b.cmp(a),
            (Self::Negative(_), Self::Unsigned(_)) => Ordering::Less,
            (Self::Unsigned(_), Self::Negative(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Int {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

macro_rules! from_unsigned {
    ($($ty:ty),+) => {$(
        impl From<$ty> for Int {
            fn from(value: $ty) -> Self {
                Self::Unsigned(value.into())
            }
        }
    )+};
}

macro_rules! from_signed {
    ($($ty:ty),+) => {$(
        impl From<$ty> for Int {
            fn from(value: $ty) -> Self {
                Self::new(value.into())
            }
        }
    )+};
}

from_unsigned!(u8, u16, u32, u64);
from_signed!(i8, i16, i32, i64);

/// ```
/// use cbor_static::Int;
///
/// assert_eq!([Int::from(7u8), Int::from(-7i8)], [Int::Unsigned(7), Int::Negative(6)]);
/// assert_eq!(i128::from(Int::Unsigned(u64::MAX)), i128::from(u64::MAX));
/// ```
impl From<Int> for i128 {
    fn from(value: Int) -> Self {
        match value {
            Int::Unsigned(n) => n.into(),
            Int::Negative(n) => -1 - Self::from(n),
        }
    }
}

/// ```
/// use cbor_static::Int;
///
/// assert_eq!(Int::try_from(-(1i128 << 64)), Ok(Int::Negative(u64::MAX)));
/// assert!(Int::try_from(1i128 << 64).is_err());
/// assert!(Int::try_from(-(1i128 << 64) - 1).is_err());
/// ```
impl TryFrom<i128> for Int {
    type Error = TryFromIntError;

    fn try_from(value: i128) -> Result<Self, TryFromIntError> {
        if value < 0 {
            u64::try_from(-1 - value).map(Self::Negative)
        } else {
            u64::try_from(value).map(Self::Unsigned)
        }
    }
}

/// Its argument as it is: no range to narrow to, and no bignum.
impl Scalar for Int {
    const LEAD: Lead = Lead::UINT.union(Lead::NINT);

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        match self {
            Self::Unsigned(n) => out.head(Major::Uint, n),
            Self::Negative(n) => out.head(Major::Nint, n),
        }
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        match item.header.major {
            Major::Uint => Ok(Self::Unsigned(item.header.arg)),
            Major::Nint => Ok(Self::Negative(item.header.arg)),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

scalar!(Int);

/// A head carrying the whole argument.
///
/// ```
/// assert_eq!(<cbor_static::Int as cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN, 9);
/// ```
impl MaxEncodedLen for Int {
    const MAX_ENCODED_LEN: usize = 1 + size_of::<u64>();
}
