//! How an enum's variants are identified on the wire.

use proc_macro2::{Literal, TokenStream};
use quote::quote;

use super::text_key;
use crate::model::{EnumForm, Variant};

/// How the layout identifies each variant. An untagged variant's heads depend on its payload type,
/// so the layout holds a placeholder that only the decoder's own layout fills in.
pub fn variant_keys(form: &EnumForm, variants: &[Variant]) -> Vec<TokenStream> {
    match form {
        EnumForm::Index => discriminants(variants)
            .into_iter()
            .map(|discriminant| quote!(__p::Key::Int(#discriminant)))
            .collect(),
        EnumForm::CborTag => variants
            .iter()
            .filter_map(|variant| variant.cbor_tag)
            .map(|tag| quote!(__p::Key::Tag(#tag)))
            .collect(),
        EnumForm::Untagged { .. } => variants
            .iter()
            .map(|_| quote!(__p::Key::Lead(__p::Lead::NONE)))
            .collect(),
        EnumForm::External | EnumForm::Internal { .. } | EnumForm::Adjacent { .. } => variants
            .iter()
            .map(|variant| text_key(&variant.name))
            .collect(),
    }
}

/// Entries after the variants: the tag and content keys of internally and adjacently tagged enums.
pub fn extras(form: &EnumForm) -> Vec<TokenStream> {
    match form {
        EnumForm::Internal { tag } => vec![text_key(tag)],
        EnumForm::Adjacent { tag, content } => vec![text_key(tag), text_key(content)],
        EnumForm::External | EnumForm::Index | EnumForm::CborTag | EnumForm::Untagged { .. } => {
            vec![]
        }
    }
}

/// Each variant's discriminant as Rust assigns it: the one written, or one more than the one
/// before, starting from 0. Each is the last one written plus a count, so the tokens grow
/// linearly with the variants.
fn discriminants(variants: &[Variant]) -> Vec<TokenStream> {
    variants
        .iter()
        .scan(None, |last: &mut Option<(TokenStream, i64)>, variant| {
            let (base, after) = match (&variant.discriminant, last.take()) {
                (Some(written), _) => (quote!((#written) as i64), 0),
                (None, Some((base, after))) => (base, after + 1),
                (None, None) => (quote!(0), 0),
            };
            let offset = Literal::i64_unsuffixed(after);
            let discriminant = quote!(#base + #offset);
            *last = Some((base, after));
            Some(discriminant)
        })
        .collect()
}
