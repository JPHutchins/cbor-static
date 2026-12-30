//! `Decode::CONTIGUOUS`, from an item's form and the fields it decodes.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{Field, Shape};

pub fn contiguous(shape: &Shape) -> TokenStream {
    use crate::model::EnumForm;

    if let Shape::Enum {
        form:
            EnumForm::Internal { .. } | EnumForm::Adjacent { .. } | EnumForm::Untagged { by_keys: true },
        ..
    } = shape
    {
        return quote!(true);
    }
    let decoded = shape.fields().into_iter().filter_map(field);
    quote!(false #(|| #decoded)*)
}

/// A field's own: none for a `skip`ped field, which is not decoded, or a byte string, which is
/// copied; a `with` field's module reads its item whole.
fn field(field: &Field) -> Option<TokenStream> {
    use crate::model::Key;

    let ty = &field.ty;
    match (&field.key, field.bytes) {
        _ if field.with_module.is_some() => Some(quote!(true)),
        (Key::Skipped, _) | (_, true) => None,
        (Key::Other, false) => Some(quote!(<#ty as __p::Other>::CONTIGUOUS)),
        (
            Key::Text(_)
            | Key::Int(_)
            | Key::Label { .. }
            | Key::Position
            | Key::Flattened
            | Key::Repeated,
            false,
        ) => Some(quote!(<#ty as ::cbor_static::Decode<'__de>>::CONTIGUOUS)),
    }
}
