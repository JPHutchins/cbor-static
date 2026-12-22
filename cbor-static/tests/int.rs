//! `Int`, CDDL's `int`: every integer a head carries, -2^64 to 2^64-1, and no bignum.

mod common;

use cbor_static::{Cbor, ErrorKind, Int};
use common::{decode, golden};

#[test]
fn the_largest_int_is_the_largest_unsigned_head() {
    golden(
        &Int::Unsigned(u64::MAX),
        b"\x1b\xff\xff\xff\xff\xff\xff\xff\xff",
    );
}

#[test]
fn the_smallest_int_is_the_largest_negative_head() {
    golden(
        &Int::Negative(u64::MAX),
        b"\x3b\xff\xff\xff\xff\xff\xff\xff\xff",
    );
}

#[test]
fn zero_is_one_byte() {
    golden(&Int::Unsigned(0), b"\x00");
}

#[test]
fn minus_one_is_one_byte() {
    golden(&Int::Negative(0), b"\x20");
}

#[test]
fn no_int_is_null() {
    golden(&None::<Int>, b"\xf6");
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Labelled {
    #[cbor(key = 1)]
    label: Int,
}

#[test]
fn an_int_field_takes_a_label_beyond_i64() {
    golden(
        &Labelled {
            label: Int::Negative(u64::MAX),
        },
        b"\xa1\x01\x3b\xff\xff\xff\xff\xff\xff\xff\xff",
    );
}

#[test]
fn a_positive_bignum_is_not_an_int() {
    assert_eq!(decode::<Int>(b"\xc2\x41\x01"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn a_negative_bignum_is_not_an_int() {
    assert_eq!(decode::<Int>(b"\xc3\x41\x01"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn a_float_is_not_an_int() {
    assert_eq!(decode::<Int>(b"\xf9\x3c\x00"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn the_default_profile_reads_a_wide_head() {
    assert_eq!(decode::<Int>(b"\x18\x01"), Ok(Int::Unsigned(1)));
}

#[test]
fn strict_refuses_a_wide_head() {
    use common::decode_strict;

    assert_eq!(
        decode_strict::<Int>(b"\x18\x01"),
        Err(ErrorKind::NotDeterministic)
    );
}
