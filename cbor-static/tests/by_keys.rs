#![deny(unsafe_code)]
//! `#[cbor(by_keys)]` on an untagged enum: a map head picks the first map variant whose payload
//! names every key the map holds and holds each it requires.

mod common;

use cbor_static::{Cbor, ErrorKind, Tagged, from_slice, to_slice};
use common::{chunked_decode, decode, golden_contiguous};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Full {
    a: u8,
    b: u8,
    c: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Lean {
    a: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    c: Option<u8>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Task {
    Full(Full),
    Lean(Lean),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Five {
    #[cbor(key = 5)]
    five: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Six {
    #[cbor(key = 6)]
    six: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Keyed {
    Code(u32),
    Five(Five),
    Six(Six),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Opened {
    o: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum OpenFirst {
    Opened(Opened),
    Lean(Lean),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Oh {
    o: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Pe {
    p: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum TwoOpen {
    Oh(Oh),
    Pe(Pe),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Counted {
    a: u8,
    b: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Named<'a> {
    a: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<&'a str>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Typed<'a> {
    Counted(Counted),
    Named(Named<'a>),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Inline {
    Lean(Lean),
    Loose { z: u8 },
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Hidden {
    a: u8,
    #[serde(skip)]
    s: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Skipping {
    Hidden(Hidden),
    Lean(Lean),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
enum Signed {
    #[cbor(cbor_tag = 100)]
    Short(u8),
    #[cbor(cbor_tag = 101)]
    Long(u32),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Wide {
    Full(Full),
    Lean(Lean),
    Seven(Tagged<7, u8>),
    Signed(Signed),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct WrappedFive(Five);

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct AnyFive {
    #[cbor(key = 5)]
    five: u8,
    #[cbor(key = 6)]
    six: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Wrapped {
    Five(WrappedFive),
    Any(AnyFive),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Holder {
    id: u8,
    task: Task,
}

const LEAN_ALL_FIELDS: Lean = Lean {
    a: 1,
    b: Some(2),
    c: Some(3),
};

const LEAN_ALL: Task = Task::Lean(LEAN_ALL_FIELDS);

#[test]
fn a_map_of_every_key_is_the_first_variant() {
    golden_contiguous(
        &Task::Full(Full { a: 1, b: 2, c: 3 }),
        b"\xa3\x61a\x01\x61b\x02\x61c\x03",
    );
}

#[test]
fn a_map_without_a_key_the_first_requires_is_the_next() {
    golden_contiguous(
        &Task::Lean(Lean {
            a: 1,
            b: Some(2),
            c: None,
        }),
        b"\xa2\x61a\x01\x61b\x02",
    );
}

#[test]
fn a_key_the_scan_requires_is_one_its_payloads_decoder_misses() {
    let map = b"\xa2\x61a\x01\x61b\x02";
    assert_eq!(decode::<Full>(map), Err(ErrorKind::MissingField));
    assert_eq!(
        decode::<Task>(map),
        Ok(Task::Lean(Lean {
            a: 1,
            b: Some(2),
            c: None
        }))
    );
}

#[test]
fn an_indefinite_map_is_scanned_to_its_break() {
    assert_eq!(
        decode::<Task>(b"\xbf\x61a\x01\xff"),
        Ok(Task::Lean(Lean {
            a: 1,
            b: None,
            c: None
        }))
    );
}

#[test]
fn a_map_no_variant_accepts_is_a_type_mismatch() {
    assert_eq!(
        decode::<Task>(b"\xa2\x61a\x01\x61z\x02"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_map_missing_a_key_every_variant_requires_is_a_type_mismatch() {
    assert_eq!(
        decode::<Task>(b"\xa1\x61b\x02"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_value_error_in_the_last_variant_is_its_own() {
    let map = b"\xa2\x61a\x01\x61b\x61x";
    assert_eq!(
        from_slice::<Task>(map).map_err(|e| (e.kind, e.field, e.offset)),
        from_slice::<Lean>(map)
            .map(Task::Lean)
            .map_err(|e| (e.kind, e.field, e.offset))
    );
}

#[test]
fn a_value_error_in_the_first_variant_does_not_fall_through() {
    let map = b"\xa2\x61a\x01\x61b\x61x";
    assert_eq!(decode::<Named>(map), Ok(Named { a: 1, b: Some("x") }));
    assert_eq!(decode::<Typed>(map), Err(ErrorKind::TypeMismatch));
}

#[test]
fn a_map_cut_before_its_end_needs_contiguous_input() {
    assert_eq!(
        chunked_decode::<Task>(b"\xa3\x61a\x01\x61b\x02\x61c\x03", 4),
        Err(ErrorKind::NeedContiguous)
    );
}

#[test]
fn open_variants_on_a_cut_map_report_its_end() {
    assert_eq!(
        from_slice::<TwoOpen>(b"\xa1\x61p").map_err(|e| e.kind),
        Err(ErrorKind::UnexpectedEnd)
    );
}

#[test]
fn open_variants_on_a_map_cut_by_its_chunk_need_contiguous_input() {
    assert_eq!(
        chunked_decode::<TwoOpen>(b"\xa1\x61p\x01", 3),
        Err(ErrorKind::NeedContiguous)
    );
}

#[test]
fn a_non_map_head_takes_its_variant_by_lead() {
    assert_eq!(decode::<Keyed>(b"\x05"), Ok(Keyed::Code(5)));
}

#[test]
fn an_integer_key_matches_in_any_head_encoding() {
    assert_eq!(
        decode::<Keyed>(b"\xa1\x18\x06\x01"),
        Ok(Keyed::Six(Six { six: 1 }))
    );
}

#[test]
fn an_indefinite_text_key_is_the_text_decoders_error() {
    assert_eq!(
        decode::<Task>(b"\xa1\x7f\x61a\xff\x01"),
        decode::<Full>(b"\xa1\x7f\x61a\xff\x01").map(Task::Full)
    );
}

#[test]
fn an_other_fields_name_as_a_key_is_the_map_decoders_error() {
    assert_eq!(
        decode::<Task>(b"\xa1\x61\xfe\x01"),
        decode::<Full>(b"\xa1\x61\xfe\x01").map(Task::Full)
    );
}

#[test]
fn a_skipped_fields_name_as_a_key_is_the_map_decoders_error() {
    assert_eq!(
        decode::<Task>(b"\xa1\x61\xff\x01"),
        decode::<Full>(b"\xa1\x61\xff\x01").map(Task::Full)
    );
}

#[test]
fn a_newtype_over_a_closed_struct_is_closed() {
    assert_eq!(
        decode::<Wrapped>(b"\xa2\x05\x01\x06\x02"),
        Ok(Wrapped::Any(AnyFive { five: 1, six: 2 }))
    );
}

#[test]
fn a_newtype_over_a_closed_struct_takes_its_keys() {
    golden_contiguous(
        &Wrapped::Five(WrappedFive(Five { five: 1 })),
        b"\xa1\x05\x01",
    );
}

#[test]
fn a_skipped_fields_reserved_name_is_the_map_decoders_error() {
    let map = b"\xa2\x61a\x01\x61\xff\x02";
    assert_eq!(
        decode::<Skipping>(map),
        decode::<Hidden>(map).map(Skipping::Hidden)
    );
}

#[test]
fn a_variant_with_a_skipped_field_decodes_by_its_other_keys() {
    golden_contiguous(&Skipping::Hidden(Hidden { a: 1, s: 0 }), b"\xa1\x61a\x01");
}

#[test]
fn an_inline_struct_variant_round_trips() {
    golden_contiguous(&Inline::Loose { z: 4 }, b"\xa1\x61z\x04");
}

#[test]
fn an_inline_struct_variant_accepts_any_other_key() {
    assert_eq!(
        decode::<Inline>(b"\xa2\x61z\x04\x61y\x05"),
        Ok(Inline::Loose { z: 4 })
    );
}

#[test]
fn wide_leads_decode_a_map_variant_by_its_keys() {
    assert_eq!(
        decode::<Wide>(b"\xa1\x61a\x01"),
        Ok(Wide::Lean(Lean {
            a: 1,
            b: None,
            c: None
        }))
    );
}

#[test]
fn wide_leads_refuse_a_value_an_earlier_variant_would_decode() {
    let mut out = [0; 16];
    assert_eq!(
        to_slice(&Wide::Lean(LEAN_ALL_FIELDS), &mut out).map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn wide_leads_take_a_tagged_variant_by_its_tag() {
    golden_contiguous(&Wide::Signed(Signed::Long(9)), b"\xd8\x65\x09");
}

#[test]
fn an_open_variant_accepts_any_other_key() {
    assert_eq!(
        decode::<OpenFirst>(b"\xa2\x61o\x01\x61z\x02"),
        Ok(OpenFirst::Opened(Opened { o: 1 }))
    );
}

#[test]
fn strict_decoding_still_refuses_the_open_variants_unknown_key() {
    use common::decode_strict;

    assert_eq!(
        decode_strict::<OpenFirst>(b"\xa2\x61o\x01\x61z\x02"),
        Err(ErrorKind::UnknownField)
    );
}

#[test]
fn a_value_an_earlier_variant_would_decode_is_refused_before_it_is_written() {
    let mut out = [0xaa; 16];
    assert_eq!(
        to_slice(&LEAN_ALL, &mut out).map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::OutOfRange, 0))
    );
    assert_eq!(out, [0xaa; 16]);
}

#[test]
fn a_refused_value_in_a_field_names_that_field() {
    use common::lean::field;

    let mut out = [0; 16];
    assert_eq!(
        to_slice(
            &Holder {
                id: 7,
                task: LEAN_ALL
            },
            &mut out
        )
        .map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::OutOfRange, field(1)))
    );
}

#[test]
fn a_value_no_earlier_variant_accepts_round_trips_in_a_field() {
    let holder = Holder {
        id: 7,
        task: Task::Lean(Lean {
            a: 1,
            b: None,
            c: Some(3),
        }),
    };
    let mut out = [0; 32];
    let len = to_slice(&holder, &mut out).expect("encodes");
    assert_eq!(from_slice::<Holder>(&out[..len]), Ok(holder));
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Echo<'a> {
    r: &'a str,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Failed {
    rc: i64,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome<R> {
    Done(R),
    Failed(Failed),
}

/// `value` encodes as `bytes`, which decode back as it.
fn round_trip(value: Outcome<Echo<'_>>, bytes: &[u8]) {
    let mut out = [0; 16];
    let len = to_slice(&value, &mut out).expect("encodes");
    assert_eq!(&out[..len], bytes);
    assert_eq!(from_slice::<Outcome<Echo>>(bytes), Ok(value));
}

#[test]
fn a_generic_enum_picks_its_parameters_variant_by_keys() {
    round_trip(Outcome::Done(Echo { r: "hi" }), b"\xa1\x61r\x62hi");
}

#[test]
fn a_generic_enum_picks_its_own_variant_by_keys() {
    round_trip(Outcome::Failed(Failed { rc: 3 }), b"\xa1\x62rc\x03");
}

#[cfg(feature = "alloc")]
mod captured {
    use cbor_static::{Cbor, ErrorKind, RawEntry, from_slice, to_vec};

    #[derive(Cbor, Debug, PartialEq)]
    #[serde(deny_unknown_fields)]
    struct Failed {
        rc: i64,
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Uploaded<'a> {
        #[serde(skip_serializing_if = "Option::is_none")]
        off: Option<u32>,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>>,
    }

    #[derive(Cbor, Debug, PartialEq)]
    #[serde(untagged)]
    #[cbor(by_keys)]
    enum Upload<'a> {
        Failed(Failed),
        Uploaded(Uploaded<'a>),
    }

    #[test]
    fn a_captured_entry_is_a_key_an_earlier_variant_may_accept() {
        let rest: Vec<RawEntry> = from_slice::<Uploaded>(b"\xa1\x62rc\x03")
            .expect("captures")
            .rest;
        assert_eq!(
            to_vec(&Upload::Uploaded(Uploaded { off: None, rest })).map_err(|e| e.kind),
            Err(ErrorKind::OutOfRange)
        );
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Coded<'a> {
        #[cbor(key = 1)]
        #[serde(skip_serializing_if = "Option::is_none")]
        one: Option<u8>,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>>,
    }

    #[derive(Cbor, Debug, PartialEq)]
    #[serde(untagged)]
    #[cbor(by_keys)]
    enum Coding<'a> {
        Failed(Failed),
        Coded(Coded<'a>),
    }

    #[test]
    fn a_captured_key_an_earlier_variant_cannot_match_is_refused() {
        let bytes = b"\xa1\x7f\x61z\xff\x02";
        let rest = from_slice::<Coded>(bytes).expect("captures").rest;
        assert_eq!(
            from_slice::<Coding>(bytes).map_err(|e| e.kind),
            Err(ErrorKind::Unsupported)
        );
        assert_eq!(
            to_vec(&Coding::Coded(Coded { one: None, rest })).map_err(|e| e.kind),
            Err(ErrorKind::OutOfRange)
        );
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Placed<'a> {
        off: u32,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>>,
    }

    #[derive(Cbor, Debug, PartialEq)]
    #[serde(untagged)]
    #[cbor(by_keys)]
    enum PlacedFirst<'a> {
        Placed(Placed<'a>),
        Failed(Failed),
    }

    #[test]
    fn a_captured_key_its_own_variant_cannot_match_is_refused() {
        let rest = from_slice::<Coded>(b"\xa1\x7f\x61z\xff\x02")
            .expect("captures")
            .rest;
        assert_eq!(
            to_vec(&PlacedFirst::Placed(Placed { off: 1, rest })).map_err(|e| e.kind),
            Err(ErrorKind::OutOfRange)
        );
    }

    #[test]
    fn a_captured_entry_no_earlier_variant_accepts_round_trips() {
        let bytes = b"\xa2\x63off\x01\x61z\x02";
        let upload = from_slice::<Upload>(bytes).expect("decodes");
        assert_eq!(
            to_vec(&upload).as_deref().map_err(|e| e.kind),
            Ok(&bytes[..])
        );
    }
}
