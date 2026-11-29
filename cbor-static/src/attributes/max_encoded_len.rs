//! # `max_encoded_len`
//!
//! `#[cbor(max_encoded_len)]` on a struct or enum implements [`crate::MaxEncodedLen`], which
//! [`crate::encode_into`] sizes its buffer by (#5 Q2). Every field it writes must be bounded: by
//! its type, by `#[cbor(bytes)]` over a fixed-capacity byte string, or by `max_len`. A generic
//! type's parameters must be bounded too.
//!
//! ```
//! use cbor_static::MaxEncodedLen;
//!
//! #[derive(cbor_static::Encode)]
//! #[cbor(max_encoded_len)]
//! struct Reading<'a> {
//!     id: u16,
//!     #[cbor(max_len = 8)]
//!     name: &'a str,
//! }
//!
//! assert_eq!(Reading::MAX_ENCODED_LEN, 21);
//! let mut out = [0u8; Reading::MAX_ENCODED_LEN];
//! let len = cbor_static::encode_into(&Reading { id: 7, name: "probe" }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x62id\x07\x64name\x65probe");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! An unbounded field does not compile, and rustc names it:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Encode)]
//! #[cbor(max_encoded_len)]
//! struct Note<'a> {
//!     text: &'a str,
//! }
//! ```
//!
//! The impl goes with `Encode`, so a type deriving `Decode` alone has none:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Decode)]
//! #[cbor(max_encoded_len)]
//! struct Ack {
//!     ok: bool,
//! }
//!
//! let _ = <Ack as cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN;
//! ```
