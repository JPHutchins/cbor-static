use syn::spanned::Spanned as _;
use syn::{Ident, Member, Type};

use crate::model::attrs::FieldAttrs;
use crate::model::{Fallback, Field, Key, StructForm};

/// Where a flattened `Vec` must stand: its elements run to the end of the input.
pub const REPEATED_LAST: &str =
    "cbor-static: a flattened `Vec` is a `sequence` struct's last field";

/// A `flatten` field: its type's entries join a map-form struct's own, or its elements an
/// array-form struct's, so it has no key of its own and takes no other attribute.
pub fn flattened(
    field: &syn::Field,
    ident: Ident,
    attrs: &FieldAttrs,
    form: StructForm,
) -> syn::Result<Field> {
    match (
        matches!(
            attrs,
            FieldAttrs {
                rename: None,
                default: Fallback::Type,
                skip_if_none: false,
                role: _,
                key: None,
                bytes: None,
                borrow: None,
                bound: None,
                with_module: None,
            }
        ),
        form,
        collection(&field.ty),
    ) {
        (false, ..) => Err(syn::Error::new(
            field.span(),
            "cbor-static: a `flatten` field takes no other field attribute",
        )),
        (true, StructForm::Map { .. } | StructForm::Array, true) => {
            Err(syn::Error::new(field.ty.span(), REPEATED_LAST))
        }
        (true, StructForm::Sequence, true) => Ok(Field {
            member: Member::Named(ident),
            ty: field.ty.clone(),
            key: Key::Repeated,
            fallback: Fallback::Default,
            omit_if_absent: true,
            counted: true,
            bytes: false,
            bound: None,
            with_module: None,
        }),
        (true, _, false) => Ok(Field {
            member: Member::Named(ident),
            ty: field.ty.clone(),
            key: Key::Flattened,
            fallback: Fallback::Type,
            omit_if_absent: false,
            counted: false,
            bytes: false,
            bound: None,
            with_module: None,
        }),
    }
}

/// Whether `ty` is spelled as a `Vec`, heapless or alloc, which a `flatten` field repeats.
fn collection(ty: &Type) -> bool {
    matches!(ty, Type::Path(path) if path.path.segments.last().is_some_and(|s| s.ident == "Vec"))
}
