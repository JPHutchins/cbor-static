//! What each enum representation changes in the derive output: its ops, how a variant is
//! identified in the layout, the layout's extra entries, and the classes of initial byte its
//! values start with.

use proc_macro2::{Literal, TokenStream};
use quote::quote;
use syn::Type;

use super::{Placed, Trait, text_key};
use crate::model::{EnumForm, Payload, Repr, Variant};

/// The ops of `form` in the direction `which`, an `index` enum's as it splices its positional
/// variants' fields or not.
pub fn ops(form: &EnumForm, spliced: bool, which: Trait) -> TokenStream {
    let (encode, decode) = match form {
        EnumForm::External => (quote!(__p::ENCODE_EXTERNAL), quote!(__p::DECODE_EXTERNAL)),
        EnumForm::Untagged { .. } => (quote!(__p::ENCODE_UNTAGGED), quote!(__p::DECODE_UNTAGGED)),
        EnumForm::Index if spliced => (
            quote!(__p::ENCODE_INDEX_POSITIONAL),
            quote!(__p::DECODE_INDEX_POSITIONAL),
        ),
        EnumForm::Index => (quote!(__p::ENCODE_INDEX), quote!(__p::DECODE_INDEX)),
        EnumForm::CborTag => (quote!(__p::ENCODE_CBOR_TAG), quote!(__p::DECODE_CBOR_TAG)),
        EnumForm::Internal { .. } => (quote!(__p::ENCODE_INTERNAL), quote!(__p::DECODE_INTERNAL)),
        EnumForm::Adjacent { .. } => (quote!(__p::ENCODE_ADJACENT), quote!(__p::DECODE_ADJACENT)),
    };
    match which {
        Trait::Encode => encode,
        Trait::Decode => decode,
    }
}

/// How the layout identifies each variant. An untagged variant's classes depend on its payload
/// type, so the layout holds a placeholder that only the decoder's own layout fills in.
pub fn variant_keys(form: &EnumForm, (variants, repr): (&[Variant], Repr)) -> Vec<TokenStream> {
    match form {
        EnumForm::Index => discriminants(variants, repr)
            .into_iter()
            .map(|discriminant| quote!(__p::Key::Int(#discriminant)))
            .collect(),
        EnumForm::CborTag => variants
            .iter()
            .filter_map(|variant| variant.cbor_tag)
            .map(|tag| quote!(__p::Key::Tag(#tag)))
            .collect(),
        EnumForm::Untagged { .. } => variants
            .iter()
            .map(|_| quote!(__p::Key::Lead(__p::Lead::NONE)))
            .collect(),
        EnumForm::External | EnumForm::Internal { .. } | EnumForm::Adjacent { .. } => variants
            .iter()
            .map(|variant| text_key(&variant.name))
            .collect(),
    }
}

/// Each variant's discriminant as Rust assigns it: the one written, or one more than the one
/// before, starting from 0. Each is the last one written plus a count, so the tokens grow
/// linearly with the variants.
fn discriminants(variants: &[Variant], repr: Repr) -> Vec<TokenStream> {
    let ty = match repr {
        Repr::Rust => quote!(::core::primitive::isize),
        Repr::U8 | Repr::CU8 => quote!(::core::primitive::u8),
    };
    variants
        .iter()
        .scan(None, |last: &mut Option<(TokenStream, i64)>, variant| {
            let (base, after) = match (&variant.discriminant, last.take()) {
                (Some(written), _) => (
                    quote!(::core::convert::identity::<#ty>(#written) as ::core::primitive::i64),
                    0,
                ),
                (None, Some((base, after))) => (base, after + 1),
                (None, None) => (quote!(0), 0),
            };
            let offset = Literal::i64_unsuffixed(after);
            let discriminant = quote!(#base + #offset);
            *last = Some((base, after));
            Some(discriminant)
        })
        .collect()
}

/// Entries after the variants: the tag and content keys of internally and adjacently tagged enums.
pub fn extras(form: &EnumForm) -> Vec<TokenStream> {
    match form {
        EnumForm::Internal { tag } => vec![text_key(tag)],
        EnumForm::Adjacent { tag, content } => vec![text_key(tag), text_key(content)],
        EnumForm::External | EnumForm::Index | EnumForm::CborTag | EnumForm::Untagged { .. } => {
            vec![]
        }
    }
}

/// What a newtype variant's payload type must be under `form`, checked at compile time for the
/// direction its impl derives: an internally tagged payload joins
/// the tag entry to its own entries, so it must be a map-form struct, none of whose keys is the tag,
/// and with no `other` field to take the tag entry.
pub fn newtype_check(form: &EnumForm, ty: &Type, which: Trait) -> Option<TokenStream> {
    let EnumForm::Internal { tag } = form else {
        return None;
    };
    let (direction, layout) = (which.marker(), which.layout(ty));
    let message =
        format!("cbor-static: a field of the payload is keyed like the enum's tag, `{tag}`");
    Some(quote! {
        __p::map_form::<#ty, #direction>();
        ::core::assert!(!__p::names_text(#layout, #tag), #message);
        ::core::assert!(!__p::holds_other(#layout), "cbor-static: an internally tagged enum's payload takes no `other` field");
    })
}

/// The classes of initial byte the enum's values start with.
pub fn lead(form: &EnumForm, variants: &[Variant], path: &TokenStream) -> TokenStream {
    match form {
        EnumForm::External => union(variants.iter().map(|variant| match variant.payload {
            Payload::Unit => quote!(__p::Lead::TEXT),
            Payload::Newtype(_) | Payload::Struct(_) | Payload::Positional(_) => {
                quote!(__p::Lead::MAP)
            }
        })),
        EnumForm::Index => union(variants.iter().map(|variant| match variant.payload {
            Payload::Unit => quote!(__p::Lead::UINT.union(__p::Lead::NINT)),
            Payload::Newtype(_) | Payload::Struct(_) | Payload::Positional(_) => {
                quote!(__p::Lead::ARRAY)
            }
        })),
        EnumForm::CborTag => union(
            variants
                .iter()
                .filter_map(|variant| variant.cbor_tag)
                .map(|tag| quote!(__p::Lead::tagged(#tag))),
        ),
        EnumForm::Internal { .. } | EnumForm::Adjacent { .. } => quote!(__p::Lead::MAP),
        EnumForm::Untagged { .. } => union(variant_leads(variants, path).into_iter()),
    }
}

/// How the decoder walks the enum: its ops, behind any statement they need, and its layout.
pub struct Walked {
    pub prelude: TokenStream,
    pub ops: TokenStream,
    pub layout: TokenStream,
}

/// The ops and layout the decoder walks: the enum's own, or for an untagged enum the same
/// placements with each variant's classes, behind asserts that no two variants share one save a
/// catch-all after specific tags. Its tag numbers fit the narrow layout unless a set of them
/// must tell variants apart.
pub fn decode_walk(
    form: &EnumForm,
    (variants, payloads): (&[Variant], &[TokenStream]),
    path: &TokenStream,
    (ops, own): (&TokenStream, &Placed),
) -> Walked {
    use super::by_keys;

    let keyed = match form {
        EnumForm::Untagged { by_keys } => *by_keys,
        EnumForm::External
        | EnumForm::Index
        | EnumForm::CborTag
        | EnumForm::Internal { .. }
        | EnumForm::Adjacent { .. } => {
            return Walked {
                prelude: TokenStream::new(),
                ops: quote!(&#ops),
                layout: own.reference.clone(),
            };
        }
    };
    if keyed {
        return by_keys::walk(variants, payloads, path, &own.fields);
    }
    let fields = &own.fields;
    let leads = variant_leads(variants, path);
    let disjoint = by_keys::pairs(variants).map(|((a, a_at), (b, b_at))| {
        let (a_lead, b_lead) = (&leads[a_at], &leads[b_at]);
        let message = format!(
            "cbor-static: untagged variants `{a}` and `{b}` can start with the same item",
            a = a.ident,
            b = b.ident
        );
        quote!(::core::assert!(#a_lead.dispatches_before(#b_lead), #message);)
    });
    Walked {
        prelude: quote! {
            #(#disjoint)*
            let __narrow = __p::Lead::narrow_enough(&[#(#leads),*]);
        },
        ops: quote!(if __narrow {
            &__p::DECODE_UNTAGGED
        } else {
            &__p::DECODE_UNTAGGED_TAGS
        }),
        layout: lead_layout(&leads, fields),
    }
}

/// The layout over `fields` with `leads` as its names: each one's [`Narrow`] when the `__narrow`
/// bound before it holds, else each whole.
pub fn lead_layout(leads: &[TokenStream], fields: &TokenStream) -> TokenStream {
    let count = Literal::usize_unsuffixed(leads.len());
    let wide = wide_layout(leads, fields);
    quote!(if __narrow {
        &__p::Layout { names: &const { __p::names::<{ __p::Narrow::ENCODED_LEN * #count }>(&[#(__p::Key::Lead(#leads)),*]) }, fields: #fields }
    } else {
        #wide
    })
}

/// The layout over `fields` with each of `leads` whole as its names.
pub fn wide_layout(leads: &[TokenStream], fields: &TokenStream) -> TokenStream {
    let count = Literal::usize_unsuffixed(leads.len());
    quote!(&__p::Layout { names: &const { __p::names::<{ __p::Lead::WIDE_LEN * #count }>(&[#(__p::Key::Wide(#leads)),*]) }, fields: #fields })
}

pub fn variant_leads(variants: &[Variant], path: &TokenStream) -> Vec<TokenStream> {
    variants
        .iter()
        .map(|variant| variant_lead(variant, path))
        .collect()
}

/// The classes of initial byte an untagged variant starts with.
fn variant_lead(variant: &Variant, path: &TokenStream) -> TokenStream {
    match &variant.payload {
        Payload::Unit => quote!(__p::Lead::NULL),
        Payload::Newtype(field) if field.with_module.is_some() => quote!(__p::Lead::ANY),
        Payload::Newtype(field) if field.bytes => quote!(__p::Lead::BYTES),
        Payload::Newtype(field) => {
            let ty = &field.ty;
            quote!(<#ty as #path>::LEAD)
        }
        Payload::Struct(_) => quote!(__p::Lead::MAP),
        Payload::Positional(_) => quote!(__p::Lead::ARRAY),
    }
}

fn union(leads: impl Iterator<Item = TokenStream>) -> TokenStream {
    leads.fold(
        quote!(__p::Lead::NONE),
        |all, lead| quote!(#all.union(#lead)),
    )
}
