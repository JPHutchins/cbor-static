//! `#[cbor(...)]` and `#[serde(...)]` attributes. `#[serde]` accepts only serde's own spellings;
//! `#[cbor]` accepts every attribute and overrides.

use cbor_static_codegen::__private::ungrouped;
use cbor_static_codegen::{Bound, Fallback, Len, Mode};
use proc_macro2::Span;
use syn::{Attribute, Expr, ExprLit, ExprRange, Lit, LitStr, Path};

use super::case::Case;

/// One attribute and where it was written.
pub struct Spanned<T> {
    pub value: T,
    pub span: Span,
}

pub enum Attr {
    Rename(String),
    RenameAll(Case),
    /// `default`, or with a path, `default = "path"`.
    Default(Option<Path>),
    SkipIfNone,
    Skip,
    /// `borrow`, or `borrow = "'a + 'b"` with the lifetimes it names.
    Borrow(Vec<String>),
    Transparent,
    OffsetOfEnum,
    /// `deterministic` or `length_first`.
    Order(Mode),
    Flatten,
    Other,
    Key(KeyLit),
    Keys(Path),
    Array,
    Sequence,
    Index,
    CborTag(u64),
    DenyUnknownFields,
    Bytes(Bytes),
    Tag(String),
    Content(String),
    Untagged,
    ByKeys,
    /// `min_len = M`, `max_len = N`, `range = a..=b` or `literal = v`.
    Bound(Box<Bound>),
    /// `max_encoded_len`: the item implements `MaxEncodedLen`.
    MaxEncodedLen,
    /// `streaming`: the item's slice calls use the streaming engine.
    Streaming,
    /// `with = module`: the module's `encode` and `decode` write and read the field.
    With(Path),
}

/// Which attribute asks for a field's byte-string encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bytes {
    /// `#[cbor(bytes)]`.
    Cbor,
    /// `#[serde(with = "serde_bytes")]`, which a `&[u8]` needs only through serde.
    SerdeBytes,
}

pub enum KeyLit {
    Int(i64),
    Text(String),
}

#[derive(Default)]
pub struct StructAttrs {
    pub keys: Option<Path>,
    pub positional: Option<Positional>,
    pub deny_unknown_fields: bool,
    pub rename_all: Option<Case>,
    pub transparent: bool,
    pub order: Option<Mode>,
}

/// `array` or `sequence`: a struct's fields by their places, in an array or as a sequence.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Positional {
    Array,
    Sequence,
}

#[derive(Default)]
pub struct EnumAttrs {
    pub form: FormAttrs,
    pub rename_all: Option<Case>,
    pub offset_of_enum: bool,
    pub order: Option<Mode>,
}

/// The attributes that choose an enum's representation.
#[derive(Default)]
pub struct FormAttrs {
    pub index: bool,
    pub tag: Option<String>,
    pub content: Option<String>,
    pub untagged: bool,
    /// `by_keys`: an untagged enum's map variants told apart by the keys a map holds.
    pub by_keys: bool,
}

#[derive(Default)]
pub struct FieldAttrs {
    pub rename: Option<String>,
    pub default: Fallback,
    pub skip_if_none: bool,
    pub role: Role,
    pub key: Option<KeyLit>,
    pub bytes: Option<Bytes>,
    /// The lifetimes `borrow` names; empty for every one the field's type has.
    pub borrow: Option<Vec<String>>,
    pub bound: Option<Bound>,
    pub with_module: Option<Path>,
}

/// Whether a field is written under a key of its own, `skip`ped, `flatten`ed into its struct's
/// map, or takes the map's `other` entries.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Keyed,
    Skip,
    Flatten,
    Other,
}

#[derive(Default)]
pub struct VariantAttrs {
    pub rename: Option<String>,
    pub cbor_tag: Option<u64>,
    /// `#[cbor(array)]`: a struct variant's fields as an `array` struct's.
    pub array: bool,
}

impl StructAttrs {
    pub fn with(self, attr: Spanned<Attr>) -> syn::Result<Self> {
        match attr.value {
            Attr::Keys(keys) => Ok(Self {
                keys: Some(keys),
                ..self
            }),
            Attr::Array => Ok(Self {
                positional: Some(positional(self.positional, Positional::Array, attr.span)?),
                ..self
            }),
            Attr::Sequence => Ok(Self {
                positional: Some(positional(
                    self.positional,
                    Positional::Sequence,
                    attr.span,
                )?),
                ..self
            }),
            Attr::DenyUnknownFields => Ok(Self {
                deny_unknown_fields: true,
                ..self
            }),
            Attr::RenameAll(case) => Ok(Self {
                rename_all: Some(case),
                ..self
            }),
            Attr::Transparent => Ok(Self {
                transparent: true,
                ..self
            }),
            Attr::Order(mode) => Ok(Self {
                order: Some(ordered(self.order, mode, attr.span)?),
                ..self
            }),
            Attr::MaxEncodedLen | Attr::Streaming => Ok(self),
            _ => Err(misplaced(attr.span, "a struct")),
        }
    }
}

impl EnumAttrs {
    pub fn with(self, attr: Spanned<Attr>) -> syn::Result<Self> {
        match attr.value {
            Attr::Index => Ok(Self {
                form: FormAttrs {
                    index: true,
                    ..self.form
                },
                ..self
            }),
            Attr::Tag(tag) => Ok(Self {
                form: FormAttrs {
                    tag: Some(tag),
                    ..self.form
                },
                ..self
            }),
            Attr::Content(content) => Ok(Self {
                form: FormAttrs {
                    content: Some(content),
                    ..self.form
                },
                ..self
            }),
            Attr::Untagged => Ok(Self {
                form: FormAttrs {
                    untagged: true,
                    ..self.form
                },
                ..self
            }),
            Attr::ByKeys => Ok(Self {
                form: FormAttrs {
                    by_keys: true,
                    ..self.form
                },
                ..self
            }),
            Attr::RenameAll(case) => Ok(Self {
                rename_all: Some(case),
                ..self
            }),
            Attr::OffsetOfEnum => Ok(Self {
                offset_of_enum: true,
                ..self
            }),
            Attr::Order(mode) => Ok(Self {
                order: Some(ordered(self.order, mode, attr.span)?),
                ..self
            }),
            Attr::MaxEncodedLen | Attr::Streaming => Ok(self),
            _ => Err(misplaced(attr.span, "an enum")),
        }
    }
}

impl FieldAttrs {
    pub fn with(self, attr: Spanned<Attr>) -> syn::Result<Self> {
        match attr.value {
            Attr::Rename(rename) => Ok(Self {
                rename: Some(rename),
                ..self
            }),
            Attr::Default(path) => Ok(Self {
                default: path.map_or(Fallback::Default, Fallback::Path),
                ..self
            }),
            Attr::SkipIfNone => Ok(Self {
                skip_if_none: true,
                ..self
            }),
            Attr::Skip => Ok(Self {
                role: role(self.role, Role::Skip, attr.span)?,
                ..self
            }),
            Attr::Borrow(lifetimes) => Ok(Self {
                borrow: Some(lifetimes),
                ..self
            }),
            Attr::Key(key) => Ok(Self {
                key: Some(key),
                ..self
            }),
            Attr::Bytes(bytes) => Ok(Self {
                bytes: Some(bytes),
                ..self
            }),
            Attr::Flatten => Ok(Self {
                role: role(self.role, Role::Flatten, attr.span)?,
                ..self
            }),
            Attr::Other => Ok(Self {
                role: role(self.role, Role::Other, attr.span)?,
                ..self
            }),
            Attr::Bound(bound) => Ok(Self {
                bound: Some(match self.bound {
                    None => *bound,
                    Some(held) => joined(held, *bound).ok_or_else(|| {
                        syn::Error::new(
                            attr.span,
                            "cbor-static: a field takes at most one `min_len` and one `max_len`, \
                             or one `range` or `literal`",
                        )
                    })?,
                }),
                ..self
            }),
            Attr::With(module) => Ok(Self {
                with_module: Some(module),
                ..self
            }),
            _ => Err(misplaced(attr.span, "a field")),
        }
    }
}

impl VariantAttrs {
    pub fn with(self, attr: Spanned<Attr>) -> syn::Result<Self> {
        match attr.value {
            Attr::Rename(rename) => Ok(Self {
                rename: Some(rename),
                ..self
            }),
            Attr::CborTag(tag) => Ok(Self {
                cbor_tag: Some(tag),
                ..self
            }),
            Attr::Array => Ok(Self {
                array: true,
                ..self
            }),
            _ => Err(misplaced(attr.span, "a variant")),
        }
    }
}

/// The `#[cbor]` and `#[serde]` attributes in `attrs`, in order: each given once in either, and
/// `#[cbor]`'s alone where both give one.
pub fn parse(attrs: &[Attribute]) -> syn::Result<Vec<Spanned<Attr>>> {
    use core::mem::discriminant;

    use cbor_static_codegen::__private::clash;

    let given = given(attrs)?;
    if let Some((_, again)) = clash(&given, |first, again| {
        (first.cbor, &first.name) == (again.cbor, &again.name)
    }) {
        return Err(syn::Error::new(
            again.attr.span,
            format!("cbor-static: `{name}` is given twice", name = again.name),
        ));
    }
    let overriding: Vec<_> = given
        .iter()
        .filter(|each| each.cbor)
        .map(|each| (each.name.clone(), discriminant(&each.attr.value)))
        .collect();
    let overridden = |each: &Given| {
        overriding
            .iter()
            .any(|(name, attr)| *name == each.name || *attr == discriminant(&each.attr.value))
    };
    Ok(given
        .into_iter()
        .filter(|each| each.cbor || !overridden(each))
        .map(|each| each.attr)
        .collect())
}

/// An attribute as it is given: by which name, and whether in `#[cbor]` or in `#[serde]`.
struct Given {
    name: String,
    cbor: bool,
    attr: Spanned<Attr>,
}

fn given(attrs: &[Attribute]) -> syn::Result<Vec<Given>> {
    use syn::LitInt;

    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("cbor") || attr.path().is_ident("serde"))
        .try_fold(Vec::new(), |mut parsed, attr| {
            let cbor = attr.path().is_ident("cbor");
            attr.parse_nested_meta(|meta| {
                let span = meta
                    .path
                    .get_ident()
                    .map_or_else(Span::call_site, syn::Ident::span);
                let name = meta
                    .path
                    .get_ident()
                    .map_or_else(String::new, ToString::to_string);
                let value = match (name.as_str(), cbor) {
                    ("rename", _) => Attr::Rename(meta.value()?.parse::<LitStr>()?.value()),
                    ("rename_all", _) => Attr::RenameAll(rename_all(&meta)?),
                    ("default", _) if meta.input.peek(syn::Token![=]) => {
                        Attr::Default(Some(meta.value()?.parse::<LitStr>()?.parse::<Path>()?))
                    }
                    ("default", _) => Attr::Default(None),
                    ("skip_serializing_if", _) => {
                        if meta.value()?.parse::<LitStr>()?.value() != "Option::is_none" {
                            return Err(meta.error(
                                "cbor-static: only `skip_serializing_if = \"Option::is_none\"`",
                            ));
                        }
                        Attr::SkipIfNone
                    }
                    ("skip", _) => Attr::Skip,
                    ("borrow", _) if meta.input.peek(syn::Token![=]) => Attr::Borrow(
                        meta.value()?
                            .parse::<LitStr>()?
                            .value()
                            .split('+')
                            .map(|lifetime| lifetime.trim().to_owned())
                            .collect(),
                    ),
                    ("borrow", _) => Attr::Borrow(Vec::new()),
                    ("transparent", _) => Attr::Transparent,
                    ("flatten", _) => Attr::Flatten,
                    ("skip_serializing" | "skip_deserializing", _) => {
                        return Err(meta.error(
                            "cbor-static: a field is skipped in both directions or not at all; \
                             use `skip`",
                        ));
                    }
                    ("deny_unknown_fields", _) => Attr::DenyUnknownFields,
                    ("tag", _) => Attr::Tag(meta.value()?.parse::<LitStr>()?.value()),
                    ("content", _) => Attr::Content(meta.value()?.parse::<LitStr>()?.value()),
                    ("untagged", _) => Attr::Untagged,
                    ("by_keys", true) => Attr::ByKeys,
                    ("key", true) => Attr::Key(key(&meta.value()?.parse::<Expr>()?)?),
                    ("keys", true) => Attr::Keys(meta.value()?.parse::<Path>()?),
                    ("array", true) => Attr::Array,
                    ("sequence", true) => Attr::Sequence,
                    ("bytes", true) => Attr::Bytes(Bytes::Cbor),
                    ("index", true) => Attr::Index,
                    ("offset_of_enum", true) => Attr::OffsetOfEnum,
                    ("other", true) => Attr::Other,
                    ("deterministic", true) => Attr::Order(Mode::Bytewise),
                    ("length_first", true) => Attr::Order(Mode::LengthFirst),
                    ("max_len", true) => bound(Bound::Len(Len::AtMost(meta.value()?.parse()?))),
                    ("min_len", true) => bound(Bound::Len(Len::AtLeast(meta.value()?.parse()?))),
                    ("range", true) => bound(Bound::Range(range(&meta)?)),
                    ("literal", true) => bound(Bound::Literal(meta.value()?.parse()?)),
                    ("max_encoded_len", true) => Attr::MaxEncodedLen,
                    ("streaming", true) => Attr::Streaming,
                    ("with", true) => Attr::With(meta.value()?.parse::<Path>()?),
                    ("with", false) => {
                        if meta.value()?.parse::<LitStr>()?.value() != "serde_bytes" {
                            return Err(meta.error(
                                "cbor-static: under `#[serde]`, only `with = \"serde_bytes\"`",
                            ));
                        }
                        Attr::Bytes(Bytes::SerdeBytes)
                    }
                    ("cbor_tag", true) => {
                        Attr::CborTag(meta.value()?.parse::<LitInt>()?.base10_parse()?)
                    }
                    _ => {
                        return Err(meta
                            .error(format!("cbor-static: `{name}` is an unsupported attribute")));
                    }
                };
                parsed.push(Given {
                    name,
                    cbor,
                    attr: Spanned { value, span },
                });
                Ok(())
            })?;
            Ok(parsed)
        })
}

/// The case a `rename_all` names.
fn rename_all(meta: &syn::meta::ParseNestedMeta) -> syn::Result<Case> {
    use super::case::RULES;

    let rule = meta.value()?.parse::<LitStr>()?;
    Case::named(&rule.value()).ok_or_else(|| {
        syn::Error::new(
            rule.span(),
            format!(
                "cbor-static: `rename_all` is one of {rules}",
                rules = RULES.map(|(name, _)| format!("\"{name}\"")).join(", ")
            ),
        )
    })
}

fn bound(bound: Bound) -> Attr {
    Attr::Bound(Box::new(bound))
}

/// `held` and `more` as one bound: a `min_len` and a `max_len`, each given once.
fn joined(held: Bound, more: Bound) -> Option<Bound> {
    match (held, more) {
        (Bound::Len(Len::AtMost(max)), Bound::Len(Len::AtLeast(min)))
        | (Bound::Len(Len::AtLeast(min)), Bound::Len(Len::AtMost(max))) => {
            Some(Bound::Len(Len::Between(min, max)))
        }
        (
            Bound::Len(_) | Bound::Range(_) | Bound::Literal(_),
            Bound::Len(_) | Bound::Range(_) | Bound::Literal(_),
        ) => None,
    }
}

/// A `range` attribute's value, which must be written as a range with a start, an end or both.
fn range(meta: &syn::meta::ParseNestedMeta) -> syn::Result<ExprRange> {
    use cbor_static_codegen::__private::TAKES_A_RANGE;

    match ungrouped(&meta.value()?.parse()?) {
        Expr::Range(range) if range.start.is_some() || range.end.is_some() => Ok(range.clone()),
        _ => Err(meta.error(TAKES_A_RANGE)),
    }
}

/// A field key: a string, or an integer literal that may be negated.
fn key(expr: &Expr) -> syn::Result<KeyLit> {
    match ungrouped(expr) {
        Expr::Lit(ExprLit {
            lit: Lit::Str(text),
            ..
        }) => Ok(KeyLit::Text(text.value())),
        int => integer(int)?
            .try_into()
            .map(KeyLit::Int)
            .map_err(|_| outside_i64(int)),
    }
}

/// An integer literal that may be negated, in a type that holds the digits of every `i64` without
/// their sign.
fn integer(expr: &Expr) -> syn::Result<i128> {
    use syn::{ExprUnary, UnOp};

    match ungrouped(expr) {
        Expr::Lit(ExprLit {
            lit: Lit::Int(int), ..
        }) => int.base10_parse().map_err(|_| outside_i64(int)),
        Expr::Unary(ExprUnary {
            op: UnOp::Neg(_),
            expr,
            ..
        }) => integer(expr).map(|int| -int),
        other => Err(syn::Error::new_spanned(
            other,
            "cbor-static: a key is an integer or a string",
        )),
    }
}

fn outside_i64(key: impl quote::ToTokens) -> syn::Error {
    syn::Error::new_spanned(
        key,
        format!(
            "cbor-static: an integer key is from {least} to {most}",
            least = i64::MIN,
            most = i64::MAX
        ),
    )
}

/// A field takes one of `skip`, `flatten` and `other`.
fn role(already: Role, role: Role, span: Span) -> syn::Result<Role> {
    match already {
        Role::Keyed => Ok(role),
        Role::Skip | Role::Flatten | Role::Other => Err(syn::Error::new(
            span,
            "cbor-static: a field takes one of `skip`, `flatten` and `other`",
        )),
    }
}

/// A type takes one key order.
fn ordered(already: Option<Mode>, mode: Mode, span: Span) -> syn::Result<Mode> {
    match already {
        None => Ok(mode),
        Some(_) => Err(syn::Error::new(
            span,
            "cbor-static: `deterministic` and `length_first` are mutually exclusive",
        )),
    }
}

fn positional(
    already: Option<Positional>,
    form: Positional,
    span: Span,
) -> syn::Result<Positional> {
    match already {
        Some(other) if other != form => Err(syn::Error::new(
            span,
            "cbor-static: a struct is an `array` or a `sequence`, not both",
        )),
        Some(_) | None => Ok(form),
    }
}

fn misplaced(span: Span, position: &str) -> syn::Error {
    syn::Error::new(
        span,
        format!("cbor-static: this attribute does not apply to {position}"),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn cbor_bytes_overrides_serde_bytes_in_either_order() {
        use syn::{Attribute, parse_quote};

        use super::{Bytes, FieldAttrs, parse};

        let cbor: Attribute = parse_quote!(#[cbor(bytes)]);
        let serde: Attribute = parse_quote!(#[serde(with = "serde_bytes")]);
        for attrs in [[cbor.clone(), serde.clone()], [serde, cbor]] {
            let bytes = parse(&attrs)
                .and_then(|parsed| {
                    parsed
                        .into_iter()
                        .try_fold(FieldAttrs::default(), FieldAttrs::with)
                })
                .map(|field| field.bytes);
            assert_eq!(bytes.ok(), Some(Some(Bytes::Cbor)));
        }
    }
}
