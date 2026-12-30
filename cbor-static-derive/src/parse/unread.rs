//! Why the derive doesn't read an attribute: serde takes it in a form that the derive has nothing
//! for, or it is wrong wherever it stands.

use syn::meta::ParseNestedMeta;
use syn::{ExprPath, LitStr, Path};

use super::attrs::{Attr, Spanned};

/// An attribute that the derive can't read: an `error`, unless it is `#[serde]`'s and `#[cbor]`
/// settles what it is `about`.
pub struct Unread {
    pub about: About,
    /// An attribute that goes where this one would, if the derive reads one.
    like: Option<Attr>,
    error: syn::Error,
}

impl Spanned<Unread> {
    /// Its error, or `with`'s, if that takes no attribute like it.
    pub fn refusal<T: Default>(
        self,
        with: impl Fn(T, Spanned<Attr>) -> syn::Result<T>,
    ) -> syn::Error {
        let Self { value, span, cbor } = self;
        value
            .like
            .and_then(|value| with(T::default(), Spanned { value, span, cbor }).err())
            .unwrap_or(value.error)
    }
}

/// What an attribute says something about.
#[derive(Clone, Copy)]
pub enum About {
    /// What a field or a variant is called.
    Name,
    /// What its fields or variants are called.
    NamesWithin,
    /// A field's value where its input has none.
    Default,
    /// How a field's value is written and read.
    Coding,
    /// Which of a field's values are left out.
    Omission,
    /// What only a field that is there has a use for.
    Presence,
}

/// Why an attribute has no value.
pub enum Refusal {
    Unread(Unread),
    Invalid(syn::Error),
}

impl From<syn::Error> for Refusal {
    fn from(error: syn::Error) -> Self {
        Self::Invalid(error)
    }
}

/// The path of a `default = "path"`, which names a function by a plain path.
pub fn default(meta: &ParseNestedMeta) -> Result<Path, Refusal> {
    let function = meta.value()?.parse::<LitStr>()?.parse::<ExprPath>()?;
    if function.qself.is_some() {
        return Err(unread(
            meta,
            About::Default,
            "`default` takes the path of a function, with no `<…>` before it",
        ));
    }
    Ok(function.path)
}

/// `name = "path"` for the one `path` that the derive reads; `message` says so of any other.
pub fn only(
    meta: &ParseNestedMeta,
    path: &str,
    about: About,
    message: &str,
) -> Result<(), Refusal> {
    let given = meta.value()?.parse::<LitStr>()?;
    given.parse::<ExprPath>()?;
    if given.value() == path {
        Ok(())
    } else {
        Err(unread(meta, about, message))
    }
}

/// Why the derive reads the attribute `name` in no form, or not in this one.
pub fn refused(meta: &ParseNestedMeta, name: &str, cbor: bool) -> syn::Result<Refusal> {
    use syn::token::Paren;

    use super::attrs::case;

    let unsupported = format!("`{name}` is an unsupported attribute");
    let one_name = format!(
        "`{name}` is the same in both directions, so it takes no `serialize` or `deserialize`"
    );
    match (name, cbor) {
        ("rename", _) => {
            by_direction(meta, |_| Ok(()))?;
            Ok(unread(meta, About::Name, &one_name))
        }
        ("rename_all", _) => {
            by_direction(meta, |rule| case(rule).map(|_| ()))?;
            Ok(unread(meta, About::NamesWithin, &one_name))
        }
        ("skip_serializing" | "skip_deserializing", _) => Ok(unread(
            meta,
            About::Presence,
            "a field is skipped in both directions or not at all; use `skip`",
        )),
        ("alias", false) => {
            meta.value()?.parse::<LitStr>()?;
            Ok(unread(meta, About::Name, &unsupported))
        }
        ("serialize_with" | "deserialize_with", false) => {
            meta.value()?.parse::<LitStr>()?.parse::<ExprPath>()?;
            Ok(unread(meta, About::Coding, &unsupported))
        }
        ("bound", false) => {
            if meta.input.peek(Paren) {
                by_direction(meta, predicates)?;
            } else {
                predicates(&meta.value()?.parse()?)?;
            }
            Ok(unread(meta, About::Presence, &unsupported))
        }
        ("getter", false) => {
            meta.value()?.parse::<LitStr>()?.parse::<ExprPath>()?;
            Ok(unread(meta, About::Presence, &unsupported))
        }
        _ => Err(meta.error(format!("cbor-static: {unsupported}"))),
    }
}

/// `name(serialize = "…", deserialize = "…")`, with either or both, each of which `check` takes.
fn by_direction(
    meta: &ParseNestedMeta,
    check: impl Fn(&LitStr) -> syn::Result<()>,
) -> syn::Result<()> {
    meta.parse_nested_meta(|direction| {
        if direction.path.is_ident("serialize") || direction.path.is_ident("deserialize") {
            check(&direction.value()?.parse()?)
        } else {
            Err(direction.error("cbor-static: the directions are `serialize` and `deserialize`"))
        }
    })
}

/// Checks what a `bound` holds: the predicates of a `where` clause.
fn predicates(bound: &LitStr) -> syn::Result<()> {
    use syn::punctuated::Punctuated;
    use syn::{Token, WherePredicate};

    bound
        .parse_with(Punctuated::<WherePredicate, Token![,]>::parse_terminated)
        .map(|_| ())
}

/// The attribute that was just parsed, unread for the reason in `message`.
fn unread(meta: &ParseNestedMeta, about: About, message: &str) -> Refusal {
    Refusal::Unread(Unread {
        about,
        like: like(&meta.path),
        error: meta.error(format!("cbor-static: {message}")),
    })
}

fn like(path: &Path) -> Option<Attr> {
    use super::case::Case;

    if path.is_ident("rename") {
        Some(Attr::Rename(String::new()))
    } else if path.is_ident("rename_all") {
        Some(Attr::RenameAll(Case::Snake))
    } else if path.is_ident("skip_serializing") || path.is_ident("skip_deserializing") {
        Some(Attr::Skip)
    } else {
        None
    }
}
