//! What makes a type one without a codec.

mod distinct;
mod enums;
mod fields;
mod holds;

use proc_macro2::Span;
use syn::spanned::Spanned as _;
use syn::{Generics, Ident, Type};

use crate::model::{Field, Item, Key, Shape, StructForm};
pub use distinct::clash;
pub use fields::{MAX_FIELDS, TAKES_A_RANGE, alone};

/// An [`Item`] that [`check`](fn@check) found nothing wrong with, the only one that
/// [`emit`](fn@crate::emit) takes.
pub struct Checked(Item);

impl Checked {
    pub(crate) const fn item(&self) -> &Item {
        &self.0
    }
}

/// The type that `item` describes, unless it has no codec.
///
/// # Errors
///
/// The first thing found wrong with the type, where it points at.
pub fn check(item: Item) -> syn::Result<Checked> {
    match &item.shape {
        Shape::Struct {
            fields,
            form,
            labels,
            ..
        } => {
            fields::fields(fields, *form, labels.is_some())?;
            others(fields, *form)?;
        }
        Shape::Unit => {}
        Shape::Newtype { field, .. } => fields::lone(field)?,
        Shape::Enum {
            variants,
            repr,
            form,
            offsets,
            order,
        } => enums::enumeration(&item.ident, variants, form, (*repr, *offsets, *order))?,
    }
    holds_not_itself(&item.ident, &item.shape)?;
    flattens_no_parameter(&item.generics, &item.shape)?;
    one_lifetime(&item.generics)?;
    Ok(Checked(item))
}

/// An `other` field takes the entries that its struct would skip, and one field takes them all.
fn others(fields: &[Field], form: StructForm) -> syn::Result<()> {
    use crate::model::Unknown;

    match (
        form,
        fields
            .iter()
            .filter(|field| matches!(field.key, Key::Other))
            .collect::<Vec<_>>()
            .as_slice(),
    ) {
        (
            StructForm::Map {
                unknown: Unknown::Deny,
            },
            [field, ..],
        ) => Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: an `other` field takes the unknown entries `deny_unknown_fields` rejects",
        )),
        (_, [_, field, ..]) => Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: a struct takes one `other` field",
        )),
        _ => Ok(()),
    }
}

/// A type that holds itself has no bounded depth; a bounded one nests a type parameter. The
/// derive names the field, where rustc would report E0072 or E0275, or, through a raw view such as
/// `ArrayRef`, E0391 on its count of nested decoders. A `skip`ped field is never coded and a
/// `with` field's module codes it, so either may hold the type behind a heap pointer.
fn holds_not_itself(ident: &Ident, shape: &Shape) -> syn::Result<()> {
    use holds::holds;

    shape
        .fields()
        .into_iter()
        .filter(|field| !matches!(field.key, Key::Skipped) && field.with_module.is_none())
        .find(|field| holds(&field.ty, ident))
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(
                field.ty.span(),
                format!(
                    "cbor-static: `{ident}` holds itself; a recursive type takes a type parameter \
                     at the recursive field, in an owned container such as `Option` or a `Vec`, \
                     nested to the depth it allows and ended by `cbor_static::TooDeep`"
                ),
            ))
        })
}

/// A flattened field's entries are copied into its struct's at compile time, into arrays whose
/// shapes the field's type names; when that type is one of the item's own parameters, stable Rust
/// cannot borrow them for `'static` (#25).
fn flattens_no_parameter(generics: &Generics, shape: &Shape) -> syn::Result<()> {
    let Shape::Struct { fields, .. } = shape else {
        return Ok(());
    };
    fields
        .iter()
        .filter(|field| matches!(field.key, Key::Flattened))
        .find(|field| {
            generics
                .type_params()
                .any(|param| names_parameter(&field.ty, &param.ident))
        })
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(
                field.ty.span(),
                "cbor-static: a type parameter cannot be flattened yet; see \
                 https://github.com/JPHutchins/cbor-static/issues/25",
            ))
        })
}

/// Whether `ty` is the type parameter `param`, or an `Option` of it.
fn names_parameter(ty: &Type, param: &Ident) -> bool {
    use crate::spelling::{first_argument, is_named, ungrouped_type};

    matches!(ungrouped_type(ty), Type::Path(path) if path.qself.is_none() && path.path.is_ident(param))
        || (is_named(ty, "Option")
            && first_argument(ty).is_some_and(|inner| names_parameter(inner, param)))
}

/// Type and const parameters may join the item's one lifetime.
fn one_lifetime(generics: &Generics) -> syn::Result<()> {
    use syn::GenericParam;

    generics
        .params
        .iter()
        .try_fold(false, |found, param| match (found, param) {
            (found, GenericParam::Type(_) | GenericParam::Const(_)) => Ok(found),
            (false, GenericParam::Lifetime(def)) if def.bounds.is_empty() => Ok(true),
            (_, GenericParam::Lifetime(other)) => Err(syn::Error::new(
                other.span(),
                "cbor-static: at most one unbounded lifetime parameter is supported",
            )),
        })
        .map(drop)
}

fn name_fits(name: &str, span: Span) -> syn::Result<()> {
    if name.len() > usize::from(u8::MAX) {
        return Err(syn::Error::new(
            span,
            "cbor-static: names are at most 255 bytes",
        ));
    }
    Ok(())
}
