//! # `default` and `default = "path"`
//!
//! A field its map or array lacks decodes to `T::default()`, or to what the path returns:
//!
//! ```
//! fn five() -> u32 {
//!     5
//! }
//!
//! #[derive(cbor_static::Decode, Debug, PartialEq)]
//! struct Config {
//!     id: u32,
//!     #[serde(default)]
//!     retries: u8,
//!     #[serde(default = "five")]
//!     timeout: u32,
//! }
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Config>(b"\xa1\x62id\x01", &mut slot)?,
//!     Config { id: 1, retries: 0, timeout: 5 }
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! A field with `default` needs a type that implements `Default`:
//!
//! ```compile_fail,E0277
//! #[derive(cbor_static::Decode)]
//! struct Port(u16);
//!
//! #[derive(cbor_static::Decode)]
//! struct Config {
//!     #[serde(default)]
//!     port: Port,
//! }
//! ```
//!
//! # `skip`
//!
//! A skipped field is never written, and decodes to its default, or with `default = "path"` to
//! what the path returns. Its type needs no codec trait:
//!
//! ```
//! #[derive(Debug, Default, PartialEq)]
//! struct Cache(u32);
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Reading {
//!     id: u32,
//!     #[serde(skip)]
//!     cache: Cache,
//! }
//!
//! let mut out = [0u8; 8];
//! let len = cbor_static::to_slice(&Reading { id: 1, cache: Cache(9) }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa1\x62id\x01");
//!
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Reading>(&out[..len], &mut slot)?,
//!     Reading { id: 1, cache: Cache(0) }
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Beside `#[cbor(skip)]`, `#[serde]` says nothing of the field but its `default`:
//!
//! ```
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! struct Reading {
//!     id: u32,
//!     #[cbor(skip)]
//!     #[serde(alias = "c", with = "hex", skip_serializing_if = "is_old", default = "fresh")]
//!     cache: u32,
//! }
//!
//! fn fresh() -> u32 {
//!     7
//! }
//!
//! assert_eq!(
//!     cbor_static::from_slice::<Reading>(b"\xa1\x62id\x01")?,
//!     Reading { id: 1, cache: 7 }
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
