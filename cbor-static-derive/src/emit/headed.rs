//! Sequence structs and `array` groups whose omissible `Option`s the next item's head decides: the
//! decode layout holds each field's whole lead, and the derive proves at compile time that no such
//! `Option` can start with an item a later field it could stand in front of also starts with. A
//! group repeats, so its first fields also stand after its last.

use proc_macro2::{Literal, TokenStream};
use quote::{ToTokens, quote};
use syn::{GenericArgument, PathArguments, Type};

use super::Trait;
use crate::model::{Field, Key, StructForm};

/// Why an element that splices a struct is refused.
const SPLICES: &str = "cbor-static: a flattened collection's elements flatten no struct";

/// Why an element of only omissible fields is refused: no item would tell where it starts.
const UNWRITTEN: &str =
    "cbor-static: a flattened collection's elements need a field they always write";

/// A struct's decode layout: a sequence with head-decided fields holds each field's lead in its
/// names, behind the asserts that each such field dispatches before every field it may precede;
/// any other keeps `layout`.
pub fn decode_layout(
    form: StructForm,
    fields: &[Field],
    (layout, placed): (&TokenStream, &TokenStream),
    path: &TokenStream,
) -> TokenStream {
    match form {
        StructForm::Sequence if fields.iter().any(|field| field.counted) => {
            leads_layout(fields, path, placed, false)
        }
        StructForm::Map { .. } | StructForm::Array | StructForm::Sequence => layout.clone(),
    }
}

/// An `array` struct's group consts in the direction `which`: its fields as consecutive items, only
/// its `skip_serializing_if` fields omissible. Other forms have none.
pub fn group(
    form: StructForm,
    fields: &[Field],
    placed: &TokenStream,
    (which, path): (Trait, &TokenStream),
) -> TokenStream {
    let omissible = fields
        .iter()
        .map(|field| field.counted || matches!(field.key, Key::Skipped));
    let regrouped = quote!(&__p::regrouped(#placed, [#(#omissible),*]));
    match (form, which) {
        (StructForm::Map { .. } | StructForm::Sequence, _) => TokenStream::new(),
        (StructForm::Array, Trait::Encode) => quote! {
            const GROUP_ENCODE: &'static __p::EncKind = &__p::EncKind::Struct {
                ops: &__p::ENCODE_SEQUENCE_HEADED,
                layout: &__p::Layout { names: &[], fields: #regrouped },
                kinds: <Self as #path>::ENCODE.kinds(),
                field_ptr: None,
            };
        },
        (StructForm::Array, Trait::Decode)
            if fields
                .iter()
                .all(|field| field.counted || matches!(field.key, Key::Skipped)) =>
        {
            quote! {
                const GROUP_DECODE: &'static __p::DecKind = panic!(#UNWRITTEN);
                const GROUP_LEAD: __p::Lead = panic!(#UNWRITTEN);
            }
        }
        (StructForm::Array, Trait::Decode) => {
            let layout = leads_layout(fields, path, &regrouped, true);
            let starts = reached(fields.iter().map(|field| (field, lead(field, path)))).fold(
                quote!(__p::Lead::NONE),
                |all, (_, lead)| quote!(#all.union(#lead)),
            );
            quote! {
                const GROUP_DECODE: &'static __p::DecKind = &__p::DecKind::Struct {
                    ops: &__p::DECODE_SEQUENCE_HEADED,
                    layout: #layout,
                    kinds: <Self as #path>::DECODE.kinds(),
                    drop: __p::drop_fn::<Self>(),
                };
                const GROUP_LEAD: __p::Lead = #starts;
            }
        }
    }
}

/// A splicing struct's group consts in the direction `which`, which refuse it as an element: its
/// group would place its own fields, not the spliced ones. Other forms have none.
pub fn spliced_group(form: StructForm, which: Trait) -> TokenStream {
    match (form, which) {
        (StructForm::Map { .. } | StructForm::Sequence, _) => TokenStream::new(),
        (StructForm::Array, Trait::Encode) => quote! {
            const GROUP_ENCODE: &'static __p::EncKind = panic!(#SPLICES);
        },
        (StructForm::Array, Trait::Decode) => quote! {
            const GROUP_DECODE: &'static __p::DecKind = panic!(#SPLICES);
            const GROUP_LEAD: __p::Lead = panic!(#SPLICES);
        },
    }
}

/// The layout over `placed` with `fields`' leads, behind the asserts that each head-decided field
/// dispatches before every field it may precede: those after it through the first required one,
/// and when `repeats`, on through the fields before it, itself included.
fn leads_layout(
    fields: &[Field],
    path: &TokenStream,
    placed: &TokenStream,
    repeats: bool,
) -> TokenStream {
    let leads: Vec<TokenStream> = fields.iter().map(|field| lead(field, path)).collect();
    let disjoint = fields
        .iter()
        .zip(&leads)
        .enumerate()
        .filter(|(_, (field, _))| field.counted)
        .flat_map(|(at, (field, field_lead))| {
            let wrapped = fields
                .iter()
                .zip(&leads)
                .take(if repeats { at + 1 } else { 0 });
            reached(fields.iter().zip(&leads).skip(at + 1).chain(wrapped)).map(
                move |(later, later_lead)| {
                    let message = format!(
                        "cbor-static: `{field}` and `{later}` after it can start with the same item, so its head cannot say whether `{field}` is present",
                        field = field.member.to_token_stream(),
                        later = later.member.to_token_stream(),
                    );
                    quote!(assert!(#field_lead.dispatches_before(#later_lead), #message);)
                },
            )
        });
    let count = Literal::usize_unsuffixed(fields.len());
    quote!({
        #(#disjoint)*
        &__p::Layout { names: &const { __p::names::<{ __p::Lead::WIDE_LEN * #count }>(&[#(__p::Key::Wide(#leads)),*]) }, fields: #placed }
    })
}

/// The coded fields a decoder may reach from the start of `fields`: each up to and including the
/// first required one.
fn reached<'a, T>(
    fields: impl Iterator<Item = (&'a Field, T)>,
) -> impl Iterator<Item = (&'a Field, T)> {
    fields
        .filter(|(field, _)| !matches!(field.key, Key::Skipped))
        .scan(true, |reaches, next| {
            let reached = *reaches;
            *reaches = next.0.counted;
            reached.then_some(next)
        })
}

/// The heads a field's item can start with: a head-decided `Option`'s are its value's, and a
/// flattened collection's are its elements' group's.
fn lead(field: &Field, path: &TokenStream) -> TokenStream {
    match (&field.key, field.with_module.is_some(), field.bytes) {
        (Key::Skipped, ..) => quote!(__p::Lead::NONE),
        (Key::Repeated, ..) => {
            let element = first_argument(&field.ty);
            quote!(<#element as #path>::GROUP_LEAD)
        }
        (_, true, _) => quote!(__p::Lead::ANY),
        (_, false, true) => quote!(__p::Lead::BYTES),
        (_, false, false) => {
            let ty = if field.counted {
                first_argument(&field.ty)
            } else {
                &field.ty
            };
            quote!(<#ty as #path>::LEAD)
        }
    }
}

/// The first type argument of `ty`: the `T` of `Option<T>` or of `Vec<T, N>`.
fn first_argument(ty: &Type) -> &Type {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .and_then(|segment| match &segment.arguments {
                PathArguments::AngleBracketed(arguments) => arguments.args.first(),
                PathArguments::None | PathArguments::Parenthesized(_) => None,
            })
            .and_then(|argument| match argument {
                GenericArgument::Type(inner) => Some(inner),
                _ => None,
            })
            .unwrap_or(ty),
        _ => ty,
    }
}
