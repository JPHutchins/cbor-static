//! # `streaming`
//!
//! [`crate::from_slice`] and [`crate::to_slice`] read and write some types through code generated
//! for them, instead of the streaming [`crate::Decoder`] and [`crate::Encoder`]: such as an `array`
//! struct, a struct keyed by integers, a tuple, newtype or unit struct, or an `index` enum, if its
//! fields allow it and it has no key order (`deterministic` or `length_first`). A firmware that
//! also streams such a type would link both. `#[cbor(streaming)]` on a struct or enum says that it
//! is used with the streaming `Decoder` and `Encoder`, so its slice calls use the same engine, as
//! do those of every type holding it. The bytes and errors are the same either way.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(array, streaming)]
//! struct Reading {
//!     id: u16,
//!     ok: bool,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Reading { id: 7, ok: true }, &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x07\xf5");
//! assert_eq!(cbor_static::from_slice::<Reading>(&out[..len])?, Reading { id: 7, ok: true });
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! let mut decoder = cbor_static::Decoder::<Reading>::new(&mut slot);
//! for chunk in out[..len].chunks(2) {
//!     decoder.feed(chunk)?;
//! }
//! assert_eq!(*decoder.finish()?, Reading { id: 7, ok: true });
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Without it, the slice calls refuse an input with the same error the engine reports:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug)]
//! #[cbor(array)]
//! struct Reading {
//!     id: u16,
//!     ok: bool,
//! }
//!
//! let cut = b"\x82\x07";
//! let mut slot = core::mem::MaybeUninit::uninit();
//! let engine = cbor_static::decode_into::<Reading>(cut, &mut slot).unwrap_err();
//! let slices = cbor_static::from_slice::<Reading>(cut).unwrap_err();
//! assert_eq!((slices.kind, slices.field, slices.offset), (engine.kind, engine.field, engine.offset));
//! ```
//!
//! It names a whole type, not a field:
//!
//! ```compile_fail
//! #[derive(cbor_static::Cbor)]
//! #[cbor(array)]
//! struct Reading {
//!     #[cbor(streaming)]
//!     id: u16,
//! }
//! ```
