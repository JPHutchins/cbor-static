use syn::spanned::Spanned as _;

use super::distinct;
use crate::model::{Bound, Fallback, Field, Fields, Key, Len, StructForm};

pub const MAX_FIELDS: usize = 64;

/// Where a flattened `Vec` must stand: its elements run to the end of the input.
const REPEATED_LAST: &str = "cbor-static: a flattened `Vec` is a `sequence` struct's last field";

/// Why a `range` is refused that is no range, or that lacks an end it needs.
pub const TAKES_A_RANGE: &str = "cbor-static: `range` takes a range, such as `range = -24..=23`";

/// A struct's or a variant's fields, which `form` lays out, an enum's variants naming their keys if
/// `labels`.
pub fn fields(fields: &Fields, form: StructForm, labels: bool) -> syn::Result<()> {
    use proc_macro2::Span;
    use syn::Member;

    if fields.len() > MAX_FIELDS {
        return Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: at most 64 fields per struct",
        ));
    }
    fields
        .declared()
        .try_for_each(|field| match (&field.member, form) {
            (Member::Unnamed(_), StructForm::Array | StructForm::Sequence) => lone(field),
            (Member::Named(_), _) | (Member::Unnamed(_), StructForm::Map { .. }) => {
                keyed(field, form).and_then(|()| coded(field))
            }
        })?;
    distinct::keys(fields)?;
    labelled(fields, labels)?;
    fields
        .iter()
        .rev()
        .skip_while(|field| matches!(field.key, Key::Skipped))
        .skip(1)
        .find(|field| matches!(field.key, Key::Repeated))
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(field.ty.span(), REPEATED_LAST))
        })
}

/// A field identified by its place alone: a tuple struct's, a newtype variant's, or a transparent
/// struct's one field. It takes `#[cbor(bytes)]`, `min_len`, `max_len`, `range`, `literal`, `with`
/// and `borrow`, and nothing else.
pub fn lone(field: &Field) -> syn::Result<()> {
    match field {
        Field {
            key: Key::Position,
            default: Fallback::Type,
            skip_if_none: false,
            ..
        } => coded(field),
        _ => Err(syn::Error::new(
            field.span,
            "cbor-static: a positional field takes only `#[cbor(bytes)]`, `min_len`, `max_len`, \
             `range`, `literal`, `with` and `borrow`",
        )),
    }
}

/// How `form` tells the field from its others.
fn keyed(field: &Field, form: StructForm) -> syn::Result<()> {
    use super::name_fits;
    use crate::spelling::is_named;

    if field.skip_if_none && !is_named(&field.ty, "Option") {
        return Err(syn::Error::new(
            field.span,
            "cbor-static: `skip_serializing_if` needs an `Option` field",
        ));
    }
    let (span, message) = match (&field.key, form) {
        (Key::Skipped, StructForm::Sequence) => (
            field.span,
            "cbor-static: a `sequence` struct reads an item into each field, so it takes no \
             `skip`ped field",
        ),
        (Key::Text(_) | Key::Int(_) | Key::Label(_), StructForm::Array | StructForm::Sequence) => (
            field.span,
            "cbor-static: `array` and `sequence` fields are positional and take no `key` or \
             `rename`",
        ),
        (Key::Other, StructForm::Array | StructForm::Sequence) => (
            field.span,
            "cbor-static: `other` takes a map's unknown entries, so an `array` or `sequence` \
             struct takes none",
        ),
        (Key::Position, StructForm::Map { .. }) => (
            field.span,
            "cbor-static: a map's field has a key, not a position",
        ),
        (Key::Repeated, StructForm::Map { .. } | StructForm::Array) => {
            (field.ty.span(), REPEATED_LAST)
        }
        (Key::Flattened, _) if is_named(&field.ty, "Vec") => (field.ty.span(), REPEATED_LAST),
        (Key::Text(name), StructForm::Map { .. }) => return name_fits(name, field.span),
        (
            Key::Int(_) | Key::Label(_) | Key::Skipped | Key::Flattened | Key::Other,
            StructForm::Map { .. },
        )
        | (Key::Position | Key::Skipped | Key::Flattened, StructForm::Array)
        | (Key::Position | Key::Flattened | Key::Repeated, StructForm::Sequence) => return Ok(()),
    };
    Err(syn::Error::new(span, message))
}

/// Whether what the field says of its value's coding goes together, and with its key.
fn coded(field: &Field) -> syn::Result<()> {
    use syn::{ExprRange, RangeLimits};

    let defaulted = matches!(field.fallback(), Fallback::Default | Fallback::Path(_));
    let message = match (&field.bound, alone(&field.key)) {
        (_, Some(message)) if says_more(field) => message,
        (
            Some(Bound::Range(
                ExprRange {
                    start: None,
                    end: None,
                    ..
                }
                | ExprRange {
                    limits: RangeLimits::Closed(_),
                    end: None,
                    ..
                },
            )),
            _,
        ) => TAKES_A_RANGE,
        (bound, _)
            if field.with_module.is_some()
                && (field.bytes || bound.is_some() || field.skip_if_none) =>
        {
            "cbor-static: a `with` field's module writes it, so it takes no `bytes`, `min_len`, \
             `max_len`, `range`, `literal` or `skip_serializing_if`"
        }
        (Some(Bound::Range(_) | Bound::Literal(_)), _) if field.bytes => {
            "cbor-static: `range` and `literal` check a field as its own type writes it, so they \
             take no `bytes`"
        }
        (Some(Bound::Range(_) | Bound::Literal(_)), _) if defaulted => {
            "cbor-static: `range` and `literal` check each decoded value, and a `default` is \
             written without one, so they take no `default`"
        }
        (Some(Bound::Len(Len::AtLeast(_) | Len::Between(..))), _) if defaulted => {
            "cbor-static: `min_len` checks each decoded value, and a `default` is written without \
             one, so it takes no `default`"
        }
        _ => return Ok(()),
    };
    Err(syn::Error::new(field.span, message))
}

/// Whether a field with no key or place of its own says more than [`alone`] lets it.
fn says_more(field: &Field) -> bool {
    let defaulted = !matches!(field.default, Fallback::Type);
    field.bytes
        || field.skip_if_none
        || field.with_module.is_some()
        || match (&field.key, &field.bound) {
            (Key::Skipped, bound) => bound.is_some(),
            (Key::Other, None | Some(Bound::Len(Len::AtMost(_)))) => defaulted,
            (_, bound) => defaulted || bound.is_some(),
        }
}

/// Why a field with no key or place of its own takes no more attributes, if `key` is such a one's.
#[must_use]
pub const fn alone(key: &Key) -> Option<&'static str> {
    match key {
        Key::Skipped => Some("cbor-static: a skipped field takes only `default`"),
        Key::Flattened | Key::Repeated => {
            Some("cbor-static: a `flatten` field takes no other field attribute")
        }
        Key::Other => {
            Some("cbor-static: an `other` field takes no other field attribute but `max_len`")
        }
        Key::Text(_) | Key::Int(_) | Key::Label(_) | Key::Position => None,
    }
}

/// A struct's labels name every key of its own fields, or none, so that the enum's variants
/// without a field can be found.
fn labelled(fields: &[Field], labels: bool) -> syn::Result<()> {
    fields
        .iter()
        .find(|field| match &field.key {
            Key::Label(_) => !labels,
            Key::Text(_) | Key::Int(_) | Key::Position => labels,
            Key::Skipped | Key::Flattened | Key::Repeated | Key::Other => false,
        })
        .map_or(Ok(()), |field| {
            Err(syn::Error::new(
                field.span,
                "cbor-static: one enum's variants label every key of a struct, or none",
            ))
        })
}
