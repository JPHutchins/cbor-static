use cbor_static_codegen::{Field, Key, StructForm};
use proc_macro2::TokenStream;
use syn::ext::IdentExt;
use syn::spanned::Spanned as _;
use syn::{Attribute, Fields, Ident, LitStr, Member, Type};

use super::attrs::{self, Bytes, KeyLit};
use super::case::Case;

/// What a struct's own attributes say of its fields' keys.
pub struct Naming {
    pub form: StructForm,
    /// `keys = Label`: each is the enum's variant named as the field.
    pub labelled: bool,
    /// `#[cbor]` settles every field's key or place, whatever `#[serde]` renames one.
    pub settled: bool,
    pub rename_all: Option<Case>,
}

impl Naming {
    pub const fn by_place(settled: bool) -> Self {
        Self {
            form: StructForm::Array,
            labelled: false,
            settled,
            rename_all: None,
        }
    }
}

/// A struct's or a variant's fields, as declared.
pub fn fields_of(fields: &Fields, naming: &Naming) -> syn::Result<Vec<Field>> {
    use syn::Index;

    fields
        .iter()
        .enumerate()
        .map(|(at, field)| {
            field_of(
                field,
                field
                    .ident
                    .clone()
                    .map_or_else(|| Member::Unnamed(Index::from(at)), Member::Named),
                naming,
            )
        })
        .collect()
}

fn field_of(field: &syn::Field, member: Member, naming: &Naming) -> syn::Result<Field> {
    use cbor_static_codegen::__private::{alone, is_named};

    use super::attrs::{FieldAttrs, Role};
    use super::settled::Settled;

    let attrs = Settled {
        itself: naming.settled,
        within: false,
    }
    .parse(&field.attrs, FieldAttrs::with)?
    .0
    .into_iter()
    .try_fold(FieldAttrs::default(), FieldAttrs::with)?;
    borrowed(field, attrs.borrow.as_deref())?;
    let named = attrs.key.is_some() || attrs.rename.is_some() || attrs.borrow.is_some();
    let key = match attrs.role {
        Role::Keyed => key(naming, &member, attrs.key, attrs.rename)
            .map_err(|message| syn::Error::new(field.span(), message))?,
        Role::Skip => Key::Skipped,
        Role::Flatten if naming.form == StructForm::Sequence && is_named(&field.ty, "Vec") => {
            Key::Repeated
        }
        Role::Flatten => Key::Flattened,
        Role::Other => Key::Other,
    };
    if let (Some(message), true) = (alone(&key), named) {
        return Err(syn::Error::new(field.span(), message));
    }
    Ok(Field {
        member,
        span: field.span(),
        ty: field.ty.clone(),
        bytes: attrs.bytes.is_some_and(|bytes| {
            as_byte_string(bytes, &field.ty) || alone(&key).is_some() || attrs.with_module.is_some()
        }),
        key,
        default: attrs.default,
        skip_if_none: attrs.skip_if_none,
        bound: attrs.bound,
        with_module: attrs.with_module,
    })
}

/// A field's key: `keys`' variant, its own `key` or `rename`, or its identifier under `rename_all`,
/// or its place; else what is wrong with its attributes.
fn key(
    naming: &Naming,
    member: &Member,
    key: Option<KeyLit>,
    rename: Option<String>,
) -> Result<Key, &'static str> {
    match (naming.labelled, key, rename) {
        (true, Some(_), _) | (true, _, Some(_)) => {
            Err("cbor-static: `keys` names every key; drop this field's `key` or `rename`")
        }
        (false, Some(_), Some(_)) => Err("cbor-static: a field takes `key` or `rename`, not both"),
        (false, Some(KeyLit::Int(int)), None) => Ok(Key::Int(int)),
        (false, Some(KeyLit::Text(text)), None) | (false, None, Some(text)) => Ok(Key::Text(text)),
        (labelled, None, None) => Ok(match (naming.form, member, labelled) {
            (StructForm::Map { .. }, Member::Named(ident), true) => {
                Key::Label(camel(ident).map_err(|_| {
                    "cbor-static: `keys` names a label after each field, and this field's, in \
                     `UpperCamelCase`, would be no identifier; rename the field"
                })?)
            }
            (StructForm::Map { .. }, Member::Named(ident), false) => Key::Text(
                naming
                    .rename_all
                    .unwrap_or(Case::Snake)
                    .field(&ident.unraw().to_string()),
            ),
            (StructForm::Map { .. }, Member::Unnamed(_), _)
            | (StructForm::Array | StructForm::Sequence, ..) => Key::Position,
        }),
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

pub fn borrowed_lifetimes(borrow: &LitStr) -> syn::Result<Vec<String>> {
    use syn::punctuated::Punctuated;
    use syn::{Lifetime, Token};

    let named = borrow.parse_with(Punctuated::<Lifetime, Token![+]>::parse_terminated)?;
    if named.is_empty() {
        return Err(syn::Error::new(
            borrow.span(),
            "cbor-static: `borrow` names at least one lifetime",
        ));
    }
    Ok(named.iter().map(ToString::to_string).collect())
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

/// Rejects every `#[cbor]` and `#[serde]` attribute in `attrs` but `max_encoded_len` and
/// `streaming`.
pub fn bare(attrs: &[Attribute], position: &str) -> syn::Result<()> {
    use super::attrs::{Attr, Parsed, Spanned};

    let with = |(), attr: Spanned<Attr>| match attr.value {
        Attr::MaxEncodedLen | Attr::Streaming => Ok(()),
        _ => Err(syn::Error::new(
            attr.span,
            format!("cbor-static: {position} takes no attributes"),
        )),
    };
    let Parsed { read, unread } = attrs::parse(attrs)?;
    if let Some(unread) = unread.into_iter().next() {
        return Err(unread.refusal(with));
    }
    read.into_iter().try_fold((), with)
}

/// The `keys = Label` variant a field maps to: its name in `UpperCamelCase`, by Rust's naming
/// rules, which change case for any letter, where serde's `rename_all` (`Case`) changes only ASCII.
fn camel(field: &Ident) -> syn::Result<Ident> {
    syn::parse_str::<Ident>(
        &field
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
    )
    .map(|label| Ident::new(&label.to_string(), field.span()))
}

/// A `&[u8]` is a byte string natively, so serde's `serde_bytes` changes nothing there.
fn as_byte_string(bytes: Bytes, ty: &Type) -> bool {
    match bytes {
        Bytes::Cbor => true,
        Bytes::SerdeBytes => !is_byte_slice(ty),
    }
}

fn is_byte_slice(ty: &Type) -> bool {
    use cbor_static_codegen::__private::ungrouped_type;

    matches!(ungrouped_type(ty), Type::Reference(reference)
        if matches!(ungrouped_type(&reference.elem), Type::Slice(slice)
            if matches!(ungrouped_type(&slice.elem), Type::Path(path) if path.path.is_ident("u8"))))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use syn::parse_quote;

    const SKIPPED: &str = "a skipped field takes only `default`";
    const FLATTENED: &str = "a `flatten` field takes no other field attribute";
    const OTHER: &str = "an `other` field takes no other field attribute but `max_len`";

    #[rstest]
    #[case::key_beside_skip(parse_quote!(#[cbor(skip, key = 1)]), SKIPPED)]
    #[case::rename_beside_skip(parse_quote!(#[serde(skip, rename = "other")]), SKIPPED)]
    #[case::borrow_beside_skip(parse_quote!(#[serde(skip, borrow)]), SKIPPED)]
    #[case::borrow_beside_flatten(parse_quote!(#[serde(flatten, borrow)]), FLATTENED)]
    #[case::borrow_beside_other(parse_quote!(#[cbor(other, borrow)]), OTHER)]
    #[case::serde_bytes_beside_skip(parse_quote!(#[serde(skip, with = "serde_bytes")]), SKIPPED)]
    #[case::serde_bytes_beside_flatten(
        parse_quote!(#[serde(flatten, with = "serde_bytes")]),
        FLATTENED
    )]
    #[case::serde_bytes_beside_other(
        parse_quote!(#[cbor(other)] #[serde(with = "serde_bytes")]),
        OTHER
    )]
    fn an_attribute_that_the_model_would_lose_is_refused(
        #[case] attributes: Attributes,
        #[case] reason: &str,
    ) {
        use crate::{Directions, codec};

        let Attributes(attributes) = attributes;
        let refusal = codec(
            &parse_quote!(
                struct Holder<'a> {
                    #(#attributes)*
                    raw: &'a [u8],
                }
            ),
            Directions::Both,
        )
        .expect_err("a refused field");
        assert!(refusal.to_string().contains(reason), "{refusal}");
    }

    struct Attributes(Vec<syn::Attribute>);

    impl syn::parse::Parse for Attributes {
        fn parse(input: syn::parse::ParseStream) -> syn::Result<Self> {
            input.call(syn::Attribute::parse_outer).map(Self)
        }
    }

    #[test]
    fn serde_bytes_is_cbor_bytes_except_on_a_byte_slice() {
        use syn::Type;

        use super::{Bytes, as_byte_string};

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
            assert!(!as_byte_string(Bytes::SerdeBytes, &ty));
            assert!(as_byte_string(Bytes::Cbor, &ty));
        }
        let owned: [Type; 3] = [
            parse_quote!([u8; 4]),
            parse_quote!(Vec<u8>),
            parse_quote!(&'a [u16]),
        ];
        for ty in owned {
            assert!(as_byte_string(Bytes::SerdeBytes, &ty));
        }
    }
}
