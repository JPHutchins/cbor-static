//! What `cbor-static`'s derives know of a type, and the code that they write for it, for a front
//! end that reads something other than Rust. It describes a type as an [`Item`],
//! [`check`](fn@check) refuses one that has no codec, and [`emit`](fn@emit) writes the codec of the
//! rest.
//!
//! `struct Reading { id: u32, note: Option<u8> }`, whose `note` is left out when it is `None`:
//!
//! ```
//! use cbor_static_codegen::{
//!     Directions, Field, Item, Key, Mode, Shape, StructForm, Unknown, check, emit,
//! };
//! use proc_macro2::Span;
//! use syn::{Generics, Member, Type, parse_quote};
//!
//! let field = |member: Member, ty: Type, key: &str| {
//!     Field::plain(member, Span::call_site(), ty, Key::Text(key.to_owned()))
//! };
//! let reading = check(Item {
//!     ident: parse_quote!(Reading),
//!     generics: Generics::default(),
//!     shape: Shape::Struct {
//!         fields: vec![
//!             field(parse_quote!(id), parse_quote!(u32), "id"),
//!             Field {
//!                 skip_if_none: true,
//!                 ..field(parse_quote!(note), parse_quote!(Option<u8>), "note")
//!             },
//!         ]
//!         .into(),
//!         form: StructForm::Map {
//!             unknown: Unknown::Skip,
//!         },
//!         order: Mode::Declared,
//!         labels: None,
//!     },
//!     max_encoded_len: false,
//!     streaming: false,
//! })?;
//! let codec = emit(&reading, Directions::Encode).to_string();
//! assert!(codec.contains("impl :: cbor_static :: Encode for Reading"));
//! # Ok::<(), syn::Error>(())
//! ```

mod check;
mod emit;
mod model;
mod spelling;

pub use check::{Checked, check};
pub use emit::emit;
pub use model::{
    Bound, Directions, EnumForm, Fallback, Field, Fields, Item, Key, Len, Mode, Offsets, Payload,
    Repr, Shape, StructForm, Unknown, Variant,
};

/// What the derives' parser shares with the checks and the emitters.
#[doc(hidden)]
pub mod __private {
    pub use crate::check::{TAKES_A_RANGE, alone, clash};
    pub use crate::spelling::{is_named, ungrouped, ungrouped_type};
}
