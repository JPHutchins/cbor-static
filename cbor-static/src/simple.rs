#![deny(unsafe_code)]
//! Typed simple values (RFC 8949 §3.3): `undefined`, and every value that has no type of its own.

use crate::engine::{Item, absent_option, dec_option, enc_option, none};
use crate::error::ErrorKind;
use crate::lead::Lead;
use crate::scalar::{Heads, Scalar, scalar};
use crate::schema::{DecKind, Decode, EncKind, Encode, Payload};
use crate::sizes::MaxEncodedLen;
use crate::wire::{FALSE, Major, UNDEFINED};

/// The simple value `undefined` (`f7`).
///
/// ```
/// use cbor_static::Undefined;
///
/// let mut out = [0u8; 1];
/// assert_eq!(cbor_static::to_slice(&Undefined, &mut out)?, 1);
/// assert_eq!(out, [0xf7]);
/// assert_eq!(cbor_static::from_slice::<Undefined>(b"\xf7")?, Undefined);
/// assert_eq!(
///     cbor_static::from_slice::<Undefined>(b"\xf6").map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::TypeMismatch)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Undefined;

/// A simple value that has no type of its own: 0 to 19 and 32 to 255. `false`, `true`, `null` and
/// `undefined` (20 to 23) are `bool`, `()` or a `None`, and [`Undefined`]; 24 to 31 have no
/// well-formed encoding as simple values.
///
/// ```
/// use cbor_static::Simple;
///
/// let mut out = [0u8; 2];
/// let len = cbor_static::to_slice(&Simple::new::<255>(), &mut out)?;
/// assert_eq!(&out[..len], b"\xf8\xff");
/// assert_eq!(cbor_static::from_slice::<Simple>(b"\xf0")?.get(), 16);
/// assert_eq!(
///     cbor_static::from_slice::<Simple>(b"\xf5").map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::TypeMismatch)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Simple(u8);

impl Simple {
    /// The simple value `VALUE`, which the compiler checks is one.
    ///
    /// ```
    /// assert_eq!(cbor_static::Simple::new::<16>().get(), 16);
    /// ```
    ///
    /// `true`, which is a `bool`, does not compile:
    ///
    /// ```compile_fail,E0080
    /// let _ = cbor_static::Simple::new::<21>();
    /// ```
    #[must_use]
    pub const fn new<const VALUE: u8>() -> Self {
        const {
            assert!(
                is_simple(VALUE),
                "cbor-static: 20 to 23 have types of their own, and 24 to 31 are no simple values"
            );
        };
        Self(VALUE)
    }

    /// ```
    /// assert_eq!(cbor_static::Simple::new::<32>().get(), 32);
    /// ```
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// ```
/// use cbor_static::{ErrorKind, Simple};
///
/// assert_eq!(Simple::try_from(19), Ok(Simple::new::<19>()));
/// assert_eq!(Simple::try_from(20), Err(ErrorKind::OutOfRange));
/// assert_eq!(Simple::try_from(31), Err(ErrorKind::OutOfRange));
/// ```
impl TryFrom<u8> for Simple {
    type Error = ErrorKind;

    fn try_from(value: u8) -> Result<Self, ErrorKind> {
        if is_simple(value) {
            Ok(Self(value))
        } else {
            Err(ErrorKind::OutOfRange)
        }
    }
}

const fn is_simple(value: u8) -> bool {
    !matches!(value, FALSE..=31)
}

impl Scalar for Undefined {
    const LEAD: Lead = Lead::OTHER_SIMPLE;
    const NARROW: bool = true;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        out.head(Major::Simple, UNDEFINED.into())
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        match (item.header.major, item.header.info) {
            (Major::Simple, UNDEFINED) => Ok(Self),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

/// Its value in the head: in the initial byte below 20, after `f8` from 32.
impl Scalar for Simple {
    const LEAD: Lead = Lead::OTHER_SIMPLE;
    const NARROW: bool = true;

    fn encode<H: Heads>(self, out: &mut H) -> H::Written {
        out.head(Major::Simple, self.0.into())
    }

    fn decode(item: &Item<'_>) -> Result<Self, ErrorKind> {
        match (item.header.major, item.header.info) {
            (Major::Simple, 0..FALSE | 24) => u8::try_from(item.header.arg)
                .map(Self)
                .map_err(|_| ErrorKind::TypeMismatch),
            _ => Err(ErrorKind::TypeMismatch),
        }
    }
}

scalar!(Undefined, Simple);

impl MaxEncodedLen for Undefined {
    const MAX_ENCODED_LEN: usize = 1;
}

/// `f8` and the value.
///
/// ```
/// assert_eq!(<cbor_static::Simple as cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN, 2);
/// ```
impl MaxEncodedLen for Simple {
    const MAX_ENCODED_LEN: usize = 2;
}
