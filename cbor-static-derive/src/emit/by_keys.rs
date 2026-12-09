//! `#[cbor(by_keys)]` untagged enums, whose map variants a decoder tells apart by the keys a map
//! holds.

use proc_macro2::TokenStream;
use quote::quote;

use super::claims::Encoded;
use super::forms::{Walked, variant_lead};
use crate::model::{EnumForm, Item, Payload, Shape, StructForm, Unknown, Variant};

/// `Decode::DENIES_UNKNOWN` for a map-form struct that rejects the keys it does not name, and for
/// a newtype or `transparent` struct, its field's, whose decoder it is.
pub fn denies(shape: &Shape) -> Option<TokenStream> {
    match shape {
        Shape::Struct {
            form: StructForm::Map {
                unknown: Unknown::Deny,
            },
            ..
        } => Some(quote!(
            const DENIES_UNKNOWN: bool = true;
        )),
        Shape::Newtype { field, .. } if field.with_module.is_none() && !field.bytes => {
            let ty = &field.ty;
            Some(quote!(
                const DENIES_UNKNOWN: bool = <#ty as ::cbor_static::Decode<'de>>::DENIES_UNKNOWN;
            ))
        }
        Shape::Struct { .. } | Shape::Newtype { .. } | Shape::Unit | Shape::Enum { .. } => None,
    }
}

/// The ops and layout a `by_keys` enum's decoder walks: an untagged enum's leads, then what each
/// variant's map accepts, behind asserts that its variants share no lead save two map variants,
/// that it has two map variants or more, and that a decoder reaches each one.
pub fn walk(
    variants: &[Variant],
    payloads: &[TokenStream],
    path: &TokenStream,
    fields: &TokenStream,
) -> Walked {
    let leads: Vec<TokenStream> = variants
        .iter()
        .map(|variant| variant_lead(variant, path))
        .collect();
    let keys: Vec<TokenStream> = variants
        .iter()
        .zip(payloads)
        .zip(&leads)
        .map(|((variant, payload), lead)| map_keys(variant, payload, lead, path))
        .collect();
    let disjoint = pairs(variants).map(|((a, a_at), (b, b_at))| {
        let (a_lead, b_lead) = (&leads[a_at], &leads[b_at]);
        let message = format!(
            "cbor-static: untagged variants `{a}` and `{b}` can start with the same item",
            a = a.ident,
            b = b.ident
        );
        quote!(assert!(#a_lead.dispatches_before(#b_lead) || (__keyed[#a_at].0.keyed() && __keyed[#b_at].0.keyed()), #message);)
    });
    let reached = pairs(variants).map(|((a, a_at), (b, b_at))| {
        let message = format!(
            "cbor-static: `by_keys` variant `{a}` accepts every key set `{b}` does, so a decoder never reaches `{b}`",
            a = a.ident,
            b = b.ident
        );
        quote!(assert!(!__p::shadows(__keyed[#a_at], __keyed[#b_at]), #message);)
    });
    let unchosen = variants.iter().enumerate().map(|(at, variant)| {
        let message = format!(
            "cbor-static: `by_keys` variant `{v}`'s payload flattens a keyed enum, whose keys are one of a group",
            v = variant.ident
        );
        quote!(assert!(!__p::holds_chosen(__keyed[#at]), #message);)
    });
    let count = variants.len();
    let lead_names =
        quote!(__p::names::<{ __p::Narrow::ENCODED_LEN * #count }>(&[#(__p::Key::Lead(#leads)),*]));
    let wide_names =
        quote!(__p::names::<{ __p::Lead::WIDE_LEN * #count }>(&[#(__p::Key::Wide(#leads)),*]));
    Walked {
        prelude: quote! {
            let __keyed = [#((#keys, #payloads)),*];
            #(#disjoint)*
            assert!(__p::map_variants(&__keyed) >= 2, "cbor-static: `by_keys` tells apart two map variants or more");
            #(#reached)*
            #(#unchosen)*
            let __narrow = __p::Lead::narrow_enough(&[#(#leads),*]);
        },
        ops: quote!(if __narrow {
            &__p::DECODE_UNTAGGED_KEYS
        } else {
            &__p::DECODE_UNTAGGED_KEYS_TAGS
        }),
        layout: quote!(if __narrow {
            &__p::Layout { names: &const { __p::keyed_names::<{ (__p::Narrow::ENCODED_LEN + 1) * #count }>(&#lead_names, &[#(#keys),*]) }, fields: #fields }
        } else {
            &__p::Layout { names: &const { __p::keyed_names::<{ (__p::Lead::WIDE_LEN + 1) * #count }>(&#wide_names, &[#(#keys),*]) }, fields: #fields }
        }),
    }
}

/// What a variant's map accepts: an inline struct's keys and any other, a newtype's as its payload
/// type says, and a unit or positional variant's none.
fn map_keys(
    variant: &Variant,
    payload: &TokenStream,
    lead: &TokenStream,
    path: &TokenStream,
) -> TokenStream {
    match &variant.payload {
        Payload::Unit | Payload::Positional(_) => quote!(__p::MapKeys::Unkeyed),
        Payload::Struct(_) => quote!(__p::MapKeys::Open),
        Payload::Newtype(field) if field.with_module.is_some() || field.bytes => {
            quote!(__p::MapKeys::Unkeyed)
        }
        Payload::Newtype(field) => {
            let ty = &field.ty;
            quote!(__p::map_keys(#payload, #lead, <#ty as #path>::DENIES_UNKNOWN))
        }
    }
}

/// Each pair of `variants`, the earlier first, with their places.
fn pairs(variants: &[Variant]) -> impl Iterator<Item = ((&Variant, usize), (&Variant, usize))> {
    variants.iter().enumerate().flat_map(move |(a_at, a)| {
        variants
            .iter()
            .enumerate()
            .skip(a_at + 1)
            .map(move |(b_at, b)| ((a, a_at), (b, b_at)))
    })
}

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

/// A `by_keys` enum's encode ops: an untagged enum's, refusing a map whose keys a variant before
/// its own accepts, as `decoder`'s layout says, narrow or wide. No variant takes the tag numbers
/// an `AnyTag` would, whose encoding the leads alone could refuse.
pub fn encoded(
    variants: &[Variant],
    decoder: &TokenStream,
    (_, layout): (&TokenStream, &TokenStream),
) -> Encoded {
    let leads: Vec<TokenStream> = variants
        .iter()
        .map(|variant| variant_lead(variant, &quote!(::cbor_static::Decode<'static>)))
        .collect();
    Encoded {
        prelude: quote! {
            assert!(!(false #(|| #leads.holds_other_tags())*), "cbor-static: a `by_keys` enum's variants hold no `AnyTag`");
            let __narrow = __p::Lead::narrow_enough(&[#(#leads),*]);
        },
        ops: quote!(if __narrow {
            &__p::KeysEncoding::<#decoder, true>::OPS
        } else {
            &__p::KeysEncoding::<#decoder, false>::OPS
        }),
        layout: layout.clone(),
    }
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
