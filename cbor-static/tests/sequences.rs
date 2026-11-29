//! `#[cbor(sequence)]`: a struct's fields as consecutive top-level items (RFC 8742), coded whole by
//! the sequence entry points or inside `Wrapped`.

use core::mem::MaybeUninit;

use cbor_static::{
    Cbor, ErrorKind, MaxEncodedLen, Nullable, RawCbor, Wrapped, decode_sequence_into,
    decode_sequence_strict_into, from_sequence, from_sequence_partial,
    from_sequence_partial_strict, to_sequence,
};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence)]
struct Info<'a> {
    label: i8,
    context: &'a [u8],
    length: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence, max_encoded_len)]
struct Bounded {
    a: u8,
    b: u16,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence)]
struct Trailing {
    first: u8,
    last: Option<u8>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence)]
struct Counted {
    first: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    middle: Option<u8>,
    last: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Pair {
    x: u8,
    y: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence)]
struct Spliced {
    a: u8,
    #[serde(flatten)]
    pair: Pair,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence)]
struct Error<'a> {
    code: i8,
    info: RawCbor<'a>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(sequence)]
struct Nulled {
    first: u8,
    last: Nullable<u8>,
}

const INFO: Info = Info {
    label: 10,
    context: b"",
    length: 32,
};

fn written<T: cbor_static::SequenceEncode>(value: &T) -> Vec<u8> {
    let mut out = [0u8; 64];
    let len = to_sequence(value, &mut out).expect("encodes");
    out[..len].to_vec()
}

#[test]
fn a_sequence_is_its_fields_with_no_head() {
    assert_eq!(written(&INFO), b"\x0a\x40\x18\x20");
}

#[test]
fn a_sequence_decodes_from_its_items() {
    assert_eq!(from_sequence::<Info>(b"\x0a\x40\x18\x20"), Ok(INFO));
}

#[test]
fn an_item_after_the_last_field_is_trailing_input() {
    assert_eq!(
        from_sequence::<Info>(b"\x0a\x40\x18\x20\x00").map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::TrailingInput, 4))
    );
}

#[test]
fn a_missing_item_is_a_missing_field() {
    assert_eq!(
        from_sequence::<Info>(b"\x0a\x40").map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}

#[test]
fn an_item_of_the_wrong_type_is_a_type_mismatch() {
    assert_eq!(
        from_sequence::<Info>(b"\x0a\x61a\x18\x20").map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::TypeMismatch, 3))
    );
}

#[test]
fn a_malformed_item_is_refused_where_it_is() {
    assert_eq!(
        from_sequence::<Info>(b"\x0a\x40\xff").map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::NotWellFormed, 3))
    );
}

#[test]
fn an_item_cut_short_is_an_unexpected_end() {
    assert_eq!(
        from_sequence::<Info>(b"\x0a\x42\x00").map_err(|e| e.kind),
        Err(ErrorKind::UnexpectedEnd)
    );
}

#[test]
fn an_empty_input_is_an_unexpected_end() {
    assert_eq!(
        from_sequence::<Trailing>(b"").map_err(|e| e.kind),
        Err(ErrorKind::UnexpectedEnd)
    );
}

#[test]
fn an_array_is_one_item_not_a_sequence() {
    assert_eq!(
        from_sequence::<Info>(b"\x83\x0a\x40\x18\x20").map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_trailing_option_ends_at_the_input_end() {
    assert_eq!(
        from_sequence::<Trailing>(b"\x01"),
        Ok(Trailing {
            first: 1,
            last: None
        })
    );
}

#[test]
fn an_absent_trailing_option_is_not_written() {
    assert_eq!(
        written(&Trailing {
            first: 1,
            last: None
        }),
        b"\x01"
    );
}

#[test]
fn a_counted_optional_item_is_present_in_three_items() {
    assert_eq!(
        from_sequence::<Counted>(b"\x01\x02\x03"),
        Ok(Counted {
            first: 1,
            middle: Some(2),
            last: 3
        })
    );
}

#[test]
fn a_counted_optional_item_is_absent_in_two_items() {
    assert_eq!(
        from_sequence::<Counted>(b"\x01\x03"),
        Ok(Counted {
            first: 1,
            middle: None,
            last: 3
        })
    );
}

#[test]
fn an_absent_counted_item_is_not_written() {
    assert_eq!(
        written(&Counted {
            first: 1,
            middle: None,
            last: 3
        }),
        b"\x01\x03"
    );
}

#[test]
fn a_flattened_array_struct_is_spliced_into_the_sequence() {
    let spliced = Spliced {
        a: 1,
        pair: Pair { x: 2, y: 3 },
    };
    assert_eq!(written(&spliced), b"\x01\x02\x03");
    assert_eq!(from_sequence::<Spliced>(b"\x01\x02\x03"), Ok(spliced));
}

#[test]
fn a_null_nullable_item_is_written() {
    assert_eq!(
        written(&Nulled {
            first: 1,
            last: Nullable(None)
        }),
        b"\x01\xf6"
    );
}

#[test]
fn a_null_nullable_item_decodes_as_none() {
    assert_eq!(
        from_sequence::<Nulled>(b"\x01\xf6"),
        Ok(Nulled {
            first: 1,
            last: Nullable(None)
        })
    );
}

#[test]
fn a_missing_nullable_item_is_a_missing_field() {
    assert_eq!(
        from_sequence::<Nulled>(b"\x01").map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}

#[test]
fn a_raw_item_takes_any_item() {
    let error = from_sequence::<Error>(b"\x01\xa1\x00\x01").expect("decodes");
    assert_eq!(error.info.as_bytes(), b"\xa1\x00\x01");
}

#[test]
fn a_partial_sequence_leaves_the_items_after_its_last_field() {
    assert_eq!(
        from_sequence_partial::<Info>(b"\x0a\x40\x18\x20\x01\x02"),
        Ok((INFO, b"\x01\x02".as_slice()))
    );
}

#[test]
fn a_strict_partial_sequence_checks_each_item() {
    assert_eq!(
        from_sequence_partial_strict::<Info>(b"\x0a\x40\x19\x00\x20")
            .map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::NotDeterministic, 5))
    );
}

#[test]
fn a_strict_sequence_takes_deterministic_items() {
    let mut slot = MaybeUninit::uninit();
    assert_eq!(
        decode_sequence_strict_into::<Info>(b"\x0a\x40\x18\x20", &mut slot).copied(),
        Ok(INFO)
    );
}

#[test]
fn a_sequence_decodes_into_a_slot() {
    let mut slot = MaybeUninit::uninit();
    assert_eq!(
        decode_sequence_into::<Info>(b"\x0a\x40\x18\x20", &mut slot).copied(),
        Ok(INFO)
    );
}

#[test]
fn a_wrapped_sequence_is_its_items_in_a_byte_string() {
    let mut out = [0u8; 16];
    let len = cbor_static::to_slice(&Wrapped(INFO), &mut out).expect("encodes");
    assert_eq!(&out[..len], b"\x44\x0a\x40\x18\x20");
}

#[test]
fn a_wrapped_sequence_reads_exactly_its_byte_string() {
    assert_eq!(
        cbor_static::from_slice::<Wrapped<Info>>(b"\x44\x0a\x40\x18\x20"),
        Ok(Wrapped(INFO))
    );
}

#[test]
fn an_item_after_a_wrapped_sequence_inside_its_byte_string_is_trailing_input() {
    assert_eq!(
        cbor_static::from_slice::<Wrapped<Info>>(b"\x45\x0a\x40\x18\x20\x00").map_err(|e| e.kind),
        Err(ErrorKind::TrailingInput)
    );
}

#[test]
fn a_wrapped_sequence_ends_its_trailing_options_at_its_byte_string() {
    assert_eq!(
        cbor_static::from_slice::<(Wrapped<Trailing>, u8)>(b"\x82\x41\x01\x07"),
        Ok((
            Wrapped(Trailing {
                first: 1,
                last: None
            }),
            7
        ))
    );
}

#[test]
fn a_sequence_bound_has_no_head() {
    assert_eq!(<Bounded as MaxEncodedLen>::MAX_ENCODED_LEN, 2 + 3);
}
