//! Positional enum variants: tuple variants of other than one field, and `#[cbor(array)]` struct
//! variants, write their fields as an array, which an `index` enum's discriminant opens.
#![forbid(unsafe_code)]

mod common;

use cbor_static::{Cbor, ErrorKind, MaxEncodedLen};
use common::lean::field;
use common::{decode, golden};
use rstest::rstest;

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array, max_encoded_len)]
struct Point {
    x: i32,
    y: bool,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(index, max_encoded_len)]
enum Command {
    Ping,
    Set(u32),
    Move(i32, i32),
    Nested(Point),
    At {
        x: i32,
        y: i32,
    },
    Pair(u8, Option<u8>),
    Empty(),
    #[cbor(array)]
    Span {
        lo: u8,
        hi: Option<u8>,
    },
    #[cbor(array)]
    Signed {
        alg: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        kid: Option<u8>,
        sig: u8,
    },
}

#[rstest]
#[case::unit(Command::Ping, b"\x00")]
#[case::newtype(Command::Set(5), b"\x82\x01\x05")]
#[case::positional(Command::Move(1, -1), b"\x83\x02\x01\x20")]
#[case::newtype_of_an_array_struct(Command::Nested(Point { x: 1, y: true }), b"\x82\x03\x82\x01\xf5")]
#[case::struct_variant(Command::At { x: 1, y: -1 }, b"\x82\x04\xa2\x61x\x01\x61y\x20")]
#[case::tuple_option_present(Command::Pair(1, Some(2)), b"\x83\x05\x01\x02")]
#[case::tuple_trailing_none_written(Command::Pair(1, None), b"\x83\x05\x01\xf6")]
#[case::no_fields(Command::Empty(), b"\x81\x06")]
#[case::array_option_present(Command::Span { lo: 1, hi: Some(2) }, b"\x83\x07\x01\x02")]
#[case::array_trailing_none_left_off(Command::Span { lo: 1, hi: None }, b"\x82\x07\x01")]
#[case::counted_present(Command::Signed { alg: 1, kid: Some(2), sig: 3 }, b"\x84\x08\x01\x02\x03")]
#[case::counted_absent_left_out(Command::Signed { alg: 1, kid: None, sig: 3 }, b"\x83\x08\x01\x03")]
fn an_index_variants_fields_follow_its_discriminant(#[case] value: Command, #[case] bytes: &[u8]) {
    golden(&value, bytes);
}

#[rstest]
#[case::indefinite(b"\x9f\x02\x01\x20\xff", Command::Move(1, -1))]
#[case::tuple_trailing_none_left_off(b"\x82\x05\x01", Command::Pair(1, None))]
#[case::indefinite_trailing_none_left_off(b"\x9f\x05\x01\xff", Command::Pair(1, None))]
#[case::indefinite_no_fields(b"\x9f\x06\xff", Command::Empty())]
#[case::array_trailing_none_null(b"\x83\x07\x01\xf6", Command::Span { lo: 1, hi: None })]
fn an_index_variant_decodes_from_each_encoding(#[case] bytes: &[u8], #[case] value: Command) {
    assert_eq!(decode::<Command>(bytes), Ok(value));
}

#[rstest]
#[case::too_few(b"\x82\x02\x01", (ErrorKind::MissingField, field(1), 3))]
#[case::only_the_discriminant(b"\x81\x02", (ErrorKind::MissingField, 0, 2))]
#[case::too_many(b"\x84\x02\x01\x20\x00", (ErrorKind::TypeMismatch, field(2), 4))]
#[case::indefinite_too_many(b"\x9f\x02\x01\x20\x00\xff", (ErrorKind::TypeMismatch, field(2), 4))]
#[case::field_of_the_wrong_type(b"\x83\x02\x01\xf5", (ErrorKind::TypeMismatch, field(1), 4))]
#[case::counted_indefinite(b"\x9f\x08\x01\x03\xff", (ErrorKind::Unsupported, field(8), 2))]
#[case::unknown_discriminant(b"\x83\x09\x01\x02", (ErrorKind::UnknownVariant, 0, 2))]
#[case::newtype_without_payload(b"\x81\x01", (ErrorKind::TypeMismatch, field(1), 2))]
fn an_index_variant_refuses_what_its_fields_refuse(
    #[case] bytes: &[u8],
    #[case] error: (ErrorKind, u16, u32),
) {
    assert_eq!(
        cbor_static::from_slice::<Command>(bytes).map_err(|e| (e.kind, e.field, e.offset)),
        Err(error)
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(max_encoded_len)]
enum External {
    Ping,
    Move(i32, i32),
    Pair(u8, Option<u8>),
    #[cbor(array)]
    Span {
        lo: u8,
        hi: Option<u8>,
    },
    Empty(),
}

#[rstest]
#[case::unit(External::Ping, b"\x64Ping")]
#[case::positional(External::Move(1, -1), b"\xa1\x64Move\x82\x01\x20")]
#[case::tuple_trailing_none_written(External::Pair(1, None), b"\xa1\x64Pair\x82\x01\xf6")]
#[case::array_trailing_none_left_off(External::Span { lo: 1, hi: None }, b"\xa1\x64Span\x81\x01")]
#[case::no_fields(External::Empty(), b"\xa1\x65Empty\x80")]
fn an_externally_tagged_variants_fields_are_its_value(
    #[case] value: External,
    #[case] bytes: &[u8],
) {
    golden(&value, bytes);
}

/// An externally tagged enum whose every variant holds a value, positional ones included, is one
/// entry of the map that flattens it.
#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
enum Choice {
    Move(u8, u8),
    #[cbor(array)]
    Span {
        lo: u8,
        hi: Option<u8>,
    },
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Envelope {
    id: u8,
    #[serde(flatten)]
    choice: Choice,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct MaybeEnvelope {
    id: u8,
    #[serde(flatten)]
    choice: Option<Choice>,
}

#[rstest]
#[case::positional(Envelope { id: 1, choice: Choice::Move(2, 3) }, b"\xa2\x62id\x01\x64Move\x82\x02\x03")]
#[case::array(Envelope { id: 1, choice: Choice::Span { lo: 2, hi: None } }, b"\xa2\x62id\x01\x64Span\x81\x02")]
fn a_flattened_external_enum_writes_its_fields_as_the_entrys_value(
    #[case] value: Envelope,
    #[case] bytes: &[u8],
) {
    golden(&value, bytes);
}

#[rstest]
#[case::present(MaybeEnvelope { id: 1, choice: Some(Choice::Move(2, 3)) }, b"\xa2\x62id\x01\x64Move\x82\x02\x03")]
#[case::absent(MaybeEnvelope { id: 1, choice: None }, b"\xa1\x62id\x01")]
fn an_optional_flattened_external_enum_is_an_entry_when_present(
    #[case] value: MaybeEnvelope,
    #[case] bytes: &[u8],
) {
    golden(&value, bytes);
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(max_encoded_len)]
enum Tagged {
    #[cbor(cbor_tag = 7)]
    Move(i32, i32),
    #[cbor(cbor_tag = 8)]
    #[cbor(array)]
    Span { lo: u8, hi: Option<u8> },
}

#[rstest]
#[case::positional(Tagged::Move(1, -1), b"\xc7\x82\x01\x20")]
#[case::array(Tagged::Span { lo: 1, hi: None }, b"\xc8\x81\x01")]
fn a_cbor_tag_variants_fields_are_its_tagged_array(#[case] value: Tagged, #[case] bytes: &[u8]) {
    golden(&value, bytes);
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(tag = "t", content = "c")]
#[cbor(max_encoded_len)]
enum Adjacent {
    Ping,
    Move(i32, i32),
}

#[rstest]
#[case::unit(Adjacent::Ping, b"\xa1\x61t\x64Ping")]
#[case::positional(Adjacent::Move(1, -1), b"\xa2\x61t\x64Move\x61c\x82\x01\x20")]
fn an_adjacently_tagged_variants_fields_are_its_content(
    #[case] value: Adjacent,
    #[case] bytes: &[u8],
) {
    common::golden_contiguous(&value, bytes);
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(max_encoded_len)]
enum Untagged {
    Missing,
    Count(u32),
    Move(i32, i32),
}

#[rstest]
#[case::unit(Untagged::Missing, b"\xf6")]
#[case::newtype(Untagged::Count(7), b"\x07")]
#[case::positional(Untagged::Move(1, -1), b"\x82\x01\x20")]
fn an_untagged_variants_fields_are_its_array(#[case] value: Untagged, #[case] bytes: &[u8]) {
    golden(&value, bytes);
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[repr(u8)]
#[cbor(index)]
enum Tabled {
    Ping,
    Move(i32, u64),
    #[cbor(array)]
    Span {
        lo: u8,
        hi: Option<u16>,
    },
    #[cbor(array)]
    Gapped {
        a: u8,
        #[serde(skip)]
        b: u32,
        c: u16,
    },
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[repr(C, u8)]
#[cbor(index)]
enum Mirrored {
    Ping,
    Move(i32, u64),
    #[cbor(array)]
    Span {
        lo: u8,
        hi: Option<u16>,
    },
    #[cbor(array)]
    Gapped {
        a: u8,
        #[serde(skip)]
        b: u32,
        c: u16,
    },
}

#[rstest]
#[case::unit(Tabled::Ping, b"\x00")]
#[case::positional(Tabled::Move(1, 2), b"\x83\x01\x01\x02")]
#[case::array(Tabled::Span { lo: 1, hi: Some(2) }, b"\x83\x02\x01\x02")]
#[case::skipped_between(Tabled::Gapped { a: 1, b: 0, c: 0x1234 }, b"\x83\x03\x01\x19\x12\x34")]
fn a_repr_u8_enum_decodes_positional_variants_in_place(
    #[case] value: Tabled,
    #[case] bytes: &[u8],
) {
    golden(&value, bytes);
}

#[rstest]
#[case::unit(Mirrored::Ping, b"\x00")]
#[case::positional(Mirrored::Move(1, 2), b"\x83\x01\x01\x02")]
#[case::array(Mirrored::Span { lo: 1, hi: None }, b"\x82\x02\x01")]
#[case::skipped_between(Mirrored::Gapped { a: 1, b: 0, c: 0x1234 }, b"\x83\x03\x01\x19\x12\x34")]
fn a_repr_c_u8_enum_decodes_positional_variants_in_place(
    #[case] value: Mirrored,
    #[case] bytes: &[u8],
) {
    golden(&value, bytes);
}

/// A key order sorts a struct variant's map, never a positional variant's fields.
#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(index, deterministic)]
enum Ordered {
    Keyed {
        zz: u8,
        a: u8,
    },
    Placed(u8, u8),
    #[cbor(array)]
    Fields {
        zz: u8,
        a: u8,
    },
}

#[rstest]
#[case::map_sorted(Ordered::Keyed { zz: 1, a: 2 }, b"\x82\x00\xa2\x61a\x02\x62zz\x01")]
#[case::tuple_in_place(Ordered::Placed(1, 2), b"\x83\x01\x01\x02")]
#[case::array_in_place(Ordered::Fields { zz: 1, a: 2 }, b"\x83\x02\x01\x02")]
fn a_key_order_leaves_positional_fields_in_place(#[case] value: Ordered, #[case] bytes: &[u8]) {
    golden(&value, bytes);
}

/// Field attributes apply to a positional variant's fields as to an `array` struct's.
#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(index)]
enum Attributed {
    Bytes(#[cbor(bytes)] [u8; 2], #[cbor(range = 1..=9)] u8),
    #[cbor(array)]
    Defaulted {
        lo: u8,
        #[serde(skip)]
        skipped: u8,
        #[serde(default)]
        hi: u8,
    },
}

#[rstest]
#[case::bytes_and_range(Attributed::Bytes([1, 2], 3), b"\x83\x00\x42\x01\x02\x03")]
#[case::skipped(Attributed::Defaulted { lo: 1, skipped: 0, hi: 2 }, b"\x83\x01\x01\x02")]
fn a_positional_fields_attributes_apply(#[case] value: Attributed, #[case] bytes: &[u8]) {
    golden(&value, bytes);
}

#[test]
fn a_positional_fields_range_refuses_a_value_outside_it() {
    assert_eq!(
        decode::<Attributed>(b"\x83\x00\x42\x01\x02\x0a"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_positional_fields_default_fills_it_when_the_array_ends_before_it() {
    assert_eq!(
        decode::<Attributed>(b"\x82\x01\x01"),
        Ok(Attributed::Defaulted {
            lo: 1,
            skipped: 0,
            hi: 0
        })
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(index, max_encoded_len)]
enum Moves {
    Move(i32, i32),
    #[cbor(array)]
    Span {
        lo: u8,
        hi: Option<u8>,
    },
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(index)]
enum Borrowed<'a> {
    Named(u8, &'a str),
}

#[test]
fn a_positional_field_borrows_from_the_input() {
    assert_eq!(
        cbor_static::from_slice::<Borrowed<'_>>(b"\x83\x00\x01\x62hi").ok(),
        Some(Borrowed::Named(1, "hi"))
    );
}

#[rstest]
#[case::index(Moves::MAX_ENCODED_LEN, 1 + 1 + 2 * 5)]
#[case::index_struct_variant(Command::MAX_ENCODED_LEN, 1 + 1 + 1 + 2 * (2 + 5))]
#[case::external(External::MAX_ENCODED_LEN, 1 + 5 + 1 + 2 * 5)]
#[case::cbor_tag(Tagged::MAX_ENCODED_LEN, 1 + 1 + 2 * 5)]
#[case::adjacent(Adjacent::MAX_ENCODED_LEN, 1 + 2 + 5 + 2 + 1 + 2 * 5)]
#[case::untagged(Untagged::MAX_ENCODED_LEN, 1 + 2 * 5)]
fn a_positional_variants_longest_encoding_is_bounded(#[case] bound: usize, #[case] longest: usize) {
    assert_eq!(bound, longest);
}
