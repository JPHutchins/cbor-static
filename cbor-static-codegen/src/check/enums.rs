use proc_macro2::Span;
use syn::Ident;
use syn::spanned::Spanned as _;

use super::{distinct, name_fits};
use crate::model::{EnumForm, Key, Mode, Offsets, Payload, Repr, Variant};

const MAX_VARIANTS: usize = 64;

pub fn enumeration(
    ident: &Ident,
    variants: &[Variant],
    form: &EnumForm,
    (repr, offsets, order): (Repr, Offsets, Mode),
) -> syn::Result<()> {
    if variants.is_empty() {
        return Err(syn::Error::new(
            ident.span(),
            "cbor-static: an enum needs a variant, for without one it has no value to encode",
        ));
    }
    if variants.len() > MAX_VARIANTS {
        return Err(syn::Error::new(
            ident.span(),
            "cbor-static: at most 64 variants per enum",
        ));
    }
    variants.iter().try_for_each(variant)?;
    distinct::names(variants)?;
    if let EnumForm::Internal { tag } | EnumForm::Adjacent { tag, .. } = form {
        name_fits(tag, Span::call_site())?;
    }
    if let EnumForm::Adjacent { content, .. } = form {
        name_fits(content, Span::call_site())?;
    }
    cbor_tags(form, variants)?;
    tag_keys(form, variants)?;
    joined_payloads(form, variants)?;
    mapped_payloads(form, variants)?;
    offset_by(offsets, repr.of_tables(variants))?;
    ordered(form, order)
}

fn variant(variant: &Variant) -> syn::Result<()> {
    use super::fields;
    use crate::model::{StructForm, Unknown};

    name_fits(&variant.name, variant.span)?;
    let (fields, message) = match &variant.payload {
        Payload::Unit => return Ok(()),
        Payload::Newtype(field) => return fields::lone(field),
        Payload::Struct(fields) => {
            fields::fields(
                fields,
                StructForm::Map {
                    unknown: Unknown::Skip,
                },
                false,
            )?;
            (
                fields,
                "cbor-static: `flatten` and `other` go on a struct's fields, not a variant's",
            )
        }
        Payload::Positional(fields) => {
            fields::fields(fields, StructForm::Array, false)?;
            (
                fields,
                "cbor-static: a positional variant's fields are not flattened; a newtype variant \
                 can wrap an `array` struct that flattens them",
            )
        }
    };
    fields
        .iter()
        .find(|field| matches!(field.key, Key::Flattened | Key::Other))
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(field.ty.span(), message))
        })
}

/// A `cbor_tag` enum's tags are distinct, and every variant has one, and a payload to tag.
fn cbor_tags(form: &EnumForm, variants: &[Variant]) -> syn::Result<()> {
    let tagged = matches!(form, EnumForm::CborTag);
    if let Some(misplaced) = variants
        .iter()
        .find(|variant| variant.cbor_tag.is_some() != tagged)
    {
        return Err(syn::Error::new(
            misplaced.ident.span(),
            if tagged {
                "cbor-static: `cbor_tag` goes on every variant or on none"
            } else {
                "cbor-static: a `cbor_tag` tells apart a `cbor_tag` enum's variants alone"
            },
        ));
    }
    if let Some((first, again)) = distinct::clash(variants, |first, again| {
        tagged && again.cbor_tag == first.cbor_tag
    }) {
        return Err(syn::Error::new(
            again.ident.span(),
            format!(
                "cbor-static: variants `{first}` and `{again}` share a `cbor_tag`",
                first = first.ident,
                again = again.ident
            ),
        ));
    }
    if let (EnumForm::CborTag, Some(unit)) = (
        form,
        variants.iter().find(|v| matches!(v.payload, Payload::Unit)),
    ) {
        return Err(syn::Error::new(
            unit.ident.span(),
            "cbor-static: a `cbor_tag` variant needs a payload",
        ));
    }
    Ok(())
}

/// An internally tagged newtype variant's payload is a map the tag entry joins, which only the
/// payload type's own descriptor can write, not a `with` module.
fn joined_payloads(form: &EnumForm, variants: &[Variant]) -> syn::Result<()> {
    variants
        .iter()
        .find_map(|variant| match &variant.payload {
            Payload::Newtype(field) if matches!(form, EnumForm::Internal { .. }) => {
                field.with_module.as_ref()
            }
            Payload::Newtype(_) | Payload::Unit | Payload::Struct(_) | Payload::Positional(_) => {
                None
            }
        })
        .map_or(Ok(()), |module| {
            Err(syn::Error::new(
                module.span(),
                "cbor-static: an internally tagged newtype variant's map takes the tag's entry, \
                 so no `with` module may write it",
            ))
        })
}

/// An internally tagged enum writes its tag as an entry of the payload's map, which a positional
/// variant's array has no place for.
fn mapped_payloads(form: &EnumForm, variants: &[Variant]) -> syn::Result<()> {
    match (
        form,
        variants
            .iter()
            .find(|variant| matches!(variant.payload, Payload::Positional(_))),
    ) {
        (EnumForm::Internal { .. }, Some(positional)) => Err(syn::Error::new(
            positional.ident.span(),
            "cbor-static: an internally tagged enum writes its tag into the payload's map, so its \
             variants are not positional",
        )),
        _ => Ok(()),
    }
}

/// The tag key shares its map with an internally tagged struct variant's fields, and with an
/// adjacently tagged enum's content key, so neither may reuse it.
fn tag_keys(form: &EnumForm, variants: &[Variant]) -> syn::Result<()> {
    match form {
        EnumForm::Internal { tag } => variants
            .iter()
            .filter(|variant| matches!(variant.payload, Payload::Struct(_)))
            .flat_map(|variant| variant.payload.fields())
            .find(|field| matches!(&field.key, Key::Text(key) if key == tag))
            .map_or(Ok(()), |field| {
                Err(syn::Error::new(
                    field.member.span(),
                    format!("cbor-static: this field's key is the enum's tag, `{tag}`"),
                ))
            }),
        EnumForm::Adjacent { tag, content } if tag == content => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: `tag` and `content` must differ",
        )),
        EnumForm::External
        | EnumForm::Index
        | EnumForm::CborTag
        | EnumForm::Adjacent { .. }
        | EnumForm::Untagged { .. } => Ok(()),
    }
}

/// `#[cbor(offset_of_enum)]` takes the tables' payload offsets from the enum itself, so it
/// needs tables: a primitive `repr` and implicit discriminants.
fn offset_by(offsets: Offsets, repr: Repr) -> syn::Result<()> {
    match (offsets, repr) {
        (Offsets::Shadows, _) | (Offsets::Enum, Repr::U8 | Repr::CU8) => Ok(()),
        (Offsets::Enum, Repr::Rust) => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: `offset_of_enum` needs repr(u8) or repr(C, u8) and implicit \
             discriminants",
        )),
    }
}

/// An internally or adjacently tagged enum writes its tag entry apart from the payload's entries, so
/// a compile-time key order cannot place it.
fn ordered(form: &EnumForm, order: Mode) -> syn::Result<()> {
    match (form, order) {
        (
            EnumForm::Internal { .. } | EnumForm::Adjacent { .. },
            Mode::Bytewise | Mode::LengthFirst,
        ) => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: an internally or adjacently tagged enum takes no key order",
        )),
        _ => Ok(()),
    }
}
