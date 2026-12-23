mod admitted;
mod by_keys;
mod choice;
mod coded;
mod direct;
mod enums;
mod glue;
mod nested;
mod params;
mod shadows;
mod sizes;
mod structs;
mod variants;
mod withs;

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

use crate::Directions;
use crate::model::{Fallback, Field, Item, Key, Mode, Shape, StructForm};
use params::{Params, codec_generics, generic, params};
use withs::{Site, withs};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trait {
    Encode,
    Decode,
}

pub fn item(item: &Item, directions: Directions) -> TokenStream {
    let body = match &item.shape {
        Shape::Struct {
            fields,
            form,
            order,
        } => structs::structure(item, fields, (*form, *order), directions),
        Shape::Unit => structs::transparent(item, None, Mode::Declared, directions),
        Shape::Newtype { field, order } => {
            structs::transparent(item, Some(field.as_ref()), *order, directions)
        }
        Shape::Enum {
            variants,
            repr,
            form,
            offsets,
            order,
        } => enums::enumeration(item, variants, (*repr, *offsets, *order), form, directions),
    };
    let max_encoded_len = sizes::max_encoded_len(item, directions);
    let nests = nested::checked(item, directions);
    quote! {
        #[allow(non_camel_case_types, non_upper_case_globals, dead_code, clippy::all, clippy::pedantic)]
        const _: () = {
            use ::cbor_static::__private as __p;
            use ::cbor_static::__private::description as __d;
            #body
            #max_encoded_len
            #nests
        };
    }
}

/// A codec trait impl's items: `walk` holds the coding the library builds, `facts` and `lead` are
/// `Decode`'s alone, and `extras` are consts only some forms have.
struct Impl {
    walk: TokenStream,
    facts: TokenStream,
    stack: TokenStream,
    lead: TokenStream,
    mode: Mode,
    extras: TokenStream,
}

/// Whether `directions` derives `which`. Each derive expands alone, so an impl of a trait other than
/// the codec traits goes with the one direction that uses it, or `#[derive(Encode, Decode)]` would
/// implement it twice (E0119).
const fn derives(directions: Directions, which: Trait) -> bool {
    matches!(
        (which, directions),
        (Trait::Encode, Directions::Encode | Directions::Both)
            | (Trait::Decode, Directions::Decode | Directions::Both)
    )
}

fn impls(
    item: &Item,
    which: Trait,
    Impl {
        walk,
        facts,
        stack,
        lead,
        mode,
        extras,
    }: &Impl,
) -> TokenStream {
    let ident = &item.ident;
    let Params { named, .. } = params(item);
    let codec = codec_generics(item, which);
    let (generics, _, bounds) = codec.split_for_impl();
    let direct = direct::hooks(item, which);
    let selects = match mode {
        Mode::Declared => None,
        Mode::Bytewise => Some(quote!(BYTEWISE)),
        Mode::LengthFirst => Some(quote!(LENGTH_FIRST)),
    }
    .map(|ops| quote!(const DETERMINISTIC: Option<&'static __p::DeterministicOps> = Some(&__p::#ops);));
    let encoded = quote! {
        const ENCODE: &'static __p::EncKind = #walk.kind;
        type Stack = #stack;
        const MAX_DEPTH: usize = #walk.depth;
        const ORDER: __p::Order = #walk.facts;
        #selects
    };
    let decoded = quote! {
        const DECODE: &'static __p::DecKind = #walk.kind;
        type Stack = #stack;
        const MAX_DEPTH: usize = #walk.depth;
        const NESTED_DECODERS: usize = #facts.nested;
    };
    let sequence = matches!(
        item.shape,
        Shape::Struct {
            form: StructForm::Sequence,
            ..
        }
    );
    match (which, sequence) {
        (Trait::Encode, true) => quote! {
            #[automatically_derived]
            unsafe impl #generics ::cbor_static::SequenceEncode for #ident #named #bounds { #encoded }
            #[automatically_derived]
            unsafe impl #generics __p::EncodeContents for #ident #named #bounds {
                type Root = __p::Sequenced<Self>;
            }
        },
        (Trait::Encode, false) => quote! {
            #[automatically_derived]
            unsafe impl #generics ::cbor_static::Encode for #ident #named #bounds { #encoded #extras #direct }
        },
        (Trait::Decode, true) => quote! {
            #[automatically_derived]
            unsafe impl #generics ::cbor_static::SequenceDecode<'de> for #ident #named #bounds { #decoded }
            #[automatically_derived]
            unsafe impl #generics __p::DecodeContents<'de> for #ident #named #bounds {
                type Root = __p::Sequenced<Self>;
            }
        },
        (Trait::Decode, false) => quote! {
            #[automatically_derived]
            unsafe impl #generics ::cbor_static::Decode<'de> for #ident #named #bounds {
                #decoded
                type OptionStack = __p::Level<Self::Stack>;
                const LEAD: __p::Lead = #lead;
                const CONTIGUOUS: bool = #facts.contiguous;
                const DENIES_UNKNOWN: bool = #facts.denies_unknown;
                #extras #direct
            }
        },
    }
}

fn text_key(name: &str) -> TokenStream {
    quote!(__p::Key::Text(#name))
}

fn key(key: &Key) -> TokenStream {
    match key {
        Key::Text(text) => text_key(text),
        Key::Int(int) => quote!(__p::Key::Int(#int)),
        Key::Label { label, variant } => quote!(__p::Key::Int(#label::#variant as i64)),
        Key::Position | Key::Flattened | Key::Repeated => quote!(__p::Key::None),
        Key::Other => quote!(__p::Key::Other),
        Key::Skipped => quote!(__p::Key::Skipped),
    }
}

/// For each of `owner`'s fields with `default = "path"`, a type whose `MakeDefault` calls the path.
fn makers(owner: &Ident, fields: &[Field], params: &Params) -> TokenStream {
    let Params {
        declared,
        named,
        bounds,
        marker,
    } = params;
    fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| match &field.fallback {
            Fallback::Path(made) => {
                let (name, ty) = (maker(owner, index), &field.ty);
                Some(quote! {
                    pub struct #name #declared #bounds { #marker }
                    impl #declared __p::MakeDefault for #name #named #bounds {
                        type Value = #ty;
                        fn make() -> #ty { #made() }
                    }
                })
            }
            Fallback::Type | Fallback::Default => None,
        })
        .collect()
}

fn maker(owner: &Ident, index: usize) -> Ident {
    format_ident!("__{owner}Default{index}", owner = owner, index = index)
}

/// The types of their own the derive emits for `item`'s `fields`: [`makers`]' and [`withs`].
fn helpers(item: &Item, fields: &[Field], params: &Params, directions: Directions) -> TokenStream {
    [
        makers(&item.ident, fields, params),
        withs(item, &item.ident, fields, directions),
    ]
    .into_iter()
    .collect()
}

fn static_type(item: &Item) -> TokenStream {
    let ident = &item.ident;
    item.lifetime
        .as_ref()
        .map_or_else(|| quote!(#ident), |_| quote!(#ident<'static>))
}

#[cfg(test)]
mod tests;
