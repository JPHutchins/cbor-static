//! # `transparent`
//!
//! A struct with exactly one field is that field on the wire:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! #[serde(transparent)]
//! struct Meters {
//!     value: u32,
//! }
//!
//! let mut out = [0u8; 4];
//! let len = cbor_static::to_slice(&Meters { value: 1000 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x19\x03\xe8");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! # `flatten`
//!
//! A field whose type is a derived map-form struct brings that struct's entries into its own
//! struct's map, in its place, at compile time (#14 Q34). Its struct alone decides what an unknown
//! entry does: the flattened struct's own `deny_unknown_fields` does not apply.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[serde(deny_unknown_fields)]
//! struct Labels {
//!     #[cbor(key = 1)]
//!     alg: i8,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Header {
//!     id: u8,
//!     #[serde(flatten)]
//!     labels: Labels,
//!     seq: u8,
//! }
//!
//! let header = Header { id: 1, labels: Labels { alg: -7 }, seq: 2 };
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&header, &mut out)?;
//! assert_eq!(&out[..len], b"\xa3\x62id\x01\x01\x26\x63seq\x02");
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Header>(b"\xa4\x63seq\x02\x05\x00\x01\x26\x62id\x01", &mut slot)?,
//!     header
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! The map's keys must differ, its flattened entries' included:
//!
//! ```compile_fail,E0080
//! #[derive(cbor_static::Encode)]
//! struct Labels {
//!     id: u8,
//! }
//!
//! #[derive(cbor_static::Encode)]
//! struct Header {
//!     id: u8,
//!     #[serde(flatten)]
//!     labels: Labels,
//! }
//!
//! let _ = cbor_static::to_slice(&Header { id: 1, labels: Labels { id: 2 } }, &mut [0u8; 16]);
//! ```
//!
//! And the field's type must be a struct encoded as a map:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! struct Header {
//!     #[serde(flatten)]
//!     count: u32,
//! }
//! ```
