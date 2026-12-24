#![forbid(unsafe_code)]
#![cfg(feature = "alloc")]
#![expect(
    clippy::upper_case_acronyms,
    reason = "the names that the derive gave its constants"
)]
//! Constants of the user's, named as the derive once named its own beside the user's expressions:
//! each expression means what it means outside the derive.

mod common;

use cbor_static::{Cbor, ErrorKind, from_slice, to_slice};
use common::{encode, golden};
use rstest::rstest;

const LAYOUT: usize = 3;
const LAYOUT_KEYS: [u8; 3] = [0; 3];
const LAYOUT_NAMES: [u8; 3] = [0; 3];
const LAYOUT_SORTED: [u8; 3] = [0; 3];
const LAYOUT_ON_KEYS: [u8; 3] = [0; 3];

macro_rules! bounded {
    ($name:ident, $limit:expr) => {
        #[derive(Cbor, Debug, PartialEq)]
        #[cbor(deterministic)]
        struct $name {
            #[cbor(min_len = $limit, max_len = $limit)]
            a: Vec<u8>,
        }

        impl From<Vec<u8>> for $name {
            fn from(a: Vec<u8>) -> Self {
                Self { a }
            }
        }
    };
}

bounded!(ByLayout, LAYOUT);
bounded!(ByKeys, LAYOUT_KEYS.len());
bounded!(ByNames, LAYOUT_NAMES.len());
bounded!(BySorted, LAYOUT_SORTED.len());

#[rstest]
#[case::layout(ByLayout::from)]
#[case::keys(ByKeys::from)]
#[case::names(ByNames::from)]
#[case::sorted(BySorted::from)]
fn a_length_is_bounded_by_the_users_constant<T: From<Vec<u8>> + cbor_static::Encode>(
    #[case] made: fn(Vec<u8>) -> T,
) {
    let mut out = [0; 16];
    for (len, written) in [
        (2, Err(ErrorKind::OutOfRange)),
        (3, Ok(7)),
        (4, Err(ErrorKind::LimitExceeded)),
    ] {
        assert_eq!(
            to_slice(&made(vec![0; len]), &mut out).map_err(|error| error.kind),
            written,
            "{len} items"
        );
    }
}

#[test]
fn a_variants_length_is_bounded_by_the_users_constant() {
    #[derive(Cbor, Debug, PartialEq)]
    enum Switch {
        ON {
            #[cbor(max_len = LAYOUT_ON_KEYS.len())]
            a: Vec<u8>,
        },
    }

    let on = Switch::ON { a: vec![1, 2, 3] };
    assert_eq!(from_slice(&encode(&on)), Ok(on));
}

#[test]
fn an_arrays_length_is_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Shorter {
        a: [u32; LAYOUT_NAMES.len()],
        long_name: u8,
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Longer {
        a: [u8; LAYOUT_KEYS.len()],
    }

    golden(
        &Shorter {
            a: [1, 2, 3],
            long_name: 4,
        },
        b"\xa2\x61a\x83\x01\x02\x03\x69long_name\x04",
    );
    golden(&Longer { a: [1, 2, 3] }, b"\xa1\x61a\x83\x01\x02\x03");
}

#[test]
fn a_value_is_checked_against_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Checked {
        #[cbor(range = 0..=LAYOUT_NAMES.len())]
        ranged: usize,
        #[cbor(literal = LAYOUT_NAMES.len())]
        literal: usize,
    }

    golden(
        &Checked {
            ranged: 3,
            literal: 3,
        },
        b"\xa2\x66ranged\x03\x67literal\x03",
    );
}

#[test]
fn a_discriminant_is_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(index)]
    enum Level {
        High = LAYOUT_NAMES.len().cast_signed(),
    }

    golden(&Level::High, b"\x03");
}

#[test]
fn a_flattening_structs_length_is_bounded_by_the_users_constants() {
    #![expect(non_upper_case_globals, reason = "the derive's locals are lower case")]

    const layout: usize = 2;
    const kinds: usize = 3;

    #[derive(Cbor, Debug, PartialEq)]
    struct Inner {
        b: u8,
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Outer {
        #[cbor(min_len = layout, max_len = kinds)]
        a: Vec<u8>,
        #[serde(flatten)]
        inner: Inner,
    }

    let outer = Outer {
        a: vec![1, 2, 3],
        inner: Inner { b: 4 },
    };
    assert_eq!(from_slice(&encode(&outer)), Ok(outer));
}

#[test]
fn a_variant_may_be_named_as_a_part_of_a_layout() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(deterministic)]
    enum Part {
        LAYOUT { a: u8 },
        KEYS { a: u8 },
        NAMES { a: u8 },
        SORTED { a: u8 },
    }

    golden(&Part::LAYOUT { a: 1 }, b"\xa1\x66LAYOUT\xa1\x61a\x01");
    golden(&Part::KEYS { a: 1 }, b"\xa1\x64KEYS\xa1\x61a\x01");
    golden(&Part::NAMES { a: 1 }, b"\xa1\x65NAMES\xa1\x61a\x01");
    golden(&Part::SORTED { a: 1 }, b"\xa1\x66SORTED\xa1\x61a\x01");
}
