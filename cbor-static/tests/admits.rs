//! `#[cbor(range = ..)]` and `#[cbor(literal = ..)]`: a value outside them is `OutOfRange` both ways,
//! on every field form and type they take.

mod common;

use std::fmt::Debug;

use cbor_static::{Cbor, Decode, Encode, ErrorKind, Int};
use common::{decode, encode, golden};

/// `value` encodes to exactly `bytes`, which decode to it: a borrowing type's `golden`.
fn written<'de, T: Encode + Decode<'de> + Copy + PartialEq + Debug>(value: T, bytes: &'de [u8]) {
    assert_eq!(encode(&value), bytes, "encode");
    assert_eq!(decode::<T>(bytes), Ok(value), "decode");
}

/// The error encoding `value` stops with.
fn refused<T: Encode>(value: &T) -> Result<usize, ErrorKind> {
    cbor_static::to_slice(value, &mut [0u8; 64]).map_err(|e| e.kind)
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Identifier {
    #[cbor(range = -24..=23)]
    id: i64,
}

#[test]
fn a_range_admits_its_lowest_value() {
    golden(&Identifier { id: -24 }, b"\x81\x37");
}

#[test]
fn a_range_admits_its_highest_value() {
    golden(&Identifier { id: 23 }, b"\x81\x17");
}

#[test]
fn a_range_refuses_to_decode_a_value_past_its_end() {
    assert_eq!(
        decode::<Identifier>(b"\x81\x18\x18"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_range_refuses_to_decode_a_value_before_its_start() {
    assert_eq!(
        decode::<Identifier>(b"\x81\x38\x18"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_range_refuses_to_encode_a_value_outside_it() {
    assert_eq!(refused(&Identifier { id: 24 }), Err(ErrorKind::OutOfRange));
}

#[test]
fn a_range_leaves_a_mismatched_type_a_type_mismatch() {
    assert_eq!(
        decode::<Identifier>(b"\x81\x40"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct HalfOpen {
    #[cbor(range = 0..10)]
    digit: u8,
}

#[test]
fn an_exclusive_range_refuses_its_end() {
    assert_eq!(decode::<HalfOpen>(b"\x81\x0a"), Err(ErrorKind::OutOfRange));
}

#[test]
fn an_exclusive_range_admits_the_value_before_its_end() {
    golden(&HalfOpen { digit: 9 }, b"\x81\x09");
}

const LAST_BOOT_MODE: u32 = 255;

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Reset {
    #[cbor(range = 0..=LAST_BOOT_MODE)]
    boot_mode: Option<u32>,
}

#[test]
fn a_range_admits_none() {
    golden(&Reset { boot_mode: None }, b"\xa1\x69boot_mode\xf6");
}

#[test]
fn a_range_admits_some_value_in_it() {
    golden(
        &Reset {
            boot_mode: Some(255),
        },
        b"\xa1\x69boot_mode\x18\xff",
    );
}

#[test]
fn a_range_refuses_to_decode_some_value_outside_it() {
    assert_eq!(
        decode::<Reset>(b"\xa1\x69boot_mode\x19\x01\x00"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_range_refuses_to_encode_some_value_outside_it() {
    assert_eq!(
        refused(&Reset {
            boot_mode: Some(256)
        }),
        Err(ErrorKind::OutOfRange)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Small(#[cbor(range = -24..=23)] i64);

#[test]
fn a_newtype_admits_a_value_in_its_range() {
    assert_eq!(decode::<Small>(b"\x17"), Ok(Small(23)));
}

#[test]
fn a_newtype_refuses_a_value_outside_its_range() {
    assert_eq!(decode::<Small>(b"\x18\x18"), Err(ErrorKind::OutOfRange));
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[serde(untagged)]
enum ConnectionId<'a> {
    Int(#[cbor(range = -24..=23)] i64),
    Bytes(&'a [u8]),
}

#[test]
fn a_newtype_variant_admits_a_value_in_its_range() {
    assert_eq!(decode::<ConnectionId>(b"\x2d"), Ok(ConnectionId::Int(-14)));
}

#[test]
fn a_newtype_variant_refuses_a_value_outside_its_range() {
    assert_eq!(
        decode::<ConnectionId>(b"\x18\x18"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_ranged_variant_leaves_the_other_alternatives_alone() {
    assert_eq!(
        decode::<ConnectionId>(b"\x41\x18"),
        Ok(ConnectionId::Bytes(b"\x18"))
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Negative(#[cbor(range = Int::Negative(u64::MAX)..=Int::new(-1))] Int);

#[test]
fn an_int_range_admits_the_smallest_int() {
    golden(
        &Negative(Int::Negative(u64::MAX)),
        b"\x3b\xff\xff\xff\xff\xff\xff\xff\xff",
    );
}

#[test]
fn an_int_range_refuses_a_value_outside_it() {
    assert_eq!(decode::<Negative>(b"\x00"), Err(ErrorKind::OutOfRange));
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Request<'a> {
    #[cbor(literal = "mode")]
    query: &'a str,
}

#[test]
fn a_text_literal_admits_its_value() {
    written(Request { query: "mode" }, b"\xa1\x65query\x64mode");
}

#[test]
fn a_text_literal_refuses_to_decode_another_value() {
    assert_eq!(
        decode::<Request>(b"\xa1\x65query\x63all"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_text_literal_refuses_to_encode_another_value() {
    assert_eq!(
        refused(&Request { query: "all" }),
        Err(ErrorKind::OutOfRange)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Optional<'a> {
    #[cbor(literal = "mode")]
    query: Option<&'a str>,
    #[cbor(literal = b"\x01\x02")]
    tag: Option<&'a [u8]>,
}

#[test]
fn an_optional_text_literal_admits_none() {
    written(
        Optional {
            query: None,
            tag: None,
        },
        b"\xa2\x65query\xf6\x63tag\xf6",
    );
}

#[test]
fn an_optional_text_literal_refuses_some_other_value() {
    assert_eq!(
        decode::<Optional>(b"\xa1\x65query\x63all"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn an_optional_bytes_literal_admits_its_value() {
    written(
        Optional {
            query: Some("mode"),
            tag: Some(b"\x01\x02"),
        },
        b"\xa2\x65query\x64mode\x63tag\x42\x01\x02",
    );
}

#[test]
fn an_optional_bytes_literal_refuses_to_encode_another_value() {
    assert_eq!(
        refused(&Optional {
            query: None,
            tag: Some(b"\x01")
        }),
        Err(ErrorKind::OutOfRange)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Downgrade {
    #[cbor(rename = "no-downgrade", literal = true)]
    no_downgrade: Option<bool>,
}

#[test]
fn a_bool_literal_admits_its_value() {
    golden(
        &Downgrade {
            no_downgrade: Some(true),
        },
        b"\xa1\x6cno-downgrade\xf5",
    );
}

#[test]
fn a_bool_literal_refuses_the_other() {
    assert_eq!(
        decode::<Downgrade>(b"\xa1\x6cno-downgrade\xf4"),
        Err(ErrorKind::OutOfRange)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(max_encoded_len)]
struct Version {
    #[cbor(literal = 1)]
    version: u8,
}

#[test]
fn a_literal_leaves_the_maximum_encoded_length_the_types() {
    use cbor_static::MaxEncodedLen;

    assert_eq!(Version::MAX_ENCODED_LEN, 11);
}

#[test]
fn an_admitted_field_encodes_as_its_type() {
    assert_eq!(encode(&Version { version: 1 }), b"\xa1\x67version\x01");
}

const ON: bool = true;
const OFF: bool = false;

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Either {
    #[cbor(literal = OFF || ON)]
    flag: bool,
}

/// The literal is one expression: `OFF || ON` is `true`, not `(flag == OFF) || ON`.
#[test]
fn a_literal_expression_is_compared_whole() {
    assert_eq!(decode::<Either>(b"\x81\xf4"), Err(ErrorKind::OutOfRange));
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Parenthesised {
    #[cbor(range = (0..=5))]
    level: u8,
}

#[test]
fn a_parenthesised_range_admits_its_end() {
    assert_eq!(
        decode::<Parenthesised>(b"\x81\x05"),
        Ok(Parenthesised { level: 5 })
    );
}

#[test]
fn a_parenthesised_range_refuses_past_its_end() {
    assert_eq!(
        decode::<Parenthesised>(b"\x81\x06"),
        Err(ErrorKind::OutOfRange)
    );
}
