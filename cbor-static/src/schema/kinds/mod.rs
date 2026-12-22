#![deny(unsafe_code)]
//! The descriptors themselves: one variant per form a type's values take on the wire.

mod decode;
mod encode;

#[cfg(any(feature = "heapless", feature = "alloc"))]
pub use decode::MapGlue;
pub use decode::{DecKind, DecVariant, Payload};
pub use encode::EncKind;
