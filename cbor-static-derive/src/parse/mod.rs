//! A type as its Rust definition and its attributes describe it.

mod attrs;
mod case;
mod enums;
mod fields;
mod itself;
mod settled;
mod unread;

use cbor_static_codegen::{Field, Item, Mode, Shape, StructForm};
use proc_macro2::Span;
use syn::{Attribute, DeriveInput, Fields};

use attrs::StructAttrs;
use fields::{Naming, fields_of};
use settled::Settled;

pub fn item(ast: &DeriveInput) -> syn::Result<Item> {
    use syn::Data;

    use enums::enumeration;
    use fields::bare;

    let ast = &itself::named(ast)?;
    let shape = match &ast.data {
        Data::Struct(data) => match &data.fields {
            fields @ Fields::Named(_) => structure(&ast.attrs, fields)?,
            fields @ Fields::Unnamed(_) => {
                let (transparent, order, naming) = tuple_attrs(&ast.attrs)?;
                match (
                    <[Field; 1]>::try_from(fields_of(fields, &naming)?),
                    transparent,
                ) {
                    (Ok([field]), _) => Shape::Newtype {
                        field: Box::new(field),
                        order,
                    },
                    (Err(fields), false) => Shape::Struct {
                        fields: fields.into(),
                        form: StructForm::Array,
                        order,
                        labels: None,
                    },
                    (Err(_), true) => return Err(not_one_field()),
                }
            }
            Fields::Unit => {
                bare(&ast.attrs, "a unit struct")?;
                Shape::Unit
            }
        },
        Data::Enum(data) => enumeration(&ast.attrs, data)?,
        Data::Union(data) => {
            return Err(syn::Error::new(
                data.union_token.span,
                "cbor-static: unions are unsupported",
            ));
        }
    };
    let attrs = attrs::parse(&ast.attrs)?.read;
    Ok(Item {
        ident: ast.ident.clone(),
        generics: ast.generics.clone(),
        shape,
        max_encoded_len: attrs
            .iter()
            .any(|attr| matches!(attr.value, attrs::Attr::MaxEncodedLen)),
        streaming: attrs
            .iter()
            .any(|attr| matches!(attr.value, attrs::Attr::Streaming)),
    })
}

fn structure(attrs: &[Attribute], fields: &Fields) -> syn::Result<Shape> {
    use cbor_static_codegen::Unknown;

    use attrs::{Attr, Positional};
    use settled::{in_cbor, without_serdes};

    let (given, settled) = Settled::default().parse(attrs, StructAttrs::with)?;
    let placed = in_cbor(&given, |attr| matches!(attr, Attr::Array | Attr::Sequence));
    let attrs = without_serdes(given, |attr| {
        placed && matches!(attr, Attr::DenyUnknownFields)
    })
    .into_iter()
    .try_fold(StructAttrs::default(), StructAttrs::with)?;
    if attrs.transparent {
        return transparent(&attrs, fields, &Naming::by_place(settled.within));
    }
    let form = match (
        attrs.positional,
        &attrs.keys,
        attrs.deny_unknown_fields,
        attrs.rename_all,
    ) {
        (Some(Positional::Sequence), None, false, None) => StructForm::Sequence,
        (Some(Positional::Sequence), ..) => {
            return Err(syn::Error::new(
                Span::call_site(),
                "cbor-static: `sequence` structs take neither `keys`, `deny_unknown_fields` \
                 nor `rename_all`",
            ));
        }
        (Some(Positional::Array), None, false, None) => StructForm::Array,
        (Some(Positional::Array), ..) => {
            return Err(syn::Error::new(
                Span::call_site(),
                "cbor-static: `array` structs take neither `keys`, `deny_unknown_fields` \
                 nor `rename_all`",
            ));
        }
        (None, Some(_), _, Some(_)) => {
            return Err(syn::Error::new(
                Span::call_site(),
                "cbor-static: `keys` names every key, so `rename_all` has nothing to rename",
            ));
        }
        (None, _, deny, _) => StructForm::Map {
            unknown: if deny { Unknown::Deny } else { Unknown::Skip },
        },
    };
    Ok(Shape::Struct {
        fields: fields_of(
            fields,
            &Naming {
                form,
                labelled: attrs.keys.is_some(),
                settled: settled.within,
                rename_all: attrs.rename_all,
            },
        )?
        .into(),
        form,
        order: attrs.order.unwrap_or_default(),
        labels: attrs.keys,
    })
}

/// A named struct with `transparent`: exactly one field, which it is on the wire, and no other
/// struct attribute.
fn transparent(attrs: &StructAttrs, fields: &Fields, naming: &Naming) -> syn::Result<Shape> {
    match (attrs, fields.len()) {
        (
            StructAttrs {
                keys: None,
                positional: None,
                deny_unknown_fields: false,
                rename_all: None,
                transparent: true,
                order,
            },
            1,
        ) => match <[Field; 1]>::try_from(fields_of(fields, naming)?) {
            Ok([field]) => Ok(Shape::Newtype {
                field: Box::new(field),
                order: order.unwrap_or_default(),
            }),
            Err(_) => Err(not_one_field()),
        },
        (_, 1) => Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: a `transparent` struct takes no other struct attribute",
        )),
        _ => Err(not_one_field()),
    }
}

/// A tuple struct takes `transparent`, which it already is when it has one field, or a key order.
fn tuple_attrs(attrs: &[Attribute]) -> syn::Result<(bool, Mode, Naming)> {
    let refused = || {
        syn::Error::new(
            Span::call_site(),
            "cbor-static: a tuple struct takes only `transparent`, `deterministic`, \
             `length_first`, `max_encoded_len` or `streaming`",
        )
    };
    let (given, settled) = Settled::default().parse(attrs, |taken, attr| match attr.value {
        attrs::Attr::RenameAll(_) => Err(refused()),
        _ => StructAttrs::with(taken, attr),
    })?;
    match given
        .into_iter()
        .try_fold(StructAttrs::default(), StructAttrs::with)?
    {
        StructAttrs {
            keys: None,
            positional: None,
            deny_unknown_fields: false,
            rename_all: None,
            transparent,
            order,
        } => Ok((
            transparent,
            order.unwrap_or_default(),
            Naming::by_place(settled.within),
        )),
        _ => Err(refused()),
    }
}

fn not_one_field() -> syn::Error {
    syn::Error::new(
        Span::call_site(),
        "cbor-static: a `transparent` struct has exactly one field",
    )
}
