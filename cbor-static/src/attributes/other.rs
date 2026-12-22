//! # `other`
//!
//! `#[cbor(other)]` on one field of a map-form struct, a flattened struct's included, takes the
//! entries no field claims: [`crate::Skipped`] counts them, and with feature `alloc` or
//! `heapless`, a `Vec` of [`crate::RawEntry`] captures each whole and writes it back in its place. It
//! is a cbor-static attribute; serde's variant-level `other` is unsupported. `#[cbor(other,
//! max_len = N)]` takes at most `N` entries: one more is `LimitExceeded`, refused before a capture
//! compares its key with the keys it holds, so that check's work is bounded by `N`.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug)]
//! struct Header {
//!     id: u8,
//!     #[cbor(other, max_len = 1)]
//!     unknown: cbor_static::Skipped,
//! }
//!
//! let mut slot = core::mem::MaybeUninit::<Header>::uninit();
//! assert_eq!(
//!     cbor_static::decode_into(b"\xa3\x62id\x07\x01\x02\x03\x04", &mut slot).map(|_| ()).map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::LimitExceeded)
//! );
//! ```
//!
//! Writing captured entries is refused if their struct's map would hold a key twice. A key that
//! repeats another entry's, or that a field claims, is `DuplicateKey`, once the entries before it
//! are written. One that can't be compared with the others, such as a map of the same pairs in
//! another order, is `Unsupported`, before any entry is.
//!
//! ```
//! # #[cfg(feature = "alloc")]
//! # {
//! use cbor_static::{ErrorKind, RawEntry, from_slice};
//!
//! #[derive(cbor_static::Encode)]
//! struct Header<'a> {
//!     #[cbor(other)]
//!     unknown: Vec<RawEntry<'a>>,
//! }
//!
//! let refusal = |[first, second]: [&[u8]; 2]| {
//!     let entry = |key| from_slice(key).map(|key| RawEntry { key, value: key });
//!     let header = Header { unknown: vec![entry(first)?, entry(second)?] };
//!     cbor_static::to_slice(&header, &mut [0; 32]).map(|_| ())
//! };
//! assert_eq!(
//!     refusal([b"\x01", b"\x01"]).map_err(|e| (e.kind, e.offset)),
//!     Err((ErrorKind::DuplicateKey, 3))
//! );
//! assert_eq!(
//!     refusal([b"\xa2\x00\x00\x01\x01", b"\xa2\x01\x01\x00\x00"]).map_err(|e| (e.kind, e.offset)),
//!     Err((ErrorKind::Unsupported, 1))
//! );
//! # }
//! ```
//!
//! `Strict` still rejects an unknown entry, and `deny_unknown_fields` beside `other` is a compile
//! error:
//!
//! ```compile_fail
//! #[derive(cbor_static::Cbor)]
//! #[serde(deny_unknown_fields)]
//! struct Header {
//!     id: u8,
//!     #[cbor(other)]
//!     unknown: cbor_static::Skipped,
//! }
//! ```
