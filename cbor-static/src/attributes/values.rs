//! # `range = a..=b` and `literal = v`
//!
//! `#[cbor(range = a..=b)]` admits only the values in a range, as CDDL's `a..b` does, and
//! `#[cbor(literal = v)]` only one value, as a CDDL rule written as a value does. Encoding or
//! decoding any other value fails with `OutOfRange`. A `range` takes an integer or an
//! [`crate::Int`]; a `literal` takes those, `bool`, [`crate::Simple`], `&str` and `&[u8]`. Either
//! takes an `Option` of one, which admits `None`, and either applies to a positional field too,
//! such as a newtype's.
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Query<'a> {
//!     #[cbor(literal = "mode")]
//!     query: &'a str,
//!     #[cbor(range = -24..=23)]
//!     id: i64,
//! }
//!
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&Query { query: "mode", id: -24 }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x65query\x64mode\x62id\x37");
//! assert_eq!(
//!     cbor_static::to_slice(&Query { query: "mode", id: 24 }, &mut out).map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::OutOfRange)
//! );
//! assert_eq!(
//!     cbor_static::from_slice::<Query>(b"\xa2\x65query\x63all\x62id\x00").map_err(|e| e.kind),
//!     Err(cbor_static::ErrorKind::OutOfRange)
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A `range` over a type with no order to range over does not compile:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Cbor)]
//! struct Name<'a> {
//!     #[cbor(range = "a"..="z")]
//!     name: &'a str,
//! }
//! ```
//!
//! Nor does a `range` that holds no value, when its end is written and one of its bounds is an
//! integer or byte literal, the other a literal or a constant's name:
//!
//! ```compile_fail,E0080
//! const LAST: u8 = 4;
//!
//! #[derive(cbor_static::Cbor)]
//! struct Mode {
//!     #[cbor(range = 9..=LAST)]
//!     mode: u8,
//! }
//! ```
//!
//! Nor does a literal of another type than the field's:
//!
//! ```compile_fail,E0308
//! #[derive(cbor_static::Cbor)]
//! struct Flag {
//!     #[cbor(literal = "true")]
//!     flag: bool,
//! }
//! ```
