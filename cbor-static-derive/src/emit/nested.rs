//! The assert that reads `Decode::NESTED_DECODERS`.

use proc_macro2::TokenStream;
use quote::quote;

use crate::Directions;
use crate::model::{Item, Shape};

/// The assert that evaluates a decoded, non-generic item's count where it is defined, so that one
/// that holds itself through a raw view does not compile; a generic one's is evaluated where it is
/// decoded.
pub fn checked(item: &Item, directions: Directions) -> Option<TokenStream> {
    use super::params::generic;
    use super::static_type;
    use crate::model::StructForm;

    (matches!(directions, Directions::Decode | Directions::Both) && !generic(item)).then(|| {
        let ty = static_type(item);
        let decode = if let Shape::Struct {
            form: StructForm::Sequence,
            ..
        } = item.shape
        {
            quote!(::cbor_static::SequenceDecode<'static>)
        } else {
            quote!(::cbor_static::Decode<'static>)
        };
        let message = format!(
            "cbor-static: `{ident}` nests more decoders than a stack holds frames",
            ident = item.ident
        );
        quote!(
            const _: () = ::core::assert!(
                __p::nests_within(<#ty as #decode>::NESTED_DECODERS),
                #message
            );
        )
    })
}
