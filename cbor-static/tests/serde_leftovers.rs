#![cfg(feature = "serde")]
//! What follows the last item a container's type reads, which the serde layer refuses as the native
//! decoder does, but where `serde_divergences` pins otherwise.

use cbor_static::ErrorKind;
use rstest::rstest;
use serde::Deserialize;

type Refused = (ErrorKind, u32);

fn refused<T>(outcome: Result<T, cbor_static::Error>) -> Option<Refused> {
    outcome.err().map(|error| (error.kind, error.offset))
}

/// How each layer refuses `input` as `T`, the native one first.
fn lax<T>(input: &[u8]) -> [Option<Refused>; 2]
where
    T: for<'de> Deserialize<'de> + for<'de> cbor_static::Decode<'de>,
{
    [
        refused(cbor_static::from_slice::<T>(input)),
        refused(cbor_static::serde::from_slice::<T>(input)),
    ]
}

fn strict<T>(input: &[u8]) -> [Option<Refused>; 2]
where
    T: for<'de> Deserialize<'de> + for<'de> cbor_static::Decode<'de>,
{
    use core::mem::MaybeUninit;

    use cbor_static::serde::Deserializer;

    [
        refused(cbor_static::decode_strict_into::<T>(
            input,
            &mut MaybeUninit::uninit(),
        )),
        refused(Deserializer::new_strict(input).decode::<T>()),
    ]
}

/// Where the head at `start` puts an error `past` bytes on.
fn at(start: &[u8], past: u32) -> u32 {
    u32::try_from(start.len()).expect("a short input") + past
}

#[derive(Deserialize, cbor_static::Decode)]
#[allow(dead_code)]
enum Choice {
    Newtype(u8),
    Tuple(u8, u8),
    Struct { x: u8 },
}

#[rstest]
#[case::nothing(b"", ErrorKind::UnexpectedEnd, 0)]
#[case::a_two_byte_argument_cut_short(b"\x19\x01", ErrorKind::UnexpectedEnd, 2)]
#[case::a_text_length_cut_short(b"\x78", ErrorKind::UnexpectedEnd, 1)]
#[case::a_map_count_cut_short(b"\xbb\x00", ErrorKind::UnexpectedEnd, 2)]
#[case::a_reserved_text_head(b"\x7e", ErrorKind::NotWellFormed, 0)]
#[case::a_reserved_unsigned_head(b"\x1c", ErrorKind::NotWellFormed, 0)]
#[case::a_reserved_simple_head(b"\xfc", ErrorKind::NotWellFormed, 0)]
#[case::a_simple_value_below_32_in_two_bytes(b"\xf8\x10", ErrorKind::NotWellFormed, 2)]
#[case::an_indefinite_unsigned(b"\x1f", ErrorKind::NotWellFormed, 1)]
#[case::an_indefinite_negative(b"\x3f", ErrorKind::NotWellFormed, 1)]
#[case::an_indefinite_tag(b"\xdf", ErrorKind::NotWellFormed, 1)]
#[case::an_unsigned(b"\x01", ErrorKind::TypeMismatch, 1)]
#[case::a_text(b"\x61A", ErrorKind::TypeMismatch, 1)]
#[case::a_text_not_utf8(b"\x61\xff", ErrorKind::TypeMismatch, 1)]
#[case::a_text_cut_short(b"\x6a", ErrorKind::TypeMismatch, 1)]
#[case::a_byte_string_cut_short(b"\x4a", ErrorKind::TypeMismatch, 1)]
#[case::an_indefinite_text(b"\x7f", ErrorKind::TypeMismatch, 1)]
#[case::an_indefinite_byte_string(b"\x5f", ErrorKind::TypeMismatch, 1)]
#[case::an_array(b"\x81", ErrorKind::TypeMismatch, 1)]
#[case::an_indefinite_array(b"\x9f", ErrorKind::TypeMismatch, 1)]
#[case::an_array_counted_2_64_minus_1(
    b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff",
    ErrorKind::TypeMismatch,
    9
)]
#[case::a_map(b"\xa1", ErrorKind::TypeMismatch, 1)]
#[case::an_indefinite_map(b"\xbf", ErrorKind::TypeMismatch, 1)]
#[case::a_map_counted_2_63(b"\xbb\x80\x00\x00\x00\x00\x00\x00\x00", ErrorKind::TypeMismatch, 9)]
#[case::a_tag(b"\xd8\x20", ErrorKind::TypeMismatch, 2)]
#[case::a_null(b"\xf6", ErrorKind::TypeMismatch, 1)]
#[case::a_half_float(b"\xf9\x3c\x00", ErrorKind::TypeMismatch, 3)]
fn a_variants_second_entry_is_refused_at_its_head(
    #[values(
        b"\xbf\x67Newtype\x00",
        b"\xbf\x65Tuple\x82\x00\x01",
        b"\xbf\x66Struct\xa1\x61x\x00"
    )]
    variant: &[u8],
    #[case] next: &[u8],
    #[case] kind: ErrorKind,
    #[case] past: u32,
) {
    let input = [variant, next].concat();
    assert_eq!(lax::<Choice>(&input), [Some((kind, at(variant, past))); 2]);
    assert_eq!(
        strict::<Choice>(&input),
        [Some((ErrorKind::NotDeterministic, 1)); 2]
    );
}

/// `T` in a variant, in a struct whose second field is owed as the variant's map opens.
#[derive(Deserialize, cbor_static::Decode)]
#[allow(dead_code)]
struct Owing<T> {
    a: Held<T>,
    b: u8,
}

#[derive(Deserialize, cbor_static::Decode)]
#[allow(dead_code)]
enum Held<T> {
    V(T),
}

type Owing4<T> = Owing<Owing<Owing<Owing<T>>>>;

/// The tokens refuse another indefinite array or map this deep, but not the native decoder, which
/// opens neither.
#[rstest]
#[case::a_scalar(b"\xa2\x61b")]
#[case::a_variants_second_entry(b"\xa2\x61b\x00\x61a\xbf\x61V\x00")]
fn an_indefinite_container_eight_owing_levels_deep_is_refused_at_its_head(
    #[case] innermost: &[u8],
    #[values(b"\x9f", b"\xbf")] next: &[u8],
) {
    let before = [&b"\xa2\x61a\xbf\x61V".repeat(8), innermost].concat();
    assert_eq!(
        lax::<Owing4<Owing4<Owing<u8>>>>(&[&before, next].concat()),
        [Some((ErrorKind::TypeMismatch, at(&before, 1))); 2]
    );
}
