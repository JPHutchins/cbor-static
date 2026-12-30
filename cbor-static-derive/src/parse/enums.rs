//! An enum's representation, and its variants.

use cbor_static_codegen::{EnumForm, Repr, Shape, Variant};
use proc_macro2::Span;
use syn::spanned::Spanned as _;
use syn::{Attribute, Ident};

use super::attrs::{self, FormAttrs};
use super::case::Case;

pub fn enumeration(item_attrs: &[Attribute], data: &syn::DataEnum) -> syn::Result<Shape> {
    use cbor_static_codegen::Offsets;

    use super::attrs::{Attr, EnumAttrs};
    use super::settled::{Settled, in_cbor, without_serdes};

    let (given, settled) = Settled {
        itself: false,
        within: data
            .variants
            .iter()
            .map(|variant| attrs::parse(&variant.attrs).map(|parsed| parsed.read))
            .collect::<syn::Result<Vec<_>>>()?
            .iter()
            .any(|given| in_cbor(given, |attr| matches!(attr, Attr::CborTag(_)))),
    }
    .parse(item_attrs, EnumAttrs::with)?;
    let tagged = in_cbor(&given, |attr| {
        matches!(attr, Attr::Tag(_) | Attr::Content(_))
    });
    let by_keys = in_cbor(&given, |attr| matches!(attr, Attr::ByKeys));
    let attrs = without_serdes(given, |attr| match attr {
        Attr::Tag(_) | Attr::Content(_) => settled.within,
        Attr::Untagged => !by_keys && (settled.within || tagged),
        _ => false,
    })
    .into_iter()
    .try_fold(EnumAttrs::default(), EnumAttrs::with)?;
    let repr = repr(item_attrs)?;
    let (variants, renamed): (Vec<Variant>, Vec<Option<Ident>>) = data
        .variants
        .iter()
        .map(|each| variant(each, attrs.rename_all, settled.within))
        .collect::<syn::Result<Vec<_>>>()?
        .into_iter()
        .unzip();
    let form = form(attrs.form, &variants)?;
    names_written(&form, attrs.rename_all, renamed.iter().flatten().next())?;
    Ok(Shape::Enum {
        offsets: if attrs.offset_of_enum {
            Offsets::Enum
        } else {
            Offsets::Shadows
        },
        order: attrs.order.unwrap_or_default(),
        repr,
        variants,
        form,
    })
}

/// The one representation the enum's attributes and its variants' `cbor_tag`s choose.
fn form(attrs: FormAttrs, variants: &[Variant]) -> syn::Result<EnumForm> {
    match (
        attrs,
        variants.iter().filter(|v| v.cbor_tag.is_some()).count(),
    ) {
        (
            FormAttrs {
                index: false,
                tag: None,
                content: None,
                untagged: false,
                by_keys: false,
            },
            0,
        ) => Ok(EnumForm::External),
        (
            FormAttrs {
                index: true,
                tag: None,
                content: None,
                untagged: false,
                by_keys: false,
            },
            0,
        ) => Ok(EnumForm::Index),
        (
            FormAttrs {
                index: false,
                tag: Some(tag),
                content: None,
                untagged: false,
                by_keys: false,
            },
            0,
        ) => Ok(EnumForm::Internal { tag }),
        (
            FormAttrs {
                index: false,
                tag: Some(tag),
                content: Some(content),
                untagged: false,
                by_keys: false,
            },
            0,
        ) => Ok(EnumForm::Adjacent { tag, content }),
        (
            FormAttrs {
                index: false,
                tag: None,
                content: None,
                untagged: true,
                by_keys,
            },
            0,
        ) => Ok(EnumForm::Untagged { by_keys }),
        (
            FormAttrs {
                by_keys: true,
                untagged: false,
                ..
            },
            _,
        ) => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: `by_keys` goes on a `#[serde(untagged)]` enum",
        )),
        (
            FormAttrs {
                index: false,
                tag: None,
                content: None,
                untagged: false,
                by_keys: false,
            },
            _,
        ) => Ok(EnumForm::CborTag),
        _ => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: one enum representation: `index`, `tag` (with `content`), \
             `untagged`, or `cbor_tag` on every variant",
        )),
    }
}

/// Only the forms that write variant names take `rename_all` or a variant's `rename`.
fn names_written(
    form: &EnumForm,
    rename_all: Option<Case>,
    renamed: Option<&Ident>,
) -> syn::Result<()> {
    match (form, rename_all, renamed) {
        (EnumForm::External | EnumForm::Internal { .. } | EnumForm::Adjacent { .. }, ..)
        | (_, None, None) => Ok(()),
        (EnumForm::Index | EnumForm::CborTag | EnumForm::Untagged { .. }, _, renamed) => {
            Err(syn::Error::new(
                renamed.map_or_else(Span::call_site, Ident::span),
                "cbor-static: an `index`, `cbor_tag` or untagged enum writes no variant names, \
                 so it takes neither `rename_all` nor `rename`",
            ))
        }
    }
}

/// A variant, named by its `rename`, else by its identifier under the enum's `rename_all`, which
/// by default keeps it as written; and its identifier, if it is renamed. `settled` says
/// that the enum's `#[cbor]` writes no names, so that `#[serde]`'s are ignored.
fn variant(
    variant: &syn::Variant,
    rename_all: Option<Case>,
    settled: bool,
) -> syn::Result<(Variant, Option<Ident>)> {
    use cbor_static_codegen::{Field, Payload, StructForm, Unknown};
    use syn::Fields;
    use syn::ext::IdentExt as _;

    use super::attrs::VariantAttrs;
    use super::fields::{Naming, fields_of};
    use super::settled::Settled;

    let attrs = Settled {
        itself: settled,
        within: false,
    }
    .parse(&variant.attrs, VariantAttrs::with)?
    .0
    .into_iter()
    .try_fold(VariantAttrs::default(), VariantAttrs::with)?;
    let renamed = attrs.rename.as_ref().map(|_| variant.ident.clone());
    let payload = match (&variant.fields, attrs.array) {
        (Fields::Unit, false) => Payload::Unit,
        (fields @ Fields::Unnamed(_), false) => {
            match <[Field; 1]>::try_from(fields_of(fields, &Naming::by_place(false))?) {
                Ok([field]) => Payload::Newtype(Box::new(field)),
                Err(fields) => Payload::Positional(fields.into()),
            }
        }
        (fields @ Fields::Named(_), false) => Payload::Struct(
            fields_of(
                fields,
                &Naming {
                    form: StructForm::Map {
                        unknown: Unknown::Skip,
                    },
                    ..Naming::by_place(false)
                },
            )?
            .into(),
        ),
        (fields @ Fields::Named(_), true) => {
            Payload::Positional(fields_of(fields, &Naming::by_place(true))?.into())
        }
        (Fields::Unnamed(_), true) => {
            return Err(syn::Error::new(
                variant.span(),
                "cbor-static: `array` goes on a struct variant; a tuple variant's fields are \
                 already positional",
            ));
        }
        (Fields::Unit, true) => {
            return Err(syn::Error::new(
                variant.span(),
                "cbor-static: `array` goes on a struct variant; a unit variant has no fields",
            ));
        }
    };
    Ok((
        Variant {
            ident: variant.ident.clone(),
            span: variant.span(),
            name: attrs.rename.unwrap_or_else(|| {
                rename_all
                    .unwrap_or(Case::Pascal)
                    .variant(&variant.ident.unraw().to_string())
            }),
            cbor_tag: attrs.cbor_tag,
            discriminant: variant
                .discriminant
                .as_ref()
                .map(|(_, discriminant)| discriminant.clone()),
            payload,
        },
        renamed,
    ))
}

fn repr(attrs: &[Attribute]) -> syn::Result<Repr> {
    attrs
        .iter()
        .filter(|a| a.path().is_ident("repr"))
        .try_fold(Repr::Rust, |_, attr| {
            let mut words = Vec::new();
            attr.parse_nested_meta(|meta| {
                words.push(
                    meta.path
                        .get_ident()
                        .map_or_else(String::new, ToString::to_string),
                );
                Ok(())
            })?;
            match words
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["u8"] => Ok(Repr::U8),
                ["C", "u8"] | ["u8", "C"] => Ok(Repr::CU8),
                _ => Err(syn::Error::new(
                    attr.span(),
                    "cbor-static: enums support repr(u8) or repr(C, u8)",
                )),
            }
        })
}
