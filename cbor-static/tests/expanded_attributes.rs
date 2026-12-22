#![forbid(unsafe_code)]
//! Attribute values that a macro passes as an `expr`, which reach the derive in an invisible group.

mod common;

use cbor_static::Cbor;
use common::encode;

macro_rules! ranged {
    ($name:ident, $range:expr) => {
        #[derive(Cbor, Debug, PartialEq)]
        struct $name {
            #[cbor(range = $range)]
            level: u8,
        }
    };
}

macro_rules! keyed {
    ($name:ident, $key:expr) => {
        #[derive(Cbor, Debug, PartialEq)]
        struct $name {
            #[cbor(key = $key)]
            level: u8,
        }
    };
}

ranged!(Ranged, 1..=5);
keyed!(Unsigned, 4);
keyed!(Negative, -4);
keyed!(Named, "volts");

#[derive(Cbor)]
struct Parenthesized {
    #[cbor(key = (4))]
    level: u8,
}

#[test]
fn a_range_passed_through_a_macro_bounds_its_field() {
    use cbor_static::ErrorKind;

    assert_eq!(encode(&Ranged { level: 5 }), b"\xa1\x65level\x05");
    assert_eq!(
        cbor_static::from_slice::<Ranged>(b"\xa1\x65level\x06").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn an_integer_key_passed_through_a_macro_keys_its_field() {
    assert_eq!(encode(&Unsigned { level: 1 }), b"\xa1\x04\x01");
}

#[test]
fn a_negative_key_passed_through_a_macro_keys_its_field() {
    assert_eq!(encode(&Negative { level: 1 }), b"\xa1\x23\x01");
}

#[test]
fn a_string_key_passed_through_a_macro_keys_its_field() {
    assert_eq!(encode(&Named { level: 1 }), b"\xa1\x65volts\x01");
}

#[test]
fn a_parenthesized_key_keys_its_field() {
    assert_eq!(encode(&Parenthesized { level: 1 }), b"\xa1\x04\x01");
}
