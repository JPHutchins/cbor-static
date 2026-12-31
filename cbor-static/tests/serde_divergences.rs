#![cfg(all(feature = "serde", feature = "alloc"))]
//! Where the serde layer knowingly refuses an input otherwise than the native decoder. Its
//! Deserializer is not always told what the native leaf knows, and it reads a string of the wrong
//! kind whole, so that a visitor can go on past it. Each pin breaks if either layer changes.

use cbor_static::{Decode, ErrorKind};
use rstest::rstest;
use serde::Deserialize;

/// A borrowed text and byte string: the native leaves cannot assemble chunks into either.
#[derive(Deserialize, Decode, Debug)]
struct Borrowed<'a> {
    t: &'a str,
    #[serde(borrow, with = "serde_bytes")]
    b: &'a [u8],
}

#[derive(Deserialize, Decode, Debug)]
struct Point {
    x: u32,
}

/// `x`, in a map whose second entry, if it has one, is still owed when `x`'s head is read.
#[derive(Deserialize, Decode, Debug)]
struct Field<T> {
    x: T,
}

#[derive(Deserialize, Decode, Debug)]
#[allow(dead_code)]
struct Pair(u32, u32);

#[derive(Deserialize, Decode, Debug)]
#[allow(dead_code)]
enum Choice {
    Tuple(u32, u32),
}

/// One test per input: the native decoder refuses it as `$ty` with `$native`, the serde layer
/// with `$serde`.
macro_rules! refused_apart {
    ($($name:ident: $ty:ty, $bytes:expr, $native:ident @ $native_at:literal, $serde:ident @ $serde_at:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(
                    cbor_static::from_slice::<$ty>($bytes).map(drop).map_err(|e| (e.kind, e.offset)),
                    Err((ErrorKind::$native, $native_at)),
                    "native"
                );
                assert_eq!(
                    cbor_static::serde::from_slice::<$ty>($bytes).map(drop).map_err(|e| (e.kind, e.offset)),
                    Err((ErrorKind::$serde, $serde_at)),
                    "serde"
                );
            }
        )*
    };
}

refused_apart! {
    a_valid_indefinite_text_into_a_borrowed_str: Borrowed, b"\xa1\x61t\x7f\x61a\xff", IndefiniteString @ 4, TypeMismatch @ 7;
    an_empty_indefinite_text_into_a_borrowed_str: Borrowed, b"\xa1\x61t\x7f\xff", IndefiniteString @ 4, TypeMismatch @ 5;
    an_indefinite_text_cut_short_into_a_borrowed_str: Borrowed, b"\xa1\x61t\x7f", IndefiniteString @ 4, UnexpectedEnd @ 4;
    a_nested_indefinite_chunk_into_a_borrowed_str: Borrowed, b"\xa1\x61t\x7f\x7f\xff\xff", IndefiniteString @ 4, NotWellFormed @ 5;
    a_byte_chunk_into_a_borrowed_str: Borrowed, b"\xa1\x61t\x7f\x41a\xff", IndefiniteString @ 4, NotWellFormed @ 5;
    an_invalid_chunk_into_a_borrowed_str: Borrowed, b"\xa1\x61t\x7f\x61\xff\xff", IndefiniteString @ 4, InvalidUtf8 @ 6;
    a_valid_indefinite_byte_string_into_borrowed_bytes: Borrowed, b"\xa1\x61b\x5f\x41a\xff", IndefiniteString @ 4, TypeMismatch @ 7;
    an_empty_indefinite_byte_string_into_borrowed_bytes: Borrowed, b"\xa1\x61b\x5f\xff", IndefiniteString @ 4, TypeMismatch @ 5;
    an_indefinite_byte_string_cut_short_into_borrowed_bytes: Borrowed, b"\xa1\x61b\x5f", IndefiniteString @ 4, UnexpectedEnd @ 4;
    a_nested_indefinite_chunk_into_borrowed_bytes: Borrowed, b"\xa1\x61b\x5f\x5f\xff\xff", IndefiniteString @ 4, NotWellFormed @ 5;
    text_into_borrowed_bytes: &[u8], b"\x62ab", TypeMismatch @ 1, TypeMismatch @ 3;
    invalid_text_into_borrowed_bytes: &[u8], b"\x62\xc3\x28", TypeMismatch @ 1, TypeMismatch @ 3;
    text_cut_short_into_borrowed_bytes: &[u8], b"\x63ab", TypeMismatch @ 1, UnexpectedEnd @ 1;
    bytes_into_a_borrowed_str: &str, b"\x42ab", TypeMismatch @ 1, TypeMismatch @ 3;
    bytes_cut_short_into_a_borrowed_str: &str, b"\x43ab", TypeMismatch @ 1, UnexpectedEnd @ 1;
    a_map_counted_past_2_63_into_a_struct: Point, b"\xbb\xfa\x67\x17\x18\x03\x2d\x72\x63", UnexpectedEnd @ 9, LimitExceeded @ 9;
    a_map_counted_past_2_63_with_an_invalid_key_into_a_struct: Point, b"\xbb\xfa\x67\x17\x18\x03\x2d\x72\x63\x61\xff\x00", InvalidUtf8 @ 11, LimitExceeded @ 9;
    an_array_counted_2_64_minus_2_into_a_vec: Field<Vec<u32>>, b"\xa2\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xfe", UnexpectedEnd @ 12, LimitExceeded @ 12;
    an_array_counted_2_64_minus_2_into_a_tuple: Field<(u32, u32)>, b"\xa2\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xfe", TypeMismatch @ 12, LimitExceeded @ 12;
    an_array_counted_2_64_minus_2_into_a_fixed_array: Field<[u32; 2]>, b"\xa2\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xfe", TypeMismatch @ 12, LimitExceeded @ 12;
    a_huge_array_in_a_huge_array_into_a_vec_of_tuples: Vec<(u32, u32)>, b"\x9b\xc0\x00\x00\x00\x00\x00\x00\x00\x9b\x60\x00\x00\x00\x00\x00\x00\x00", TypeMismatch @ 18, LimitExceeded @ 18;
    a_huge_array_in_a_huge_array_into_a_vec_of_vecs: Vec<Vec<u32>>, b"\x9b\xc0\x00\x00\x00\x00\x00\x00\x00\x9b\x60\x00\x00\x00\x00\x00\x00\x00", UnexpectedEnd @ 18, LimitExceeded @ 18;
    a_short_array_in_a_huge_array_into_a_vec_of_tuples: Vec<(u32, u32)>, b"\x9b\xff\xff\xff\xff\xff\xff\xff\xfe\x83", TypeMismatch @ 10, LimitExceeded @ 10;
    an_array_counted_2_64_minus_1_into_a_tuple: (u32, u32), b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 9, TypeMismatch @ 9;
    an_array_counted_2_64_minus_1_into_a_fixed_array: [u32; 2], b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 9, TypeMismatch @ 9;
    an_array_counted_2_64_minus_1_into_an_empty_fixed_array: [u32; 0], b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 9, TypeMismatch @ 9;
    an_array_counted_2_64_minus_1_into_a_vec: Vec<u32>, b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 9, UnexpectedEnd @ 9;
    an_array_counted_2_64_minus_1_into_a_tuple_struct: Pair, b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 9, UnexpectedEnd @ 9;
    an_array_counted_2_64_minus_1_into_a_tuple_variant: Choice, b"\xa1\x65Tuple\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 16, UnexpectedEnd @ 16;
    a_maps_last_value_counted_2_64_minus_1_into_a_tuple: Field<(u32, u32)>, b"\xa1\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 12, TypeMismatch @ 12;
    a_maps_last_value_counted_2_64_minus_1_into_a_fixed_array: Field<[u32; 2]>, b"\xa1\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 12, TypeMismatch @ 12;
    a_maps_last_value_counted_2_64_minus_1_into_a_vec: Field<Vec<u32>>, b"\xa1\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 12, UnexpectedEnd @ 12;
    an_indefinite_maps_value_counted_2_64_minus_1_into_a_tuple: Field<(u32, u32)>, b"\xbf\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 12, TypeMismatch @ 12;
    an_indefinite_maps_value_counted_2_64_minus_1_into_a_fixed_array: Field<[u32; 2]>, b"\xbf\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 12, TypeMismatch @ 12;
    an_indefinite_maps_value_counted_2_64_minus_1_into_a_vec: Field<Vec<u32>>, b"\xbf\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xff", LimitExceeded @ 12, UnexpectedEnd @ 12;
}

#[derive(Deserialize, Decode, Debug, PartialEq)]
struct Span(u8, Option<u8>);

#[derive(Deserialize, Decode, Debug, PartialEq)]
enum Spans {
    Span(u8, Option<u8>),
}

/// Natively a last `Option` that a short array leaves out is `None`. A derived serde visitor asks
/// for every element, and is not told that one may be missing.
#[rstest]
#[case::definite(b"\x81\x01", 2)]
#[case::indefinite(b"\x9f\x01\xff", 3)]
fn a_short_array_without_its_last_option(#[case] array: &[u8], #[case] end: u32) {
    let variant = [b"\xa1\x64Span", array].concat();
    assert_eq!(cbor_static::from_slice(array), Ok(Span(1, None)));
    assert_eq!(cbor_static::from_slice(&variant), Ok(Spans::Span(1, None)));
    assert_eq!(
        cbor_static::serde::from_slice::<Span>(array).map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::MissingField, end))
    );
    assert_eq!(
        cbor_static::serde::from_slice::<Spans>(&variant).map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::MissingField, 6 + end))
    );
}

/// Why the serde layer cannot refuse an indefinite string at the head as the native borrowed
/// leaf does: `deserialize_str` is a hint, and any visitor that takes a transient `&str` accepts
/// the assembled text.
#[test]
fn an_assembled_indefinite_text_reaches_a_visitor_of_any_str() {
    #[derive(Deserialize, Debug, PartialEq)]
    struct Owned<'a> {
        #[serde(borrow)]
        t: std::borrow::Cow<'a, str>,
    }

    assert_eq!(
        cbor_static::serde::from_slice::<Owned>(b"\xa1\x61t\x7f\x61a\x61a\xff"),
        Ok(Owned { t: "aa".into() })
    );
}
