//! The two rules the feature `lean-errors` relaxes, at each kind of site, pinned in the default
//! build and the lean one alike: the error each build gives, the same through the slice calls as
//! through the streaming ones.

#![forbid(unsafe_code)]

mod common;

use cbor_static::{Cbor, Decode, ErrorKind, RawCbor, Simple, Tagged, Verbatim};
use common::lean::{break_where, field};
use rstest::rstest;

type Refused = (ErrorKind, u16, u32);

type Decoding = fn(&'static [u8]) -> Refused;

/// How `input` is refused as `T`, the same through `from_slice` as through `decode_into`.
fn refused<T: Decode<'static>>(input: &'static [u8]) -> Refused {
    use core::mem::MaybeUninit;

    let mut slot = MaybeUninit::<T>::uninit();
    let streamed = cbor_static::decode_into(input, &mut slot)
        .map(|_| ())
        .unwrap_err();
    let sliced = cbor_static::from_slice::<T>(input).map(|_| ()).unwrap_err();
    assert_eq!(sliced, streamed);
    (sliced.kind, sliced.field, sliced.offset)
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Reading {
    id: u8,
    ok: bool,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Outer {
    id: u8,
    reading: Reading,
}

#[derive(Cbor, Debug)]
struct Keyed {
    #[cbor(key = 1)]
    id: u8,
    #[cbor(key = 2)]
    ok: bool,
}

#[derive(Cbor, Debug)]
#[cbor(deny_unknown_fields)]
struct KeyedDeny {
    #[cbor(key = 1)]
    id: u8,
}

#[derive(Cbor, Debug)]
struct Named {
    a: u8,
}

#[derive(Cbor, Debug)]
#[cbor(deny_unknown_fields)]
struct NamedDeny {
    a: u8,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Raw<'a> {
    raw: RawCbor<'a>,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Kept<'a> {
    kept: Verbatim<'a, u8>,
}

#[derive(Cbor, Debug)]
#[cbor(index)]
enum Index {
    A,
    B(bool),
}

#[derive(Cbor, Debug)]
enum External {
    A,
    B(u8),
}

#[derive(Cbor, Debug)]
#[cbor(untagged)]
enum Untagged {
    Number(u8),
    Flag(bool),
}

#[derive(Cbor, Debug)]
#[serde(tag = "t")]
enum Internal {
    B { y: u8 },
}

#[derive(Cbor, Debug)]
#[serde(tag = "t", content = "c")]
enum Adjacent {
    B(u8),
}

/// Reads one token, whatever it is, and writes one, or refuses as `OutOfRange` a value past 7.
mod any_token {
    use cbor_static::{Error, TokenWriter, Tokens};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a `with` module's `encode` takes its value by reference"
    )]
    pub fn encode(value: &u8, writer: &mut TokenWriter<'_>) -> Result<(), Error> {
        use super::ErrorKind;
        use cbor_static::Token;

        if *value > 7 {
            return Err(ErrorKind::OutOfRange.into());
        }
        writer.write(Token::Unsigned((*value).into())).map(|_| ())
    }

    pub fn decode(tokens: &mut Tokens<'_>) -> Result<u8, Error> {
        tokens.next().map_or(Ok(0), |token| token.map(|_| 1))
    }
}

#[derive(Cbor, Debug)]
struct WithModule {
    id: u8,
    #[cbor(with = any_token)]
    how: u8,
}

#[rstest]
#[case::a_field_of_the_wrong_type(refused::<Reading>, b"\x82\x01\x01", (ErrorKind::TypeMismatch, 1, 3))]
#[case::a_missing_field(refused::<Reading>, b"\x81\x01", (ErrorKind::MissingField, 1, 2))]
#[case::a_nested_structs_field(refused::<Outer>, b"\x82\x00\x82\x01\x01", (ErrorKind::TypeMismatch, 1, 5))]
#[case::an_option_of_a_framed_kind(refused::<Option<&str>>, b"\x41\x00", (ErrorKind::TypeMismatch, 1, 2))]
#[case::a_variants_payload(refused::<Index>, b"\x82\x01\x01", (ErrorKind::TypeMismatch, 1, 3))]
#[case::a_map_entry(refused::<Keyed>, b"\xa1\x02\x01", (ErrorKind::TypeMismatch, 1, 3))]
fn a_decode_error_names_its_field_but_under_lean_errors(
    #[case] refused: Decoding,
    #[case] input: &'static [u8],
    #[case] (kind, index, offset): Refused,
) {
    assert_eq!(refused(input), (kind, field(index), offset));
}

#[test]
fn an_encode_error_names_its_field_but_under_lean_errors() {
    use cbor_static::Encoder;

    let value = WithModule { id: 1, how: 8 };
    let streamed = Encoder::new(&value).resume(&mut [0; 16]).unwrap_err();
    assert_eq!(cbor_static::to_slice(&value, &mut [0; 16]), Err(streamed));
    assert_eq!(
        (streamed.kind, streamed.field, streamed.offset),
        (ErrorKind::OutOfRange, field(1), 9)
    );
}

#[rstest]
#[case::a_scalar(refused::<u32>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_bool(refused::<bool>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::the_unit(refused::<()>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_float(refused::<f64>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_simple_value(refused::<Simple>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_borrowed_string(refused::<&str>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::an_option(refused::<Option<u8>>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::an_array_struct(refused::<Reading>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::an_array_structs_field(refused::<Reading>, b"\x81\xff", (ErrorKind::TypeMismatch, 0, 2))]
#[case::a_map_structs_value(refused::<Named>, b"\xa1\x61a\xff", (ErrorKind::TypeMismatch, 0, 4))]
#[case::an_indefinite_map_structs_value(refused::<Named>, b"\xbf\x61a\xff\xff", (ErrorKind::TypeMismatch, 0, 4))]
#[case::an_integer_keyed_value(refused::<Keyed>, b"\xa1\x01\xff", (ErrorKind::TypeMismatch, 0, 3))]
#[case::an_index_enums_discriminant(refused::<Index>, b"\x82\xff\x00", (ErrorKind::TypeMismatch, 0, 2))]
#[case::an_index_enums_payload(refused::<Index>, b"\x82\x01\xff", (ErrorKind::TypeMismatch, 1, 3))]
#[case::an_external_enums_key(refused::<External>, b"\xa1\xff\x00", (ErrorKind::TypeMismatch, 0, 2))]
#[case::an_external_enums_payload(refused::<External>, b"\xa1\x61B\xff", (ErrorKind::TypeMismatch, 1, 4))]
#[case::an_untagged_enum(refused::<Untagged>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_tags_content(refused::<Tagged<1, u8>>, b"\xc1\xff", (ErrorKind::TypeMismatch, 0, 2))]
#[case::an_arrays_element(refused::<[u8; 2]>, b"\x82\x00\xff", (ErrorKind::TypeMismatch, 1, 3))]
#[case::a_tuples_element(refused::<(u8, u8)>, b"\x82\x00\xff", (ErrorKind::TypeMismatch, 1, 3))]
#[case::a_key_under_deny_unknown_fields(refused::<KeyedDeny>, b"\xa1\xff\x00", (ErrorKind::UnknownField, 0, 2))]
#[case::a_text_key_under_deny_unknown_fields(refused::<NamedDeny>, b"\xa1\xff\x00", (ErrorKind::UnknownField, 0, 2))]
#[case::a_key_skipped_unless_known(refused::<Keyed>, b"\xa1\xff\x00", (ErrorKind::NotWellFormed, 0, 2))]
#[case::a_text_key_skipped_unless_known(refused::<Named>, b"\xa1\xff\x00", (ErrorKind::NotWellFormed, 0, 2))]
#[case::a_raw_item(refused::<RawCbor>, b"\xff", (ErrorKind::NotWellFormed, 0, 1))]
#[case::a_raw_field(refused::<Raw>, b"\x81\xff", (ErrorKind::NotWellFormed, 0, 2))]
#[case::a_verbatim_item(refused::<Verbatim<u8>>, b"\xff", (ErrorKind::NotWellFormed, 0, 1))]
#[case::a_verbatim_field(refused::<Kept>, b"\x81\xff", (ErrorKind::NotWellFormed, 0, 2))]
#[case::a_with_modules_item(refused::<WithModule>, b"\xa2\x62id\x00\x63how\xff", (ErrorKind::NotWellFormed, 1, 10))]
#[case::an_internally_tagged_enums_key(refused::<Internal>, b"\xa1\xff\x00", (ErrorKind::NotWellFormed, 0, 1))]
#[case::an_internally_tagged_enums_field(refused::<Internal>, b"\xa2\x61t\x61B\x61y\xff", (ErrorKind::NotWellFormed, 0, 1))]
#[case::an_adjacently_tagged_enums_content(refused::<Adjacent>, b"\xa2\x61t\x61B\x61c\xff", (ErrorKind::NotWellFormed, 0, 1))]
fn a_break_where_an_item_goes_is_refused_by_what_reads_it_under_lean_errors(
    #[case] refused: Decoding,
    #[case] input: &'static [u8],
    #[case] (lean, index, offset): Refused,
) {
    assert_eq!(refused(input), (break_where(lean), field(index), offset));
}

#[cfg(feature = "alloc")]
#[derive(Cbor, Debug)]
struct Open<'a> {
    a: u8,
    #[cbor(other)]
    rest: Vec<cbor_static::RawEntry<'a>>,
}

#[cfg(feature = "alloc")]
#[rstest]
#[case::an_owned_string(refused::<String>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_vec(refused::<Vec<u8>>, b"\xff", (ErrorKind::TypeMismatch, 0, 1))]
#[case::a_vecs_element(refused::<Vec<u16>>, b"\x81\xff", (ErrorKind::TypeMismatch, 0, 2))]
#[case::a_btree_maps_key(refused::<std::collections::BTreeMap<u8, u8>>, b"\xa1\xff\x00", (ErrorKind::TypeMismatch, 0, 2))]
#[case::a_btree_maps_value(refused::<std::collections::BTreeMap<u8, u8>>, b"\xa1\x00\xff", (ErrorKind::TypeMismatch, 0, 3))]
#[case::a_key_the_other_capture_reads(refused::<Open>, b"\xa1\xff\x00", (ErrorKind::NotWellFormed, 0, 2))]
#[case::a_value_the_other_capture_reads(refused::<Open>, b"\xa1\x61z\xff", (ErrorKind::NotWellFormed, 1, 2))]
fn a_break_where_an_allocated_item_goes_is_refused_by_what_reads_it_under_lean_errors(
    #[case] refused: Decoding,
    #[case] input: &'static [u8],
    #[case] (lean, index, offset): Refused,
) {
    assert_eq!(refused(input), (break_where(lean), field(index), offset));
}

#[cfg(feature = "heapless")]
#[rstest]
#[case::a_heapless_vecs_element(refused::<heapless::Vec<u16, 2>>, b"\x81\xff", (ErrorKind::TypeMismatch, 0, 2))]
#[case::a_linear_maps_key(refused::<heapless::LinearMap<u8, u8, 2>>, b"\xa1\xff\x00", (ErrorKind::TypeMismatch, 0, 2))]
fn a_break_where_a_heapless_item_goes_is_refused_by_what_reads_it_under_lean_errors(
    #[case] refused: Decoding,
    #[case] input: &'static [u8],
    #[case] (lean, index, offset): Refused,
) {
    assert_eq!(refused(input), (break_where(lean), field(index), offset));
}

#[cfg(feature = "serde")]
#[test]
fn the_serde_layer_refuses_a_break_where_an_item_goes_as_not_well_formed_in_either_build() {
    let error = cbor_static::serde::from_slice::<[u8; 1]>(b"\x81\xff").unwrap_err();
    assert_eq!((error.kind, error.offset), (ErrorKind::NotWellFormed, 2));
}
