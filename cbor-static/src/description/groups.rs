//! An `array` struct as one element of a flattened collection: its fields as consecutive items,
//! only the head-decided ones omissible.

use core::marker::PhantomData;

use super::leads::{Started, disjoint, holds_no_any_tag, wide};
use super::structs::Omission;
use super::{Decoding, Described, Encoding, Field, folded};
use crate::engine::{DECODE_SEQUENCE_HEADED, ENCODE_SEQUENCE_HEADED};
use crate::lead::Lead;
use crate::schema::{DecKind, EncKind, FieldLayout, Layout};

/// Refuses fields that `T` cannot encode as an element.
///
/// # Panics
/// At compile time.
pub const fn encodes_group<T: Described<Encoding>>() {
    flattens_none(T::FIELDS);
    holds_no_any_tag(
        T::FIELDS,
        "cbor-static: a flattened collection's elements hold no `AnyTag`, whose encoding could not refuse the tag numbers the fields before it claim",
    );
}

/// Refuses fields that `T` cannot decode as an element.
///
/// # Panics
/// At compile time, naming them.
pub const fn decodes_group<'de, T: Described<Decoding<'de>> + Started<'de, N>, const N: usize>() {
    flattens_none(T::FIELDS);
    assert!(
        folded!(T::FIELDS, false, |any, field| any || written(field)),
        "cbor-static: a flattened collection's elements need a field they always write"
    );
    disjoint(T::FIELDS, &T::HEADS, true);
}

const fn flattens_none<K, F>(fields: &[Field<K, F>]) {
    assert!(
        !folded!(fields, false, |any, field| any
            || field.coding.entries.is_some()),
        "cbor-static: a flattened collection's elements flatten no struct"
    );
}

const fn written<K, F>(field: &Field<K, F>) -> bool {
    matches!(field.omission, Omission::Never | Omission::Absent)
}

/// How `T` is encoded as an element.
#[must_use]
pub const fn group_encoding<T: Described<Encoding>, const N: usize>() -> &'static EncKind {
    GroupEncoding::<T, N>::ENCODE
}

/// How `T` is decoded as an element.
#[must_use]
pub const fn group_decoding<'de, T: Described<Decoding<'de>> + Started<'de, N>, const N: usize>()
-> &'static DecKind {
    GroupDecoding::<'de, T, N>::DECODE
}

/// The heads such an element can start with.
#[must_use]
pub const fn group_lead<'de, T: Described<Decoding<'de>> + Started<'de, N>, const N: usize>() -> Lead
{
    GroupDecoding::<'de, T, N>::LEAD
}

struct GroupEncoding<T, const N: usize>(PhantomData<T>);

impl<T: Described<Encoding>, const N: usize> GroupEncoding<T, N> {
    const PLACES: [FieldLayout; N] = regrouped(T::FIELDS, T::SHAPE.table.layout);
    const ENCODE: &'static EncKind = &EncKind::Struct {
        ops: &ENCODE_SEQUENCE_HEADED,
        layout: &Layout {
            names: &[],
            fields: &Self::PLACES,
        },
        kinds: T::SHAPE.table.kinds,
        field_ptr: None,
    };
}

struct GroupDecoding<'de, T, const N: usize>(PhantomData<(&'de (), T)>);

impl<'de, T: Described<Decoding<'de>> + Started<'de, N>, const N: usize> GroupDecoding<'de, T, N> {
    const NAMES: [[u8; Lead::WIDE_LEN]; N] = wide(&T::HEADS);
    const PLACES: [FieldLayout; N] = regrouped(T::FIELDS, T::SHAPE.table.layout);
    const DECODE: &'static DecKind = &DecKind::Struct {
        ops: &DECODE_SEQUENCE_HEADED,
        layout: &Layout {
            names: Self::NAMES.as_flattened(),
            fields: &Self::PLACES,
        },
        kinds: T::SHAPE.table.kinds,
        drop: T::SHAPE.glue,
    };
    /// The heads its first required field, and those before it, start with.
    const LEAD: Lead = {
        let (mut lead, mut at) = (Lead::NONE, 0);
        while at < N {
            lead = lead.union(T::HEADS[at]);
            if written(&T::FIELDS[at]) {
                break;
            }
            at += 1;
        }
        lead
    };
}

const fn regrouped<K, F, const N: usize>(
    fields: &[Field<K, F>],
    layout: &Layout,
) -> [FieldLayout; N] {
    let mut places = [FieldLayout {
        offset: 0,
        name_at: 0,
        name_len: 0,
        omit_if_absent: false,
    }; N];
    let mut at = 0;
    while at < N {
        places[at] = FieldLayout {
            omit_if_absent: matches!(fields[at].omission, Omission::Counted | Omission::Skipped),
            ..layout.fields[at]
        };
        at += 1;
    }
    places
}
