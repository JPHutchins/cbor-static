//! # Positional variants
//!
//! A tuple variant of other than one field, or a struct variant with `#[cbor(array)]`, writes its
//! fields as an array, as a tuple or `array` struct does: the smallest form, for a protocol whose
//! both sides know the schema. In an `index` enum the fields follow the discriminant in the enum's
//! own array:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(index)]
//! enum Command {
//!     Ping,
//!     Set(u32),
//!     Move(i32, i32),
//!     #[cbor(array)]
//!     Jump { x: i32, y: i32 },
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Command::Move(1, -1), &mut out)?;
//! assert_eq!(&out[..len], b"\x83\x02\x01\x20");
//! let len = cbor_static::to_slice(&Command::Jump { x: 1, y: -1 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x83\x03\x01\x20");
//! assert_eq!(cbor_static::from_slice::<Command>(&out[..len])?, Command::Jump { x: 1, y: -1 });
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A one-field tuple variant stays a newtype variant, whose payload is its field; a newtype of an
//! `array` struct is that struct's own array:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! #[cbor(array)]
//! struct Point {
//!     x: i32,
//!     y: i32,
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[cbor(index)]
//! enum Shape {
//!     Dot(Point),
//!     #[cbor(array)]
//!     Mark { at: i32 },
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Shape::Dot(Point { x: 1, y: 2 }), &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x00\x82\x01\x02");
//! let len = cbor_static::to_slice(&Shape::Mark { at: 3 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x01\x03");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Every other representation writes the array as the payload: externally tagged as the name's
//! value, `cbor_tag` inside the tag, adjacently tagged as the content, and untagged alone,
//! dispatched by its initial byte:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! enum External {
//!     Move(i32, i32),
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! enum Tagged {
//!     #[cbor(cbor_tag = 7)]
//!     Move(i32, i32),
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[serde(tag = "t", content = "c")]
//! enum Adjacent {
//!     Move(i32, i32),
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[serde(untagged)]
//! enum Untagged {
//!     Count(u32),
//!     Move(i32, i32),
//! }
//!
//! let mut out = [0u8; 16];
//! let len = cbor_static::to_slice(&External::Move(1, -1), &mut out)?;
//! assert_eq!(&out[..len], b"\xa1\x64Move\x82\x01\x20");
//! let len = cbor_static::to_slice(&Tagged::Move(1, -1), &mut out)?;
//! assert_eq!(&out[..len], b"\xc7\x82\x01\x20");
//! let len = cbor_static::to_slice(&Adjacent::Move(1, -1), &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x61t\x64Move\x61c\x82\x01\x20");
//! let len = cbor_static::to_slice(&Untagged::Move(1, -1), &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x01\x20");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! The two spellings write the same bytes, except when a trailing `Option` is `None`: a tuple
//! variant writes every field, as a tuple struct does, and an `array` variant leaves trailing
//! absent `Option`s off, as an `array` struct does. Decoding accepts both:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[cbor(index)]
//! enum Range {
//!     Tuple(u8, Option<u8>),
//!     #[cbor(array)]
//!     Fields { lo: u8, hi: Option<u8> },
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Range::Tuple(1, None), &mut out)?;
//! assert_eq!(&out[..len], b"\x83\x00\x01\xf6");
//! let len = cbor_static::to_slice(&Range::Fields { lo: 1, hi: None }, &mut out)?;
//! assert_eq!(&out[..len], b"\x82\x01\x01");
//! assert_eq!(cbor_static::from_slice::<Range>(b"\x82\x00\x01")?, Range::Tuple(1, None));
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! An internally tagged enum writes its tag into the payload's map, so its variants are not
//! positional:
//!
//! ```compile_fail
//! #[derive(cbor_static::Cbor)]
//! #[serde(tag = "type")]
//! enum Event {
//!     Move(i32, i32),
//! }
//! ```
//!
//! An `index` enum with a positional variant has no entry per variant, so a map-form struct cannot
//! flatten it:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Cbor)]
//! #[cbor(index)]
//! enum Command {
//!     Move(i32, i32),
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! struct Envelope {
//!     id: u8,
//!     #[serde(flatten)]
//!     command: Command,
//! }
//! ```
