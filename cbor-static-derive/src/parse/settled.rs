//! What `#[cbor]` settles, whatever `#[serde]` says of the same thing.

use syn::Attribute;

use super::attrs::{Attr, Spanned, parse};

/// What `#[cbor]` settles, which leaves `#[serde]`'s names for it unused.
#[derive(Clone, Copy, Default)]
pub struct Settled {
    /// How a field or a variant is told from its siblings, so its `rename`.
    pub itself: bool,
    /// How its fields or variants are told apart, so its `rename_all` and each one's `rename`.
    pub within: bool,
}

impl Settled {
    /// The attributes in `attrs` but those unused, and what they settle beyond what is settled
    /// around them.
    pub fn parse(self, attrs: &[Attribute]) -> syn::Result<(Vec<Spanned<Attr>>, Self)> {
        let given = parse(attrs)?;
        let settled = Self {
            itself: self.itself
                || in_cbor(&given, |attr| {
                    matches!(
                        attr,
                        Attr::Key(_) | Attr::Skip | Attr::Flatten | Attr::Other
                    )
                }),
            within: self.within
                || in_cbor(&given, |attr| {
                    matches!(
                        attr,
                        Attr::Keys(_)
                            | Attr::Array
                            | Attr::Sequence
                            | Attr::Transparent
                            | Attr::Index
                            | Attr::Untagged
                    )
                }),
        };
        Ok((
            without_serdes(given, |attr| match attr {
                Attr::Rename(_) => settled.itself,
                Attr::RenameAll(_) => settled.within,
                _ => false,
            }),
            settled,
        ))
    }
}

/// `attrs` without those of `#[serde]` that are `unused`.
pub fn without_serdes(
    attrs: Vec<Spanned<Attr>>,
    unused: impl Fn(&Attr) -> bool,
) -> Vec<Spanned<Attr>> {
    attrs
        .into_iter()
        .filter(|attr| attr.cbor || !unused(&attr.value))
        .collect()
}

/// Whether `#[cbor]` gives one of `attrs` that `chosen` names.
pub fn in_cbor(attrs: &[Spanned<Attr>], chosen: impl Fn(&Attr) -> bool) -> bool {
    attrs.iter().any(|attr| attr.cbor && chosen(&attr.value))
}
