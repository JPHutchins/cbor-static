#![deny(unsafe_code)]
//! CDDL's `T / nil` in a place that is always written: an array element, a sequence item, or a map
//! value whose key is not optional.

use crate::lead::Lead;
use crate::schema::{DecKind, Decode, EncKind, Encode, Order};
use crate::sizes::MaxEncodedLen;

/// An `Option` whose `None` is always written, as null, and never omitted: not truncated from the
/// end of an array, nor dropped from a map, and required on decode, where a missing value is
/// [`crate::ErrorKind::MissingField`] rather than `None`.
///
/// ```
/// use cbor_static::{ErrorKind, Nullable};
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(array)]
/// struct Encrypt0<'a> {
///     protected: &'a [u8],
///     ciphertext: Nullable<&'a [u8]>,
/// }
///
/// let detached = Encrypt0 { protected: b"", ciphertext: Nullable(None) };
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&detached, &mut out)?;
/// assert_eq!(&out[..len], b"\x82\x40\xf6");
/// assert_eq!(cbor_static::from_slice::<Encrypt0>(&out[..len])?, detached);
/// assert_eq!(
///     cbor_static::from_slice::<Encrypt0>(b"\x81\x40").map_err(|e| e.kind),
///     Err(ErrorKind::MissingField)
/// );
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Reading {
///     value: Nullable<u32>,
/// }
///
/// assert_eq!(cbor_static::from_slice::<Reading>(b"\xa1\x65value\xf6")?.value, Nullable(None));
/// assert_eq!(
///     cbor_static::from_slice::<Reading>(b"\xa0").map_err(|e| e.kind),
///     Err(ErrorKind::MissingField)
/// );
/// assert_eq!(Option::from(Nullable::from(Some(7))), Some(7));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Nullable<T>(pub Option<T>);

impl<T> From<Option<T>> for Nullable<T> {
    fn from(value: Option<T>) -> Self {
        Self(value)
    }
}

impl<T> From<Nullable<T>> for Option<T> {
    fn from(value: Nullable<T>) -> Self {
        value.0
    }
}

#[allow(unsafe_code)]
unsafe impl<T: Encode> Encode for Nullable<T> {
    const ENCODE: &'static EncKind = &always_present(<Option<T> as Encode>::ENCODE);
    type Stack = <Option<T> as Encode>::Stack;
    const MAX_DEPTH: usize = <Option<T> as Encode>::MAX_DEPTH;
    const ORDER: Order = <Option<T> as Encode>::ORDER;
}

#[allow(unsafe_code)]
unsafe impl<'de, T: Decode<'de>> Decode<'de> for Nullable<T> {
    const DECODE: &'static DecKind = &required(<Option<T> as Decode<'de>>::DECODE);
    type Stack = <Option<T> as Decode<'de>>::Stack;
    const MAX_DEPTH: usize = <Option<T> as Decode<'de>>::MAX_DEPTH;
    type OptionStack = <Option<T> as Decode<'de>>::OptionStack;
    const LEAD: Lead = <Option<T> as Decode<'de>>::LEAD;
    const CONTIGUOUS: bool = <Option<T> as Decode<'de>>::CONTIGUOUS;
    const NESTED_DECODERS: usize = <Option<T> as Decode<'de>>::NESTED_DECODERS;
}

impl<T: MaxEncodedLen> MaxEncodedLen for Nullable<T> {
    const MAX_ENCODED_LEN: usize = <Option<T> as MaxEncodedLen>::MAX_ENCODED_LEN;
}

/// An `Option`'s encoding, written whether or not it holds a value.
const fn always_present(option: &'static EncKind) -> EncKind {
    match *option {
        EncKind::Leaf { encode, .. } => EncKind::Leaf {
            encode,
            absent: None,
        },
        EncKind::Option {
            ops,
            some,
            some_ptr,
            ..
        } => EncKind::Option {
            ops,
            absent: None,
            some,
            some_ptr,
        },
        EncKind::Struct { .. }
        | EncKind::Enum { .. }
        | EncKind::Array { .. }
        | EncKind::Chunks { .. }
        | EncKind::Seq { .. }
        | EncKind::Tagged { .. }
        | EncKind::Map { .. }
        | EncKind::Select { .. } => {
            panic!("cbor-static: an `Option` encodes as a leaf or an option")
        }
        #[cfg(feature = "alloc")]
        EncKind::Ordered { .. } => {
            panic!("cbor-static: an `Option` encodes as a leaf or an option")
        }
    }
}

/// An `Option`'s decoding with no default: a frameless leaf's own, or the `Option` behind a form
/// that only retargets to it.
const fn required(option: &'static DecKind) -> DecKind {
    use crate::engine::DECODE_NULLABLE;

    match *option {
        DecKind::Leaf {
            decode,
            drop,
            payload,
            ..
        } => DecKind::Leaf {
            decode,
            default: None,
            drop,
            payload,
        },
        DecKind::Struct { .. }
        | DecKind::Enum { .. }
        | DecKind::Array { .. }
        | DecKind::Option { .. }
        | DecKind::Owned { .. }
        | DecKind::Seq { .. }
        | DecKind::Raw { .. }
        | DecKind::Described { .. }
        | DecKind::Chosen { .. }
        | DecKind::Map { .. } => DecKind::Described {
            ops: &DECODE_NULLABLE,
            inner: option,
            drop: option.drop_fn(),
        },
        #[cfg(feature = "alloc")]
        DecKind::Boxed { .. } => DecKind::Described {
            ops: &DECODE_NULLABLE,
            inner: option,
            drop: option.drop_fn(),
        },
    }
}
