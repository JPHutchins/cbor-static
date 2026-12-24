#![forbid(unsafe_code)]
//! Entry identifiers pre-encoded at compile time into one blob per layout, so that a key known
//! only to const evaluation (`Label::Alg`) costs the same as a literal.
//!
//! An entry's `name_at`/`name_len` follow one rule for every identifier the encoder writes: its
//! item spans `name_at - h .. name_at + name_len`, where `h` is 1, or 2 once `name_len` reaches
//! 24. A text item's payload is exactly `name_at .. name_at + name_len`.

use crate::engine::{
    DECODE_MAP, DECODE_MAP_CHOICE, DECODE_MAP_DENY, DECODE_MAP_DENY_CHOICE, DECODE_MAP_INT,
    DECODE_MAP_INT_CHOICE, DECODE_MAP_INT_DENY, DECODE_MAP_INT_DENY_CHOICE, DECODE_MAP_INT_OTHER,
    DECODE_MAP_INT_OTHER_CHOICE, DECODE_MAP_MIXED, DECODE_MAP_MIXED_CHOICE, DECODE_MAP_MIXED_DENY,
    DECODE_MAP_MIXED_DENY_CHOICE, DECODE_MAP_MIXED_OTHER, DECODE_MAP_MIXED_OTHER_CHOICE,
    DECODE_MAP_OTHER, DECODE_MAP_OTHER_CHOICE, DecOps, EncOps, get, offset, set,
};
use crate::lead::{Lead, Narrow};
use crate::schema::{DecKind, FieldLayout, Layout, Storage, head_before};
use crate::wire::{Head, Major};

/// An entry's identifier on the wire.
pub enum Key {
    Text(&'static str),
    Int(i64),
    Tag(u64),
    /// The first-item classes an untagged variant accepts, as [`Narrow::to_le_bytes`]; never
    /// written.
    Lead(Lead),
    /// The same, with its tag numbers, as [`Lead::to_wide_bytes`]; never written.
    Wide(Lead),
    /// Positional: no identifier.
    None,
    /// A `skip`ped field's: one byte of text that is not UTF-8, which no key can match.
    Skipped,
    /// An `other` field's, another such byte: the entries no key matches go to it.
    Other,
}

/// The key a variant of the C-like enum `Label` names, from its `discriminant`.
///
/// # Panics
/// At compile time, when the label is no integer key. `as i128` has made the upper half of a
/// `repr(u128)` negative, so `discriminant` alone can't tell.
#[must_use]
#[track_caller]
pub const fn label<Label>(discriminant: i128) -> Key {
    assert!(
        size_of::<core::mem::Discriminant<Label>>() < size_of::<i128>(),
        "cbor-static: a `keys` enum is of at most 64 bits"
    );
    assert!(
        i64::MIN as i128 <= discriminant && discriminant <= i64::MAX as i128,
        "cbor-static: an integer key is from -9223372036854775808 to 9223372036854775807"
    );
    #[expect(clippy::cast_possible_truncation, reason = "asserted above")]
    Key::Int(discriminant as i64)
}

/// The total length of `keys`' pre-encoded identifiers.
#[must_use]
pub const fn names_len(keys: &[Key]) -> usize {
    match keys.split_first() {
        None => 0,
        Some((key, rest)) => item_len(key) + names_len(rest),
    }
}

/// `keys`' identifiers, pre-encoded and concatenated; `N` is [`names_len`].
///
/// # Panics
/// At compile time, when `N` is not [`names_len`].
#[must_use]
pub const fn names<const N: usize>(keys: &[Key]) -> [u8; N] {
    let (mut blob, mut at, mut key) = ([0; N], 0, 0);
    while key < keys.len() {
        at = item(&keys[key], &mut blob, at);
        key += 1;
    }
    assert!(N == at, "cbor-static: names_len mismatch");
    blob
}

/// The layout of entry `index` of `keys`, `offset` bytes into its parent.
///
/// # Panics
/// At compile time, when the blob outgrows `u16` or a name outgrows `u8`.
#[must_use]
pub const fn field(keys: &[Key], index: usize, at: usize, omit_if_absent: bool) -> FieldLayout {
    let start = names_len(keys.split_at(index).0) + prefix(&keys[index]);
    let len = name_len(&keys[index]);
    assert!(
        start <= u16::MAX as usize,
        "cbor-static: names exceed 64 KiB"
    );
    assert!(
        len <= u8::MAX as usize,
        "cbor-static: a name exceeds 255 bytes"
    );
    FieldLayout {
        offset: offset(at),
        #[expect(clippy::cast_possible_truncation, reason = "asserted above")]
        name_at: start as u16,
        #[expect(clippy::cast_possible_truncation, reason = "asserted above")]
        name_len: len as u8,
        omit_if_absent,
    }
}

/// The order of `fields`' identifiers in `names` under deterministic encoding, as indices
/// into `fields`: bytewise by their encodings (RFC 8949 §4.2.1), or with `length_first`, shorter
/// encodings first (§4.2.3). Entries that encode alike keep their order.
#[must_use]
pub const fn sorted<S: Storage<u8>>(names: &[u8], fields: &[FieldLayout], length_first: bool) -> S {
    use crate::engine::filled;

    let mut order: S = filled(0);
    let mut at = 0;
    while at < fields.len() {
        let mut hole = at;
        while hole > 0
            && precedes(
                identifier(names, fields[at]),
                identifier(names, fields[get::<u8, S>(&order, hole - 1) as usize]),
                length_first,
            )
        {
            let later = get::<u8, S>(&order, hole - 1);
            set(&mut order, hole, later);
            hole -= 1;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a layout has at most 64 entries"
        )]
        set(&mut order, hole, at as u8);
        at += 1;
    }
    order
}

/// `items` in the order [`sorted`] gives.
#[must_use]
pub const fn permuted<X: Copy, S: Storage<X>>(items: S, order: &[u8]) -> S {
    let mut out = items;
    let mut at = 0;
    while at < order.len() {
        set(&mut out, at, get::<X, S>(&items, order[at] as usize));
        at += 1;
    }
    out
}

/// Whether no two of `layout`'s entries are named alike, `skip`ped and `other` fields aside, whose
/// names no key can match; a struct and the structs it flattens share one map.
#[must_use]
pub const fn distinct(layout: &Layout) -> bool {
    let mut a = 0;
    while a < layout.fields.len() {
        let name = identifier(layout.names, layout.fields[a]);
        let mut b = a + 1;
        while b < layout.fields.len() {
            if named(layout, b, name) && !reserved(name) {
                return false;
            }
            b += 1;
        }
        a += 1;
    }
    true
}

pub(crate) const fn named(layout: &Layout, index: usize, name: &[u8]) -> bool {
    let place = layout.fields[index];
    let before = head_before(place.name_len);
    before + place.name_len as usize == name.len()
        && holds(layout.names, place.name_at as usize - before, name)
}

pub(crate) const fn identifier(names: &[u8], place: FieldLayout) -> &[u8] {
    let name_at = place.name_at as usize;
    names
        .split_at(name_at + place.name_len as usize)
        .0
        .split_at(name_at - head_before(place.name_len))
        .1
}

const fn precedes(a: &[u8], b: &[u8], length_first: bool) -> bool {
    if length_first && a.len() != b.len() {
        a.len() < b.len()
    } else {
        bytewise_less(a, b)
    }
}

const fn bytewise_less(a: &[u8], b: &[u8]) -> bool {
    let mut at = 0;
    while at < a.len() && at < b.len() {
        if a[at] != b[at] {
            return a[at] < b[at];
        }
        at += 1;
    }
    a.len() < b.len()
}

/// The decode ops for a map of `layout`'s entries: matching only the key kinds they name, an integer
/// or a text, where a `skip`ped or `other` field's name counts as neither; and skipping, with `deny`
/// rejecting, or with an `other` field taking, unknown entries.
///
/// # Panics
/// At compile time, for more than one `other` field, or one beside `deny`.
#[must_use]
pub const fn map_ops(layout: &Layout, deny: bool) -> &'static DecOps {
    of_maps(&MAPS, layout, deny)
}

/// [`map_ops`] for a flattening struct, whose `kinds` may hold a keyed enum's variants: then the
/// ops that keep one variant at most and default the enum once.
///
/// # Panics
/// As [`map_ops`].
#[must_use]
pub const fn flat_map_ops(
    layout: &Layout,
    kinds: &[&'static DecKind],
    deny: bool,
) -> &'static DecOps {
    use crate::engine::holds_choice;

    of_maps(
        if holds_choice(kinds) {
            &CHOICE_MAPS
        } else {
            &MAPS
        },
        layout,
        deny,
    )
}

/// Map ops by the keys they match (text, integer, or both) and by what they do with an unknown
/// entry (skip, reject, or hand it to an `other` field).
type Maps = [[&'static DecOps; 3]; 3];

const MAPS: Maps = [
    [&DECODE_MAP, &DECODE_MAP_DENY, &DECODE_MAP_OTHER],
    [&DECODE_MAP_INT, &DECODE_MAP_INT_DENY, &DECODE_MAP_INT_OTHER],
    [
        &DECODE_MAP_MIXED,
        &DECODE_MAP_MIXED_DENY,
        &DECODE_MAP_MIXED_OTHER,
    ],
];

const CHOICE_MAPS: Maps = [
    [
        &DECODE_MAP_CHOICE,
        &DECODE_MAP_DENY_CHOICE,
        &DECODE_MAP_OTHER_CHOICE,
    ],
    [
        &DECODE_MAP_INT_CHOICE,
        &DECODE_MAP_INT_DENY_CHOICE,
        &DECODE_MAP_INT_OTHER_CHOICE,
    ],
    [
        &DECODE_MAP_MIXED_CHOICE,
        &DECODE_MAP_MIXED_DENY_CHOICE,
        &DECODE_MAP_MIXED_OTHER_CHOICE,
    ],
];

const fn of_maps(maps: &Maps, layout: &Layout, deny: bool) -> &'static DecOps {
    let (mut int, mut text, mut at) = (false, false, 0);
    while at < layout.fields.len() {
        let name = identifier(layout.names, layout.fields[at]);
        match Major::of(name[0]) {
            Major::Uint | Major::Nint => int = true,
            Major::Text => text |= !reserved(name),
            Major::Bytes | Major::Array | Major::Map | Major::Tag | Major::Simple => {}
        }
        at += 1;
    }
    let keys = match (int, text) {
        (false, _) => &maps[0],
        (true, false) => &maps[1],
        (true, true) => &maps[2],
    };
    match (deny, other(layout)) {
        (true, true) => panic!(
            "cbor-static: an `other` field takes the unknown entries `deny_unknown_fields` rejects"
        ),
        (false, false) => keys[0],
        (true, false) => keys[1],
        (false, true) => keys[2],
    }
}

/// The encode ops for a map of `layout`'s entries: writing an `other` field's entries in its place,
/// with no key of its own, when it has one.
///
/// # Panics
/// At compile time, for more than one `other` field.
#[must_use]
pub const fn encode_ops(layout: &Layout) -> &'static EncOps {
    use crate::engine::{ENCODE_MAP, ENCODE_MAP_OTHER};

    if other(layout) {
        &ENCODE_MAP_OTHER
    } else {
        &ENCODE_MAP
    }
}

/// The entry of `layout`'s `other` field, if it has one, found as the engine runs, so without the
/// const helpers' panics.
pub(crate) fn other_field(layout: &Layout) -> Option<u8> {
    (0..layout.fields.len())
        .filter_map(|at| u8::try_from(at).ok())
        .find(|&at| layout.name_item(at) == OTHER)
}

/// Whether a descriptor's layout has an `other` field. An internally tagged enum's tag shares its
/// payload's map, so a payload's `other` field would take the tag entry.
#[must_use]
pub const fn holds_other(layout: Option<&Layout>) -> bool {
    match layout {
        None => false,
        Some(layout) => other(layout),
    }
}

/// Whether `layout` has an `other` field: one at most, a flattened struct's included.
const fn other(layout: &Layout) -> bool {
    let (mut found, mut at) = (false, 0);
    while at < layout.fields.len() {
        if named(layout, at, &OTHER) {
            assert!(
                !found,
                "cbor-static: a struct takes one `other` field, its flattened fields' included"
            );
            found = true;
        }
        at += 1;
    }
    found
}

/// Whether `name` is a `skip`ped or an `other` field's, which no key can match.
pub(crate) const fn reserved(name: &[u8]) -> bool {
    matches!(name.as_array(), Some(&(SKIPPED | OTHER)))
}

pub(crate) const SKIPPED: [u8; item_len(&Key::Skipped)] = names(&[Key::Skipped]);
pub(crate) const OTHER: [u8; item_len(&Key::Other)] = names(&[Key::Other]);

/// Whether an entry of `layout` is named by the text `name`. An internally tagged enum's tag shares
/// its payload's map, so no payload field may be keyed like it.
#[must_use]
pub const fn names_text(layout: Option<&Layout>, name: &str) -> bool {
    match layout {
        None => false,
        Some(layout) => names_from(
            layout,
            Head::new(Major::Text, name.len() as u64).as_bytes(),
            name.as_bytes(),
            0,
        ),
    }
}

const fn names_from(layout: &Layout, head: &[u8], name: &[u8], index: usize) -> bool {
    match layout.fields.split_at(index).1.split_first() {
        None => false,
        Some((place, _)) => {
            (place.name_len as usize == name.len()
                && place.name_at as usize >= head.len()
                && holds(layout.names, place.name_at as usize - head.len(), head)
                && holds(layout.names, place.name_at as usize, name))
                || names_from(layout, head, name, index + 1)
        }
    }
}

/// Whether `blob` holds `bytes` from `at`.
const fn holds(blob: &[u8], at: usize, bytes: &[u8]) -> bool {
    let mut byte = 0;
    while byte < bytes.len() {
        if at + byte >= blob.len() || blob[at + byte] != bytes[byte] {
            return false;
        }
        byte += 1;
    }
    true
}

const fn head(key: &Key) -> Option<Head> {
    match argument(key) {
        Some((major, arg)) => Some(Head::new(major, arg)),
        None => None,
    }
}

const fn argument(key: &Key) -> Option<(Major, u64)> {
    match *key {
        Key::Text(text) => Some((Major::Text, text.len() as u64)),
        Key::Int(int) if int < 0 => Some((Major::Nint, !int.cast_unsigned())),
        Key::Int(int) => Some((Major::Uint, int.cast_unsigned())),
        Key::Tag(tag) => Some((Major::Tag, tag)),
        Key::Skipped | Key::Other => Some((Major::Text, 1)),
        Key::Lead(_) | Key::Wide(_) | Key::None => None,
    }
}

const fn payload(key: &Key) -> &[u8] {
    match key {
        Key::Text(text) => text.as_bytes(),
        Key::Int(_) | Key::Tag(_) | Key::None => &[],
        Key::Lead(_) => &[0; Narrow::ENCODED_LEN],
        Key::Wide(_) => &[0; Lead::WIDE_LEN],
        Key::Skipped => &[0xff],
        Key::Other => &[0xfe],
    }
}

const fn head_len(key: &Key) -> usize {
    use crate::sizes::head_len;

    match argument(key) {
        Some((_, arg)) => head_len(arg),
        None => 0,
    }
}

/// The length of a key's encoding.
#[must_use]
pub const fn item_len(key: &Key) -> usize {
    head_len(key) + payload(key).len()
}

/// Bytes of the item before `name_at`.
const fn prefix(key: &Key) -> usize {
    match key {
        Key::Text(_) | Key::Skipped | Key::Other => head_len(key),
        Key::Int(_) | Key::Tag(_) => 1,
        Key::Lead(_) | Key::Wide(_) | Key::None => 0,
    }
}

const fn name_len(key: &Key) -> usize {
    item_len(key) - prefix(key)
}

/// Returns where the item ends.
const fn item(key: &Key, blob: &mut [u8], at: usize) -> usize {
    match (key, head(key)) {
        (Key::Lead(lead), _) => copied(blob, at, &lead.narrow().to_le_bytes()),
        (Key::Wide(lead), _) => copied(blob, at, &lead.to_wide_bytes()),
        (_, Some(head)) => {
            let at = copied(blob, at, head.as_bytes());
            copied(blob, at, payload(key))
        }
        (_, None) => at,
    }
}

/// Returns where `bytes` end.
pub(crate) const fn copied(blob: &mut [u8], at: usize, bytes: &[u8]) -> usize {
    let mut byte = 0;
    while byte < bytes.len() {
        blob[at + byte] = bytes[byte];
        byte += 1;
    }
    at + byte
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{Key, field, names, names_len, sorted};
    use crate::lead::Lead;
    use crate::schema::Layout;

    const KEYS: &[Key] = &[
        Key::Text("id"),
        Key::Int(-1),
        Key::Int(1000),
        Key::Tag(18),
        Key::Text("a twenty-four byte name!"),
        Key::Lead(Lead::MAP.union(Lead::tagged(18))),
        Key::None,
    ];
    const NAMES: [u8; names_len(KEYS)] = names(KEYS);
    const LAYOUT: Layout = Layout {
        names: &NAMES,
        fields: &[
            field(KEYS, 0, 0, false),
            field(KEYS, 1, 4, true),
            field(KEYS, 2, 8, false),
            field(KEYS, 3, 12, false),
            field(KEYS, 4, 16, false),
        ],
    };

    #[test]
    fn every_identifier_is_pre_encoded_in_order() {
        assert_eq!(
            NAMES.as_slice(),
            [
                b"\x62id\x20\x19\x03\xe8\xd2\x78\x18".as_slice(),
                b"a twenty-four byte name!",
                b"\x60\x00\x01\x12\0\0\0\0\0\0\0",
            ]
            .concat()
        );
    }

    #[test]
    fn a_name_of_the_greatest_length_is_written_at_compile_time() {
        const LONGEST: &str = match core::str::from_utf8(&[b'a'; 255]) {
            Ok(name) => name,
            Err(_) => "",
        };
        const BLOB: [u8; 257] = names(&[Key::Text(LONGEST)]);

        assert_eq!(BLOB.split_at(2), (&[0x78, 0xff][..], LONGEST.as_bytes()));
    }

    #[test]
    #[should_panic(expected = "names_len mismatch")]
    fn a_blob_longer_than_its_identifiers_is_refused() {
        let _: [u8; 3] = names(&[Key::Text("a")]);
    }

    #[test]
    #[should_panic(expected = "index out of bounds")]
    fn a_blob_shorter_than_its_identifiers_is_refused() {
        let _: [u8; 1] = names(&[Key::Text("a")]);
    }

    #[rstest]
    #[case::skipped(Key::Skipped, true)]
    #[case::other(Key::Other, true)]
    #[case::one_byte_of_text(Key::Text("a"), false)]
    #[case::two_bytes_of_text(Key::Text("ab"), false)]
    #[case::no_text(Key::Text(""), false)]
    #[case::an_integer(Key::Int(0x61), false)]
    fn only_skipped_and_other_entries_are_reserved(#[case] key: Key, #[case] expected: bool) {
        use super::{item, item_len, reserved};

        let mut blob = [0; 3];
        let end = item(&key, &mut blob, 0);
        assert_eq!(end, item_len(&key));
        assert_eq!(reserved(&blob[..end]), expected);
    }

    #[test]
    fn only_a_text_entry_names_a_text() {
        assert!(super::names_text(Some(&LAYOUT), "id"));
        assert!(super::names_text(Some(&LAYOUT), "a twenty-four byte name!"));
        assert!(!super::names_text(Some(&LAYOUT), "i"));
        assert!(!super::names_text(Some(&LAYOUT), "\x19"));
        assert!(!super::names_text(None, "id"));
    }

    #[test]
    fn the_encoder_recovers_each_item_and_the_matcher_each_text_payload() {
        let items: [&[u8]; 5] = [b"\x62id", b"\x20", b"\x19\x03\xe8", b"\xd2", &NAMES[8..34]];
        for (index, item) in (0..).zip(items) {
            assert_eq!(LAYOUT.name_item(index), item);
        }
        let text = &LAYOUT.fields[4];
        assert_eq!(
            &NAMES[usize::from(text.name_at)..][..usize::from(text.name_len)],
            b"a twenty-four byte name!"
        );
        assert_eq!(
            (LAYOUT.fields[1].offset, LAYOUT.fields[1].omit_if_absent),
            (4, true)
        );
    }

    #[rstest]
    fn an_entry_is_named_by_its_own_item_alone(
        #[values(0, 1, 2, 3, 4)] entry: u8,
        #[values(0, 1, 2, 3, 4)] item: u8,
    ) {
        use super::named;

        assert_eq!(
            named(&LAYOUT, usize::from(entry), LAYOUT.name_item(item)),
            entry == item
        );
    }

    #[rstest]
    #[case::the_whole_item(b"\x62id", true)]
    #[case::the_item_cut_short(b"\x62i", false)]
    #[case::the_item_and_the_next_one(b"\x62id\x20", false)]
    #[case::the_text_without_its_head(b"id", false)]
    fn an_entry_is_named_by_a_whole_item(#[case] name: &[u8], #[case] expected: bool) {
        use super::named;

        assert_eq!(named(&LAYOUT, 0, name), expected);
    }

    #[rstest]
    #[case::at_its_end(1, b"bc", true)]
    #[case::one_byte_past_its_end(2, b"cd", false)]
    #[case::another_byte(0, b"ac", false)]
    fn a_blob_holds_only_what_is_in_it(
        #[case] at: usize,
        #[case] bytes: &[u8],
        #[case] expected: bool,
    ) {
        use super::holds;

        assert_eq!(holds(b"abc", at, bytes), expected);
    }

    #[test]
    fn entries_sort_bytewise_or_shorter_first_by_their_whole_encodings() {
        const UNSORTED: &[Key] = &[
            Key::Text("aa"),
            Key::Int(-1),
            Key::Text("a twenty-four byte name!"),
            Key::Text("z"),
            Key::Int(100),
            Key::Int(10),
        ];
        const UNSORTED_NAMES: [u8; names_len(UNSORTED)] = names(UNSORTED);
        const FIELDS: [crate::schema::FieldLayout; 6] = [
            field(UNSORTED, 0, 0, false),
            field(UNSORTED, 1, 0, false),
            field(UNSORTED, 2, 0, false),
            field(UNSORTED, 3, 0, false),
            field(UNSORTED, 4, 0, false),
            field(UNSORTED, 5, 0, false),
        ];
        assert_eq!(
            sorted::<[u8; 6]>(&UNSORTED_NAMES, &FIELDS, false),
            [5, 4, 1, 3, 0, 2]
        );
        assert_eq!(
            sorted::<[u8; 6]>(&UNSORTED_NAMES, &FIELDS, true),
            [5, 1, 4, 3, 0, 2]
        );
    }

    #[test]
    fn entries_that_encode_alike_keep_their_order() {
        const TWICE: &[Key] = &[Key::Text("b"), Key::Text("a"), Key::Text("b")];
        const TWICE_NAMES: [u8; names_len(TWICE)] = names(TWICE);
        const FIELDS: [crate::schema::FieldLayout; 3] = [
            field(TWICE, 0, 0, false),
            field(TWICE, 1, 0, false),
            field(TWICE, 2, 0, false),
        ];
        assert_eq!(sorted::<[u8; 3]>(&TWICE_NAMES, &FIELDS, false), [1, 0, 2]);
    }

    #[test]
    fn items_take_the_order_given() {
        use super::permuted;

        assert_eq!(permuted(['a', 'b', 'c'], &[2, 0, 1]), ['c', 'a', 'b']);
    }

    /// A layout of `keys`, at no offsets.
    macro_rules! layout_of {
        ($($key:expr),*) => {{
            const KEYS: &[Key] = &[$($key),*];
            const NAMES: [u8; names_len(KEYS)] = names(KEYS);
            const FIELDS: &[crate::schema::FieldLayout] = &{
                let mut fields = [field(KEYS, 0, 0, false); KEYS.len()];
                let mut at = 0;
                while at < KEYS.len() {
                    fields[at] = field(KEYS, at, 0, false);
                    at += 1;
                }
                fields
            };
            Layout { names: &NAMES, fields: FIELDS }
        }};
    }

    #[test]
    fn a_map_links_only_the_key_matching_its_names_need() {
        use super::map_ops;
        use crate::engine::{
            DECODE_MAP, DECODE_MAP_DENY, DECODE_MAP_INT, DECODE_MAP_INT_DENY, DECODE_MAP_MIXED,
            DECODE_MAP_MIXED_DENY, DecOps,
        };

        let cases: [(Layout, [&DecOps; 2]); 5] = [
            (
                layout_of!(Key::Text("a"), Key::Skipped),
                [&DECODE_MAP, &DECODE_MAP_DENY],
            ),
            (layout_of!(Key::Skipped), [&DECODE_MAP, &DECODE_MAP_DENY]),
            (
                layout_of!(Key::Int(-1), Key::Int(1000)),
                [&DECODE_MAP_INT, &DECODE_MAP_INT_DENY],
            ),
            (
                layout_of!(Key::Int(1), Key::Skipped),
                [&DECODE_MAP_INT, &DECODE_MAP_INT_DENY],
            ),
            (
                layout_of!(Key::Int(1), Key::Text("a")),
                [&DECODE_MAP_MIXED, &DECODE_MAP_MIXED_DENY],
            ),
        ];
        for (layout, [skip, deny]) in cases {
            assert!(core::ptr::eq(map_ops(&layout, false), skip));
            assert!(core::ptr::eq(map_ops(&layout, true), deny));
        }
    }

    #[test]
    fn names_differ_unless_both_are_skipped() {
        use super::distinct;

        assert!(distinct(&layout_of!(
            Key::Text("a"),
            Key::Int(1),
            Key::Skipped,
            Key::Skipped
        )));
        assert!(!distinct(&layout_of!(
            Key::Text("a"),
            Key::Skipped,
            Key::Text("a")
        )));
        assert!(!distinct(&layout_of!(Key::Int(24), Key::Int(24))));
        assert!(distinct(&layout_of!(
            Key::Int(24),
            Key::Int(-25),
            Key::Text("\x18")
        )));
    }
}
