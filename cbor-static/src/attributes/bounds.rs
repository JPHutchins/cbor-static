//! # `max_len = N`
//!
//! `#[cbor(max_len = N)]` bounds a field's `len()`: bytes for `&str`, `&[u8]` and a `String`,
//! elements for a `Vec`, entries for `BTreeMap` and `LinearMap`, alloc's and heapless's alike, and an `Option` of
//! any of them when it is `Some` (#5 Q15). Encoding a longer value fails with `LimitExceeded`, and so does
//! decoding one: a definite length at its head, before any copy, and an indefinite one at the
//! chunk or element that would pass `N`. A borrowed `&str` or `&[u8]` copies nothing and is
//! checked once its payload is in one chunk, so a truncated one is `UnexpectedEnd`, and one split
//! across chunks `NeedContiguous` (D-16).
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Name<'a> {
//!     #[cbor(max_len = 4)]
//!     name: &'a str,
//! }
//!
//! assert_eq!(
//!     cbor_static::to_slice(&Name { name: "probe" }, &mut [0u8; 16]).map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::LimitExceeded)
//! );
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     cbor_static::decode_into::<Name>(b"\xa1\x64name\x65probe", &mut slot).map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::LimitExceeded)
//! );
//! assert_eq!(
//!     *cbor_static::decode_into::<Name>(b"\xa1\x64name\x64prob", &mut slot)?,
//!     Name { name: "prob" }
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A type whose length is fixed, such as `[T; N]`, or that it does not bound yet, such as
//! [`crate::Chunks`], [`crate::ArrayRef`] and [`crate::MapRef`], takes none:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Cbor)]
//! struct Key {
//!     #[cbor(max_len = 2)]
//!     id: [u8; 4],
//! }
//!
//! let _ = cbor_static::to_slice(&Key { id: [0; 4] }, &mut [0u8; 16]);
//! ```
//!
//! With a limit of its own, such as heapless `String<N>`'s, the smaller one applies, and a
//! `max_len` above it does not compile.
