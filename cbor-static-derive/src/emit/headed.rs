//! Sequence structs whose omissible `Option`s the next item's head decides: the decode layout holds
//! each field's whole lead, and the derive proves at compile time that no such `Option` can start
//! with an item a later field it could stand in front of also starts with.

use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote};
use syn::{GenericArgument, PathArguments, Type};

use crate::model::Field;

/// The decode layout over `placed`, the struct's fields, with their leads as its names, behind the
/// asserts that each head-decided field dispatches before every field it may precede.
pub fn headed_layout(fields: &[Field], path: &TokenStream, placed: &TokenStream) -> TokenStream {
    let leads: Vec<TokenStream> = fields.iter().map(|field| lead(field, path)).collect();
    let disjoint = fields
        .iter()
        .zip(&leads)
        .enumerate()
        .filter(|(_, (field, _))| field.counted)
        .flat_map(|(at, (field, field_lead))| {
            fields
                .iter()
                .zip(&leads)
                .skip(at + 1)
                .scan(true, |reaches, next| {
                    let reached = *reaches;
                    *reaches = next.0.counted;
                    reached.then_some(next)
                })
                .map(move |(later, later_lead)| {
                    let message = format!(
                        "cbor-static: `{field}` and `{later}` after it can start with the same item, so its head cannot say whether `{field}` is present",
                        field = field.member.to_token_stream(),
                        later = later.member.to_token_stream(),
                    );
                    quote!(assert!(#field_lead.dispatches_before(#later_lead), #message);)
                })
        });
    let count = Literal::usize_unsuffixed(fields.len());
    quote!({
        #(#disjoint)*
        &__p::Layout { names: &const { __p::names::<{ __p::Lead::WIDE_LEN * #count }>(&[#(__p::Key::Wide(#leads)),*]) }, fields: #placed }
    })
}

/// The heads a field's item can start with: a head-decided `Option`'s are its value's.
fn lead(field: &Field, path: &TokenStream) -> TokenStream {
    match (field.with_module.is_some(), field.bytes) {
        (true, _) => quote!(__p::Lead::ANY),
        (false, true) => quote!(__p::Lead::BYTES),
        (false, false) => {
            let ty = if field.counted {
                present(&field.ty)
            } else {
                &field.ty
            };
            quote!(<#ty as #path>::LEAD)
        }
    }
}

/// The `T` of `Option<T>`.
fn present(ty: &Type) -> &Type {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .and_then(|segment| match &segment.arguments {
                PathArguments::AngleBracketed(arguments) => arguments.args.first(),
                PathArguments::None | PathArguments::Parenthesized(_) => None,
            })
            .and_then(|argument| match argument {
                GenericArgument::Type(inner) => Some(inner),
                _ => None,
            })
            .unwrap_or(ty),
        _ => ty,
    }
}
