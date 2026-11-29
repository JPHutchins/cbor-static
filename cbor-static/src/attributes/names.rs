//! # `rename_all`
//!
//! `"snake_case"`, `"camelCase"`, `"PascalCase"` or `"kebab-case"` renames, as serde does, each
//! field of a struct, or each variant of an enum, that has no `rename` of its own:
//!
//! ```
//! #[derive(cbor_static::Cbor)]
//! #[serde(rename_all = "camelCase")]
//! struct Header {
//!     key_ops: u32,
//!     #[serde(rename = "Alg")]
//!     alg_id: i32,
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[serde(rename_all = "snake_case")]
//! enum Command {
//!     ReadAll,
//! }
//!
//! #[derive(cbor_static::Cbor)]
//! #[serde(rename_all = "PascalCase")]
//! struct Params {
//!     base_iv: u32,
//! }
//!
//! #[derive(cbor_static::Cbor, Debug, PartialEq)]
//! #[serde(rename_all = "kebab-case")]
//! enum Mode {
//!     WriteThrough,
//! }
//!
//! let mut out = [0u8; 32];
//! let len = cbor_static::to_slice(&Header { key_ops: 1, alg_id: -7 }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa2\x66keyOps\x01\x63Alg\x26");
//! let len = cbor_static::to_slice(&Command::ReadAll, &mut out)?;
//! assert_eq!(&out[..len], b"\x68read_all");
//! let len = cbor_static::to_slice(&Params { base_iv: 2 }, &mut out)?;
//! assert_eq!(&out[..len], b"\xa1\x66BaseIv\x02");
//! let len = cbor_static::to_slice(&Mode::WriteThrough, &mut out)?;
//! assert_eq!(&out[..len], b"\x6dwrite-through");
//! let mut slot = core::mem::MaybeUninit::uninit();
//! assert_eq!(
//!     *cbor_static::decode_into::<Mode>(&out[..len], &mut slot)?,
//!     Mode::WriteThrough
//! );
//! # Ok::<(), cbor_static::Error>(())
//! ```
