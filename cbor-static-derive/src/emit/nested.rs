//! `Decode::NESTED_DECODERS`, the deepest of the fields it decodes, and the assert that reads it.

use proc_macro2::TokenStream;
use quote::quote;

use crate::Directions;
use crate::model::{Field, Item, Shape};

pub fn nested(shape: &Shape) -> TokenStream {
    use crate::model::Payload;

    match shape {
        Shape::Enum { variants, .. } => {
            deepest(variants.iter().flat_map(|variant| match &variant.payload {
                Payload::Unit => &[],
                Payload::Newtype(field) => core::slice::from_ref(field.as_ref()),
                Payload::Struct(fields) | Payload::Positional(fields) => fields.as_slice(),
            }))
        }
        Shape::Struct { fields, .. } => deepest(fields.iter()),
        Shape::Newtype { field, .. } => deepest(core::iter::once(field.as_ref())),
        Shape::Unit => deepest(core::iter::empty()),
    }
}

/// The assert that evaluates a decoded, non-generic item's count where it is defined, so that one
/// that holds itself through a raw view does not compile; a generic one's is evaluated where it is
/// decoded.
pub fn checked(item: &Item, directions: Directions) -> Option<TokenStream> {
    use super::params::generic;
    use super::static_type;
    use crate::model::StructForm;

    (matches!(directions, Directions::Decode | Directions::Both) && !generic(item)).then(|| {
        let ty = static_type(item);
        let decode = if let Shape::Struct {
            form: StructForm::Sequence,
            ..
        } = item.shape
        {
            quote!(::cbor_static::SequenceDecode<'static>)
        } else {
            quote!(::cbor_static::Decode<'static>)
        };
        let message = format!(
            "cbor-static: `{ident}` nests more decoders than a stack holds frames",
            ident = item.ident
        );
        quote!(
            const _: () = ::core::assert!(
                __p::nests_within(<#ty as #decode>::NESTED_DECODERS),
                #message
            );
        )
    })
}

fn deepest<'a>(fields: impl Iterator<Item = &'a Field>) -> TokenStream {
    fields.filter_map(field).fold(
        quote!(0),
        |deepest, nested| quote!(__p::deeper(#deepest, #nested)),
    )
}

/// A field's own: none for a `skip`ped field, which is not decoded, a byte string, which is
/// copied, captured entries, which stay raw, or a `with` field, whose module reads its item whole.
fn field(field: &Field) -> Option<TokenStream> {
    use crate::model::Key;

    let ty = &field.ty;
    match (&field.key, field.bytes) {
        _ if field.with_module.is_some() => None,
        (Key::Skipped | Key::Other, _) | (_, true) => None,
        (
            Key::Text(_)
            | Key::Int(_)
            | Key::Label { .. }
            | Key::Position
            | Key::Flattened
            | Key::Repeated,
            false,
        ) => Some(quote!(<#ty as ::cbor_static::Decode<'de>>::NESTED_DECODERS)),
    }
}
