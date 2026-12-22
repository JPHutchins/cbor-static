#![deny(unsafe_code)]
//! The entry points of a `#[cbor(sequence)]` struct (RFC 8742): its fields are consecutive
//! top-level items, so it is coded only whole, as the counterparts of the item entry points.

use core::mem::MaybeUninit;

use crate::engine::{SequenceDecode, SequenceEncode, Sequenced, sequenced};
use crate::error::Error;

/// Encodes `value`'s fields into `out` as consecutive items, returning the bytes written.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Info<'a> {
///     label: i8,
///     context: &'a [u8],
///     length: u8,
///     #[serde(skip_serializing_if = "Option::is_none")]
///     note: Option<u8>,
/// }
///
/// let mut out = [0u8; 8];
/// let info = Info { label: 10, context: b"", length: 32, note: None };
/// let len = cbor_static::to_sequence(&info, &mut out)?;
/// assert_eq!(&out[..len], b"\x0a\x40\x18\x20");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`crate::to_slice`].
pub fn to_sequence<T: SequenceEncode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    crate::to_slice(sequenced(value), out)
}

/// Decodes the sequence spanning all of `input`, and returns it. Fields after the last item take
/// their defaults, and an item after the last field is trailing input.
///
/// ```
/// use cbor_static::ErrorKind;
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Error2<'a> {
///     code: i8,
///     info: cbor_static::RawCbor<'a>,
/// }
///
/// let error = cbor_static::from_sequence::<Error2>(b"\x01\x63abc")?;
/// assert_eq!((error.code, error.info.as_bytes()), (1, b"\x63abc".as_slice()));
/// assert_eq!(
///     cbor_static::from_sequence::<Error2>(b"\x01\x02\x03").map_err(|e| (e.kind, e.offset)),
///     Err((ErrorKind::TrailingInput, 2))
/// );
/// assert_eq!(
///     cbor_static::from_sequence::<Error2>(b"\x01").map_err(|e| e.kind),
///     Err(ErrorKind::MissingField)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`crate::from_slice`]; an empty `input` is [`crate::ErrorKind::UnexpectedEnd`], unless
/// every field may be absent.
pub fn from_sequence<'de, T: SequenceDecode<'de>>(input: &'de [u8]) -> Result<T, Error> {
    held_by_nothing(input).map_or_else(
        || crate::from_slice::<Sequenced<T>>(input).map(|Sequenced(value)| value),
        Ok,
    )
}

/// Decodes the sequence `input` starts with, an item for each field at most, and returns it with
/// the bytes after it.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Pair {
///     a: u8,
///     b: u8,
/// }
///
/// let (pair, rest) = cbor_static::from_sequence_partial::<Pair>(b"\x01\x02\x03")?;
/// assert_eq!((pair, rest), (Pair { a: 1, b: 2 }, b"\x03".as_slice()));
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Nothing marks where a sequence ends but its input's end, so a sequence with optional fields
/// takes the items after it as far as it has fields:
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Tail {
///     a: u8,
///     b: Option<u8>,
/// }
///
/// assert_eq!(
///     cbor_static::from_sequence_partial::<Tail>(b"\x01\x05")?,
///     (Tail { a: 1, b: Some(5) }, [].as_slice())
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`from_sequence`], save [`crate::ErrorKind::TrailingInput`].
pub fn from_sequence_partial<'de, T: SequenceDecode<'de>>(
    input: &'de [u8],
) -> Result<(T, &'de [u8]), Error> {
    partial(input, crate::from_slice_partial)
}

/// [`from_sequence_partial`] under the `Strict` profile: each item is checked on its own.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Pair {
///     a: u8,
///     b: u8,
/// }
///
/// assert_eq!(
///     cbor_static::from_sequence_partial_strict::<Pair>(b"\x01\x18\x02").map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::NotDeterministic)
/// );
/// ```
///
/// # Errors
/// As [`from_sequence_partial`], plus those of [`crate::decode_strict_into`].
pub fn from_sequence_partial_strict<'de, T: SequenceDecode<'de>>(
    input: &'de [u8],
) -> Result<(T, &'de [u8]), Error> {
    partial(input, crate::from_slice_partial_strict)
}

/// Decodes the sequence spanning all of `input` into `slot`, as [`from_sequence`] does.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Pair {
///     a: u8,
///     b: u8,
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// assert_eq!(*cbor_static::decode_sequence_into::<Pair>(b"\x01\x02", &mut slot)?, Pair { a: 1, b: 2 });
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`from_sequence`].
pub fn decode_sequence_into<'de, 's, T: SequenceDecode<'de>>(
    input: &'de [u8],
    slot: &'s mut MaybeUninit<T>,
) -> Result<&'s mut T, Error> {
    into(input, slot, crate::decode_into)
}

/// [`decode_sequence_into`] under the `Strict` profile, which RFC 9528 §9.8 lets an EDHOC receiver
/// apply.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Pair {
///     a: u8,
///     b: u8,
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// assert_eq!(
///     cbor_static::decode_sequence_strict_into::<Pair>(b"\x01\x19\x00\x02", &mut slot)
///         .map(|_| ())
///         .map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::NotDeterministic)
/// );
/// ```
///
/// # Errors
/// As [`decode_sequence_into`], plus those of [`crate::decode_strict_into`].
pub fn decode_sequence_strict_into<'de, 's, T: SequenceDecode<'de>>(
    input: &'de [u8],
    slot: &'s mut MaybeUninit<T>,
) -> Result<&'s mut T, Error> {
    into(input, slot, crate::decode_strict_into)
}

fn partial<'de, T: SequenceDecode<'de>>(
    input: &'de [u8],
    decode: impl FnOnce(&'de [u8]) -> Result<(Sequenced<T>, &'de [u8]), Error>,
) -> Result<(T, &'de [u8]), Error> {
    held_by_nothing(input).map_or_else(
        || decode(input).map(|(Sequenced(value), rest)| (value, rest)),
        |value| Ok((value, input)),
    )
}

fn into<'de, 's, T: SequenceDecode<'de>>(
    input: &'de [u8],
    slot: &'s mut MaybeUninit<T>,
    decode: impl FnOnce(
        &'de [u8],
        &'s mut MaybeUninit<Sequenced<T>>,
    ) -> Result<&'s mut Sequenced<T>, Error>,
) -> Result<&'s mut T, Error> {
    use crate::engine::sequenced_slot;

    match held_by_nothing(input) {
        Some(value) => Ok(slot.write(value)),
        None => decode(input, sequenced_slot(slot)).map(|sequenced| &mut sequenced.0),
    }
}

/// The sequence an empty `input` holds, when every field of `T` may be absent.
fn held_by_nothing<'de, T: SequenceDecode<'de>>(input: &[u8]) -> Option<T> {
    use crate::engine::no_items;

    input.is_empty().then(no_items::<T>).flatten()
}
