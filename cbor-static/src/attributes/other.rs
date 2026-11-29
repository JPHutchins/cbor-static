//! # `other`
//!
//! `#[cbor(other)]` on one field of a map-form struct, a flattened struct's included, takes the
//! entries no field claims (R-128): [`crate::Skipped`] counts them, and with feature `alloc` or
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
