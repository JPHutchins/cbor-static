//! An enum's variants: each one's name, attributes and payload.

use syn::ext::IdentExt;
use syn::spanned::Spanned as _;
use syn::{Fields, Ident};

use super::super::attrs::{self, VariantAttrs};
use super::super::case::Case;
use super::super::{Field, Key, Payload, StructForm, Unknown, Variant};
use super::{check_name, fields_of, positional};

/// A variant, named by its `rename`, else by its identifier under the enum's `rename_all`, which
/// by default keeps it as written; and its identifier, if it is renamed.
pub fn variant(
    variant: &syn::Variant,
    rename_all: Option<Case>,
) -> syn::Result<(Variant, Option<Ident>)> {
    let attrs = attrs::parse(&variant.attrs)?
        .into_iter()
        .try_fold(VariantAttrs::default(), VariantAttrs::with)?;
    let renamed = attrs.rename.as_ref().map(|_| variant.ident.clone());
    let name = attrs.rename.unwrap_or_else(|| {
        rename_all
            .unwrap_or(Case::Pascal)
            .variant(&variant.ident.unraw().to_string())
    });
    check_name(&name, variant.span())?;
    let payload = match (&variant.fields, attrs.array) {
        (Fields::Unit, false) => Payload::Unit,
        (Fields::Unnamed(unnamed), false) => match <[Field; 1]>::try_from(positional(unnamed)?) {
            Ok([field]) => Payload::Newtype(Box::new(field)),
            Err(fields) => Payload::Positional(fields.into()),
        },
        (Fields::Named(named), false) => Payload::Struct(fields_of(
            named.named.iter(),
            StructForm::Map {
                unknown: Unknown::Skip,
            },
            None,
            None,
        )?),
        (Fields::Named(named), true) => Payload::Positional(fields_of(
            named.named.iter(),
            StructForm::Array,
            None,
            None,
        )?),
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
    if let Some((field, message)) = misplaced_field(&payload) {
        return Err(syn::Error::new(field.ty.span(), message));
    }
    Ok((
        Variant {
            ident: variant.ident.clone(),
            name,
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

/// A variant's field that only a struct's may be, `flatten` or `other`, and why.
fn misplaced_field(payload: &Payload) -> Option<(&Field, &'static str)> {
    let (fields, message) = match payload {
        Payload::Unit | Payload::Newtype(_) => return None,
        Payload::Struct(fields) => (
            fields,
            "cbor-static: `flatten` and `other` go on a struct's fields, not a variant's",
        ),
        Payload::Positional(fields) => (
            fields,
            "cbor-static: a positional variant's fields are not flattened; a newtype variant can \
             wrap an `array` struct that flattens them",
        ),
    };
    fields
        .iter()
        .find(|field| matches!(field.key, Key::Flattened | Key::Other))
        .map(|field| (field, message))
}
