#![forbid(unsafe_code)]
//! The serde attributes the derives honour beyond names and
//! keys. Each is written `#[serde(...)]` or `#[cbor(...)]`. `#[cbor(...)]` wins where both say the
//! same thing, and a serde name or tag is ignored where `#[cbor(...)]` leaves it nothing to name, so
//! that a type can have names for JSON and none in CBOR. A serde attribute that the derives can't
//! read, such as `alias`, is ignored where `#[cbor(...)]` gives the same attribute, or settles what
//! that attribute is about: a name, the names inside, how a field is coded, or when it is left out,
//! and with `#[cbor(skip)]`, all of a field but its `default`. Any other is a compile error.
//! `#[serde(deny_unknown_fields)]` asks nothing of an `array` or a `sequence`, which have no field
//! names that could be unknown:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! #[serde(rename_all = "camelCase", deny_unknown_fields)]
//! #[cbor(array)]
//! struct Reading {
//!     #[serde(rename = "id", alias = "sensor")]
//!     sensor_id: u8,
//! }
//!
//! let mut out = [0; 8];
//! let len = cbor_static::to_slice(&Reading { sensor_id: 7 }, &mut out)?;
//! assert_eq!(&out[..len], b"\x81\x07");
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Names that begin with two underscores are the derives' own: one of the user's, of any kind, may
//! meet theirs.
//!
//! Each family of attributes is a module of its own, which holds no items.

pub mod bounds;
pub mod by_keys;
pub mod bytes;
pub mod defaults;
pub mod max_encoded_len;
pub mod names;
pub mod other;
pub mod positional;
pub mod shapes;
pub mod streaming;
pub mod values;
pub mod with;
