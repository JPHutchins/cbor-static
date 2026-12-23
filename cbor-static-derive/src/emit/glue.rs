//! What only a Rust-repr enum itself can do: tell its variant, find its fields, and be made of a
//! variant's shadow.

use proc_macro2::{Literal, TokenStream};
use quote::quote;

use super::enums::index;
use super::shadows::{Shadow, shadowed};
use super::{Params, Trait, codec_generics, derives};
use crate::Directions;
use crate::model::{Field, Item, Mode, Payload, Repr, Variant};

/// The glue a Rust-repr enum's encoding (`EnumGlue`) and decoding (`Assemble`) go through, each with
/// the direction that uses it. A struct variant's fields are asked for by their place in its layout,
/// which in a key order other than declaration order is the sorted one.
pub fn glue(
    item: &Item,
    (variants, shadows): (&[Variant], &[Option<Shadow>]),
    (repr, mode, directions): (Repr, Mode, Directions),
    Params {
        declared,
        named,
        bounds,
        ..
    }: &Params,
) -> TokenStream {
    if repr != Repr::Rust {
        return TokenStream::new();
    }
    let ident = &item.ident;
    let enum_glue = derives(directions, Trait::Encode).then(|| {
        let indices = variants.iter().enumerate().map(|(at, variant)| {
            let at = Literal::u8_unsuffixed(index(at));
            let name = &variant.ident;
            quote!(Self::#name { .. } => #at)
        });
        let pointers = variants
            .iter()
            .enumerate()
            .flat_map(|(at, variant)| pointers(at, variant, mode));
        let codec = codec_generics(item, Trait::Encode);
        let (generics, _, bounds) = codec.split_for_impl();
        quote! {
            #[automatically_derived]
            impl #generics __p::EnumGlue for #ident #named #bounds {
                fn variant_index(&self) -> u8 { match self { #(#indices),* } }
                fn field_ptr(&self, field: u8) -> *const u8 {
                    match (self, field) { #(#pointers,)* _ => ::core::ptr::null() }
                }
            }
        }
    });
    let assembles = variants
        .iter()
        .zip(shadows)
        .enumerate()
        .filter(|_| derives(directions, Trait::Decode))
        .map(|(at, (variant, shadow))| {
            let at = Literal::u8_unsuffixed(index(at));
            let name = &variant.ident;
            let (shadow_ty, build) = match (&variant.payload, shadow) {
                (Payload::Newtype(_), Some(s)) => (s.ty.clone(), quote!(Self::#name(shadow))),
                (Payload::Struct(fields) | Payload::Positional(fields), Some(s)) => {
                    let moves = fields.iter().map(|Field { member, .. }| {
                        let in_shadow = shadowed(member);
                        quote!(#member: shadow.#in_shadow)
                    });
                    (s.ty.clone(), quote!(Self::#name { #(#moves),* }))
                }
                _ => (quote!(()), quote!({ let () = shadow; Self::#name })),
            };
            quote! {
                #[automatically_derived]
                impl #declared __p::Assemble<#at> for #ident #named #bounds {
                    type Shadow = #shadow_ty;
                    fn assemble(shadow: Self::Shadow) -> Self { #build }
                }
            }
        });
    quote!(#enum_glue #(#assembles)*)
}

/// The arms that find `variant`'s fields.
fn pointers(at: usize, variant: &Variant, mode: Mode) -> Vec<TokenStream> {
    let name = &variant.ident;
    let sorted = mode != Mode::Declared && matches!(variant.payload, Payload::Struct(_));
    let v = Literal::u8_unsuffixed(index(at));
    match &variant.payload {
        Payload::Unit => vec![],
        Payload::Newtype(_) => {
            vec![quote!((Self::#name(value), 0) => ::core::ptr::from_ref(value).cast())]
        }
        Payload::Struct(fields) | Payload::Positional(fields) => fields
            .iter()
            .enumerate()
            .map(|(place, Field { member, .. })| {
                let place = Literal::u8_unsuffixed(index(place));
                if sorted {
                    quote!((Self::#name { #member: value, .. }, field) if const { <Self as __d::Described<__p::Encoding, #v>>::SORTED }.get(usize::from(field)) == Some(&#place) => ::core::ptr::from_ref(value).cast())
                } else {
                    quote!((Self::#name { #member: value, .. }, #place) => ::core::ptr::from_ref(value).cast())
                }
            })
            .collect(),
    }
}
