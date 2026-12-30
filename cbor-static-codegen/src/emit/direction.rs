//! The two directions a type derives, and what each names in the library: its trait, a type's
//! descriptor, and the marker that the library's traits over a direction take.

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};

use crate::model::{Directions, Item};

#[derive(Clone, Copy)]
pub enum Trait {
    Encode,
    Decode,
}

impl Trait {
    pub fn path(self) -> TokenStream {
        match self {
            Self::Encode => quote!(::cbor_static::Encode),
            Self::Decode => quote!(::cbor_static::Decode<'__de>),
        }
    }

    pub fn kind(self) -> TokenStream {
        match self {
            Self::Encode => quote!(__p::EncKind),
            Self::Decode => quote!(__p::DecKind),
        }
    }

    pub fn marker(self) -> TokenStream {
        match self {
            Self::Encode => quote!(__p::Encoding),
            Self::Decode => quote!(__p::Decoding),
        }
    }

    pub fn descriptor(self, ty: &impl ToTokens) -> TokenStream {
        let path = self.path();
        match self {
            Self::Encode => quote!(<#ty as #path>::ENCODE),
            Self::Decode => quote!(<#ty as #path>::DECODE),
        }
    }

    pub fn layout(self, ty: &impl ToTokens) -> TokenStream {
        let (kind, descriptor) = (self.kind(), self.descriptor(ty));
        quote!(#kind::layout(#descriptor))
    }

    pub fn kinds(self, ty: &impl ToTokens) -> TokenStream {
        let (kind, descriptor) = (self.kind(), self.descriptor(ty));
        quote!(#kind::kinds(#descriptor))
    }
}

/// `item`'s impls of the library's traits over a direction, in each that `directions` derives: the
/// name of each trait and its impl's items, given the direction's marker.
pub fn marker_impls<const N: usize>(
    item: &Item,
    directions: Directions,
    impls: impl Fn(&TokenStream) -> [(TokenStream, TokenStream); N],
) -> TokenStream {
    use super::{Params, params};

    let ident = &item.ident;
    let Params {
        declared,
        named,
        bounds,
        ..
    } = params(item);
    each(directions, |which| {
        let marker = which.marker();
        let (names, items): (Vec<_>, Vec<_>) = impls(&marker).into_iter().unzip();
        quote!(#(impl #declared __p::#names<#marker> for #ident #named #bounds { #items })*)
    })
}

pub fn each(directions: Directions, written: impl FnMut(Trait) -> TokenStream) -> TokenStream {
    [Trait::Encode, Trait::Decode]
        .into_iter()
        .filter(|which| derives(directions, *which))
        .map(written)
        .collect()
}

/// Each derive expands alone, so an impl of a trait other than the codec traits goes with the one
/// direction that uses it, or `#[derive(Encode, Decode)]` would implement it twice (E0119).
pub const fn derives(directions: Directions, which: Trait) -> bool {
    matches!(
        (which, directions),
        (Trait::Encode, Directions::Encode | Directions::Both)
            | (Trait::Decode, Directions::Decode | Directions::Both)
    )
}

/// The `Flat` impl's items of a type whose map has the `count` entries its own layout names.
pub fn flat(count: usize) -> TokenStream {
    quote! {
        type Entries<__CborX: ::core::marker::Copy + 'static> = [__CborX; #count];
        type Names = [::core::primitive::u8; <[_]>::len(&__LAYOUT_NAMES)];
    }
}
