//! The direct path's hooks: straight-line reads and writes for the shapes it covers, in force
//! only when every field's type is covered too, which each type's own const says.

use proc_macro2::TokenStream;
use quote::quote;

use super::Trait;
use crate::model::{Fallback, Field, Item, Key, Mode, Shape, StructForm};

/// What the direct path writes for an item.
enum Covered<'a> {
    /// An `array` struct or tuple struct: its kept fields as the elements, its skipped ones
    /// defaulted.
    Array {
        kept: Vec<&'a Field>,
        skipped: Vec<&'a Field>,
    },
    /// A newtype struct: its field.
    Newtype(&'a Field),
    /// A unit struct: null.
    Unit,
}

fn covered(item: &Item) -> Option<Covered<'_>> {
    match &item.shape {
        Shape::Struct {
            fields,
            form: StructForm::Array,
            order: Mode::Declared,
        } if fields.iter().all(plain) => {
            let (kept, skipped) = fields
                .iter()
                .partition(|field| matches!(field.key, Key::Position));
            Some(Covered::Array { kept, skipped })
        }
        Shape::Newtype {
            field,
            order: Mode::Declared,
        } if plain(field) => Some(Covered::Newtype(field)),
        Shape::Unit => Some(Covered::Unit),
        Shape::Struct { .. } | Shape::Newtype { .. } | Shape::Enum { .. } => None,
    }
}

/// A field coded by its type alone: no `bytes`, bound, `with` or `skip_serializing_if`.
fn plain(field: &Field) -> bool {
    matches!(field.key, Key::Position | Key::Skipped)
        && !field.bytes
        && !field.counted
        && field.bound.is_none()
        && field.with_module.is_none()
}

/// The hooks `which` impl overrides for `item`, or none when the direct path does not cover it.
pub fn hooks(item: &Item, which: Trait) -> TokenStream {
    match which {
        Trait::Encode => encode(item),
        Trait::Decode => decode(item),
    }
}

fn decode(item: &Item) -> TokenStream {
    let Some(covered) = covered(item) else {
        return TokenStream::new();
    };
    let (tys, body, absent) = match covered {
        Covered::Array { kept, skipped } => {
            let reads = kept.iter().map(|Field { member, ty, fallback, .. }| {
                let absent = absent(ty, fallback);
                quote!(#member: items.field(reader, <#ty as ::cbor_static::Decode<'de>>::direct_read, #absent)?)
            });
            let defaults = skipped.iter().map(
                |Field {
                     member, fallback, ..
                 }| {
                    let value = match fallback {
                        Fallback::Type | Fallback::Default => {
                            quote!(::core::default::Default::default())
                        }
                        Fallback::Path(path) => quote!(#path()),
                    };
                    quote!(#member: #value)
                },
            );
            let finish = if skipped.is_empty() {
                quote!(items.finish(reader)?;)
            } else {
                quote!(items.finish_before_skipped(reader)?;)
            };
            (
                kept.iter().map(|field| &field.ty).collect(),
                quote! {
                    let mut items = reader.array()?;
                    let value = Self { #(#reads,)* #(#defaults,)* };
                    #finish
                    ::core::result::Result::Ok(value)
                },
                TokenStream::new(),
            )
        }
        Covered::Newtype(Field { member, ty, .. }) => (
            vec![ty],
            quote! {
                <#ty as ::cbor_static::Decode<'de>>::direct_read(reader).map(|value| Self { #member: value })
            },
            quote! {
                fn direct_absent() -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
                    <#ty as ::cbor_static::Decode<'de>>::direct_absent().map(|value| Self { #member: value })
                }
            },
        ),
        Covered::Unit => (
            Vec::new(),
            quote!(<() as ::cbor_static::Decode<'de>>::direct_read(reader).map(|()| Self)),
            TokenStream::new(),
        ),
    };
    quote! {
        const DIRECT_DECODE: bool = true #(&& <#tys as ::cbor_static::Decode<'de>>::DIRECT_DECODE)*;
        fn direct_read(reader: &mut __p::direct::Reader<'de>) -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
            #body
        }
        #absent
    }
}

/// What a field holds past the array's last element, as a `fn() -> Result<T, ErrorKind>`.
fn absent(ty: &syn::Type, fallback: &Fallback) -> TokenStream {
    match fallback {
        Fallback::Type => quote!(<#ty as ::cbor_static::Decode<'de>>::direct_absent),
        Fallback::Default => {
            quote!(|| ::core::result::Result::Ok(::core::default::Default::default()))
        }
        Fallback::Path(path) => quote!(|| ::core::result::Result::Ok(#path())),
    }
}

fn encode(item: &Item) -> TokenStream {
    let Some(covered) = covered(item) else {
        return TokenStream::new();
    };
    let (tys, body, absent) = match covered {
        Covered::Array { kept, .. } => {
            let fixed = kept
                .iter()
                .rposition(|field| !field.omit_if_absent)
                .map_or(0, |last| last + 1);
            let lengths = kept.iter().enumerate().skip(fixed).rev().map(
                |(index, Field { member, .. })| {
                    let len = index + 1;
                    quote!(if !::cbor_static::Encode::direct_absent(&self.#member) { #len } else)
                },
            );
            let writes = kept
                .iter()
                .enumerate()
                .map(|(index, Field { member, .. })| {
                    let write =
                        quote!(::cbor_static::Encode::direct_write(&self.#member, writer)?;);
                    if index < fixed {
                        write
                    } else {
                        quote!(if len > #index { #write })
                    }
                });
            (
                kept.iter().map(|field| &field.ty).collect(),
                quote! {
                    let len: usize = #(#lengths)* { #fixed };
                    writer.array(len)?;
                    #(#writes)*
                    ::core::result::Result::Ok(())
                },
                TokenStream::new(),
            )
        }
        Covered::Newtype(Field { member, ty, .. }) => (
            vec![ty],
            quote!(::cbor_static::Encode::direct_write(&self.#member, writer)),
            quote! {
                fn direct_absent(&self) -> bool {
                    ::cbor_static::Encode::direct_absent(&self.#member)
                }
            },
        ),
        Covered::Unit => (
            Vec::new(),
            quote!(::cbor_static::Encode::direct_write(&(), writer)),
            TokenStream::new(),
        ),
    };
    quote! {
        const DIRECT_ENCODE: bool = true #(&& <#tys as ::cbor_static::Encode>::DIRECT_ENCODE)*;
        fn direct_write(&self, writer: &mut __p::direct::Writer<'_>) -> ::core::result::Result<(), ::cbor_static::ErrorKind> {
            #body
        }
        #absent
    }
}
