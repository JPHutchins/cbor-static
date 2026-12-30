//! The type that a codec's impl names as its stack: a struct of its own, so that only its private
//! field names the types of the item's fields, which may be private where the item is not.

use proc_macro2::TokenStream;

use super::Trait;
use crate::model::Item;

/// The struct laid out as `stack` in the direction `which`, and its name with the parameters of
/// `item`'s impl.
pub fn named(item: &Item, which: Trait, stack: &TokenStream) -> (TokenStream, TokenStream) {
    use quote::quote;

    use super::params::codec_generics;

    let ident = &item.ident;
    let (_, own, _) = item.generics.split_for_impl();
    let generics = codec_generics(item, which);
    let (declared, named, bounds) = generics.split_for_impl();
    let (name, input) = match which {
        Trait::Encode => (quote!(__EncodeStack), quote!(())),
        Trait::Decode => (quote!(__DecodeStack), quote!(&'__de ())),
    };
    (
        quote! {
            #[repr(C)]
            pub struct #name #declared #bounds {
                __stack: #stack,
                __marker: ::core::marker::PhantomData<fn() -> (#input, #ident #own)>,
            }
        },
        quote!(#name #named),
    )
}
