//! Array-form structs whose `skip_serializing_if` options are omitted when absent: the element
//! count says how many of them are present, the first in declaration order.

mod common;

use cbor_static::{Cbor, Encode, ErrorKind};
use common::{decode, golden};

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Signed {
    context: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    sign: Option<u8>,
    aad: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    tail: Option<u8>,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Mixed {
    #[serde(skip_serializing_if = "Option::is_none")]
    omitted: Option<u8>,
    nulled: Option<u8>,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Plain {
    first: Option<u8>,
    last: u8,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Inner {
    a: u8,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Nested {
    #[serde(skip_serializing_if = "Option::is_none")]
    inner: Option<Inner>,
    last: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Skipping {
    a: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<u8>,
    #[serde(skip)]
    cached: u8,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Outer<T> {
    a: T,
    b: u8,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(index)]
#[repr(u8)]
enum Message {
    #[cbor(array)]
    Signed {
        context: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        sign: Option<u8>,
        aad: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        tail: Option<u8>,
    } = 1,
}

const REFUSED_MESSAGE: Message = Message::Signed {
    context: 1,
    sign: None,
    aad: 3,
    tail: Some(4),
};

const fn signed(sign: Option<u8>, tail: Option<u8>) -> Signed {
    Signed {
        context: 1,
        sign,
        aad: 3,
        tail,
    }
}

#[test]
fn absent_omissible_fields_are_not_written() {
    golden(&signed(None, None), b"\x82\x01\x03");
}

#[test]
fn one_omissible_field_present_is_the_one_surplus_element() {
    golden(&signed(Some(2), None), b"\x83\x01\x02\x03");
}

#[test]
fn both_omissible_fields_present_are_two_surplus_elements() {
    golden(&signed(Some(2), Some(4)), b"\x84\x01\x02\x03\x04");
}

#[test]
fn one_surplus_element_fills_the_first_omissible_field() {
    assert_eq!(
        decode::<Signed>(b"\x83\x01\x02\x03"),
        Ok(signed(Some(2), None))
    );
}

#[test]
fn a_later_omissible_field_present_after_an_absent_one_is_out_of_range() {
    assert_eq!(
        cbor_static::to_slice(&signed(None, Some(4)), &mut [0u8; 8]).map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `value` is refused after the bytes of `before`, and by each later resume, which writes nothing.
fn refused_again<T: Encode>(value: &T, before: &[u8]) {
    use cbor_static::Encoder;

    let mut encoder = Encoder::new(value);
    let mut resumed = || {
        let mut out = [0xaa; 16];
        (encoder.resume(&mut out), out)
    };
    let (first, out) = resumed();
    assert_eq!(
        first.map_err(|e| (e.kind, usize::try_from(e.offset))),
        Err((ErrorKind::OutOfRange, Ok(before.len())))
    );
    assert_eq!(
        out.split_at(before.len()),
        (before, [0xaa; 16].split_at(before.len()).1)
    );
    assert_eq!([resumed(), resumed()], [(first, [0xaa; 16]); 2]);
}

#[test]
fn a_refused_counted_struct_is_refused_again() {
    refused_again(&signed(None, Some(4)), b"");
}

#[test]
fn a_refused_counted_struct_in_a_map_is_refused_again() {
    refused_again(
        &Outer {
            a: signed(None, Some(4)),
            b: 7,
        },
        b"\xa2\x61a",
    );
}

#[test]
fn a_refused_counted_struct_as_an_indexed_variant_is_refused_again() {
    refused_again(&REFUSED_MESSAGE, b"");
}

#[test]
fn a_refused_counted_struct_as_an_indexed_variant_in_a_map_is_refused_again() {
    refused_again(
        &Outer {
            a: REFUSED_MESSAGE,
            b: 7,
        },
        b"\xa2\x61a",
    );
}

#[test]
fn one_surplus_element_is_read_into_the_first_omissible_field() {
    assert_eq!(
        decode::<Signed>(b"\x83\x01\x03\x04"),
        Ok(Signed {
            context: 1,
            sign: Some(3),
            aad: 4,
            tail: None,
        })
    );
}

#[test]
fn fewer_elements_than_the_fields_always_present_are_a_missing_field() {
    assert_eq!(decode::<Signed>(b"\x81\x01"), Err(ErrorKind::MissingField));
}

#[test]
fn more_elements_than_every_field_are_a_type_mismatch() {
    assert_eq!(
        decode::<Signed>(b"\x85\x01\x02\x03\x04\x05"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn an_indefinite_counted_array_is_unsupported() {
    assert_eq!(
        decode::<Signed>(b"\x9f\x01\x03\xff"),
        Err(ErrorKind::Unsupported)
    );
}

#[test]
fn a_plain_option_beside_an_omissible_one_is_written_as_null() {
    golden(
        &Mixed {
            omitted: None,
            nulled: None,
        },
        b"\x81\xf6",
    );
}

#[test]
fn a_plain_option_beside_an_omissible_one_takes_its_element() {
    golden(
        &Mixed {
            omitted: Some(1),
            nulled: None,
        },
        b"\x82\x01\xf6",
    );
}

#[test]
fn a_struct_without_omissible_fields_writes_a_null_mid_array() {
    golden(
        &Plain {
            first: None,
            last: 2,
        },
        b"\x82\xf6\x02",
    );
}

#[test]
fn a_nested_omissible_field_present_is_counted() {
    golden(
        &Nested {
            inner: Some(Inner { a: 7 }),
            last: 2,
        },
        b"\x82\xa1\x61a\x07\x02",
    );
}

#[test]
fn a_nested_omissible_field_absent_is_not_written() {
    golden(
        &Nested {
            inner: None,
            last: 2,
        },
        b"\x81\x02",
    );
}

#[test]
fn a_surplus_element_past_the_omissible_fields_is_refused_by_a_skipped_field() {
    assert_eq!(
        decode::<Skipping>(b"\x83\x01\x02\x03"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_skipped_field_of_a_counted_struct_is_never_written() {
    golden(
        &Skipping {
            a: 1,
            b: Some(2),
            cached: 0,
        },
        b"\x82\x01\x02",
    );
}

#[test]
fn a_counted_array_is_checked_under_strict() {
    use common::decode_strict;

    assert_eq!(
        decode_strict::<Signed>(b"\x82\x01\x18\x03"),
        Err(ErrorKind::NotDeterministic)
    );
}
