//! `Undefined` and `Simple`: typed simple values, each refusing those with types of their own.

mod common;

use cbor_static::{Cbor, ErrorKind, Simple, Undefined};
use common::{decode, golden};

#[test]
fn undefined_is_f7() {
    golden(&Undefined, b"\xf7");
}

#[test]
fn null_is_not_undefined() {
    assert_eq!(decode::<Undefined>(b"\xf6"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn some_undefined_is_f7() {
    golden(&Some(Undefined), b"\xf7");
}

#[test]
fn no_undefined_is_null() {
    golden(&None::<Undefined>, b"\xf6");
}

#[test]
fn simple_zero_is_one_byte() {
    golden(&Simple::new::<0>(), b"\xe0");
}

#[test]
fn simple_nineteen_is_one_byte() {
    golden(&Simple::new::<19>(), b"\xf3");
}

#[test]
fn simple_thirty_two_follows_f8() {
    golden(&Simple::new::<32>(), b"\xf8\x20");
}

#[test]
fn simple_two_fifty_five_follows_f8() {
    golden(&Simple::new::<255>(), b"\xf8\xff");
}

#[test]
fn false_is_not_a_simple() {
    assert_eq!(decode::<Simple>(b"\xf4"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn true_is_not_a_simple() {
    assert_eq!(decode::<Simple>(b"\xf5"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn null_is_not_a_simple() {
    assert_eq!(decode::<Simple>(b"\xf6"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn undefined_is_not_a_simple() {
    assert_eq!(decode::<Simple>(b"\xf7"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn a_half_float_is_not_a_simple() {
    assert_eq!(
        decode::<Simple>(b"\xf9\x00\x05"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_two_byte_simple_below_thirty_two_is_malformed() {
    assert!(decode::<Simple>(b"\xf8\x10").is_err());
}

#[test]
fn an_integer_is_not_a_simple() {
    assert_eq!(decode::<Simple>(b"\x10"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn strict_reads_a_two_byte_simple() {
    use common::decode_strict;

    assert_eq!(
        decode_strict::<Simple>(b"\xf8\x20"),
        Ok(Simple::new::<32>())
    );
}

/// One test per value `Simple::try_from` refuses.
macro_rules! refused {
    ($($test:ident: $value:literal),+ $(,)?) => {$(
        #[test]
        fn $test() {
            assert_eq!(Simple::try_from($value), Err(ErrorKind::OutOfRange));
        }
    )+};
}

refused!(
    false_has_a_type_of_its_own: 20,
    true_has_a_type_of_its_own: 21,
    null_has_a_type_of_its_own: 22,
    undefined_has_a_type_of_its_own: 23,
    twenty_four_is_no_simple_value: 24,
    twenty_five_is_no_simple_value: 25,
    twenty_six_is_no_simple_value: 26,
    twenty_seven_is_no_simple_value: 27,
    twenty_eight_is_no_simple_value: 28,
    twenty_nine_is_no_simple_value: 29,
    thirty_is_no_simple_value: 30,
    thirty_one_is_no_simple_value: 31,
);

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Flagged {
    #[cbor(literal = Simple::new::<16>())]
    flag: Simple,
    unset: Option<Undefined>,
}

#[test]
fn a_simple_literal_admits_its_value() {
    golden(
        &Flagged {
            flag: Simple::new::<16>(),
            unset: Some(Undefined),
        },
        b"\x82\xf0\xf7",
    );
}

#[test]
fn a_simple_literal_refuses_another_value() {
    assert_eq!(
        decode::<Flagged>(b"\x82\xf1\xf7"),
        Err(ErrorKind::OutOfRange)
    );
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[serde(untagged)]
enum Either {
    Flag(bool),
    Simple(Simple),
}

#[test]
fn an_untagged_choice_reads_a_bool_as_a_bool() {
    assert_eq!(decode::<Either>(b"\xf5"), Ok(Either::Flag(true)));
}

#[test]
fn an_untagged_choice_reads_a_one_byte_simple_as_a_simple() {
    assert_eq!(
        decode::<Either>(b"\xf0"),
        Ok(Either::Simple(Simple::new::<16>()))
    );
}

#[test]
fn an_untagged_choice_reads_a_two_byte_simple_as_a_simple() {
    assert_eq!(
        decode::<Either>(b"\xf8\x20"),
        Ok(Either::Simple(Simple::new::<32>()))
    );
}
