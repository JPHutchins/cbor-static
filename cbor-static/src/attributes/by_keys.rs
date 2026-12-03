#![forbid(unsafe_code)]
//! # `by_keys`
//!
//! `#[cbor(by_keys)]` on a `#[serde(untagged)]` enum tells apart variants that are maps by the keys
//! a map holds. The decoder scans the map's keys in the input it holds, then the first map
//! variant that names every key present and holds each key it requires decodes the whole map. A
//! variant without `deny_unknown_fields`, or with an `other` field, names every key. A key is
//! required when its field has no default. An error in a value is that variant's, and a map no
//! variant fits is `TypeMismatch`. Any other item takes its variant by its first byte, as in any
//! untagged enum.
//!
//! ```
//! # use cbor_static::Cbor;
//! #[derive(Cbor, Debug, PartialEq)]
//! #[serde(deny_unknown_fields)]
//! struct Full {
//!     id: u8,
//!     runtime: u32,
//! }
//!
//! #[derive(Cbor, Debug, PartialEq)]
//! #[serde(deny_unknown_fields)]
//! struct Brief {
//!     id: u8,
//!     #[serde(skip_serializing_if = "Option::is_none")]
//!     runtime: Option<u32>,
//! }
//!
//! #[derive(Cbor, Debug, PartialEq)]
//! #[serde(untagged)]
//! #[cbor(by_keys)]
//! enum Task {
//!     Full(Full),
//!     Brief(Brief),
//! }
//!
//! assert_eq!(
//!     cbor_static::from_slice::<Task>(b"\xa2\x62id\x01\x67runtime\x05")?,
//!     Task::Full(Full { id: 1, runtime: 5 })
//! );
//! assert_eq!(
//!     cbor_static::from_slice::<Task>(b"\xa1\x62id\x01")?,
//!     Task::Brief(Brief { id: 1, runtime: None })
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
//!
//! Encoding refuses a value that an earlier variant would decode, before writing anything:
//!
//! ```
//! # use cbor_static::{Cbor, ErrorKind};
//! # #[derive(Cbor)]
//! # #[serde(deny_unknown_fields)]
//! # struct Full { id: u8, runtime: u32 }
//! # #[derive(Cbor)]
//! # #[serde(deny_unknown_fields)]
//! # struct Brief { id: u8, #[serde(skip_serializing_if = "Option::is_none")] runtime: Option<u32> }
//! # #[derive(Cbor)]
//! # #[serde(untagged)]
//! # #[cbor(by_keys)]
//! # enum Task { Full(Full), Brief(Brief) }
//! let mut out = [0u8; 16];
//! assert_eq!(
//!     cbor_static::to_slice(&Task::Brief(Brief { id: 1, runtime: Some(5) }), &mut out)
//!         .map_err(|e| e.kind),
//!     Err(ErrorKind::OutOfRange)
//! );
//! ```
//!
//! A variant that an earlier one accepts every key set of is never decoded, which is a compile
//! error:
//!
//! ```compile_fail,E0080
//! # use cbor_static::Cbor;
//! # #[derive(Cbor)]
//! # #[serde(deny_unknown_fields)]
//! # struct Full { id: u8, runtime: u32 }
//! # #[derive(Cbor)]
//! # #[serde(deny_unknown_fields)]
//! # struct Brief { id: u8, runtime: Option<u32> }
//! #[derive(Cbor)]
//! #[serde(untagged)]
//! #[cbor(by_keys)]
//! enum Task {
//!     Brief(Brief),
//!     Full(Full),
//! }
//!
//! let _ = cbor_static::from_slice::<Task>(b"\xa0");
//! ```
//!
//! The scan needs the whole map in one chunk, so the enum's decoding needs contiguous input:
//!
//! ```compile_fail,E0080
//! # use cbor_static::Cbor;
//! # #[derive(Cbor)]
//! # #[serde(deny_unknown_fields)]
//! # struct Full { id: u8, runtime: u32 }
//! # #[derive(Cbor)]
//! # #[serde(deny_unknown_fields)]
//! # struct Brief { id: u8, runtime: Option<u32> }
//! # #[derive(Cbor)]
//! # #[serde(untagged)]
//! # #[cbor(by_keys)]
//! # enum Task { Full(Full), Brief(Brief) }
//! cbor_static::__private::resumable::<Task>();
//! ```
