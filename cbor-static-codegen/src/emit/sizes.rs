//! `#[cbor(max_encoded_len)]`: the item's `MaxEncodedLen`, summed in const evaluation from
//! its fields' own bounds, its keys and its heads. An unbounded field fails to compile (E0277) at
//! the field's type.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::spanned::Spanned as _;

use super::Trait;
use crate::model::{Directions, EnumForm, Field, Item, Key, Variant};

pub fn max_encoded_len(item: &Item, directions: Directions) -> TokenStream {
    use super::params::bounded;
    use super::{derives, forms};
    use crate::model::{Shape, StructForm};

    if !(item.max_encoded_len && derives(directions, Trait::Encode)) {
        return TokenStream::new();
    }
    let len = match &item.shape {
        Shape::Struct {
            fields,
            form: StructForm::Map { .. },
            ..
        } => map(fields, &[]),
        Shape::Struct {
            fields,
            form: StructForm::Array,
            ..
        } => array(fields),
        Shape::Struct {
            fields,
            form: StructForm::Sequence,
            ..
        } => {
            let (_, items) = elements(fields);
            quote!(0 #(+ #items)*)
        }
        Shape::Unit => null(),
        Shape::Newtype { field, .. } => value(field),
        Shape::Enum {
            variants,
            repr,
            form,
            ..
        } => variants
            .iter()
            .zip(forms::variant_keys(form, (variants, *repr)))
            .map(|(variant, name)| variant_len(form, variant, &quote!(__p::key_len(&#name))))
            .reduce(|largest, len| quote!(__p::larger(#largest, #len)))
            .unwrap_or_else(null),
    };
    let ident = &item.ident;
    let generics = bounded(
        item,
        &quote!(::cbor_static::MaxEncodedLen + ::cbor_static::Encode),
        None,
    );
    let (generics, named, bounds) = generics.split_for_impl();
    quote! {
        #[automatically_derived]
        impl #generics ::cbor_static::MaxEncodedLen for #ident #named #bounds {
            const MAX_ENCODED_LEN: ::core::primitive::usize = #len;
        }
    }
}

/// A variant's longest encoding under `form`, whose encoded identifier is `name`.
fn variant_len(form: &EnumForm, variant: &Variant, name: &TokenStream) -> TokenStream {
    use crate::model::Payload;

    let payload = match (form, &variant.payload) {
        (EnumForm::Index, Payload::Positional(fields)) => {
            let (counts, written) = elements(fields);
            return quote!(__p::head_len((1 #(+ #counts)*) as ::core::primitive::u64) + #name #(+ #written)*);
        }
        (_, Payload::Unit) => None,
        (_, Payload::Newtype(field)) => Some(value(field)),
        (_, Payload::Struct(fields)) => Some(map(fields, &[])),
        (_, Payload::Positional(fields)) => Some(array(fields)),
    };
    match (form, payload) {
        (EnumForm::External | EnumForm::Index | EnumForm::CborTag, None) => name.clone(),
        (EnumForm::External | EnumForm::Index, Some(payload)) => {
            quote!(__p::head_len(1) + #name + #payload)
        }
        (EnumForm::CborTag, Some(payload)) => quote!(#name + #payload),
        (EnumForm::Untagged { .. }, None) => null(),
        (EnumForm::Untagged { .. }, Some(payload)) => payload,
        (EnumForm::Adjacent { tag, content }, payload) => {
            let tagged = quote!(__p::key_len(&__p::Key::Text(#tag)) + #name);
            payload.map_or_else(
                || quote!(__p::head_len(1) + #tagged),
                |payload| {
                    quote!(__p::head_len(2) + #tagged + __p::key_len(&__p::Key::Text(#content)) + #payload)
                },
            )
        }
        (EnumForm::Internal { tag }, _) => {
            let tagged = quote!(__p::key_len(&__p::Key::Text(#tag)) + #name);
            match &variant.payload {
                Payload::Unit => quote!(__p::head_len(1) + #tagged),
                Payload::Struct(fields) => map(fields, &[tagged]),
                Payload::Positional(_) => {
                    quote!(::core::compile_error!(
                        "cbor-static: internally tagged positional variant"
                    ))
                }
                Payload::Newtype(field) => {
                    let ty = &field.ty;
                    let (count, entries) = flattened(&quote!(#ty), field);
                    quote!(__p::head_len((1 + #count) as ::core::primitive::u64) + #tagged + #entries)
                }
            }
        }
    }
}

/// A map of `fields`' entries after `leading` ones, each given as its encoded key and value
/// together.
fn map(fields: &[Field], leading: &[TokenStream]) -> TokenStream {
    let (counts, entries): (Vec<_>, Vec<_>) = fields.iter().filter_map(entry).unzip();
    let count = leading.len();
    quote!(__p::head_len((#count #(+ #counts)*) as ::core::primitive::u64) #(+ #leading)* #(+ #entries)*)
}

/// A field's entries in its struct's map: how many, and their longest encoding.
fn entry(field: &Field) -> Option<(TokenStream, TokenStream)> {
    use super::key;

    let ty = &field.ty;
    match &field.key {
        Key::Skipped | Key::Position | Key::Repeated => None,
        Key::Other => Some((quote!(0), bound(&quote!(#ty), field))),
        Key::Flattened => Some(flattened(&quote!(#ty), field)),
        named @ (Key::Text(_) | Key::Int(_) | Key::Label { .. }) => {
            let key = key(named);
            let value = value(field);
            Some((quote!(1), quote!(__p::key_len(&#key) + #value)))
        }
    }
}

/// A map-form type's entries joined to another map: as many as its kinds, or one of a keyed enum's
/// variants, and its bound but for its own head, which is at least one byte.
fn flattened(ty: &TokenStream, field: &Field) -> (TokenStream, TokenStream) {
    let (own, kinds) = (bound(ty, field), Trait::Encode.kinds(ty));
    (
        quote!(__p::Choice::entries(<#ty as ::cbor_static::Encode>::CHOICE, #kinds.len())),
        quote!((#own - 1)),
    )
}

/// An array of `fields`' elements, each flattened field's in its place.
fn array(fields: &[Field]) -> TokenStream {
    let (counts, written) = elements(fields);
    quote!(__p::head_len((0 #(+ #counts)*) as ::core::primitive::u64) #(+ #written)*)
}

/// How many elements each written field of `fields` takes, and their longest encoding.
fn elements(fields: &[Field]) -> (Vec<TokenStream>, Vec<TokenStream>) {
    fields
        .iter()
        .filter(|field| !matches!(field.key, Key::Skipped))
        .map(|field| match field.key {
            Key::Flattened => {
                let ty = &field.ty;
                flattened(&quote!(#ty), field)
            }
            Key::Text(_)
            | Key::Int(_)
            | Key::Label { .. }
            | Key::Position
            | Key::Repeated
            | Key::Skipped
            | Key::Other => (quote!(1), value(field)),
        })
        .unzip()
}

fn null() -> TokenStream {
    quote!(<() as ::cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN)
}

/// The longest encoding of a field's value: its type's bound, or under `bytes` or `max_len`, that
/// of the string or container they bound; `min_len`, `range` and `literal` leave it the type's. A
/// `with` field's module may write anything, so it has none.
fn value(field: &Field) -> TokenStream {
    use quote::ToTokens as _;

    use crate::model::{Bound, Len};

    let ty = &field.ty;
    match (field.bytes, &field.bound) {
        _ if field.with_module.is_some() => {
            let message = format!(
                "cbor-static: `{member}` is written `with` a module, so it has no maximum encoded \
                 length",
                member = field.member.to_token_stream()
            );
            quote_spanned!(field.ty.span()=> ::core::compile_error!(#message))
        }
        (true, Some(Bound::Len(Len::AtMost(max_len) | Len::Between(_, max_len)))) => {
            quote!(__p::container_len({ #max_len }, 1))
        }
        (true, None | Some(Bound::Len(Len::AtLeast(_)) | Bound::Range(_) | Bound::Literal(_))) => {
            let capacity = quote_spanned!(field.ty.span()=> <#ty as __p::ByteCapacity>::CAPACITY);
            quote!(__p::container_len(#capacity, 1))
        }
        (false, Some(Bound::Len(Len::AtMost(max_len) | Len::Between(_, max_len)))) => {
            bound(&quote!(__p::Limited<#ty, { #max_len }>), field)
        }
        (false, None | Some(Bound::Len(Len::AtLeast(_)) | Bound::Range(_) | Bound::Literal(_))) => {
            bound(&quote!(#ty), field)
        }
    }
}

/// `ty`'s `MaxEncodedLen`, which rustc reports missing at `field`'s type.
fn bound(ty: &TokenStream, field: &Field) -> TokenStream {
    quote_spanned!(field.ty.span()=> <#ty as ::cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN)
}
