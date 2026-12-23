#![forbid(unsafe_code)]
//! The classes of initial byte an item can start with, and for a tag, which tag numbers. An
//! untagged enum is restricted to variants whose leads are disjoint, so it picks its variant from
//! the item's head alone; a catch-all for the tags no earlier variant takes is the
//! one overlap allowed.

mod narrow;

pub use narrow::Narrow;

use narrow::{ARRAY, BOOL, BYTES, FLOAT, MAP, NINT, NULL_CLASS, OTHER_SIMPLE, TAG, TEXT, UINT};

/// A set of initial-byte classes; within the tag class, a few tag numbers, any, or the ones no
/// earlier variant of an untagged enum takes.
///
/// ```
/// use cbor_static::__private::Lead;
///
/// assert!(Lead::of(0x05).overlaps(Lead::UINT));
/// assert!(Lead::of(0xf6).overlaps(Lead::NULL));
/// assert!(!Lead::UINT.union(Lead::NINT).overlaps(Lead::TEXT));
/// assert!(!Lead::tagged(0).overlaps(Lead::tagged(1)));
/// assert!(Lead::tagged(0).overlaps(Lead::TAG));
/// assert!(!Lead::tagged(0).union(Lead::tagged(1)).overlaps(Lead::tagged(97)));
/// assert!(Lead::tagged(0).union(Lead::tagged(1)).overlaps(Lead::tagged(1)));
/// assert!(Lead::tagged(0).dispatches_before(Lead::OTHER_TAGS));
/// assert!(!Lead::OTHER_TAGS.dispatches_before(Lead::tagged(0)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lead {
    classes: u16,
    tags: Tags,
}

/// The tag numbers within the tag class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tags {
    Any,
    /// The first `len` of `numbers`, ascending.
    Set {
        len: u8,
        numbers: [u64; Lead::TAG_SET_CAP],
    },
    /// Those no earlier variant takes.
    Rest,
}

impl Lead {
    pub const UINT: Self = Self::class(UINT);
    pub const NINT: Self = Self::class(NINT);
    pub const BYTES: Self = Self::class(BYTES);
    pub const TEXT: Self = Self::class(TEXT);
    pub const ARRAY: Self = Self::class(ARRAY);
    pub const MAP: Self = Self::class(MAP);
    /// Any tag number.
    pub const TAG: Self = Self::class(TAG);
    /// The tag numbers no earlier variant of an untagged enum takes.
    pub const OTHER_TAGS: Self = Self {
        tags: Tags::Rest,
        ..Self::TAG
    };
    pub const BOOL: Self = Self::class(BOOL);
    pub const NULL: Self = Self::class(NULL_CLASS);
    pub const FLOAT: Self = Self::class(FLOAT);
    pub const OTHER_SIMPLE: Self = Self::class(OTHER_SIMPLE);
    pub const ANY: Self = Self::class((1 << 11) - 1);
    pub const NONE: Self = Self::class(0);
    /// The most tag numbers a lead tells apart; a union holding more takes any tag.
    pub const TAG_SET_CAP: usize = 8;
    /// The bytes [`Lead::to_wide_bytes`] writes.
    pub const WIDE_LEN: usize = 3 + 8 * Self::TAG_SET_CAP;

    const fn class(classes: u16) -> Self {
        Self {
            classes,
            tags: Tags::Any,
        }
    }

    /// The tag `number`, and no other.
    #[must_use]
    pub const fn tagged(number: u64) -> Self {
        Self {
            tags: Tags::Set {
                len: 1,
                numbers: shifted_in([0; Self::TAG_SET_CAP], number, 0, 0),
            },
            ..Self::TAG
        }
    }

    /// The class of an item starting with `initial`, any tag number included.
    #[must_use]
    pub const fn of(initial: u8) -> Self {
        Self::class(Narrow::of(initial).classes)
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            classes: self.classes | other.classes,
            tags: match (self.has_tag(), other.has_tag(), self.tags, other.tags) {
                (true, false, tags, _) | (false, true, _, tags) => tags,
                (true, true, Tags::Set { len, numbers }, Tags::Set { .. }) => {
                    merged(other.tags, len, numbers, 0)
                }
                (true, true, Tags::Rest, Tags::Rest) => Tags::Rest,
                (false, false, ..)
                | (true, true, Tags::Any, _)
                | (true, true, Tags::Set { .. } | Tags::Rest, Tags::Any)
                | (true, true, Tags::Set { .. }, Tags::Rest)
                | (true, true, Tags::Rest, Tags::Set { .. }) => Tags::Any,
            },
        }
    }

    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.classes & other.classes & !TAG != 0
            || (self.has_tag() && other.has_tag() && tags_meet(self.tags, other.tags))
    }

    /// Whether an untagged enum may hold `self` ahead of `later`: they share no item, or `later`
    /// takes only the tags no earlier variant does, and `self` only some tag numbers there.
    #[must_use]
    pub const fn dispatches_before(self, later: Self) -> bool {
        !self.overlaps(later)
            || (self.classes & later.classes & !TAG == 0
                && matches!((self.tags, later.tags), (Tags::Set { .. }, Tags::Rest)))
    }

    /// Whether every variant's lead fits [`Narrow`]'s entry: no lead of two or more tag numbers
    /// beside another lead that takes tags.
    #[must_use]
    pub const fn narrow_enough(leads: &[Self]) -> bool {
        narrow_from(leads, 0)
    }

    /// The lead as [`Narrow`] holds it: a set of tag numbers but one, and the tags no earlier
    /// variant takes, become any tag number.
    #[must_use]
    pub const fn narrow(self) -> Narrow {
        Narrow::new(
            self.classes,
            match self.tags {
                Tags::Set { len: 1, numbers } => Some(numbers[0]),
                Tags::Any | Tags::Set { .. } | Tags::Rest => None,
            },
        )
    }

    const fn has_tag(self) -> bool {
        self.classes & TAG != 0
    }

    /// Whether the lead takes a set of two or more tag numbers, which [`Narrow`] would widen to
    /// any tag.
    #[must_use]
    pub const fn holds_tags(self) -> bool {
        self.has_tag() && matches!(self.tags, Tags::Set { len: 2.., .. })
    }

    /// Whether the lead takes the tag numbers no other lead before it takes, as an
    /// [`crate::AnyTag`] does: which number it writes is known only when it is written.
    #[must_use]
    pub const fn holds_other_tags(self) -> bool {
        self.has_tag() && matches!(self.tags, Tags::Rest)
    }

    /// The set as an untagged enum's wide layout stores it: the classes as two little-endian bytes,
    /// a byte for the tag numbers, 0 for any, 255 for the rest, or how many, then each as eight
    /// little-endian bytes.
    #[must_use]
    pub const fn to_wide_bytes(self) -> [u8; Self::WIDE_LEN] {
        use crate::keys::copied;

        let (count, numbers) = match self.tags {
            Tags::Any => (0, [0; Self::TAG_SET_CAP]),
            Tags::Rest => (u8::MAX, [0; Self::TAG_SET_CAP]),
            Tags::Set { len, numbers } => (len, numbers),
        };
        let mut bytes = [0; Self::WIDE_LEN];
        let mut end = copied(&mut bytes, 0, &self.classes.to_le_bytes());
        end = copied(&mut bytes, end, &[count]);
        let mut at = 0;
        while at < Self::TAG_SET_CAP {
            end = copied(&mut bytes, end, &numbers[at].to_le_bytes());
            at += 1;
        }
        bytes
    }

    /// Whether an item whose head starts with `initial`, with argument `arg`, starts the lead
    /// [`Lead::to_wide_bytes`] wrote into `entry`.
    #[must_use]
    pub fn wide_entry_starts(entry: &[u8], initial: u8, arg: u64) -> bool {
        match (entry, initial >> 5) {
            ([low, high, tags, numbers @ ..], 6) => {
                u16::from_le_bytes([*low, *high]) & TAG != 0
                    && match *tags {
                        0 | u8::MAX => true,
                        len => numbers
                            .as_chunks::<8>()
                            .0
                            .iter()
                            .take(usize::from(len))
                            .any(|number| *number == arg.to_le_bytes()),
                    }
            }
            ([low, high, ..], _) => {
                u16::from_le_bytes([*low, *high]) & Narrow::of(initial).classes != 0
            }
            _ => false,
        }
    }
}

/// `numbers`' first `len` with `other`'s from its `at`th merged in, ascending; any tag past the cap.
const fn merged(other: Tags, len: u8, numbers: [u64; Lead::TAG_SET_CAP], at: usize) -> Tags {
    match other {
        Tags::Set {
            len: other_len,
            numbers: others,
        } if at < other_len as usize => match inserted(len, numbers, others[at]) {
            Some((len, numbers)) => merged(other, len, numbers, at + 1),
            None => Tags::Any,
        },
        _ => Tags::Set { len, numbers },
    }
}

/// `numbers`' first `len` with `number` in its place, or None past the cap.
const fn inserted(
    len: u8,
    numbers: [u64; Lead::TAG_SET_CAP],
    number: u64,
) -> Option<(u8, [u64; Lead::TAG_SET_CAP])> {
    let at = position(len, &numbers, number, 0);
    if at < len as usize && numbers[at] == number {
        Some((len, numbers))
    } else if len as usize == Lead::TAG_SET_CAP {
        None
    } else {
        Some((len + 1, shifted_in(numbers, number, at, len as usize)))
    }
}

/// The first index of `numbers`' first `len` holding `number` or more.
const fn position(len: u8, numbers: &[u64; Lead::TAG_SET_CAP], number: u64, at: usize) -> usize {
    if at < len as usize && numbers[at] < number {
        position(len, numbers, number, at + 1)
    } else {
        at
    }
}

/// `numbers` with `number` at `at`, the ones from there to `end` moved up one.
const fn shifted_in(
    numbers: [u64; Lead::TAG_SET_CAP],
    number: u64,
    at: usize,
    end: usize,
) -> [u64; Lead::TAG_SET_CAP] {
    let mut next = numbers;
    if end > at {
        next[end] = numbers[end - 1];
        shifted_in(next, number, at, end - 1)
    } else {
        next[at] = number;
        next
    }
}

const fn tags_meet(a: Tags, b: Tags) -> bool {
    match (a, b) {
        (Tags::Set { len, numbers }, _) => shares(len, numbers, b, 0),
        (Tags::Any | Tags::Rest, _) => true,
    }
}

/// Whether `other` takes one of `numbers`' first `len` from the `at`th.
const fn shares(len: u8, numbers: [u64; Lead::TAG_SET_CAP], other: Tags, at: usize) -> bool {
    at < len as usize && (takes(other, numbers[at]) || shares(len, numbers, other, at + 1))
}

const fn takes(tags: Tags, number: u64) -> bool {
    match tags {
        Tags::Any | Tags::Rest => true,
        Tags::Set { len, numbers } => {
            let at = position(len, &numbers, number, 0);
            at < len as usize && numbers[at] == number
        }
    }
}

const fn narrow_from(leads: &[Lead], at: usize) -> bool {
    at == leads.len()
        || (!(leads[at].holds_tags() && another_tags(leads, at, 0)) && narrow_from(leads, at + 1))
}

/// Whether a lead of `leads` other than the `but`th, from the `at`th, takes tags.
const fn another_tags(leads: &[Lead], but: usize, at: usize) -> bool {
    at < leads.len() && ((at != but && leads[at].has_tag()) || another_tags(leads, but, at + 1))
}

#[cfg(test)]
mod tests {
    use super::{Lead, Narrow};

    #[test]
    fn every_initial_byte_has_exactly_one_class() {
        let classes = [
            Lead::UINT,
            Lead::NINT,
            Lead::BYTES,
            Lead::TEXT,
            Lead::ARRAY,
            Lead::MAP,
            Lead::TAG,
            Lead::BOOL,
            Lead::NULL,
            Lead::FLOAT,
            Lead::OTHER_SIMPLE,
        ];
        for initial in 0..=u8::MAX {
            let of = Lead::of(initial);
            assert_eq!(
                classes.iter().filter(|class| of.overlaps(**class)).count(),
                1,
                "{initial:#04x}"
            );
            assert!(Lead::ANY.overlaps(of));
        }
        let expected = [
            (0x17, Lead::UINT),
            (0x38, Lead::NINT),
            (0x5f, Lead::BYTES),
            (0x7f, Lead::TEXT),
            (0x9f, Lead::ARRAY),
            (0xa0, Lead::MAP),
            (0xd2, Lead::TAG),
            (0xf4, Lead::BOOL),
            (0xf5, Lead::BOOL),
            (0xf6, Lead::NULL),
            (0xf7, Lead::OTHER_SIMPLE),
            (0xf9, Lead::FLOAT),
            (0xfb, Lead::FLOAT),
            (0xff, Lead::OTHER_SIMPLE),
        ];
        for (initial, class) in expected {
            assert_eq!(Lead::of(initial), class, "{initial:#04x}");
        }
    }

    const COSE: Lead = Lead::tagged(98)
        .union(Lead::tagged(16))
        .union(Lead::tagged(97))
        .union(Lead::tagged(17))
        .union(Lead::tagged(96))
        .union(Lead::tagged(18));

    #[test]
    fn a_union_of_tag_numbers_keeps_each() {
        assert!(COSE.overlaps(Lead::tagged(97)));
    }

    #[test]
    fn a_union_of_tag_numbers_takes_no_other() {
        assert!(!COSE.overlaps(Lead::tagged(61)));
    }

    #[test]
    fn a_union_is_the_same_in_any_order() {
        assert_eq!(
            COSE,
            Lead::tagged(16)
                .union(Lead::tagged(17))
                .union(Lead::tagged(18))
                .union(Lead::tagged(96))
                .union(Lead::tagged(97))
                .union(Lead::tagged(98))
        );
    }

    #[test]
    fn a_tag_number_twice_is_held_once() {
        assert_eq!(Lead::tagged(5).union(Lead::tagged(5)), Lead::tagged(5));
    }

    #[test]
    fn tag_numbers_past_the_cap_take_any_tag() {
        assert_eq!(
            (0..=8).fold(Lead::NONE, |lead, number| lead.union(Lead::tagged(number))),
            Lead::TAG
        );
    }

    #[test]
    fn tag_numbers_up_to_the_cap_stay_a_set() {
        assert!(
            !(0..8)
                .fold(Lead::NONE, |lead, number| lead.union(Lead::tagged(number)))
                .overlaps(Lead::tagged(8))
        );
    }

    #[test]
    fn a_class_union_keeps_its_tag_numbers() {
        assert!(!Lead::tagged(0).union(Lead::UINT).overlaps(Lead::tagged(1)));
    }

    #[test]
    fn any_tag_overlaps_a_tag_number() {
        assert!(Lead::TAG.overlaps(Lead::tagged(1)));
    }

    #[test]
    fn two_sets_sharing_a_number_overlap() {
        assert!(COSE.overlaps(Lead::tagged(61).union(Lead::tagged(18))));
    }

    #[test]
    fn the_other_tags_hold_other_tags() {
        assert!(Lead::OTHER_TAGS.holds_other_tags());
    }

    #[test]
    fn a_tag_number_holds_no_other_tags() {
        assert!(!Lead::tagged(1).holds_other_tags());
    }

    #[test]
    fn any_tag_holds_no_other_tags() {
        assert!(!Lead::TAG.holds_other_tags());
    }

    #[test]
    fn the_other_tags_follow_a_set() {
        assert!(COSE.dispatches_before(Lead::OTHER_TAGS));
    }

    #[test]
    fn the_other_tags_do_not_lead_a_set() {
        assert!(!Lead::OTHER_TAGS.dispatches_before(COSE));
    }

    #[test]
    fn the_other_tags_do_not_follow_any_tag() {
        assert!(!Lead::TAG.dispatches_before(Lead::OTHER_TAGS));
    }

    #[test]
    fn the_other_tags_do_not_follow_themselves() {
        assert!(!Lead::OTHER_TAGS.dispatches_before(Lead::OTHER_TAGS));
    }

    #[test]
    fn the_other_tags_do_not_follow_a_shared_class() {
        assert!(
            !Lead::UINT
                .union(Lead::tagged(1))
                .dispatches_before(Lead::OTHER_TAGS.union(Lead::UINT))
        );
    }

    #[test]
    fn the_other_tags_stay_so_beside_a_class() {
        assert!(Lead::tagged(1).dispatches_before(Lead::OTHER_TAGS.union(Lead::NULL)));
    }

    #[test]
    fn a_set_of_two_tag_numbers_holds_tags() {
        assert!(COSE.holds_tags());
    }

    #[test]
    fn a_single_tag_number_holds_no_tags() {
        assert!(!Lead::tagged(61).holds_tags());
    }

    #[test]
    fn a_lone_set_is_narrow_enough() {
        assert!(Lead::narrow_enough(&[COSE, Lead::UINT]));
    }

    #[test]
    fn a_set_beside_another_tag_is_not_narrow_enough() {
        assert!(!Lead::narrow_enough(&[Lead::tagged(61), COSE]));
    }

    #[test]
    fn single_tag_numbers_are_narrow_enough() {
        assert!(Lead::narrow_enough(&[
            Lead::tagged(61),
            Lead::tagged(1),
            Lead::OTHER_TAGS
        ]));
    }

    #[test]
    fn a_narrow_lead_keeps_one_tag_number() {
        assert_eq!(Lead::tagged(61).narrow(), Narrow::tagged(61));
    }

    #[test]
    fn a_narrow_lead_of_a_set_is_any_tag() {
        assert!(COSE.narrow().overlaps(Narrow::tagged(61)));
    }

    #[test]
    fn a_narrow_lead_round_trips_its_bytes() {
        let lead = Lead::tagged(u64::MAX).union(Lead::MAP).narrow();
        assert_eq!(Narrow::from_le_bytes(lead.to_le_bytes()), lead);
    }

    #[test]
    fn a_wide_entry_is_its_classes_then_how_many_tags_and_each() {
        let bytes = Lead::tagged(1000).union(Lead::tagged(18)).to_wide_bytes();
        let (written, unused) = bytes.split_at(19);
        assert_eq!(
            written,
            [
                Lead::TAG.classes.to_le_bytes().as_slice(),
                &[2],
                &18_u64.to_le_bytes(),
                &1000_u64.to_le_bytes(),
            ]
            .concat()
        );
        assert!(unused.iter().all(|&byte| byte == 0));
    }

    #[test]
    fn a_wide_entry_starts_with_each_of_its_tags() {
        assert!(Lead::wide_entry_starts(&COSE.to_wide_bytes(), 0xd8, 98));
    }

    #[test]
    fn a_wide_entry_does_not_start_with_another_tag() {
        assert!(!Lead::wide_entry_starts(&COSE.to_wide_bytes(), 0xd8, 61));
    }

    #[test]
    fn a_wide_entry_of_the_other_tags_starts_with_any_tag() {
        assert!(Lead::wide_entry_starts(
            &Lead::OTHER_TAGS.to_wide_bytes(),
            0xd8,
            61
        ));
    }

    #[test]
    fn a_wide_entry_starts_with_its_classes() {
        assert!(Lead::wide_entry_starts(
            &COSE.union(Lead::MAP).to_wide_bytes(),
            0xa1,
            1
        ));
    }

    #[test]
    fn a_wide_entry_does_not_start_with_another_class() {
        assert!(!Lead::wide_entry_starts(&COSE.to_wide_bytes(), 0xa1, 1));
    }

    #[test]
    fn a_short_wide_entry_starts_nothing() {
        assert!(!Lead::wide_entry_starts(&[0xff], 0x01, 1));
    }
}
