#![forbid(unsafe_code)]
//! The serde attributes the derives honour beyond names and keys (D-08, #13 Q30 and Q31, #14
//! Q34). Each is written `#[serde(...)]` or `#[cbor(...)]`; any other serde attribute is a compile
//! error. Each family of attributes is a module of its own, which holds no items.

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
