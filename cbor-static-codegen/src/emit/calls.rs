//! `#[cbor(with = module)]` and `default = "path"`: for each field that names a function of the
//! user's, the item's own impl that calls it, told from the others by the field's place, so that a
//! `Self` in it is the item.

use proc_macro2::{Literal, TokenStream};

use super::Trait;
use crate::model::{Directions, Field, Item, Shape};

/// Whose fields they are: the item's, or those of an enum's variant, by its index.
#[derive(Clone, Copy)]
pub struct Site(pub usize);

impl Site {
    /// The place of field `index` among all of the item's.
    pub fn at(self, index: usize) -> Literal {
        use crate::check::MAX_FIELDS;

        Literal::usize_unsuffixed(self.0 * MAX_FIELDS + index)
    }
}

/// The item's `WithEncode`, `WithDecode` and `MakeDefault` impls, in the directions that use them.
pub fn calls(item: &Item, directions: Directions) -> TokenStream {
    use super::each;

    each(directions, |which| {
        placed(&item.shape)
            .into_iter()
            .map(|(at, field)| call(item, field, &at, which))
            .collect()
    })
}

fn placed(shape: &Shape) -> Vec<(Literal, &Field)> {
    let at = |site: Site| move |(index, field)| (site.at(index), field);
    match shape {
        Shape::Enum { variants, .. } => variants
            .iter()
            .enumerate()
            .flat_map(|(variant, held)| {
                held.payload
                    .fields()
                    .iter()
                    .enumerate()
                    .map(at(Site(variant)))
            })
            .collect(),
        Shape::Struct { .. } | Shape::Newtype { .. } | Shape::Unit => shape
            .fields()
            .into_iter()
            .enumerate()
            .map(at(Site(0)))
            .collect(),
    }
}

fn call(item: &Item, field: &Field, at: &Literal, which: Trait) -> TokenStream {
    use quote::quote;

    use super::params::codec_generics;
    use crate::model::Fallback;

    let (ident, ty) = (&item.ident, &field.ty);
    let codec = codec_generics(item, which);
    let (generics, _, bounds) = codec.split_for_impl();
    let (declared, named, declared_bounds) = item.generics.split_for_impl();
    let with = field.with_module.as_ref().map(|module| match which {
        Trait::Encode => quote! {
            impl #generics __p::WithEncode<#ty, #at> for #ident #named #bounds {
                fn __to_item(
                    __value: &#ty,
                    __writer: &mut ::cbor_static::TokenWriter<'_>,
                ) -> ::core::result::Result<(), ::cbor_static::Error> {
                    #module::encode(__value, __writer)
                }
            }
        },
        Trait::Decode => quote! {
            impl #generics __p::WithDecode<'__de, #ty, #at> for #ident #named #bounds {
                fn __from_item(
                    __tokens: &mut ::cbor_static::Tokens<'__de>,
                ) -> ::core::result::Result<#ty, ::cbor_static::Error> {
                    #module::decode(__tokens)
                }
            }
        },
    });
    let made = match (which, field.fallback()) {
        (Trait::Decode, Fallback::Path(made)) => Some(quote! {
            impl #declared __p::MakeDefault<#ty, #at> for #ident #named #declared_bounds {
                fn __by_path() -> #ty { #made() }
            }
        }),
        (Trait::Encode, _) | (Trait::Decode, Fallback::Type | Fallback::Default) => None,
    };
    quote!(#with #made)
}
