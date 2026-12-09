//! Probe for 4.4c: the direct path's hooks for plain array structs.

use proc_macro2::TokenStream;
use quote::quote;

use crate::model::{Fallback, Field, Item, Key, Mode, Shape, StructForm};

fn covered(item: &Item) -> Option<&[Field]> {
    match &item.shape {
        Shape::Struct {
            fields,
            form: StructForm::Array,
            order: Mode::Declared,
        } if fields.iter().all(|field| {
            matches!(field.key, Key::Position)
                && matches!(field.fallback, Fallback::Type)
                && !field.bytes
                && !field.counted
                && field.bound.is_none()
                && field.with_module.is_none()
        }) =>
        {
            Some(fields)
        }
        _ => None,
    }
}

pub fn decode(item: &Item) -> TokenStream {
    let Some(fields) = covered(item) else {
        return TokenStream::new();
    };
    let tys = fields.iter().map(|field| &field.ty);
    let reads = fields.iter().map(|Field { member, ty, .. }| {
        quote!(#member: items.field(reader, <#ty as ::cbor_static::Decode<'de>>::direct_read, <#ty as ::cbor_static::Decode<'de>>::direct_absent)?)
    });
    quote! {
        const DIRECT_DECODE: bool = true #(&& <#tys as ::cbor_static::Decode<'de>>::DIRECT_DECODE)*;
        fn direct_read(reader: &mut __p::direct::Reader<'de>) -> ::core::result::Result<Self, ::cbor_static::ErrorKind> {
            let mut items = reader.array()?;
            let value = Self { #(#reads,)* };
            items.finish(reader)?;
            ::core::result::Result::Ok(value)
        }
    }
}

pub fn encode(item: &Item) -> TokenStream {
    let Some(fields) = covered(item) else {
        return TokenStream::new();
    };
    let tys = fields.iter().map(|field| &field.ty);
    let fixed = fields
        .iter()
        .rposition(|field| !field.omit_if_absent)
        .map_or(0, |last| last + 1);
    let lengths = (fixed..fields.len()).rev().map(|index| {
        let member = &fields[index].member;
        let len = index + 1;
        quote!(if !::cbor_static::Encode::direct_absent(&self.#member) { #len } else)
    });
    let writes = fields.iter().enumerate().map(|(index, Field { member, .. })| {
        let write = quote!(::cbor_static::Encode::direct_write(&self.#member, writer)?;);
        if index < fixed {
            write
        } else {
            quote!(if len > #index { #write })
        }
    });
    quote! {
        const DIRECT_ENCODE: bool = true #(&& <#tys as ::cbor_static::Encode>::DIRECT_ENCODE)*;
        fn direct_write(&self, writer: &mut __p::direct::Writer<'_>) -> ::core::result::Result<(), ::cbor_static::ErrorKind> {
            let len: usize = #(#lengths)* { #fixed };
            writer.array(len)?;
            #(#writes)*
            ::core::result::Result::Ok(())
        }
    }
}
