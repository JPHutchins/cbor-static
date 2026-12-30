//! Keyed enums: externally tagged or `index` enums whose every variant holds a payload, so a
//! map-form struct can flatten one, or an `Option` of one, taking each variant's key as its own
//! entry.

use proc_macro2::TokenStream;
use quote::quote;

use super::{Placed, Trait};
use crate::model::{Directions, EnumForm, Item, Variant};

/// Each variant an entry, its key and its payload: an `index` enum's positional variant has no
/// payload apart from its key, so it makes the enum not keyed.
fn keyed(form: &EnumForm, variants: &[Variant]) -> bool {
    use crate::model::Payload;

    matches!(form, EnumForm::External | EnumForm::Index)
        && variants.iter().all(|variant| {
            matches!(
                (form, &variant.payload),
                (
                    EnumForm::External,
                    Payload::Newtype(_) | Payload::Struct(_) | Payload::Positional(_)
                ) | (EnumForm::Index, Payload::Newtype(_) | Payload::Struct(_))
            )
        })
}

/// A keyed enum's `Flat` and `Keyed` impls in each direction it derives: one entry per variant.
pub fn flats(
    item: &Item,
    form: &EnumForm,
    variants: &[Variant],
    directions: Directions,
) -> TokenStream {
    use super::{flat, marker_impls};

    if !keyed(form, variants) {
        return TokenStream::new();
    }
    marker_impls(item, directions, |_| {
        [
            (quote!(Flat), flat(variants.len())),
            (quote!(Keyed), TokenStream::new()),
        ]
    })
}

/// A keyed enum's `CHOICE` in the direction `which`: its layout with every entry at the enum's own
/// offset, and each variant's kinds.
pub fn choice(form: &EnumForm, variants: &[Variant], own: &Placed, which: Trait) -> TokenStream {
    use proc_macro2::Literal;

    if !keyed(form, variants) {
        return TokenStream::new();
    }
    let Placed { reference, .. } = own;
    let count = variants.len();
    let indices =
        (0..count).map(|index| Literal::u8_unsuffixed(u8::try_from(index).unwrap_or(u8::MAX)));
    let kind = which.kind();
    let (glue, plain, optional) = match which {
        Trait::Encode => (
            quote!(__p::ChosenEncoding::<Self),
            quote!(ENCODE),
            quote!(OPTIONAL_ENCODE),
        ),
        Trait::Decode => (
            quote!(__p::ChosenDecoding::<'__de, Self),
            quote!(DECODE),
            quote!(OPTIONAL_DECODE),
        ),
    };
    let plains = indices.clone().map(|index| quote!(#glue, #index>::#plain));
    let optionals = indices.map(|index| quote!(#glue, #index>::#optional));
    quote! {
        const CHOICE: ::core::option::Option<__p::Choice<#kind>> = ::core::option::Option::Some({
            ::core::assert!(::core::mem::size_of::<Self>() != 0, "cbor-static: a flattened enum is not zero-sized, since its variants' entries are told apart by its place");
            __p::Choice {
            layout: &const {
                __p::Layout {
                    names: (#reference).names,
                    fields: __p::as_slice(&const { __p::chosen_fields::<#count>(#reference) }),
                }
            },
            variants: &const { [#(#plains),*] },
            optional: &const { [#(#optionals),*] },
            }
        });
    }
}
