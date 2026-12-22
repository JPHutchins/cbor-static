//! `Nullable<T>`, CDDL's `T / nil` where the value is always written: null for `None`, never
//! omitted, and required on decode.

mod common;

use cbor_static::{Cbor, ErrorKind, Nullable};
use common::{decode, encode, golden};

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Last {
    first: u8,
    last: Nullable<u8>,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct LastOption {
    first: u8,
    last: Option<u8>,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Keyed {
    value: Nullable<u8>,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Inner {
    a: u8,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Holder {
    inner: Nullable<Inner>,
}

#[test]
fn a_nullable_value_is_its_value() {
    golden(&Nullable(Some(5u8)), b"\x05");
}

#[test]
fn no_nullable_value_is_null() {
    golden(&Nullable::<u8>(None), b"\xf6");
}

#[test]
fn a_last_nullable_element_keeps_its_null() {
    golden(
        &Last {
            first: 1,
            last: Nullable(None),
        },
        b"\x82\x01\xf6",
    );
}

#[test]
fn a_last_option_element_is_truncated() {
    assert_eq!(
        encode(&LastOption {
            first: 1,
            last: None
        }),
        b"\x81\x01"
    );
}

#[test]
fn a_missing_nullable_element_is_a_missing_field() {
    assert_eq!(decode::<Last>(b"\x81\x01"), Err(ErrorKind::MissingField));
}

#[test]
fn a_null_nullable_map_value_is_written() {
    golden(
        &Keyed {
            value: Nullable(None),
        },
        b"\xa1\x65value\xf6",
    );
}

#[test]
fn a_missing_nullable_map_value_is_a_missing_field() {
    assert_eq!(decode::<Keyed>(b"\xa0"), Err(ErrorKind::MissingField));
}

#[test]
fn a_nested_nullable_value_is_its_value() {
    golden(
        &Holder {
            inner: Nullable(Some(Inner { a: 2 })),
        },
        b"\x81\xa1\x61a\x02",
    );
}

#[test]
fn no_nested_nullable_value_is_null() {
    golden(
        &Holder {
            inner: Nullable(None),
        },
        b"\x81\xf6",
    );
}

#[test]
fn a_missing_nested_nullable_element_is_a_missing_field() {
    assert_eq!(decode::<Holder>(b"\x80"), Err(ErrorKind::MissingField));
}

#[test]
fn a_nested_nullable_value_of_the_wrong_type_is_a_type_mismatch() {
    assert_eq!(decode::<Holder>(b"\x81\x01"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn nullable_bytes_encode_as_a_byte_string() {
    assert_eq!(encode(&Nullable(Some(b"\x00".as_slice()))), b"\x41\x00");
}

#[test]
fn nullable_bytes_decode_from_a_byte_string() {
    assert_eq!(
        decode::<Nullable<&[u8]>>(b"\x41\x00"),
        Ok(Nullable(Some(b"\x00".as_slice())))
    );
}

#[test]
fn no_nullable_bytes_encode_as_null() {
    assert_eq!(encode(&Nullable::<&[u8]>(None)), b"\xf6");
}

#[test]
fn no_nullable_bytes_decode_from_null() {
    assert_eq!(decode::<Nullable<&[u8]>>(b"\xf6"), Ok(Nullable(None)));
}

#[test]
fn a_nullable_value_is_checked_under_strict() {
    use common::decode_strict;

    assert_eq!(
        decode_strict::<Nullable<u8>>(b"\x18\x01"),
        Err(ErrorKind::NotDeterministic)
    );
}

#[test]
fn a_nullable_value_converts_into_its_option() {
    assert_eq!(Option::from(Nullable(Some(3u8))), Some(3));
}

#[test]
fn an_option_converts_into_a_nullable_value() {
    assert_eq!(Nullable::from(None::<u8>), Nullable(None));
}

#[test]
fn the_default_nullable_value_is_null() {
    assert_eq!(Nullable::<u8>::default(), Nullable(None));
}

#[test]
fn a_nullable_encoding_is_at_most_its_option_encoding() {
    use cbor_static::MaxEncodedLen;

    assert_eq!(
        <Nullable<u32> as MaxEncodedLen>::MAX_ENCODED_LEN,
        <Option<u32> as MaxEncodedLen>::MAX_ENCODED_LEN
    );
}
