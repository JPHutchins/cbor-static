//! `#[cbor(by_keys)]` untagged enums, whose encoder reads its decoder.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{EnumForm, Item, Shape};

/// The `'static` self whose decoder an encoding reads: each lifetime `'static`, each type and
/// const parameter itself.
pub fn decoder(item: &Item) -> TokenStream {
    use syn::{ConstParam, GenericParam, TypeParam};

    let ident = &item.ident;
    let arguments = item.generics.params.iter().map(|param| match param {
        GenericParam::Lifetime(_) => quote!('static),
        GenericParam::Type(TypeParam { ident, .. })
        | GenericParam::Const(ConstParam { ident, .. }) => quote!(#ident),
    });
    quote!(#ident<#(#arguments),*>)
}

/// Whether `item` is a `by_keys` enum, whose encoding reads its decoder, so that its `Encode` impl
/// bounds each type parameter by `Decode<'static>` too.
pub fn reads_decoder(item: &Item) -> bool {
    matches!(
        item.shape,
        Shape::Enum {
            form: EnumForm::Untagged { by_keys: true },
            ..
        }
    )
}
