//! Derives for `cbor-static`: each emits constant descriptors and, for enums without a
//! primitive `repr`, safe glue. The only `unsafe` in derive output is the `unsafe impl` of the
//! codec traits.

mod check;
mod emit;
mod model;
mod parse;
mod spelling;

use check::check;
use emit::emit;
use model::Directions;
use proc_macro::TokenStream;
use syn::DeriveInput;

#[proc_macro_derive(Encode, attributes(cbor, serde))]
pub fn derive_encode(input: TokenStream) -> TokenStream {
    expand(input, Directions::Encode)
}

#[proc_macro_derive(Decode, attributes(cbor, serde))]
pub fn derive_decode(input: TokenStream) -> TokenStream {
    expand(input, Directions::Decode)
}

#[proc_macro_derive(Cbor, attributes(cbor, serde))]
pub fn derive_cbor(input: TokenStream) -> TokenStream {
    expand(input, Directions::Both)
}

fn expand(input: TokenStream, directions: Directions) -> TokenStream {
    syn::parse(input)
        .and_then(|ast| codec(&ast, directions))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn codec(ast: &DeriveInput, directions: Directions) -> syn::Result<proc_macro2::TokenStream> {
    Ok(emit(&check(parse::item(ast)?)?, directions))
}

#[cfg(test)]
mod refusals;
