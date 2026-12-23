//! An enum: its variants' payloads, how each is told from the others, and its descriptor in each
//! direction.

use core::marker::PhantomData;

use super::leads::LeadNames;
use super::message::require;
use super::{Coding, CodingOf, Decoded, Decoding, Direction, Encoding, folded};
use crate::by_keys::{holds_chosen, keyed_names, map_keys, map_variants, shadows};
use crate::engine::{
    DECODE_ADJACENT, DECODE_CBOR_TAG, DECODE_EXTERNAL, DECODE_INDEX, DECODE_INDEX_POSITIONAL,
    DECODE_INTERNAL, DECODE_UNTAGGED, DECODE_UNTAGGED_KEYS, DECODE_UNTAGGED_KEYS_TAGS,
    DECODE_UNTAGGED_TAGS, DecOps, ENCODE_ADJACENT, ENCODE_CBOR_TAG, ENCODE_EXTERNAL, ENCODE_INDEX,
    ENCODE_INDEX_POSITIONAL, ENCODE_INTERNAL, ENCODE_UNTAGGED, ENCODE_UNTAGGED_CLAIMED,
    ENCODE_UNTAGGED_CLAIMED_NARROW, EncOps, FieldPtrFn, IndexFn, MapKeys, WriteFn, drop_fn,
    holds_any_tag, offset,
};
use crate::keys::{holds_other, names_text};
use crate::lead::{Lead, Narrow};
use crate::schema::{Assemble, DecKind, DecVariant, EncKind, FieldLayout, Layout, Order};
use crate::stack::deeper;

/// An enum's description in one direction.
pub trait Enumerated<D: Direction, const N: usize> {
    const VARIANTS: &'static [Variant<D::Kind, D::Facts>; N];
    const SHAPE: EnumShape;
    /// The layout this direction walks, when its names are not the variants' identifiers.
    const WALKED: &'static Layout = Self::SHAPE.layout;
    /// [`encodes_enum`] or [`decodes_enum`], evaluated where the enum is defined.
    const CHECKED: ();
}

/// What an enum is besides its variants.
#[derive(Clone, Copy)]
pub struct EnumShape {
    pub tagging: Tagging,
    pub layout: &'static Layout,
    pub order: Order,
    /// The leads the decoder tells the variants of an untagged enum apart by, unless this
    /// direction cannot name them.
    pub leads: Option<LeadNames>,
}

/// How an enum identifies its variant on the wire.
#[derive(Clone, Copy)]
pub enum Tagging {
    External,
    Index,
    CborTag,
    /// The variant's name under this key of its payload's own map.
    Internal(&'static str),
    Adjacent,
    Untagged,
    ByKeys,
}

pub struct Variant<K: 'static, F> {
    pub name: &'static str,
    /// Where its payload lies in the enum.
    pub at: usize,
    pub payload: Payload<K, F>,
}

pub enum Payload<K: 'static, F> {
    Unit,
    Newtype(Coding<K, F>),
    Map(Coding<K, F>),
    Array(Coding<K, F>),
}

impl<K, F> Payload<K, F> {
    const fn coding(&self) -> Option<&Coding<K, F>> {
        match self {
            Self::Unit => None,
            Self::Newtype(coding) | Self::Map(coding) | Self::Array(coding) => Some(coding),
        }
    }
}

/// How the encoder reads an enum's variant, and in place of the enum's own layout, its fields.
pub trait Indexed {
    const READS: Reads;
}

pub struct Reads {
    pub index: IndexFn,
    pub field_ptr: Option<FieldPtrFn>,
    /// A `by_keys` enum's ops, over its decoder's narrow and whole leads.
    pub keyed: Option<[&'static EncOps; 2]>,
}

/// How the decoder makes each variant of its payload.
pub trait Assembled<'de, const N: usize> {
    const ASSEMBLES: [WriteFn; N];
}

/// [`Assemble`]'s glue for variant `V`.
///
/// # Panics
/// At compile time, when the payload does not fit the enum it is assembled in.
#[must_use]
pub const fn assembles<E: Assemble<V>, const V: u8>() -> WriteFn {
    assert!(
        size_of::<E::Shadow>() <= size_of::<E>() && align_of::<E::Shadow>() <= align_of::<E>(),
        "cbor-static: a variant payload does not fit its enum; add #[repr(C, u8)]",
    );
    crate::engine::assemble::<E, V>
}

/// Refuses variants that `T` cannot encode.
///
/// # Panics
/// At compile time, naming them.
pub const fn encodes_enum<T: Enumerated<Encoding, N>, const N: usize>() {
    folded!(T::VARIANTS, (), |all, variant| {
        if let Payload::Newtype(Coding { facts, kind, .. }) = &variant.payload {
            require!(
                T::SHAPE.order.admits(*facts),
                "cbor-static: `",
                variant.name,
                "` does not sort its map keys the same way"
            );
            joins_tag(T::SHAPE.tagging, kind.layout());
        }
        all
    });
    match (T::SHAPE.tagging, T::SHAPE.leads) {
        (Tagging::ByKeys, leads) => assert!(
            !claimed(leads),
            "cbor-static: a `by_keys` enum's variants hold no `AnyTag`"
        ),
        (Tagging::Untagged, None) => {
            let mut at = 1;
            while at < N {
                if let Payload::Newtype(Coding { kind, .. }) = &T::VARIANTS[at].payload {
                    assert!(!holds_any_tag(kind), "{}", UNTAGGED_UNCHECKED);
                }
                at += 1;
            }
        }
        _ => {}
    }
}

/// Refuses variants that `T` cannot decode.
///
/// # Panics
/// At compile time, naming them.
pub const fn decodes_enum<
    'de,
    T: Enumerated<Decoding<'de>, N> + Assembled<'de, N>,
    const N: usize,
>() {
    folded!(T::VARIANTS, (), |all, variant| {
        if let Payload::Newtype(Coding { kind, .. }) = &variant.payload {
            joins_tag(T::SHAPE.tagging, kind.layout());
        }
        all
    });
    if let Tagging::Untagged | Tagging::ByKeys = T::SHAPE.tagging {
        told_apart(
            T::VARIANTS,
            T::SHAPE.leads,
            &EnumDecoding::<'de, T, N>::KEYED,
            matches!(T::SHAPE.tagging, Tagging::ByKeys),
        );
    }
}

/// Each identifier's place, and whether its variant's fields follow it in the enum's own array.
#[must_use]
pub const fn variant_places<K, F, const M: usize>(
    tagging: Tagging,
    named: [FieldLayout; M],
    variants: &[Variant<K, F>],
) -> [FieldLayout; M] {
    let (mut places, mut at) = (named, 0);
    while at < variants.len() {
        places[at] = FieldLayout {
            offset: offset(variants[at].at),
            omit_if_absent: matches!(
                (tagging, &variants[at].payload),
                (Tagging::Index, Payload::Array(_))
            ),
            ..named[at]
        };
        at += 1;
    }
    places
}

/// As [`super::struct_encoding`], for an enum.
#[must_use]
pub const fn enum_encoding<T: Enumerated<Encoding, N> + Indexed, const N: usize>()
-> CodingOf<Encoding> {
    EnumEncoding::<T, N>::CODING
}

/// As [`enum_encoding`], to decode it.
#[must_use]
pub const fn enum_decoding<
    'de,
    T: Enumerated<Decoding<'de>, N> + Assembled<'de, N>,
    const N: usize,
>() -> CodingOf<Decoding<'de>> {
    EnumDecoding::<'de, T, N>::CODING
}

/// As [`super::struct_facts`], for an enum.
#[must_use]
pub const fn enum_facts<'de, T: Enumerated<Decoding<'de>, N>, const N: usize>() -> Decoded {
    let facts = folded!(T::VARIANTS, Decoded::NONE, |all, variant| {
        match variant.payload.coding() {
            Some(coding) => all.beside(coding.facts),
            None => all,
        }
    });
    Decoded {
        contiguous: facts.contiguous
            || matches!(
                T::SHAPE.tagging,
                Tagging::Internal(_) | Tagging::Adjacent | Tagging::ByKeys
            ),
        ..facts
    }
}

struct EnumEncoding<T, const N: usize>(PhantomData<T>);

impl<T: Enumerated<Encoding, N> + Indexed, const N: usize> EnumEncoding<T, N> {
    const PAYLOADS: [Option<&'static EncKind>; N] = {
        let mut payloads = [None; N];
        let mut at = 0;
        while at < N {
            if let Some(Coding { kind, .. }) = T::VARIANTS[at].payload.coding() {
                payloads[at] = Some(*kind);
            }
            at += 1;
        }
        payloads
    };
    const CODING: CodingOf<Encoding> = Coding {
        kind: &EncKind::Enum {
            ops: encode_enum(
                T::SHAPE.tagging,
                T::VARIANTS,
                T::SHAPE.leads,
                T::READS.keyed,
            ),
            layout: if claimed(T::SHAPE.leads) {
                T::WALKED
            } else {
                T::SHAPE.layout
            },
            payloads: &Self::PAYLOADS,
            index: T::READS.index,
            field_ptr: T::READS.field_ptr,
        },
        depth: {
            let () = T::CHECKED;
            depth(T::SHAPE.tagging, T::VARIANTS)
        },
        facts: match (T::SHAPE.order, T::SHAPE.tagging) {
            (order @ (Order::Bytewise | Order::LengthFirst), _) => order,
            (_, Tagging::Internal(_) | Tagging::Adjacent) => Order::Declared,
            _ => folded!(T::VARIANTS, Order::Any, |all, variant| {
                match variant.payload.coding() {
                    Some(coding) => all.join(coding.facts),
                    None => all,
                }
            }),
        },
        entries: None,
        counted: false,
        skips: false,
    };
}

struct EnumDecoding<'de, T, const N: usize>(PhantomData<(&'de (), T)>);

impl<'de, T: Enumerated<Decoding<'de>, N> + Assembled<'de, N>, const N: usize>
    EnumDecoding<'de, T, N>
{
    const PAYLOADS: [DecVariant; N] = {
        let mut payloads = [DecVariant {
            payload: None,
            assemble: T::ASSEMBLES[0],
        }; N];
        let mut at = 0;
        while at < N {
            payloads[at] = DecVariant {
                payload: match T::VARIANTS[at].payload.coding() {
                    Some(Coding { kind, .. }) => Some(*kind),
                    None => None,
                },
                assemble: T::ASSEMBLES[at],
            };
            at += 1;
        }
        payloads
    };
    const KEYED: [(MapKeys, Option<&'static DecKind>); N] = {
        let mut keyed = [(MapKeys::Unkeyed, None); N];
        let mut at = 0;
        while at < N {
            keyed[at] = match (&T::VARIANTS[at].payload, T::SHAPE.leads) {
                (Payload::Map(Coding { kind, .. }), _) => (MapKeys::Open, Some(*kind)),
                (Payload::Newtype(Coding { kind, facts, .. }), Some(names)) => (
                    map_keys(Some(*kind), names.leads[at], facts.denies_unknown),
                    Some(*kind),
                ),
                (Payload::Unit | Payload::Array(_) | Payload::Newtype(_), _) => {
                    (MapKeys::Unkeyed, None)
                }
            };
            at += 1;
        }
        keyed
    };
    const CODING: CodingOf<Decoding<'de>> = Coding {
        kind: &DecKind::Enum {
            ops: decode_enum(T::SHAPE.tagging, T::VARIANTS, T::SHAPE.leads),
            layout: T::WALKED,
            variants: &Self::PAYLOADS,
            drop: drop_fn::<T>(),
        },
        depth: {
            let () = T::CHECKED;
            depth(T::SHAPE.tagging, T::VARIANTS)
        },
        facts: enum_facts::<'de, T, N>(),
        entries: None,
        counted: false,
        skips: false,
    };
}

const fn encode_enum(
    tagging: Tagging,
    variants: &'static [Variant<EncKind, Order>],
    leads: Option<LeadNames>,
    keyed: Option<[&'static EncOps; 2]>,
) -> &'static EncOps {
    match tagging {
        Tagging::External => &ENCODE_EXTERNAL,
        Tagging::Index if positional(variants) => &ENCODE_INDEX_POSITIONAL,
        Tagging::Index => &ENCODE_INDEX,
        Tagging::CborTag => &ENCODE_CBOR_TAG,
        Tagging::Internal(_) => &ENCODE_INTERNAL,
        Tagging::Adjacent => &ENCODE_ADJACENT,
        Tagging::Untagged if claimed(leads) => {
            if narrow(leads) {
                &ENCODE_UNTAGGED_CLAIMED_NARROW
            } else {
                &ENCODE_UNTAGGED_CLAIMED
            }
        }
        Tagging::Untagged => &ENCODE_UNTAGGED,
        Tagging::ByKeys => match keyed {
            Some([ops, _]) if narrow(leads) => ops,
            Some([_, ops]) => ops,
            None => panic!("cbor-static: a `by_keys` enum's encoder reads its decoder"),
        },
    }
}

const UNTAGGED_UNCHECKED: &str = "cbor-static: an `AnyTag` after an untagged enum's first variant needs the enum to derive `Cbor` (both directions in one derive), without type parameters, so that encoding it refuses the tag numbers the variants before it claim";

const fn decode_enum(
    tagging: Tagging,
    variants: &'static [Variant<DecKind, Decoded>],
    leads: Option<LeadNames>,
) -> &'static DecOps {
    match tagging {
        Tagging::External => &DECODE_EXTERNAL,
        Tagging::Index if positional(variants) => &DECODE_INDEX_POSITIONAL,
        Tagging::Index => &DECODE_INDEX,
        Tagging::CborTag => &DECODE_CBOR_TAG,
        Tagging::Internal(_) => &DECODE_INTERNAL,
        Tagging::Adjacent => &DECODE_ADJACENT,
        Tagging::Untagged => {
            if narrow(leads) {
                &DECODE_UNTAGGED
            } else {
                &DECODE_UNTAGGED_TAGS
            }
        }
        Tagging::ByKeys => {
            if narrow(leads) {
                &DECODE_UNTAGGED_KEYS
            } else {
                &DECODE_UNTAGGED_KEYS_TAGS
            }
        }
    }
}

/// Requires a decoder to reach each variant: no two share a lead, save a catch-all after specific
/// tags, and `by_keys`, two maps neither of which accepts all the other does.
const fn told_apart(
    variants: &[Variant<DecKind, Decoded>],
    leads: Option<LeadNames>,
    keyed: &[(MapKeys, Option<&'static DecKind>)],
    by_keys: bool,
) {
    let Some(LeadNames { leads, .. }) = leads else {
        panic!("cbor-static: an untagged enum's variants have leads");
    };
    pairs(variants, leads, keyed, by_keys, false);
    if by_keys {
        assert!(
            map_variants(keyed) >= 2,
            "cbor-static: `by_keys` tells apart two map variants or more"
        );
        pairs(variants, leads, keyed, by_keys, true);
        let mut at = 0;
        while at < variants.len() {
            require!(
                !holds_chosen(keyed[at]),
                "cbor-static: `by_keys` variant `",
                variants[at].name,
                "`'s payload flattens a keyed enum, whose keys are one of a group"
            );
            at += 1;
        }
    }
}

const fn pairs(
    variants: &[Variant<DecKind, Decoded>],
    leads: &[Lead],
    keyed: &[(MapKeys, Option<&'static DecKind>)],
    by_keys: bool,
    reached: bool,
) {
    let mut a = 0;
    while a < variants.len() {
        let mut b = a + 1;
        while b < variants.len() {
            if reached {
                require!(
                    !shadows(keyed[a], keyed[b]),
                    "cbor-static: `by_keys` variant `",
                    variants[a].name,
                    "` accepts every key set `",
                    variants[b].name,
                    "` does, so a decoder never reaches `",
                    variants[b].name,
                    "`"
                );
            } else {
                require!(
                    leads[a].dispatches_before(leads[b])
                        || (by_keys && keyed[a].0.keyed() && keyed[b].0.keyed()),
                    "cbor-static: untagged variants `",
                    variants[a].name,
                    "` and `",
                    variants[b].name,
                    "` can start with the same item"
                );
            }
            b += 1;
        }
        a += 1;
    }
}

/// Requires a payload that shares its map with the enum's tag to leave the tag entry alone.
const fn joins_tag(tagging: Tagging, layout: Option<&Layout>) {
    if let Tagging::Internal(tag) = tagging {
        require!(
            !names_text(layout, tag),
            "cbor-static: a field of the payload is keyed like the enum's tag, `",
            tag,
            "`"
        );
        assert!(
            !holds_other(layout),
            "cbor-static: an internally tagged enum's payload takes no `other` field"
        );
    }
}

const fn positional<K, F>(variants: &[Variant<K, F>]) -> bool {
    folded!(variants, false, |any, variant| any
        || matches!(variant.payload, Payload::Array(_)))
}

/// One frame over the deepest payload's; an internally tagged unit variant decodes through an
/// empty payload map.
const fn depth<K, F>(tagging: Tagging, variants: &[Variant<K, F>]) -> usize {
    1 + folded!(variants, 0, |all, variant| match variant.payload.coding() {
        Some(coding) => deeper(all, coding.depth),
        None if matches!(tagging, Tagging::Internal(_)) => deeper(all, 1),
        None => all,
    })
}

const fn claimed(leads: Option<LeadNames>) -> bool {
    match leads {
        Some(LeadNames { leads, .. }) => {
            folded!(leads, false, |any, lead| any || lead.holds_other_tags())
        }
        None => false,
    }
}

const fn narrow(leads: Option<LeadNames>) -> bool {
    match leads {
        Some(LeadNames { leads, .. }) => Lead::narrow_enough(leads),
        None => true,
    }
}

/// A `by_keys` enum's layout: its variants' leads, then what each one's map accepts, in `NARROW`
/// bytes or, whole, in `WIDE`.
#[must_use]
pub const fn led_by_keys<
    'de,
    T: Enumerated<Decoding<'de>, N> + Assembled<'de, N>,
    const N: usize,
    const NARROW: usize,
    const WIDE: usize,
>() -> Layout {
    Layout {
        names: if narrow(T::SHAPE.leads) {
            &KeyedNames::<'de, T, N, NARROW>::NAMES
        } else {
            &KeyedNames::<'de, T, N, WIDE>::NAMES
        },
        fields: T::SHAPE.layout.fields,
    }
}

struct KeyedNames<'de, T, const N: usize, const LEN: usize>(PhantomData<(&'de (), T)>);

impl<'de, T: Enumerated<Decoding<'de>, N> + Assembled<'de, N>, const N: usize, const LEN: usize>
    KeyedNames<'de, T, N, LEN>
{
    const NAMES: [u8; LEN] = match T::SHAPE.leads {
        Some(leads) => keyed_names(
            leads.chosen(LEN == (Narrow::ENCODED_LEN + 1) * N),
            &EnumDecoding::<'de, T, N>::KEYED,
        ),
        None => panic!("cbor-static: a `by_keys` enum's variants have leads"),
    };
}

/// `layout`, named by `leads`.
#[must_use]
pub const fn led(leads: Option<LeadNames>, layout: &'static Layout) -> Layout {
    Layout {
        names: match leads {
            Some(names) => names.chosen(narrow(leads)),
            None => layout.names,
        },
        fields: layout.fields,
    }
}
