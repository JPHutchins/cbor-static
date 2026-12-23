//! A struct, or an enum's variant with fields: its layout and kinds, and its descriptor in each
//! direction.

use core::marker::PhantomData;

use super::leads::{LeadNames, disjoint, holds_no_any_tag};
use super::message::require;
use super::{
    Coding, CodingOf, Decoded, Decoding, Direction, Encoding, Field, FieldsOf, each, folded,
};
use crate::engine::{
    DECODE_ARRAY, DECODE_COUNTED, DECODE_SEQUENCE, DECODE_SEQUENCE_HEADED,
    DECODE_SEQUENCE_HEADED_NARROW, DecOps, ENCODE_ARRAY, ENCODE_COUNTED, ENCODE_INDEXED,
    ENCODE_INDEXED_COUNTED, ENCODE_SEQUENCE, ENCODE_SEQUENCE_HEADED,
    ENCODE_SEQUENCE_HEADED_CLAIMED, ENCODE_SEQUENCE_HEADED_CLAIMED_NARROW, EncOps, as_slice,
    filled, gathered, offset, placed, set,
};
use crate::keys::{distinct, encode_ops, map_ops, permuted, sorted};
use crate::schema::{DecKind, EncKind, FieldLayout, Layout, Order, Storage, holds_omissible};
use crate::stack::deeper;

/// A struct's description in one direction, or that of variant `V`'s fields.
pub trait Described<D: Direction, const V: u8 = 0> {
    const FIELDS: FieldsOf<D>;
    /// The order its fields go on the wire in, when it sorts them by key.
    const SORTED: &'static [u8] = &[];
    const SHAPE: Shape<D>;
    /// [`encodes`] or [`decodes`], evaluated where the type is defined, so that what it refuses is
    /// reported there.
    const CHECKED: ();
}

/// What a struct is besides its fields.
pub struct Shape<D: Direction> {
    pub form: Form,
    pub table: Table<D::Kind>,
    /// The order it writes its own map in.
    pub order: Order,
    pub glue: D::Glue,
    /// The leads the decoder of a head-decided sequence tells its fields apart by, unless this
    /// direction cannot name them.
    pub leads: Option<LeadNames>,
}

/// How fields are laid out on the wire.
#[derive(Clone, Copy)]
pub enum Form {
    Map {
        deny: bool,
    },
    Array,
    /// The fields after their variant's index, in the enum's own array.
    Indexed,
    Sequence,
}

/// When a field is left out.
#[derive(Clone, Copy)]
pub enum Omission {
    Never,
    /// When absent, unless another field's omission depends on the element count.
    Absent,
    /// When absent, as the element count or the next item's head tells the decoder.
    Counted,
    Skipped,
}

/// A struct's entries in wire order, those of the structs it flattens included.
pub struct Table<K: 'static> {
    pub layout: &'static Layout,
    pub kinds: &'static [&'static K],
}

impl<K> Table<K> {
    pub(super) const fn of_struct(
        layout: Option<&'static Layout>,
        kinds: &'static [&'static K],
    ) -> Self {
        Self {
            layout: crate::schema::flattened(layout),
            kinds,
        }
    }
}

/// Refuses fields that `T` cannot encode.
///
/// # Panics
/// At compile time, naming them.
pub const fn encodes<T: Described<Encoding, V>, const V: u8>() {
    checked(T::SHAPE.form, T::FIELDS, T::SHAPE.table.layout);
    let _ = encode_struct(
        T::SHAPE.form,
        T::FIELDS,
        T::SHAPE.table.layout,
        T::SHAPE.leads,
    );
    each!(T::FIELDS, |field| {
        require!(
            T::SHAPE.order.admits(field.coding.facts),
            "cbor-static: `",
            field.name,
            "` does not sort its map keys the same way"
        );
    });
    if matches!(T::SHAPE.form, Form::Sequence) && counted(T::FIELDS) && T::SHAPE.leads.is_none() {
        holds_no_any_tag(after_counted(T::FIELDS), SEQUENCE_UNCHECKED);
    }
}

/// Refuses fields that `T` cannot decode.
///
/// # Panics
/// At compile time, naming them.
pub const fn decodes<'de, T: Described<Decoding<'de>, V>, const V: u8>() {
    checked(T::SHAPE.form, T::FIELDS, T::SHAPE.table.layout);
    let _ = decode_struct(T::SHAPE.form, T::FIELDS, &T::SHAPE.table, T::SHAPE.leads);
    if let (Form::Sequence, Some(names)) = (T::SHAPE.form, T::SHAPE.leads) {
        disjoint(T::FIELDS, names.leads, false);
    }
}

/// How `T` is encoded. A function, so that a type is checked where it is encoded and not where it is
/// defined.
#[must_use]
pub const fn struct_encoding<T: Described<Encoding, V>, const V: u8>() -> CodingOf<Encoding> {
    StructEncoding::<T, V>::CODING
}

/// As [`struct_encoding`], to decode it.
#[must_use]
pub const fn struct_decoding<'de, T: Described<Decoding<'de>, V>, const V: u8>()
-> CodingOf<Decoding<'de>> {
    StructDecoding::<'de, T, V>::CODING
}

/// What a container needs to know of `T`, whether or not `T` can be decoded.
#[must_use]
pub const fn struct_facts<'de, T: Described<Decoding<'de>, V>, const V: u8>() -> Decoded {
    Decoded {
        denies_unknown: matches!(T::SHAPE.form, Form::Map { deny: true }),
        ..folded!(T::FIELDS, Decoded::NONE, |all, field| all
            .beside(field.coding.facts))
    }
}

struct StructEncoding<T, const V: u8 = 0>(PhantomData<T>);

impl<T: Described<Encoding, V>, const V: u8> StructEncoding<T, V> {
    const LED: &'static Layout = &led(T::SHAPE.leads, T::FIELDS, T::SHAPE.table.layout);
    const CODING: CodingOf<Encoding> = Coding {
        kind: &EncKind::Struct {
            ops: encode_struct(
                T::SHAPE.form,
                T::FIELDS,
                T::SHAPE.table.layout,
                T::SHAPE.leads,
            ),
            layout: if claimed(T::SHAPE.leads) {
                Self::LED
            } else {
                T::SHAPE.table.layout
            },
            kinds: T::SHAPE.table.kinds,
            field_ptr: T::SHAPE.glue,
        },
        depth: {
            let () = T::CHECKED;
            1 + deepest(T::FIELDS)
        },
        facts: match (T::SHAPE.form, T::SHAPE.order) {
            (Form::Map { .. }, order) | (_, order @ (Order::Bytewise | Order::LengthFirst)) => {
                order
            }
            _ => folded!(T::FIELDS, Order::Any, |all, field| all
                .join(field.coding.facts)),
        },
        entries: None,
        counted: false,
        skips: false,
    };
}

struct StructDecoding<'de, T, const V: u8 = 0>(PhantomData<(&'de (), T)>);

impl<'de, T: Described<Decoding<'de>, V>, const V: u8> StructDecoding<'de, T, V> {
    const LED: &'static Layout = &led(T::SHAPE.leads, T::FIELDS, T::SHAPE.table.layout);
    const CODING: CodingOf<Decoding<'de>> = Coding {
        kind: &DecKind::Struct {
            ops: decode_struct(T::SHAPE.form, T::FIELDS, &T::SHAPE.table, T::SHAPE.leads),
            layout: if T::SHAPE.leads.is_some() {
                Self::LED
            } else {
                T::SHAPE.table.layout
            },
            kinds: T::SHAPE.table.kinds,
            drop: T::SHAPE.glue,
        },
        depth: {
            let () = T::CHECKED;
            1 + deepest(T::FIELDS)
        },
        facts: struct_facts::<'de, T, V>(),
        entries: None,
        counted: false,
        skips: false,
    };
}

const fn encode_struct(
    form: Form,
    fields: &[Field<EncKind, Order>],
    layout: &Layout,
    leads: Option<LeadNames>,
) -> &'static EncOps {
    match (form, counted(fields)) {
        (Form::Map { .. }, _) => encode_ops(layout),
        (Form::Array, false) => &ENCODE_ARRAY,
        (Form::Array, true) => &ENCODE_COUNTED,
        (Form::Indexed, false) => &ENCODE_INDEXED,
        (Form::Indexed, true) => &ENCODE_INDEXED_COUNTED,
        (Form::Sequence, false) => &ENCODE_SEQUENCE,
        (Form::Sequence, true) if claimed(leads) => {
            if narrow(leads, fields) {
                &ENCODE_SEQUENCE_HEADED_CLAIMED_NARROW
            } else {
                &ENCODE_SEQUENCE_HEADED_CLAIMED
            }
        }
        (Form::Sequence, true) => &ENCODE_SEQUENCE_HEADED,
    }
}

const fn decode_struct(
    form: Form,
    fields: &[Field<DecKind, Decoded>],
    table: &Table<DecKind>,
    leads: Option<LeadNames>,
) -> &'static DecOps {
    match (form, counted(fields), leads) {
        (Form::Map { deny }, ..) => map_ops(table.layout, table.kinds, deny),
        (Form::Array | Form::Indexed, false, _) => &DECODE_ARRAY,
        (Form::Array | Form::Indexed, true, _) => &DECODE_COUNTED,
        (Form::Sequence, true, Some(_)) => {
            if narrow(leads, fields) {
                &DECODE_SEQUENCE_HEADED_NARROW
            } else {
                &DECODE_SEQUENCE_HEADED
            }
        }
        (Form::Sequence, ..) => &DECODE_SEQUENCE,
    }
}

const SEQUENCE_UNCHECKED: &str = "cbor-static: an `AnyTag` after a field the next item's head decides needs the `sequence` struct to derive `Cbor` (both directions in one derive), without type parameters, so that encoding it refuses the tag numbers those fields claim";

/// What a struct's entries must be, whichever direction codes them.
const fn checked<K, F>(form: Form, fields: &[Field<K, F>], layout: &Layout) {
    let flattens = folded!(fields, false, |any, field| any
        || field.coding.entries.is_some());
    let counted = counted(fields);
    match form {
        Form::Map { .. } if flattens => {
            assert!(
                layout.fields.len() <= 64,
                "cbor-static: a struct has at most 64 entries, those of its flattened fields included"
            );
            assert!(
                distinct(layout),
                "cbor-static: a flattened field's key is also another entry's"
            );
        }
        Form::Map { .. } => {}
        Form::Array | Form::Indexed | Form::Sequence => {
            assert!(
                layout.fields.len() <= 64,
                "cbor-static: a struct has at most 64 fields, those of its flattened fields included"
            );
            each!(fields, |field| {
                if let Some(Table { layout, .. }) = &field.coding.entries {
                    assert!(
                        !counted || field.coding.counted || !holds_omissible(layout),
                        "cbor-static: a struct whose element count decides its omissible fields flattens one whose `Option`s are null or truncated instead"
                    );
                    assert!(
                        !field.coding.skips,
                        "cbor-static: a flattened struct takes no `skip`ped field, which would sit among its parent's elements"
                    );
                }
            });
        }
    }
    if matches!(form, Form::Sequence) {
        assert!(
            !(flattens && counted),
            "cbor-static: a `sequence` struct that flattens a struct takes no field the next item's head decides: no `Option` omitted when absent, its own or the flattened struct's, and no flattened `Vec`"
        );
        assert!(
            counted || crate::schema::holds_written(layout),
            "cbor-static: a `sequence` struct needs a field it always writes, or its encoding may be empty"
        );
    }
}

/// The deepest of `fields`' frames.
pub(super) const fn deepest<K, F>(fields: &[Field<K, F>]) -> usize {
    folded!(fields, 0, |all, field| deeper(all, field.coding.depth))
}

/// Whether the element count, or the next item's head, decides `fields`' omissible ones.
pub(super) const fn counted<K, F>(fields: &[Field<K, F>]) -> bool {
    folded!(fields, false, |any, field| any
        || matches!(field.omission, Omission::Counted)
        || field.coding.counted)
}

/// Whether any of `fields` is `skip`ped.
pub(super) const fn skips<K, F>(fields: &[Field<K, F>]) -> bool {
    folded!(fields, false, |any, field| any
        || matches!(field.omission, Omission::Skipped))
}

const fn after_counted<K, F>(fields: &[Field<K, F>]) -> &[Field<K, F>] {
    match fields {
        [] => &[],
        [first, rest @ ..] if matches!(first.omission, Omission::Counted) => rest,
        [_, rest @ ..] => after_counted(rest),
    }
}

const fn claimed(leads: Option<LeadNames>) -> bool {
    match leads {
        Some(LeadNames { leads, .. }) => {
            folded!(leads, false, |any, lead| any || lead.holds_other_tags())
        }
        None => false,
    }
}

/// Whether the narrow leads tell `fields` apart: narrowed, a set of tag numbers becomes any tag,
/// which changes whether a field it decides is present.
const fn narrow<K, F>(leads: Option<LeadNames>, fields: &[Field<K, F>]) -> bool {
    match leads {
        Some(LeadNames { leads, .. }) => {
            let mut at = 0;
            while at < fields.len() {
                if matches!(fields[at].omission, Omission::Counted) && leads[at].holds_tags() {
                    return false;
                }
                at += 1;
            }
            true
        }
        None => true,
    }
}

const fn led<K, F>(
    leads: Option<LeadNames>,
    fields: &[Field<K, F>],
    layout: &'static Layout,
) -> Layout {
    Layout {
        names: match leads {
            Some(names) => names.chosen(narrow(leads, fields)),
            None => layout.names,
        },
        fields: layout.fields,
    }
}

/// `own` names, then those of each field that flattens a struct.
#[must_use]
pub const fn names_in<K, F, S: Storage<u8>>(own: &[u8], fields: &[Field<K, F>]) -> S {
    let mut names: S = filled(0);
    let mut end = placed(&mut names, 0, own);
    each!(fields, |field| {
        if let Some(Table { layout, .. }) = &field.coding.entries {
            end = placed(&mut names, end, layout.names);
        }
    });
    names
}

/// Where each entry of `fields` lies and is named, in `order`: `own` says where a struct's own names
/// lie in its first `own_names` bytes of them.
///
/// # Panics
/// At compile time, when the names outgrow 64 KiB.
#[must_use]
pub const fn places<K, F, S: Storage<FieldLayout>>(
    (own_names, own): (usize, &[FieldLayout]),
    fields: &[Field<K, F>],
    order: &[u8],
) -> S {
    let counted = counted(fields);
    let mut out: S = filled(FieldLayout {
        offset: 0,
        name_at: 0,
        name_len: 0,
        omit_if_absent: false,
    });
    let (mut each_own, mut at, mut names) = (0, 0, own_names);
    while each_own < fields.len() {
        let Field {
            at: base,
            omission,
            coding,
            ..
        } = &fields[each_own];
        if let Some(Table { layout, .. }) = &coding.entries {
            let mut each = 0;
            while each < layout.fields.len() {
                let place = layout.fields[each];
                let name_at = place.name_at as usize + names;
                assert!(
                    name_at <= u16::MAX as usize,
                    "cbor-static: names exceed 64 KiB"
                );
                set(
                    &mut out,
                    at,
                    FieldLayout {
                        offset: offset(place.offset as usize + *base),
                        #[expect(clippy::cast_possible_truncation, reason = "asserted above")]
                        name_at: name_at as u16,
                        ..place
                    },
                );
                (each, at) = (each + 1, at + 1);
            }
            names += layout.names.len();
        } else {
            let omitted = match omission {
                Omission::Never => false,
                Omission::Absent => !counted,
                Omission::Counted | Omission::Skipped => true,
            };
            set(
                &mut out,
                at,
                FieldLayout {
                    offset: offset(*base),
                    omit_if_absent: omitted,
                    ..own[each_own]
                },
            );
            at += 1;
        }
        each_own += 1;
    }
    permuted(out, order)
}

/// Each entry's kind, in `order`.
#[must_use]
pub const fn kinds<K, F, S: Storage<&'static K>>(fields: &[Field<K, F>], order: &[u8]) -> S {
    if fields.is_empty() {
        return gathered(&[]);
    }
    let mut out: S = filled(fields[0].coding.kind);
    let mut end = 0;
    each!(fields, |field| {
        if let Some(Table { kinds, .. }) = &field.coding.entries {
            end = placed(&mut out, end, kinds);
        } else {
            set(&mut out, end, field.coding.kind);
            end += 1;
        }
    });
    permuted(out, order)
}

/// The order `mode` sorts the entries in, which [`places`] and [`kinds`] take.
#[must_use]
pub const fn arrangement<K, F, S: Storage<u8>, P: Storage<FieldLayout>>(
    names: &[u8],
    own: (usize, &[FieldLayout]),
    fields: &[Field<K, F>],
    mode: Order,
) -> S {
    sorted(
        names,
        as_slice(&places::<K, F, P>(own, fields, &[])),
        matches!(mode, Order::LengthFirst),
    )
}

#[cfg(test)]
mod tests {
    use super::{Omission, Table, kinds, names_in, places};
    use crate::description::{Coding, Field};
    use crate::keys::{Key, name_places, names, names_len};
    use crate::schema::{EncKind, Encode, FieldLayout, Layout, Order};

    const CHILD_KEYS: &[Key] = &[Key::Text("x"), Key::Int(-1)];
    const CHILD_NAMES: [u8; names_len(CHILD_KEYS)] = names(CHILD_KEYS);
    const CHILD: Layout = Layout {
        names: &CHILD_NAMES,
        fields: &places::<_, _, [FieldLayout; 2]>(
            (CHILD_NAMES.len(), &name_places::<2>(CHILD_KEYS)),
            &[
                field(2, Omission::Never, None),
                field(6, Omission::Absent, None),
            ],
            &[],
        ),
    };
    const CHILD_KINDS: &[&EncKind] = &[u8::ENCODE, bool::ENCODE];
    const OWN_KEYS: &[Key] = &[Key::Text("ab"), Key::None, Key::Text("c")];
    const OWN_NAMES: [u8; names_len(OWN_KEYS)] = names(OWN_KEYS);
    const FIELDS: &[Field<EncKind, Order>] = &[
        field(0, Omission::Never, None),
        field(
            8,
            Omission::Never,
            Some(Table {
                layout: &CHILD,
                kinds: CHILD_KINDS,
            }),
        ),
        field(20, Omission::Never, None),
    ];
    const LAYOUT: Layout = Layout {
        names: &names_in::<_, _, [u8; OWN_NAMES.len() + CHILD_NAMES.len()]>(&OWN_NAMES, FIELDS),
        fields: &places::<_, _, [FieldLayout; 4]>(
            (OWN_NAMES.len(), &name_places::<3>(OWN_KEYS)),
            FIELDS,
            &[],
        ),
    };

    const fn field(
        at: usize,
        omission: Omission,
        entries: Option<Table<EncKind>>,
    ) -> Field<EncKind, Order> {
        Field {
            name: "",
            at,
            omission,
            coding: Coding {
                kind: u32::ENCODE,
                depth: 0,
                facts: Order::Any,
                entries,
                counted: false,
                skips: false,
            },
        }
    }

    #[test]
    fn a_flattened_layout_follows_its_struct_in_names_and_in_offsets() {
        let items: [&[u8]; 4] = [b"\x62ab", b"\x61x", b"\x20", b"\x61c"];
        for (at, item) in (0..).zip(items) {
            assert_eq!(LAYOUT.name_item(at), item);
        }
        assert_eq!(
            [0, 1, 2, 3].map(|at| {
                let place: FieldLayout = LAYOUT.fields[at];
                (place.offset, place.omit_if_absent)
            }),
            [(0, false), (10, false), (14, true), (20, false)]
        );
    }

    #[test]
    fn a_flattened_field_brings_its_kinds_into_its_place() {
        const KINDS: [&EncKind; 4] = kinds(FIELDS, &[]);
        for (kind, expected) in
            KINDS
                .into_iter()
                .zip([u32::ENCODE, u8::ENCODE, bool::ENCODE, u32::ENCODE])
        {
            assert!(core::ptr::eq(kind, expected));
        }
    }
}
