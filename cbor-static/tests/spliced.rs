#![forbid(unsafe_code)]
//! `flatten` in an `array` struct: an array-form struct's elements are spliced into its parent's
//! array at the field's place, at compile time.

mod common;

use cbor_static::{Cbor, ErrorKind};
use common::{decode, golden};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array, max_encoded_len)]
struct Pair {
    x: u8,
    y: u16,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array, max_encoded_len)]
struct Spliced {
    a: u8,
    #[serde(flatten)]
    pair: Pair,
    b: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Twice {
    #[serde(flatten)]
    spliced: Spliced,
    #[serde(flatten)]
    pair: Pair,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Optional {
    x: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<u8>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Counting {
    #[serde(flatten)]
    optional: Optional,
    last: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Trailing {
    x: u8,
    y: Option<u8>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct TrailingLast {
    first: u8,
    #[serde(flatten)]
    trailing: Trailing,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct TrailingMid {
    #[serde(flatten)]
    trailing: Trailing,
    last: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Inner {
    v: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Nested {
    inner: Inner,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct HoldsNested {
    #[serde(flatten)]
    nested: Nested,
    after: Inner,
}

const SPLICED: Spliced = Spliced {
    a: 1,
    pair: Pair { x: 2, y: 3 },
    b: 4,
};

#[test]
fn a_flattened_struct_takes_its_place_among_the_elements() {
    golden(&SPLICED, b"\x84\x01\x02\x03\x04");
}

#[test]
fn flattened_structs_nest_and_repeat() {
    golden(
        &Twice {
            spliced: SPLICED,
            pair: Pair { x: 5, y: 500 },
        },
        b"\x86\x01\x02\x03\x04\x05\x19\x01\xf4",
    );
}

#[test]
fn an_element_missing_from_the_splice_is_a_missing_field() {
    assert_eq!(
        decode::<Spliced>(b"\x83\x01\x02\x03"),
        Err(ErrorKind::MissingField)
    );
}

#[test]
fn an_element_past_the_splice_is_a_type_mismatch() {
    assert_eq!(
        decode::<Spliced>(b"\x85\x01\x02\x03\x04\x05"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_flattened_counted_struct_makes_its_parent_counted() {
    golden(
        &Counting {
            optional: Optional { x: 1, y: None },
            last: 3,
        },
        b"\x82\x01\x03",
    );
}

#[test]
fn a_flattened_counted_struct_takes_its_surplus_element() {
    golden(
        &Counting {
            optional: Optional { x: 1, y: Some(2) },
            last: 3,
        },
        b"\x83\x01\x02\x03",
    );
}

#[test]
fn a_flattened_trailing_option_last_is_truncated() {
    golden(
        &TrailingLast {
            first: 1,
            trailing: Trailing { x: 2, y: None },
        },
        b"\x82\x01\x02",
    );
}

#[test]
fn a_flattened_trailing_option_mid_array_is_null() {
    golden(
        &TrailingMid {
            trailing: Trailing { x: 2, y: None },
            last: 3,
        },
        b"\x83\x02\xf6\x03",
    );
}

#[test]
fn a_flattened_struct_keeps_its_nested_fields() {
    golden(
        &HoldsNested {
            nested: Nested {
                inner: Inner { v: 1 },
            },
            after: Inner { v: 2 },
        },
        b"\x82\xa1\x61v\x01\xa1\x61v\x02",
    );
}

#[test]
fn a_spliced_bound_counts_the_spliced_elements_under_one_head() {
    use cbor_static::MaxEncodedLen;

    assert_eq!(
        <Spliced as MaxEncodedLen>::MAX_ENCODED_LEN,
        1 + 2 + 3 + 2 + 2
    );
}
