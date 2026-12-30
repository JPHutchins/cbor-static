//! # `borrow`
//!
//! A field that borrows decodes zero-copy with or without it; it is accepted as serde accepts it,
//! on a field whose type has a lifetime to borrow:
//!
//! ```
//! #[derive(cbor_static::Decode, Debug, PartialEq)]
//! struct Named<'a> {
//!     #[serde(borrow)]
//!     name: &'a str,
//! }
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Named>(b"\xa1\x64name\x61a", &mut slot)?,
//!     Named { name: "a" }
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! # `with = "serde_bytes"`
//!
//! It reads as `#[cbor(bytes)]`, so one type can derive both layers with a byte field. A `&[u8]` is
//! a byte string natively already. Any other `with` under `#[serde]` is a compile error,
//! unless `#[cbor(...)]` says how the field is coded, or skips it.
//!
//! ```
//! #[derive(cbor_static::Encode)]
//! struct Frame<'a> {
//!     #[serde(with = "serde_bytes")]
//!     id: [u8; 2],
//!     #[serde(with = "serde_bytes")]
//!     payload: &'a [u8],
//! }
//!
//! let mut buf = [0; 24];
//! let len = cbor_static::to_slice(&Frame { id: [1, 2], payload: b"ab" }, &mut buf)?;
//! assert_eq!(&buf[..len], b"\xa2\x62id\x42\x01\x02\x67payload\x42ab");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! ```
//! #[derive(cbor_static::Encode)]
//! struct Frame {
//!     #[serde(with = "hex")]
//!     #[cbor(bytes)]
//!     id: [u8; 2],
//! }
//!
//! let mut buf = [0; 8];
//! let len = cbor_static::to_slice(&Frame { id: [1, 2] }, &mut buf)?;
//! assert_eq!(&buf[..len], b"\xa1\x62id\x42\x01\x02");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! ```compile_fail
//! #[derive(cbor_static::Encode)]
//! struct Frame {
//!     #[serde(with = "hex")]
//!     id: [u8; 2],
//! }
//! ```
