#![deny(unsafe_code)]
//! A value in a CBOR tag whose number is known only at runtime.

use core::mem::offset_of;

use crate::engine::{AnyTagDecoding, AnyTagEncoding};
use crate::lead::Lead;
use crate::schema::{DecKind, Decode, EncKind, Encode, Order};
use crate::sizes::{MaxEncodedLen, head_len};
use crate::stack::Level;

/// A value wrapped in a CBOR tag of any number, which decoding records and encoding writes back.
///
/// ```
/// use cbor_static::AnyTag;
///
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&AnyTag::new(1000, 7u8), &mut out)?;
/// assert_eq!(&out[..len], b"\xd9\x03\xe8\x07");
///
/// let tag: AnyTag<u8> = cbor_static::from_slice(b"\xc1\x07")?;
/// assert_eq!((tag.number, tag.value), (1, 7));
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// In an untagged enum it takes the tags no earlier variant does, so it follows the variants with
/// specific tags:
///
/// ```
/// use cbor_static::{AnyTag, Tagged};
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[serde(untagged)]
/// enum Timestamp {
///     Epoch(Tagged<1, u64>),
///     Other(AnyTag<u64>),
/// }
///
/// assert_eq!(cbor_static::from_slice::<Timestamp>(b"\xc1\x07")?, Timestamp::Epoch(Tagged(7)));
/// assert_eq!(
///     cbor_static::from_slice::<Timestamp>(b"\xd8\x64\x07")?,
///     Timestamp::Other(AnyTag::new(100, 7))
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Ahead of them it would take their tags too, so it does not compile:
///
/// ```compile_fail,E0080
/// use cbor_static::{AnyTag, Tagged};
///
/// #[derive(cbor_static::Cbor)]
/// #[serde(untagged)]
/// enum Timestamp {
///     Other(AnyTag<u64>),
///     Epoch(Tagged<1, u64>),
/// }
///
/// let _ = cbor_static::from_slice::<Timestamp>(b"\xc1\x07");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct AnyTag<T> {
    pub value: T,
    pub number: u64,
}

impl<T> AnyTag<T> {
    /// The engine reads and writes the value at the tag's own address.
    pub(crate) const VALUE_FIRST: () = assert!(
        offset_of!(Self, value) == 0,
        "cbor-static: AnyTag's value is laid out first"
    );

    #[must_use]
    pub const fn new(number: u64, value: T) -> Self {
        Self { value, number }
    }
}

#[allow(unsafe_code)]
unsafe impl<T: Encode> Encode for AnyTag<T> {
    const ENCODE: &'static EncKind = AnyTagEncoding::<T>::ENCODE;
    type Stack = Level<T::Stack>;
    const MAX_DEPTH: usize = 1 + T::MAX_DEPTH;
    const ORDER: Order = T::ORDER;
}

#[allow(unsafe_code)]
unsafe impl<'de, T: Decode<'de>> Decode<'de> for AnyTag<T> {
    const DECODE: &'static DecKind = AnyTagDecoding::<'de, T>::DECODE;
    type Stack = T::Stack;
    const MAX_DEPTH: usize = T::MAX_DEPTH;
    type OptionStack = Level<Self::Stack>;
    const LEAD: Lead = Lead::OTHER_TAGS;
    const CONTIGUOUS: bool = T::CONTIGUOUS;
    const NESTED_DECODERS: usize = T::NESTED_DECODERS;
}

impl<T: MaxEncodedLen> MaxEncodedLen for AnyTag<T> {
    const MAX_ENCODED_LEN: usize = head_len(u64::MAX) + T::MAX_ENCODED_LEN;
}
