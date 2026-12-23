//! The heads an untagged enum's variants, and a sequence's fields, are told apart by.

use core::marker::PhantomData;

use super::message::require;
use super::structs::Omission;
use super::{Decoded, Field, folded};
use crate::engine::holds_any_tag;
use crate::lead::{Lead, Narrow};
use crate::schema::{DecKind, EncKind, Order};

/// What each field's, or variant's, item can start with.
pub trait Started<'de, const N: usize> {
    const HEADS: [Lead; N];
}

/// The heads any of `T`'s variants can start with.
#[must_use]
pub const fn any_lead<'de, T: Started<'de, N>, const N: usize>() -> Lead {
    folded!(T::HEADS, Lead::NONE, |all, lead| all.union(*lead))
}

/// Leads, and as the names of a layout, narrow and whole.
#[derive(Clone, Copy)]
pub struct LeadNames {
    pub leads: &'static [Lead],
    narrow: &'static [u8],
    wide: &'static [u8],
}

impl LeadNames {
    #[must_use]
    pub const fn of<'de, T: Started<'de, N>, const N: usize>() -> Self {
        Self {
            leads: const { &T::HEADS },
            narrow: Names::<'de, T, N>::NARROW.as_flattened(),
            wide: Names::<'de, T, N>::WIDE.as_flattened(),
        }
    }

    pub(super) const fn chosen(self, narrow: bool) -> &'static [u8] {
        if narrow { self.narrow } else { self.wide }
    }
}

struct Names<'de, T, const N: usize>(PhantomData<(&'de (), T)>);

impl<'de, T: Started<'de, N>, const N: usize> Names<'de, T, N> {
    const NARROW: &'static [[u8; Narrow::ENCODED_LEN]; N] = &{
        let mut names = [[0; Narrow::ENCODED_LEN]; N];
        let mut at = 0;
        while at < N {
            names[at] = T::HEADS[at].narrow().to_le_bytes();
            at += 1;
        }
        names
    };
    /// Zeros when no lead holds a set of tag numbers, since then the narrow names serve.
    const WIDE: &'static [[u8; Lead::WIDE_LEN]; N] =
        &if folded!(T::HEADS, false, |any, lead| any || lead.holds_tags()) {
            wide(&T::HEADS)
        } else {
            [[0; Lead::WIDE_LEN]; N]
        };
}

pub(super) const fn wide<const N: usize>(leads: &[Lead; N]) -> [[u8; Lead::WIDE_LEN]; N] {
    let mut names = [[0; Lead::WIDE_LEN]; N];
    let mut at = 0;
    while at < N {
        names[at] = leads[at].to_wide_bytes();
        at += 1;
    }
    names
}

/// Requires each head-decided field to dispatch before every field it may precede: those after it
/// through the first required one, and when they `repeat`, on through the fields before it, itself
/// included.
pub(super) const fn disjoint(fields: &[Field<DecKind, Decoded>], leads: &[Lead], repeat: bool) {
    let mut at = 0;
    while at < fields.len() {
        let mut step = 1;
        let mut reaches = matches!(fields[at].omission, Omission::Counted);
        while reaches && step <= fields.len() && (repeat || at + step < fields.len()) {
            let later = (at + step) % fields.len();
            if !matches!(fields[later].omission, Omission::Skipped) {
                require!(
                    leads[at].dispatches_before(leads[later]),
                    "cbor-static: `",
                    fields[at].name,
                    "` and `",
                    fields[later].name,
                    "` after it can start with the same item, so its head cannot say whether `",
                    fields[at].name,
                    "` is present"
                );
                reaches = matches!(fields[later].omission, Omission::Counted);
            }
            step += 1;
        }
        at += 1;
    }
}

/// Refuses an `AnyTag` among `fields`, saying `why`.
pub(super) const fn holds_no_any_tag(fields: &[Field<EncKind, Order>], why: &str) {
    folded!(fields, (), |all, field| {
        assert!(!holds_any_tag(field.coding.kind), "{}", why);
        all
    });
}
