#![forbid(unsafe_code)]
//! What a `by_keys` untagged enum's derive builds and checks at compile time: each variant's
//! [`MapKeys`] after its decoder's leads, and the variants a decoder could never reach.

use crate::engine::MapKeys;
use crate::keys::identifier;
use crate::lead::Lead;
use crate::schema::{DecKind, Layout};

/// What a variant whose payload is `payload`, and starts with `lead`, accepts: a map-form struct's
/// keys, and any other unless it `denies` them and has no `other` field.
///
/// ```
/// use cbor_static::Decode;
/// use cbor_static::__private::{Lead, MapKeys, map_keys};
///
/// #[derive(cbor_static::Decode)]
/// #[serde(deny_unknown_fields)]
/// struct Echo {
///     r: u8,
/// }
///
/// #[derive(cbor_static::Decode)]
/// struct Loose {
///     r: u8,
/// }
///
/// const fn keys<T: Decode<'static>>() -> MapKeys {
///     map_keys(Some(T::DECODE), T::LEAD, T::DENIES_UNKNOWN)
/// }
/// assert_eq!(keys::<Echo>(), MapKeys::Closed);
/// assert_eq!(keys::<Loose>(), MapKeys::Open);
/// assert_eq!(keys::<u8>(), MapKeys::Unkeyed);
/// ```
#[must_use]
pub const fn map_keys(payload: Option<&DecKind>, lead: Lead, denies: bool) -> MapKeys {
    match payload {
        Some(DecKind::Struct { layout, .. }) if lead.overlaps(Lead::MAP) => {
            if denies && !crate::keys::holds_other(Some(layout)) {
                MapKeys::Closed
            } else {
                MapKeys::Open
            }
        }
        Some(_) | None => MapKeys::Unkeyed,
    }
}

impl MapKeys {
    /// Whether the variant starts with a map whose keys tell it apart.
    #[must_use]
    pub const fn keyed(self) -> bool {
        !matches!(self, Self::Unkeyed)
    }
}

/// A decoder layout's names: the variants' `leads`, then what each one's map accepts.
///
/// # Panics
/// At compile time, when `N` is shorter than both.
#[must_use]
pub const fn keyed_names<const N: usize>(leads: &[u8], variants: &[Variant<'_>]) -> [u8; N] {
    use crate::keys::copied;

    let mut names = [0; N];
    let (mut end, mut at) = (copied(&mut names, 0, leads), 0);
    while at < variants.len() {
        end = copied(&mut names, end, &[variants[at].0 as u8]);
        at += 1;
    }
    names
}

/// A variant as the derive sees it: what its map accepts, and its payload's decode kind.
pub type Variant<'a> = (MapKeys, Option<&'a DecKind>);

/// A map variant's keys.
#[derive(Clone, Copy)]
struct Keys {
    layout: &'static Layout,
    kinds: &'static [&'static DecKind],
    open: bool,
}

const fn keys(variant: Variant<'_>) -> Option<Keys> {
    match variant {
        (MapKeys::Unkeyed, _) => None,
        (keys, Some(DecKind::Struct { layout, kinds, .. })) => Some(Keys {
            layout,
            kinds,
            open: matches!(keys, MapKeys::Open),
        }),
        (MapKeys::Open | MapKeys::Closed, _) => None,
    }
}

/// How many of `variants` start with a map whose keys tell it apart.
#[must_use]
pub const fn map_variants(variants: &[Variant<'_>]) -> usize {
    let (mut count, mut at) = (0, 0);
    while at < variants.len() {
        if keys(variants[at]).is_some() {
            count += 1;
        }
        at += 1;
    }
    count
}

/// Whether a map variant's payload flattens a keyed enum, whose keys are one of a group.
#[must_use]
pub const fn holds_chosen(variant: Variant<'_>) -> bool {
    use crate::engine::holds_choice;

    match keys(variant) {
        Some(Keys { kinds, .. }) => holds_choice(kinds),
        None => false,
    }
}

/// Whether map variant `earlier` accepts every key set map variant `later` does, so that a decoder
/// never reaches `later`: `earlier` requires none `later` does not, and it accepts any key, or
/// every key `later` accepts, which are all `later` names.
#[must_use]
pub const fn shadows(earlier: Variant<'_>, later: Variant<'_>) -> bool {
    match (keys(earlier), keys(later)) {
        (Some(earlier), Some(later)) => {
            within(earlier, later, true)
                && (earlier.open || (!later.open && within(later, earlier, false)))
        }
        _ => false,
    }
}

/// Whether each name of `some` (each it requires, if `required`) is one `all` names (one it
/// requires, if `required`).
const fn within(some: Keys, all: Keys, required: bool) -> bool {
    let mut field = 0;
    while field < some.layout.fields.len() {
        let name = identifier(some.layout.names, some.layout.fields[field]);
        if counts(some, field, required) && !names(all, name, required) {
            return false;
        }
        field += 1;
    }
    true
}

const fn names(keys: Keys, name: &[u8], required: bool) -> bool {
    use crate::keys::holds;

    let mut field = 0;
    while field < keys.layout.fields.len() {
        let other = identifier(keys.layout.names, keys.layout.fields[field]);
        if counts(keys, field, required) && other.len() == name.len() && holds(other, 0, name) {
            return true;
        }
        field += 1;
    }
    false
}

/// Whether entry `field` is a key, and, if `required`, one with no default.
const fn counts(keys: Keys, field: usize, required: bool) -> bool {
    use crate::keys::reserved;

    !reserved(identifier(keys.layout.names, keys.layout.fields[field]))
        && (!required || keys.kinds[field].default_fn().is_none())
}

#[cfg(test)]
mod tests {
    use super::{MapKeys, keyed_names};

    #[test]
    fn a_layouts_names_are_its_leads_then_what_each_map_accepts() {
        assert_eq!(
            keyed_names::<4>(&[7, 8], &[(MapKeys::Open, None), (MapKeys::Unkeyed, None)]),
            [7, 8, 1, 0]
        );
    }
}
