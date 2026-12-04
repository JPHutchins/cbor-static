mod flatten;

use proc_macro2::{Span, TokenStream};
use quote::format_ident;
use syn::ext::IdentExt;
use syn::spanned::Spanned as _;
use syn::{Attribute, Fields, FieldsUnnamed, Ident, Index, Member, Path, Type};

use super::attrs::{self, Attr, Bytes, FieldAttrs, KeyLit, Role, VariantAttrs};
use super::case::Case;
use super::distinct;
use super::{Bound, Fallback, Field, Key, Len, MAX_FIELDS, Payload, StructForm, Unknown, Variant};
use flatten::{REPEATED_LAST, flattened};

/// A variant, named by its `rename`, else by its identifier under the enum's `rename_all`, which
/// by default keeps it as written.
pub fn variant(variant: &syn::Variant, rename_all: Option<Case>) -> syn::Result<Variant> {
    let attrs = attrs::parse(&variant.attrs)?
        .into_iter()
        .try_fold(VariantAttrs::default(), VariantAttrs::with)?;
    let renamed = attrs.rename.is_some();
    let name = attrs.rename.unwrap_or_else(|| {
        rename_all
            .unwrap_or(Case::Pascal)
            .variant(&variant.ident.unraw().to_string())
    });
    check_name(&name, variant.span())?;
    let payload = match &variant.fields {
        Fields::Unit => Payload::Unit,
        Fields::Unnamed(unnamed) => match <[Field; 1]>::try_from(positional(unnamed)?) {
            Ok([field]) => Payload::Newtype(Box::new(field)),
            Err(_) => {
                return Err(syn::Error::new(
                    unnamed.span(),
                    "cbor-static: tuple variants need exactly one field",
                ));
            }
        },
        Fields::Named(named) => Payload::Struct(fields_of(
            named.named.iter(),
            StructForm::Map {
                unknown: Unknown::Skip,
            },
            None,
            None,
        )?),
    };
    if let Payload::Struct(fields) = &payload
        && let Some(field) = fields
            .iter()
            .find(|field| matches!(field.key, Key::Flattened | Key::Other))
    {
        return Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: `flatten` and `other` go on a struct's fields, not a variant's",
        ));
    }
    Ok(Variant {
        ident: variant.ident.clone(),
        name,
        renamed,
        cbor_tag: attrs.cbor_tag,
        discriminant: variant
            .discriminant
            .as_ref()
            .map(|(_, discriminant)| discriminant.clone()),
        payload,
    })
}

/// A named struct's or struct variant's fields, in their wire order: as declared, with the `skip`ped
/// ones last, which an `array` struct needs and a map does not mind.
pub fn fields_of<'a>(
    fields: impl ExactSizeIterator<Item = &'a syn::Field>,
    form: StructForm,
    keys: Option<&Path>,
    rename_all: Option<Case>,
) -> syn::Result<Vec<Field>> {
    within_limit(fields.len())?;
    let (kept, skipped): (Vec<Field>, Vec<Field>) = fields
        .map(|field| {
            let attrs = attrs::parse(&field.attrs)?
                .into_iter()
                .try_fold(FieldAttrs::default(), FieldAttrs::with)?;
            let is_option = is_option(&field.ty);
            if attrs.skip_if_none && !is_option {
                return Err(syn::Error::new(
                    field.span(),
                    "cbor-static: `skip_serializing_if` needs an `Option` field",
                ));
            }
            let ident = field
                .ident
                .clone()
                .ok_or_else(|| syn::Error::new(field.span(), "unnamed field"))?;
            borrowed(field, attrs.borrow.as_deref())?;
            match attrs.role {
                Role::Skip if form == StructForm::Sequence => {
                    return Err(syn::Error::new(
                        field.span(),
                        "cbor-static: a `sequence` struct reads an item into each field, so it \
                         takes no `skip`ped field",
                    ));
                }
                Role::Skip => return skip(field, ident, attrs),
                Role::Flatten => return flattened(field, ident, &attrs, form),
                Role::Other => return other(field, ident, form, attrs),
                Role::Keyed => {}
            }
            let key = key(form, keys, rename_all, &ident, attrs.key, attrs.rename)
                .map_err(|message| syn::Error::new(field.span(), message))?;
            if let Key::Text(text) = &key {
                check_name(text, field.span())?;
            }
            let absent_as_none = is_option && attrs.with_module.is_none();
            let fallback = match (attrs.default, absent_as_none) {
                (Fallback::Default, true) => Fallback::Type,
                (fallback, _) => fallback,
            };
            Ok(Field {
                member: Member::Named(ident),
                ty: field.ty.clone(),
                key,
                omit_if_absent: match form {
                    StructForm::Map { .. } => attrs.skip_if_none,
                    StructForm::Array | StructForm::Sequence => absent_as_none,
                },
                counted: matches!(form, StructForm::Array | StructForm::Sequence)
                    && attrs.skip_if_none,
                with_module: coded_with(
                    field,
                    attrs.with_module,
                    [
                        attrs.bytes.is_some(),
                        attrs.bound.is_some(),
                        attrs.skip_if_none,
                    ],
                )?,
                bytes: as_byte_string(attrs.bytes, &field.ty),
                bound: bounded(
                    field,
                    (as_byte_string(attrs.bytes, &field.ty), &fallback),
                    attrs.bound,
                )?,
                fallback,
            })
        })
        .collect::<syn::Result<Vec<_>>>()?
        .into_iter()
        .partition(|field| !matches!(field.key, Key::Skipped));
    distinct::keys(&kept)?;
    if let Some(field) = kept
        .iter()
        .rev()
        .skip(1)
        .find(|field| matches!(field.key, Key::Repeated))
    {
        return Err(syn::Error::new(field.ty.span(), REPEATED_LAST));
    }
    let counted = kept.iter().any(|field| field.counted);
    Ok(kept
        .into_iter()
        .chain(skipped)
        .map(|field| Field {
            omit_if_absent: if counted {
                field.counted || matches!(field.key, Key::Skipped)
            } else {
                field.omit_if_absent
            },
            ..field
        })
        .collect())
}

/// A field's key: `keys`' variant, its own `key` or `rename`, or its identifier under `rename_all`;
/// else what is wrong with its attributes.
fn key(
    form: StructForm,
    keys: Option<&Path>,
    rename_all: Option<Case>,
    ident: &Ident,
    key: Option<KeyLit>,
    rename: Option<String>,
) -> Result<Key, &'static str> {
    match (form, keys, key, rename) {
        (StructForm::Array | StructForm::Sequence, _, None, None) => Ok(Key::Position),
        (StructForm::Array | StructForm::Sequence, ..) => Err(
            "cbor-static: `array` and `sequence` fields are positional and take no `key` or `rename`",
        ),
        (_, Some(label), None, None) => Ok(Key::Label {
            label: label.clone(),
            variant: camel(ident),
        }),
        (_, Some(_), ..) => {
            Err("cbor-static: `keys` names every key; drop this field's `key` or `rename`")
        }
        (_, None, Some(_), Some(_)) => {
            Err("cbor-static: a field takes `key` or `rename`, not both")
        }
        (_, None, Some(KeyLit::Int(int)), None) => Ok(Key::Int(int)),
        (_, None, Some(KeyLit::Text(text)), None) | (_, None, None, Some(text)) => {
            Ok(Key::Text(text))
        }
        (_, None, None, None) => Ok(Key::Text(
            rename_all
                .unwrap_or(Case::Snake)
                .field(&ident.unraw().to_string()),
        )),
    }
}

/// A `skip`ped field (#13 Q31): never written, never matched, and given `T::default()` or its
/// `default = "path"` on decode, so it takes nothing else.
fn skip(field: &syn::Field, ident: Ident, attrs: FieldAttrs) -> syn::Result<Field> {
    match attrs {
        FieldAttrs {
            rename: None,
            key: None,
            skip_if_none: false,
            bytes: None,
            borrow: None,
            bound: None,
            with_module: None,
            role: _,
            default,
        } => Ok(Field {
            member: Member::Named(ident),
            ty: field.ty.clone(),
            key: Key::Skipped,
            fallback: match default {
                Fallback::Type => Fallback::Default,
                written => written,
            },
            omit_if_absent: true,
            counted: false,
            bytes: false,
            bound: None,
            with_module: None,
        }),
        _ => Err(syn::Error::new(
            field.span(),
            "cbor-static: a skipped field takes only `default`",
        )),
    }
}

/// An `other` field (R-128): it takes its map's unknown entries, so it has no key of its own and
/// takes no other attribute.
fn other(
    field: &syn::Field,
    ident: Ident,
    form: StructForm,
    attrs: FieldAttrs,
) -> syn::Result<Field> {
    match (form, attrs) {
        (StructForm::Array | StructForm::Sequence, _) => Err(syn::Error::new(
            field.span(),
            "cbor-static: `other` takes a map's unknown entries, so an `array` or `sequence` \
             struct takes none",
        )),
        (
            StructForm::Map { .. },
            FieldAttrs {
                rename: None,
                default: Fallback::Type,
                skip_if_none: false,
                role: _,
                key: None,
                bytes: None,
                borrow: None,
                bound: bound @ (None | Some(Bound::Len(Len::AtMost(_)))),
                with_module: None,
            },
        ) => Ok(Field {
            member: Member::Named(ident),
            ty: field.ty.clone(),
            key: Key::Other,
            fallback: Fallback::Type,
            omit_if_absent: true,
            counted: false,
            bytes: false,
            bound,
            with_module: None,
        }),
        (StructForm::Map { .. }, _) => Err(syn::Error::new(
            field.span(),
            "cbor-static: an `other` field takes no other field attribute but `max_len`",
        )),
    }
}

/// A tuple or newtype struct's fields, in order: never omitted, so every one is written, as serde
/// does.
pub fn positional(fields: &FieldsUnnamed) -> syn::Result<Vec<Field>> {
    within_limit(fields.unnamed.len())?;
    fields
        .unnamed
        .iter()
        .enumerate()
        .map(|(index, field)| lone(field, Member::Unnamed(Index::from(index))))
        .collect()
}

/// A field identified by its place alone: a tuple struct's, a newtype variant's, or a transparent
/// struct's one field. It takes `#[cbor(bytes)]`, `min_len`, `max_len`, `range`, `literal`, `with`
/// and `borrow`, and nothing else.
pub fn lone(field: &syn::Field, member: Member) -> syn::Result<Field> {
    match attrs::parse(&field.attrs)?
        .into_iter()
        .try_fold(FieldAttrs::default(), FieldAttrs::with)?
    {
        FieldAttrs {
            rename: None,
            default: Fallback::Type,
            skip_if_none: false,
            role: Role::Keyed,
            key: None,
            bytes,
            borrow,
            bound,
            with_module,
        } => borrowed(field, borrow.as_deref()).and_then(|()| {
            Ok(Field {
                member,
                ty: field.ty.clone(),
                key: Key::Position,
                fallback: Fallback::Type,
                omit_if_absent: false,
                counted: false,
                with_module: coded_with(field, with_module, [bytes.is_some(), bound.is_some()])?,
                bytes: as_byte_string(bytes, &field.ty),
                bound: bounded(
                    field,
                    (as_byte_string(bytes, &field.ty), &Fallback::Type),
                    bound,
                )?,
            })
        }),
        _ => Err(syn::Error::new(
            field.span(),
            "cbor-static: a positional field takes only `#[cbor(bytes)]`, `min_len`, `max_len`, \
             `range`, `literal`, `with` and `borrow`",
        )),
    }
}

/// A field's `with` module, which writes the field itself, so none of `bytes`, `min_len`,
/// `max_len`, `range`, `literal` and `skip_serializing_if` may say how, or whether: each of
/// `others` says whether one is given.
fn coded_with<const N: usize>(
    field: &syn::Field,
    with_module: Option<Path>,
    others: [bool; N],
) -> syn::Result<Option<Path>> {
    match (with_module, others.contains(&true)) {
        (Some(_), true) => Err(syn::Error::new(
            field.span(),
            "cbor-static: a `with` field's module writes it, so it takes no `bytes`, `min_len`, \
             `max_len`, `range`, `literal` or `skip_serializing_if`",
        )),
        (with_module, _) => Ok(with_module),
    }
}

/// A field's bound. `range` and `literal` check the value as its own type writes and reads it, so
/// a field written as its byte string takes neither; and neither they nor `min_len` take a
/// `default` that decoding writes without reading it.
fn bounded(
    field: &syn::Field,
    (bytes, fallback): (bool, &Fallback),
    bound: Option<Bound>,
) -> syn::Result<Option<Bound>> {
    match (bytes, fallback, bound) {
        (true, _, Some(Bound::Range(_) | Bound::Literal(_))) => Err(syn::Error::new(
            field.span(),
            "cbor-static: `range` and `literal` check a field as its own type writes it, so they \
             take no `bytes`",
        )),
        (_, Fallback::Default | Fallback::Path(_), Some(Bound::Range(_) | Bound::Literal(_))) => {
            Err(syn::Error::new(
                field.span(),
                "cbor-static: `range` and `literal` check each decoded value, and a `default` is \
                 written without one, so they take no `default`",
            ))
        }
        (
            _,
            Fallback::Default | Fallback::Path(_),
            Some(Bound::Len(Len::AtLeast(_) | Len::Between(..))),
        ) => Err(syn::Error::new(
            field.span(),
            "cbor-static: `min_len` checks each decoded value, and a `default` is written without \
             one, so it takes no `default`",
        )),
        (_, _, bound) => Ok(bound),
    }
}

/// `borrow` is a no-op, since a borrowing field decodes zero-copy anyway, but as in serde it needs a
/// lifetime of the field's type to borrow, and each lifetime it names must be one.
fn borrowed(field: &syn::Field, borrow: Option<&[String]>) -> syn::Result<()> {
    use quote::ToTokens as _;

    let has = lifetimes(field.ty.to_token_stream());
    match borrow {
        None => Ok(()),
        Some(_) if has.is_empty() => Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: `borrow` needs a field type with a lifetime",
        )),
        Some(named) if named.iter().all(|lifetime| has.contains(lifetime)) => Ok(()),
        Some(_) => Err(syn::Error::new(
            field.ty.span(),
            "cbor-static: `borrow` names a lifetime this field's type does not have",
        )),
    }
}

/// Whether a field of type `ty` holds a value of the type `ident`: it is `ident` or `Self`, or an
/// array, a tuple or a container of the vocabulary that holds one. A type the derive does not know,
/// such as `Id<Node>` or `PhantomData<Self>`, may name the type without holding it, and a path into
/// another module may name another type; rustc refuses the recursion through a raw view this
/// misses.
pub fn holds(ty: &Type, ident: &Ident) -> bool {
    use syn::{GenericArgument, PathArguments};

    const HOLDERS: [&str; 14] = [
        "Option",
        "Nullable",
        "Tagged",
        "SelfDescribed",
        "AnyTag",
        "Embedded",
        "Wrapped",
        "Bounded",
        "ArrayRef",
        "MapRef",
        "Vec",
        "LinearMap",
        "BTreeMap",
        "Box",
    ];
    match ty {
        Type::Path(path) if path.qself.is_none() && path.path.is_ident("Self") => true,
        Type::Path(path) if path.qself.is_none() => path.path.segments.last().is_some_and(|last| {
            names(&path.path, ident)
                || (HOLDERS.contains(&last.ident.to_string().as_str())
                    && matches!(&last.arguments, PathArguments::AngleBracketed(arguments)
                    if arguments.args.iter().any(|argument| {
                        matches!(argument, GenericArgument::Type(inner) if holds(inner, ident))
                    })))
        }),
        Type::Array(array) => holds(&array.elem, ident),
        Type::Tuple(tuple) => tuple.elems.iter().any(|elem| holds(elem, ident)),
        Type::Paren(inner) => holds(&inner.elem, ident),
        Type::Group(inner) => holds(&inner.elem, ident),
        _ => false,
    }
}

/// Whether `path` names `ident` as the module defining it does: `Node` or `self::Node`.
fn names(path: &syn::Path, ident: &Ident) -> bool {
    match path
        .segments
        .iter()
        .map(|segment| &segment.ident)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [name] => *name == ident,
        [module, name] => *module == "self" && *name == ident,
        _ => false,
    }
}

/// The lifetimes in `tokens` other than `'static`, as written: `'a`.
fn lifetimes(tokens: TokenStream) -> Vec<String> {
    use proc_macro2::TokenTree;

    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    trees
        .iter()
        .enumerate()
        .flat_map(|(at, tree)| {
            match tree {
            TokenTree::Group(group) => lifetimes(group.stream()),
            TokenTree::Ident(name)
                if name != "static"
                    && at.checked_sub(1).and_then(|before| trees.get(before)).is_some_and(
                        |before| matches!(before, TokenTree::Punct(tick) if tick.as_char() == '\''),
                    ) =>
            {
                vec![format!("'{name}")]
            }
            _ => vec![],
        }
        })
        .collect()
}

fn within_limit(fields: usize) -> syn::Result<()> {
    if fields > MAX_FIELDS {
        return Err(syn::Error::new(
            Span::call_site(),
            "cbor-static: at most 64 fields per struct",
        ));
    }
    Ok(())
}

/// Rejects every `#[cbor]` and `#[serde]` attribute in `attrs` but `max_encoded_len`.
pub fn bare(attrs: &[Attribute], position: &str) -> syn::Result<()> {
    attrs::parse(attrs)?
        .into_iter()
        .find(|attr| !matches!(attr.value, Attr::MaxEncodedLen))
        .map_or(Ok(()), |attr| {
            Err(syn::Error::new(
                attr.span,
                format!("cbor-static: {position} takes no attributes"),
            ))
        })
}

/// The `keys = Label` variant a field maps to: its name in `UpperCamelCase`, by Rust's naming
/// rules, which change case for any letter, where serde's `rename_all` (`Case`) changes only ASCII.
fn camel(field: &Ident) -> Ident {
    format_ident!(
        "{camel}",
        camel = field
            .unraw()
            .to_string()
            .split('_')
            .flat_map(|word| {
                word.chars()
                    .take(1)
                    .flat_map(char::to_uppercase)
                    .chain(word.chars().skip(1))
            })
            .collect::<String>(),
        span = field.span()
    )
}

/// Whether a field of type `ty` is written as its type's byte string under the attribute `bytes`
/// asks for it with: always under `#[cbor(bytes)]`, and under serde's `serde_bytes` unless it is a
/// `&[u8]`, which is a byte string natively (D-08a).
fn as_byte_string(bytes: Option<Bytes>, ty: &Type) -> bool {
    match bytes {
        None => false,
        Some(Bytes::Cbor) => true,
        Some(Bytes::SerdeBytes) => !is_byte_slice(ty),
    }
}

fn is_byte_slice(ty: &Type) -> bool {
    matches!(ungrouped(ty), Type::Reference(reference)
        if matches!(ungrouped(&reference.elem), Type::Slice(slice)
            if matches!(ungrouped(&slice.elem), Type::Path(path) if path.path.is_ident("u8"))))
}

/// `ty` without the parentheses, or the invisible group a macro's `$t:ty` adds, around it.
fn ungrouped(ty: &Type) -> &Type {
    match ty {
        Type::Group(group) => ungrouped(&group.elem),
        Type::Paren(paren) => ungrouped(&paren.elem),
        other => other,
    }
}

fn is_option(ty: &Type) -> bool {
    matches!(ty, Type::Path(path) if path.path.segments.last().is_some_and(|s| s.ident == "Option"))
}

pub fn check_name(name: &str, span: Span) -> syn::Result<()> {
    if name.len() > usize::from(u8::MAX) {
        return Err(syn::Error::new(
            span,
            "cbor-static: names are at most 255 bytes",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use quote::format_ident;
    use syn::{Type, parse_quote};

    use super::{Bytes, as_byte_string, holds};

    #[test]
    fn a_field_holds_its_type_directly_or_through_the_vocabulary() {
        let node = format_ident!("Node");
        let holding: [Type; 13] = [
            parse_quote!(Node),
            parse_quote!(Self),
            parse_quote!(self::Node),
            parse_quote!(Option<Self>),
            parse_quote!([Node; 2]),
            parse_quote!((u32, Node)),
            parse_quote!(cbor_static::ArrayRef<'a, Node<'a>>),
            parse_quote!(heapless::Vec<Option<Node>, 4>),
            parse_quote!(ArrayRef<'a, Nullable<Node<'a>>>),
            parse_quote!(ArrayRef<'a, cbor_static::Wrapped<self::Node<'a>>>),
            parse_quote!(MapRef<'a, u8, Embedded<Node<'a>>>),
            parse_quote!(Box<AnyTag<Bounded<Node, 2>>>),
            parse_quote!(BTreeMap<u8, Node>),
        ];
        for ty in holding {
            assert!(holds(&ty, &node), "{ty}", ty = quote::quote!(#ty));
        }
        let naming: [Type; 6] = [
            parse_quote!(Id<Node>),
            parse_quote!(core::marker::PhantomData<Self>),
            parse_quote!(other::Node),
            parse_quote!(crate::other::Node),
            parse_quote!(self::other::Node),
            parse_quote!(u32),
        ];
        for ty in naming {
            assert!(!holds(&ty, &node), "{ty}", ty = quote::quote!(#ty));
        }
    }

    #[test]
    fn serde_bytes_is_cbor_bytes_except_on_a_byte_slice() {
        let grouped = Type::Group(syn::TypeGroup {
            group_token: syn::token::Group::default(),
            elem: Box::new(parse_quote!(&'a [u8])),
        });
        let slices: [Type; 4] = [
            parse_quote!(&[u8]),
            parse_quote!(&'a [u8]),
            parse_quote!((&'a [u8])),
            grouped,
        ];
        for ty in slices {
            assert!(!as_byte_string(Some(Bytes::SerdeBytes), &ty));
            assert!(as_byte_string(Some(Bytes::Cbor), &ty));
        }
        let owned: [Type; 3] = [
            parse_quote!([u8; 4]),
            parse_quote!(Vec<u8>),
            parse_quote!(&'a [u16]),
        ];
        for ty in owned {
            assert!(as_byte_string(Some(Bytes::SerdeBytes), &ty));
        }
        assert!(!as_byte_string(None, &parse_quote!([u8; 4])));
    }
}
