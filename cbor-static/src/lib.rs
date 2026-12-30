#![no_std]
#![cfg_attr(feature = "nightly", feature(f16))]
//! RFC 8949 CBOR for `no_std`: derives emit constant descriptors, and one non-generic,
//! iterative, resumable engine walks them.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Reading<'a> {
//!     id: u32,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     rssi: Option<u32>,
//!     name: &'a str,
//! }
//!
//! let mut out = [0u8; 32];
//! let len = cbor_static::to_slice(&Reading { id: 7, rssi: None, name: "a" }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x62id\x07\x64name\x61a");
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! let decoded: &mut Reading = cbor_static::decode_into(&out[..len], &mut slot)?;
//! assert_eq!(decoded, &Reading { id: 7, rssi: None, name: "a" });
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Integer and enum keys, negative ones included, and `deny_unknown_fields`:
//!
//! ```
//! #[derive(Clone, Copy)]
//! enum Label {
//!     Alg = 1,
//!     Crv = -1,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(keys = Label, deny_unknown_fields)]
//! struct Key {
//!     alg: i32,
//!     crv: u32,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Key { alg: -7, crv: 1 }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x01\x26\x20\x01");
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! let refused = cbor_static::decode_into::<Key>(b"\xa2\x01\x26\x02\x01", &mut slot).map(|_| ());
//! assert_eq!(refused.map_err(|e| e.kind), Err(cbor_static::ErrorKind::UnknownField));
//! assert_eq!(cbor_static::from_slice::<Key>(b"\xa2\x01\x26\x02\x01").map(|_| ()), refused);
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A field maps to the `keys` variant its name gives in `UpperCamelCase`, so `key_ops` maps to
//! `KeyOps`. A field without its variant does not compile:
//!
//! ```compile_fail,E0599
//! #[derive(Clone, Copy)]
//! enum Label {
//!     Alg = 1,
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[cbor(keys = Label)]
//! struct Key {
//!     alg: i32,
//!     key_ops: u32,
//! }
//! ```
//!
//! Nor does a variant without its field:
//!
//! ```compile_fail,E0004
//! #[derive(Clone, Copy)]
//! enum Label {
//!     Alg = 1,
//!     KeyOps = 4,
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[cbor(keys = Label)]
//! struct Key {
//!     alg: i32,
//! }
//! ```
//!
//! Positional structs, whose trailing `None`s are truncated, and tuples:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array)]
//! struct Point {
//!     at: (i32, i32),
//!     label: Option<u32>,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Point { at: (1, -2), label: None }, &mut out)?;
//! assert_eq!(&out[..len], b"\x81\x82\x01\x21");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! The derive knows an `Option` by its name, so it writes a trailing one behind an alias as null:
//!
//! ```
//! type Label = Option<u32>;
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array)]
//! struct Point {
//!     x: i32,
//!     label: Label,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Point { x: 1, label: None }, &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x01\xf6");
//! assert_eq!(cbor_static::from_slice::<Point>(b"\x81\x01")?, Point { x: 1, label: None });
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Unit, newtype and tuple structs take serde's shapes: null, the field, and an array of every
//! field:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Ping;
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Meters(u32);
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Span(u32, Option<u32>);
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&(Ping, Meters(1000), Span(1, None)), &mut out)?;
//! assert_eq!(&out[..len], b"\x83\xf6\x19\x03\xe8\x82\x01\xf6");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Their fields are positional, so a key attribute does not compile:
//!
//! ```compile_fail
//! #[derive(cbor_static::Cbor)]
//! struct Meters(#[serde(rename = "m")] u32);
//! ```
//!
//! A newtype variant's field is positional too: it takes `#[cbor(bytes)]`, `min_len`, `max_len`,
//! `range`, `literal`, `with` and `borrow`, and nothing else.
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! enum Frame {
//!     Raw(#[cbor(bytes)] [u8; 4]),
//! }
//!
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&Frame::Raw([1, 2, 3, 4]), &mut out)?;
//! assert_eq!(&out[..len], b"\xa1\x63Raw\x44\x01\x02\x03\x04");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! ```compile_fail
//! #[derive(cbor_static::Cbor)]
//! enum Frame {
//!     Raw(#[serde(rename = "r")] [u8; 4]),
//! }
//! ```
//!
//! An `Option` of a nested type is null or the value:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Inner {
//!     x: u32,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&[Some(Inner { x: 1 }), None], &mut out)?;
//! assert_eq!(&out[..len], b"\x82\xa1\x61x\x01\xf6");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Untagged enums whose variants start with different items, picked by the initial byte:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[serde(untagged)]
//! enum Id<'a> {
//!     Number(u64),
//!     Name(&'a str),
//! }
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(*cbor_static::decode_into::<Id>(b"\x61a", &mut slot)?, Id::Name("a"));
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Integer-indexed and CBOR-tag-discriminated enums, whose positional variants'
//! fields follow the discriminant ([`attributes::positional`]):
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(index)]
//! enum Command {
//!     Ping,
//!     Set(u32),
//!     Move(i32, i32),
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! enum Envelope {
//!     #[cbor(cbor_tag = 18)]
//!     Signed(u32),
//!     #[cbor(cbor_tag = 17)]
//!     Maced(u32),
//! }
//!
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&(Command::Set(5), Envelope::Maced(1)), &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x82\x01\x05\xd1\x01");
//! let len = cbor_static::to_slice(&Command::Move(1, -1), &mut out)?;
//! assert_eq!(&out[..len], b"\x83\x02\x01\x20");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! An attribute macro that adds a `repr` to such an enum goes above the derive, which otherwise
//! doesn't see the `repr`, and may write other discriminants than the enum has.
//!
//! A `repr(u8)` or `repr(C, u8)` enum with implicit discriminants decodes in place through
//! tables, whose payload offsets come from shadow structs laid out as RFC 2195 lays out the
//! variants. With `#[cbor(offset_of_enum)]` they come from `offset_of!` on the enum itself, which
//! needs nightly and `#![feature(offset_of_enum)]` in the deriving crate; without it:
//!
//! ```compile_fail,E0658
//! #[derive(cbor_static::Cbor)]
//! #[repr(u8)]
//! #[cbor(offset_of_enum)]
//! enum Frame {
//!     Data(u32),
//! }
//! ```
//!
//! Internally and adjacently tagged enums, whose decoding needs contiguous input:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[serde(tag = "type")]
//! enum Event {
//!     Start,
//!     Move { x: i32 },
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[serde(tag = "t", content = "c")]
//! enum Message {
//!     Data(u32),
//! }
//!
//! let mut out = [0u8; 32];
//! let len = cbor_static::to_slice(&Event::Move { x: 1 }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x64type\x64Move\x61x\x01");
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Message>(b"\xa2\x61c\x07\x61t\x64Data", &mut slot)?,
//!     Message::Data(7)
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Variants that can start with the same item do not compile:
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Cbor)]
//! #[serde(untagged)]
//! enum Ambiguous {
//!     Small(u32),
//!     Large(u64),
//! }
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! let _ = cbor_static::decode_into::<Ambiguous>(b"\x01", &mut slot);
//! ```
//!
//! They do in an enum that is only encoded, which derives [`Encode`] alone:
//!
//! ```
//! #[derive(cbor_static::Encode)]
//! #[serde(untagged)]
//! enum Ambiguous {
//!     Small(u32),
//!     Large(u64),
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&[Ambiguous::Small(1), Ambiguous::Large(2)], &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x01\x02");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! The serde attributes beyond names and keys (`rename_all`, `default`, `skip`, `transparent`,
//! `borrow`, `with = "serde_bytes"`, `flatten`) and the entries no field claims (`other`) are
//! described in [`attributes`], deterministic encoding in [`deterministic`], and, with `alloc`,
//! containers that use a chosen allocator in `allocators`.

#[cfg(feature = "alloc")]
extern crate alloc;
extern crate self as cbor_static;
#[cfg(any(test, feature = "std"))]
extern crate std;

mod admits;
#[cfg(feature = "alloc")]
mod allocated;
#[cfg(feature = "alloc")]
pub mod allocators;
mod any_tag;
pub mod attributes;
#[cfg(feature = "heapless")]
mod bounded;
#[cfg(feature = "alloc")]
mod bounded_len;
mod by_keys;
mod containers;
pub mod deterministic;
mod direct;
#[cfg(feature = "embedded-io")]
pub mod embedded_io;
mod engine;
mod error;
mod half;
mod indefinite;
mod int;
#[cfg(feature = "std")]
pub mod io;
mod keys;
mod lead;
#[cfg(test)]
#[path = "../tests/common/lean.rs"]
mod lean;
mod limits;
mod minimums;
mod nullable;
mod resumable;
mod scalar;
mod schema;
mod sequences;
#[cfg(feature = "serde")]
pub mod serde;
mod simple;
mod sizes;
mod slices;
mod stack;
#[cfg(any(feature = "embedded-io", feature = "std"))]
mod streams;
mod tags;
mod token;
mod too_deep;
#[cfg(feature = "alloc")]
mod vectors;
mod verbatim;
#[cfg(test)]
mod well_formed;
mod wire;
mod wrapped;

use core::mem::MaybeUninit;

pub use any_tag::AnyTag;
#[cfg(feature = "alloc")]
pub use bounded_len::Bounded;
pub use cbor_static_derive::{Cbor, Decode, Encode};
pub use engine::{
    ArrayIter, ArrayRef, Chunk, ChunkIter, Chunks, Decoder, Encoder, Fed, MapIter, MapRef,
    Progress, RawCbor, RawEntry, SequenceDecode, SequenceEncode, Skipped,
};
pub use error::{Error, ErrorKind};
pub use half::F16;
pub use indefinite::{encode_into_indefinite, to_slice_indefinite};
pub use int::Int;
pub use nullable::Nullable;
pub use schema::{ByteString, Decode, Encode, Other};
pub use sequences::{
    decode_sequence_into, decode_sequence_strict_into, from_sequence, from_sequence_partial,
    from_sequence_partial_strict, to_sequence,
};
pub use simple::{Simple, Undefined};
pub use sizes::{MaxEncodedLen, encode_into, encoded_len};
pub use slices::{from_slice, from_slice_partial, from_slice_partial_strict};
#[cfg(any(feature = "embedded-io", feature = "std"))]
pub use streams::IoError;
pub use tags::{DateTime, Embedded, Epoch, SelfDescribed, Tagged};
pub use token::{Token, TokenWriter, Tokens};
pub use too_deep::TooDeep;
#[cfg(feature = "alloc")]
pub use vectors::{to_sequence_vec, to_vec, to_vec_in, to_vec_indefinite, to_vec_indefinite_in};
pub use verbatim::Verbatim;
pub use wrapped::Wrapped;

/// Encodes `value` into `out` in one call, returning the bytes written.
///
/// ```
/// let mut out = [0u8; 3];
/// assert_eq!(cbor_static::to_slice(&500u16, &mut out)?, 3);
/// assert_eq!(
///     cbor_static::to_slice(&70_000u32, &mut out).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::BufferTooSmall)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// [`ErrorKind::BufferTooSmall`] when `out` cannot hold the whole encoding, and
/// [`ErrorKind::LimitExceeded`] when a field is longer than its `#[cbor(max_len = N)]`, and
/// [`ErrorKind::OutOfRange`] when one is shorter than its `#[cbor(min_len = M)]` or outside its
/// `range` or `literal`; and what another attribute or type refuses to write, as its docs say.
pub fn to_slice<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    if T::DIRECT_ENCODE {
        return direct::to_slice(value, out);
    }
    match Encoder::new(value).resume(out)? {
        Progress::Done(written) => Ok(written),
        Progress::NeedSpace(written) => Err(Error::new(ErrorKind::BufferTooSmall, 0, written)),
    }
}

/// Decodes exactly one item spanning all of `input` into `slot`.
///
/// ```
/// let mut slot = core::mem::MaybeUninit::<[u16; 2]>::uninit();
/// assert_eq!(*cbor_static::decode_into(b"\x82\x01\x19\x01\xf4", &mut slot)?, [1, 500]);
/// assert_eq!(
///     cbor_static::decode_into(b"\x82\x01\x19\x01", &mut slot).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::UnexpectedEnd)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// Any [`ErrorKind`]: malformed or truncated input, a type or range mismatch, a missing or
/// duplicate field, or bytes left over after the item.
pub fn decode_into<'de, 's, T: Decode<'de>>(
    input: &'de [u8],
    slot: &'s mut MaybeUninit<T>,
) -> Result<&'s mut T, Error> {
    whole(&mut Decoder::new(slot), input)
}

/// [`decode_into`] under the `Strict` profile ([`Decoder::new_strict`]).
///
/// ```
/// #[derive(cbor_static::Decode, Debug, PartialEq)]
/// struct Reading {
///     id: u32,
///     ok: bool,
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// assert_eq!(
///     *cbor_static::decode_strict_into::<Reading>(b"\xa2\x62id\x07\x62ok\xf5", &mut slot)?,
///     Reading { id: 7, ok: true }
/// );
/// assert_eq!(
///     cbor_static::decode_strict_into::<Reading>(b"\xa2\x62ok\xf5\x62id\x07", &mut slot)
///         .map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::NotDeterministic)
/// );
/// assert_eq!(
///     cbor_static::decode_strict_into::<Reading>(b"\xa3\x61z\x00\x62id\x07\x62ok\xf5", &mut slot)
///         .map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::UnknownField)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`decode_into`], plus [`ErrorKind::NotDeterministic`] for anything RFC 8949 §4.2.1's
/// deterministic encoding would not write, and [`ErrorKind::UnknownField`] for an entry no field
/// claims.
pub fn decode_strict_into<'de, 's, T: Decode<'de>>(
    input: &'de [u8],
    slot: &'s mut MaybeUninit<T>,
) -> Result<&'s mut T, Error> {
    whole(&mut Decoder::new_strict(slot), input)
}

/// Feeds `input` to `decoder` as one chunk that must hold exactly one item.
fn whole<'de, 's, T: Decode<'de>>(
    decoder: &mut Decoder<'de, 's, T>,
    input: &'de [u8],
) -> Result<&'s mut T, Error> {
    match decoder.feed(input) {
        Ok(Fed::Done(consumed)) if consumed == input.len() => decoder.finish(),
        fed => Err(not_whole(fed, input)),
    }
}

/// Why feeding all of `input` as one chunk did not decode exactly one item.
fn not_whole(fed: Result<Fed, Error>, input: &[u8]) -> Error {
    match fed {
        Ok(Fed::Done(consumed)) => Error::new(ErrorKind::TrailingInput, 0, consumed),
        Ok(Fed::NeedInput) => Error::new(ErrorKind::UnexpectedEnd, 0, input.len()),
        Err(error) if error.kind == ErrorKind::NeedContiguous => Error {
            kind: ErrorKind::UnexpectedEnd,
            ..error
        },
        Err(error) => error,
    }
}

#[doc(hidden)]
pub mod __private {
    pub mod direct {
        pub use crate::direct::{Items, Reader, Variant, Writer};
    }

    pub use crate::admits::{
        Admissible, Admits, Admitted, AdmittedDecode, Ranged, encode_admitted, literal, ranged,
    };
    pub use crate::by_keys::{holds_chosen, keyed_names, map_keys, map_variants, shadows};
    pub use crate::engine::{
        BYTEWISE, ChosenDecoding, ChosenEncoding, DECODE_ADJACENT, DECODE_ARRAY, DECODE_CBOR_TAG,
        DECODE_COUNTED, DECODE_EXTERNAL, DECODE_INDEX, DECODE_INDEX_POSITIONAL, DECODE_INTERNAL,
        DECODE_MAP, DECODE_MAP_DENY, DECODE_MAP_INT, DECODE_MAP_INT_DENY, DECODE_MAP_MIXED,
        DECODE_MAP_MIXED_DENY, DECODE_SEQUENCE, DECODE_SEQUENCE_HEADED,
        DECODE_SEQUENCE_HEADED_NARROW, DECODE_UNTAGGED, DECODE_UNTAGGED_KEYS,
        DECODE_UNTAGGED_KEYS_TAGS, DECODE_UNTAGGED_TAGS, DecodeContents, DeterministicOps,
        ENCODE_ADJACENT, ENCODE_ARRAY, ENCODE_CBOR_TAG, ENCODE_COUNTED, ENCODE_EXTERNAL,
        ENCODE_INDEX, ENCODE_INDEX_POSITIONAL, ENCODE_INDEXED, ENCODE_INDEXED_COUNTED,
        ENCODE_INTERNAL, ENCODE_MAP, ENCODE_SEQUENCE, ENCODE_SEQUENCE_HEADED,
        ENCODE_SEQUENCE_HEADED_CLAIMED, ENCODE_SEQUENCE_HEADED_CLAIMED_NARROW, ENCODE_SKIPPED,
        ENCODE_UNTAGGED, ENCODE_UNTAGGED_CLAIMED, ENCODE_UNTAGGED_CLAIMED_NARROW, EncodeContents,
        KeysEncoding, LENGTH_FIRST, MapKeys, Pending, Sequenced, WithDecode, WithDecoding,
        WithEncode, WithEncoding, as_slice, assemble, drop_fn, field_ptr_of, gathered,
        holds_any_tag, index_of, index_tag, offset, wraps, write_default, write_made, write_tag,
    };
    pub use crate::keys::item_len as key_len;
    pub use crate::keys::{
        Key, distinct, encode_ops, field, flat_map_ops, holds_other, label, map_ops, names,
        names_len, names_text, permuted, sorted,
    };
    pub use crate::lead::{Lead, Narrow};
    pub use crate::limits::{
        Limit, Limited, LimitedBytes, LimitedDecode, LimitedOther, encode_limited,
    };
    pub use crate::minimums::{
        AtLeast, AtLeastBytes, AtLeastDecode, encode_at_least, encode_between,
    };
    pub use crate::resumable::resumable;
    pub use crate::schema::{
        ArrayForm, Assemble, Choice, Concat, DecKind, DecVariant, Decoding, EncKind, Encoding,
        EnumGlue, FieldLayout, Flat, Keyed, Layout, MakeDefault, MapForm, Order, Other, Run,
        chosen_fields, entries, flattened, holds_omissible, holds_written, map_form, regrouped,
    };
    pub use crate::sizes::{ByteCapacity, container_len, head_len, larger};
    pub use crate::stack::{Level, Widest, deeper, nests_within};
}
