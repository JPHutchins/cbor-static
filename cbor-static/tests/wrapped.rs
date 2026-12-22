//! `Wrapped<T>`, a value in a byte string with no tag (`bstr .cbor T`): `Embedded`'s encoding and
//! decoding, without tag 24.

mod common;

use cbor_static::{Cbor, ErrorKind, Wrapped};
use common::{decode, decode_strict, golden_contiguous};

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Claims {
    sub: u8,
    admin: bool,
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Signed {
    payload: Wrapped<Claims>,
    #[cbor(bytes)]
    signature: [u8; 2],
}

#[test]
fn a_wrapped_value_is_its_encoding_in_a_byte_string() {
    golden_contiguous(
        &Wrapped(Claims {
            sub: 7,
            admin: false,
        }),
        b"\x4d\xa2\x63sub\x07\x65admin\xf4",
    );
}

#[test]
fn a_wrapped_field_is_its_byte_string() {
    golden_contiguous(
        &Signed {
            payload: Wrapped(Claims {
                sub: 1,
                admin: true,
            }),
            signature: [1, 2],
        },
        b"\xa2\x67payload\x4d\xa2\x63sub\x01\x65admin\xf5\x69signature\x42\x01\x02",
    );
}

#[test]
fn wrapped_values_nest() {
    golden_contiguous(&Wrapped(Wrapped(500u16)), b"\x44\x43\x19\x01\xf4");
}

#[test]
fn a_wrapped_value_nests_inside_an_embedded_one() {
    use cbor_static::Embedded;

    golden_contiguous(&Embedded(Wrapped(1u8)), b"\xd8\x18\x42\x41\x01");
}

#[test]
fn some_wrapped_value_is_its_byte_string() {
    golden_contiguous(&Some(Wrapped('a')), b"\x42\x61a");
}

#[test]
fn no_wrapped_value_is_null() {
    golden_contiguous(&None::<Wrapped<u8>>, b"\xf6");
}

#[test]
fn bytes_after_the_wrapped_item_are_trailing_input() {
    assert_eq!(
        decode::<Wrapped<u8>>(b"\x42\x01\x02"),
        Err(ErrorKind::TrailingInput)
    );
}

#[test]
fn a_wrapped_item_cut_short_is_an_unexpected_end() {
    assert_eq!(
        decode::<Wrapped<(u8, u8)>>(b"\x42\x82\x01"),
        Err(ErrorKind::UnexpectedEnd)
    );
}

#[test]
fn an_empty_byte_string_wraps_no_item() {
    assert_eq!(
        decode::<Wrapped<u8>>(b"\x40"),
        Err(ErrorKind::UnexpectedEnd)
    );
}

#[test]
fn tag_24_is_not_a_wrapped_value() {
    assert_eq!(
        decode::<Wrapped<u8>>(b"\xd8\x18\x41\x01"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_text_string_is_not_a_wrapped_value() {
    assert_eq!(
        decode::<Wrapped<u8>>(b"\x61\x01"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn an_indefinite_byte_string_is_refused() {
    assert_eq!(
        decode::<Wrapped<u8>>(b"\x5f\x41\x01\xff"),
        Err(ErrorKind::IndefiniteString)
    );
}

#[test]
fn strict_reads_a_preferred_wrapped_value() {
    assert_eq!(decode_strict::<Wrapped<u8>>(b"\x41\x01"), Ok(Wrapped(1)));
}

const WIDE: &[u8] = b"\x42\x18\x01";
const UNKNOWN: &[u8] = b"\x50\xa3\x63sub\x07\x65admin\xf4\x61z\x00";

#[test]
fn the_default_profile_reads_a_wide_head_inside_the_byte_string() {
    assert_eq!(decode::<Wrapped<u8>>(WIDE), Ok(Wrapped(1)));
}

#[test]
fn strict_refuses_a_wide_head_inside_the_byte_string() {
    assert_eq!(
        decode_strict::<Wrapped<u8>>(WIDE),
        Err(ErrorKind::NotDeterministic)
    );
}

#[test]
fn the_default_profile_skips_an_unknown_field_inside_the_byte_string() {
    assert_eq!(
        decode::<Wrapped<Claims>>(UNKNOWN),
        Ok(Wrapped(Claims {
            sub: 7,
            admin: false
        }))
    );
}

#[test]
fn strict_refuses_an_unknown_field_inside_the_byte_string() {
    assert_eq!(
        decode_strict::<Wrapped<Claims>>(UNKNOWN),
        Err(ErrorKind::UnknownField)
    );
}

#[test]
fn strict_refuses_a_wide_head_on_the_byte_string_itself() {
    assert_eq!(
        decode_strict::<Wrapped<u8>>(b"\x58\x01\x01"),
        Err(ErrorKind::NotDeterministic)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(deterministic)]
struct Root {
    value: Wrapped<f64>,
}

/// The value is counted under the root's deterministic encoding, which writes a NaN's payload
/// away, so the byte string's head holds the length actually written.
#[test]
fn a_wrapped_value_is_counted_as_its_root_writes_it() {
    use common::encode;

    assert_eq!(
        encode(&Root {
            value: Wrapped(f64::from_bits(0x7ff8_0000_0000_0001))
        }),
        b"\xa1\x65value\x43\xf9\x7e\x00"
    );
}

#[derive(cbor_static::Encode)]
struct Name<'a> {
    #[cbor(max_len = 2)]
    name: &'a str,
}

#[test]
fn a_wrapped_value_that_fails_to_count_stops_the_encoder() {
    use cbor_static::Encoder;

    let wrapped = Wrapped(Name { name: "abc" });
    let mut encoder = Encoder::new(&wrapped);
    for _ in 0..2 {
        let mut out = [0u8; 16];
        assert_eq!(
            encoder.resume(&mut out).map_err(|e| (e.kind, e.offset)),
            Err((ErrorKind::LimitExceeded, 0))
        );
        assert_eq!(out, [0; 16]);
    }
}

#[test]
fn a_wrapped_value_takes_contiguous_input_and_no_frame_to_decode() {
    use cbor_static::Decode;

    const { assert!(<Wrapped<u8> as Decode>::CONTIGUOUS) };
    const { assert!(<Wrapped<Claims> as Decode>::MAX_DEPTH == 0) };
    const { assert!(<Wrapped<Claims> as cbor_static::Encode>::MAX_DEPTH == 2) };
}

#[test]
fn a_wrapped_value_may_borrow_from_the_input() {
    use std::mem::MaybeUninit;

    let input = b"\x44\x63abc";
    let mut slot = MaybeUninit::uninit();
    let text = cbor_static::decode_into::<Wrapped<&str>>(input, &mut slot).expect("decodes");
    assert_eq!(text.0, "abc");
    assert!(input.as_ptr_range().contains(&text.0.as_ptr()));
}

/// Wrapped is dispatched by its byte-string head alone, so an untagged choice can hold it beside
/// any non-bytes alternative (`bstr .cbor T / nil`, as a COSE payload).
#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[serde(untagged)]
enum Payload {
    Nil(()),
    Claims(Wrapped<u8>),
}

#[test]
fn an_untagged_choice_reads_null_beside_a_wrapped_value() {
    assert_eq!(decode::<Payload>(b"\xf6"), Ok(Payload::Nil(())));
}

#[test]
fn an_untagged_choice_reads_a_wrapped_value_beside_null() {
    assert_eq!(
        decode::<Payload>(b"\x41\x07"),
        Ok(Payload::Claims(Wrapped(7)))
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Headers {
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")]
    alg: Option<i8>,
}

#[test]
fn a_wrapped_none_is_an_empty_byte_string() {
    golden_contiguous(&Wrapped(None::<Headers>), b"\x40");
}

#[test]
fn a_wrapped_some_is_its_value_in_the_byte_string() {
    golden_contiguous(
        &Wrapped(Some(Headers { alg: Some(-7) })),
        b"\x43\xa1\x01\x26",
    );
}

#[test]
fn a_wrapped_some_of_an_empty_map_is_not_none() {
    golden_contiguous(&Wrapped(Some(Headers { alg: None })), b"\x41\xa0");
}

#[test]
fn a_wrapped_null_is_not_none() {
    assert_eq!(
        decode::<Wrapped<Option<Headers>>>(b"\x41\xf6"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_wrapped_nullable_keeps_its_null() {
    golden_contiguous(
        &Wrapped(cbor_static::Nullable(None::<Headers>)),
        b"\x41\xf6",
    );
}

#[test]
fn a_wrapped_option_takes_trailing_input_as_the_value_does() {
    assert_eq!(
        decode::<Wrapped<Option<u8>>>(b"\x42\x01\x02"),
        Err(ErrorKind::TrailingInput)
    );
}
