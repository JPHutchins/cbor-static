//! A field's description: how its type is coded, when it is left out, and where it lies.

use proc_macro2::TokenStream;
use quote::{format_ident, quote, quote_spanned};
use syn::Ident;
use syn::spanned::Spanned as _;

use super::withs::via;
use super::{Site, Trait, admitted, maker};
use crate::model::{Bound, Fallback, Field, Key, Len};

/// Whose fields are described: in which direction, for which owner of the derive's own types, and
/// whether as a map's entries.
#[derive(Clone, Copy)]
pub struct Container<'a> {
    pub which: Trait,
    pub site: Site<'a>,
    pub map: bool,
}

impl Trait {
    pub fn direction(self) -> TokenStream {
        match self {
            Self::Encode => quote!(__p::Encoding),
            Self::Decode => quote!(__p::Decoding<'de>),
        }
    }
}

/// The type that says how `field` is coded: its own, or the library's for its form.
pub fn coded(field: &Field, index: usize, container: Container) -> TokenStream {
    let ty = &field.ty;
    let at = ty.span();
    match &field.key {
        Key::Skipped => {
            let made = made(field, index, container.site);
            quote_spanned!(at=> __d::Skips<#made>)
        }
        Key::Other => quote_spanned!(at=> __d::Captures<#ty>),
        Key::Repeated => quote_spanned!(at=> __d::Repeats<#ty>),
        Key::Flattened if container.map => quote_spanned!(at=> __d::Flattens<#ty>),
        Key::Flattened => quote_spanned!(at=> __d::Splices<#ty>),
        Key::Text(_) | Key::Int(_) | Key::Label { .. } | Key::Position => {
            match via(field, container.site, container.which) {
                Some(via) => quote_spanned!(at=> __d::With<#via>),
                None if field.bytes => quote_spanned!(at=> __d::Bytes<#ty>),
                None => quote!(#ty),
            }
        }
    }
}

/// The heads `field`'s item can start with.
pub fn starts(field: &Field, index: usize, container: Container) -> TokenStream {
    let coded = coded(field, index, container);
    let plain = matches!(field.key, Key::Position) && !field.bytes && field.with_module.is_none();
    if field.counted && plain {
        quote_spanned!(field.ty.span()=> <__d::Counted<#coded> as __d::Starts<'de>>::LEAD)
    } else {
        quote_spanned!(field.ty.span()=> <#coded as __d::Starts<'de>>::LEAD)
    }
}

/// `field` as its container describes it, named `name` in a diagnostic and lying at `offset`.
pub fn described(
    field: &Field,
    index: usize,
    container: Container,
    (name, offset): (&str, &TokenStream),
) -> TokenStream {
    let coding = coding(field, index, container);
    let omission = match field {
        Field {
            key: Key::Skipped, ..
        } => quote!(Skipped),
        Field { counted: true, .. } => quote!(Counted),
        Field {
            omit_if_absent: true,
            ..
        } => quote!(Absent),
        _ => quote!(Never),
    };
    quote!(__d::Field { name: #name, at: #offset, omission: __d::Omission::#omission, coding: #coding })
}

/// How `field` is coded: as [`coded`] says, behind its bound and its default.
pub fn coding(field: &Field, index: usize, container: Container) -> TokenStream {
    let direction = container.which.direction();
    let coded = coded(field, index, container);
    let own = quote_spanned!(field.ty.span()=> <#coded as __d::Coded<#direction>>::CODING);
    let bounded = field
        .bound
        .as_ref()
        .map(|bound| bounded(field, bound, container.which, &quote!(#own.kind)));
    let defaulted = match (&field.key, &field.fallback, container.which) {
        (Key::Skipped | Key::Other | Key::Repeated, ..)
        | (_, Fallback::Type, _)
        | (.., Trait::Encode) => None,
        (_, Fallback::Default | Fallback::Path(_), Trait::Decode) => {
            let made = made(field, index, container.site);
            let kind = bounded.clone().unwrap_or_else(|| quote!(#own.kind));
            Some(
                quote_spanned!(field.ty.span()=> &const { __p::DecKind::defaulted(#kind, __p::write_made::<#made>) }),
            )
        }
    };
    defaulted.or(bounded).map_or_else(
        || own.clone(),
        |kind| quote!(__d::Coding { kind: #kind, ..#own }),
    )
}

/// The `MakeDefault` type of `field`'s default.
fn made(field: &Field, index: usize, Site { owner, named }: Site) -> TokenStream {
    let ty = &field.ty;
    match field.fallback {
        Fallback::Type | Fallback::Default => quote_spanned!(ty.span()=> __d::Made<#ty>),
        Fallback::Path(_) => {
            let maker = maker(owner, index);
            quote!(#maker #named)
        }
    }
}

/// The kind of `field` under `bound`, `own` being its kind without one.
fn bounded(field: &Field, bound: &Bound, which: Trait, own: &TokenStream) -> TokenStream {
    let ty = &field.ty;
    let (limited, at_least) = if field.bytes {
        (
            quote!(__p::LimitedBytes > ::DECODE_BYTES),
            quote!(__p::AtLeastBytes > ::DECODE_BYTES),
        )
    } else {
        (
            quote!(__p::LimitedDecode<'de>>::DECODE),
            quote!(__p::AtLeastDecode<'de>>::DECODE),
        )
    };
    match (which, bound) {
        (_, Bound::Len(Len::AtMost(max))) if matches!(field.key, Key::Other) => {
            let kind = match which {
                Trait::Encode => quote!(ENCODE_OTHER),
                Trait::Decode => quote!(DECODE_OTHER),
            };
            quote!(<__p::Limited<#ty, { #max }> as __p::LimitedOther>::#kind)
        }
        (Trait::Encode, Bound::Len(Len::AtMost(max))) => {
            quote!(&const { __p::encode_limited::<#ty, { #max }>(#own) })
        }
        (Trait::Encode, Bound::Len(Len::AtLeast(min))) => {
            quote!(&const { __p::encode_at_least::<#ty, { #min }>(#own) })
        }
        (Trait::Encode, Bound::Len(Len::Between(min, max))) => quote!(&const {
            __p::encode_between::<#ty, { #min }, { #max }>(
                &const { __p::encode_at_least::<#ty, { #min }>(#own) },
            )
        }),
        (Trait::Decode, Bound::Len(Len::AtMost(max))) => {
            quote!(<__p::Limited<#ty, { #max }> as #limited)
        }
        (Trait::Decode, Bound::Len(Len::AtLeast(min))) => {
            quote!(<__p::AtLeast<#ty, { #min }> as #at_least)
        }
        (Trait::Decode, Bound::Len(Len::Between(min, max))) => {
            quote!(<__p::AtLeast<__p::Limited<#ty, { #max }>, { #min }> as #at_least)
        }
        (_, Bound::Range(range)) => {
            admitted::admitted(ty, &admitted::ranged(ty, range), which, || own.clone())
        }
        (_, Bound::Literal(literal)) => {
            admitted::admitted(ty, &admitted::literal(literal), which, || own.clone())
        }
    }
}

/// One stack frame over what `stacks` take, in a balanced tree of unions, so that a type's nesting
/// grows with the log of its fields, not with their number, which overflows rustc's query depth at
/// 64 fields.
pub fn level(stacks: &[TokenStream]) -> TokenStream {
    let widest = widest(stacks);
    quote!(__p::Level<#widest>)
}

fn widest(stacks: &[TokenStream]) -> TokenStream {
    match stacks {
        [] => quote!(()),
        [stack] => quote!(__p::Widest<#stack, ()>),
        _ => {
            let (left, right) = stacks.split_at(stacks.len() / 2);
            let (left, right) = (widest(left), widest(right));
            quote!(__p::Widest<#left, #right>)
        }
    }
}

/// The stack `fields` take under one frame.
pub fn stack(fields: &[Field], container: Container) -> TokenStream {
    level(
        &fields
            .iter()
            .enumerate()
            .map(|(index, field)| stack_of(field, index, container))
            .collect::<Vec<_>>(),
    )
}

/// The stack `field` takes. A public type's `Stack` may not name a private type, so one that the
/// derive makes for a `with` or `skip`ped field is not asked for its own.
pub fn stack_of(field: &Field, index: usize, container: Container) -> TokenStream {
    if matches!(field.key, Key::Skipped) {
        return quote!(());
    }
    if field.with_module.is_some() {
        return match container.which {
            Trait::Encode => quote!(__p::Level<()>),
            Trait::Decode => quote!(()),
        };
    }
    let (coded, direction) = (coded(field, index, container), container.which.direction());
    quote_spanned!(field.ty.span()=> <#coded as __d::Coded<#direction>>::Stack)
}

/// The consts that name `container`'s keys, and hold them encoded.
pub fn keys(name: &str, keys: impl Iterator<Item = TokenStream>) -> TokenStream {
    let (all, names, places) = (
        format_ident!("{name}_KEYS"),
        names_ident(name),
        places_ident(name),
    );
    quote! {
        const #all: &[__p::Key] = &[#(#keys),*];
        const #names: [u8; const { __p::names_len(#all) }] = const { __p::names(#all) };
        const #places: [__p::FieldLayout; #all.len()] = const { __p::name_places(#all) };
    }
}

pub fn places_ident(name: &str) -> Ident {
    format_ident!("{name}_PLACES")
}

pub fn names_ident(name: &str) -> Ident {
    format_ident!("{name}_NAMES")
}
