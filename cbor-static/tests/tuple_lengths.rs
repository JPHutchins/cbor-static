#![cfg(feature = "serde")]
//! A tuple and `[T; N]` are arrays of exactly their length. Both layers refuse any other count at
//! the head, before the elements, and an indefinite array that ends early at its break.

mod common;

use cbor_static::{Decode, ErrorKind};
use rstest::rstest;
use serde::Deserialize;

type Refused = (ErrorKind, u32);

/// How the native decoder refuses an input at once and fed a byte at a time, and how the serde
/// layer does.
type Layers = fn(&[u8]) -> [Option<Refused>; 3];

/// A type's [`Layers`], and those of strict decoding.
struct Decoding {
    lax: Layers,
    strict: Layers,
}

impl Decoding {
    fn of<T: for<'de> Deserialize<'de> + for<'de> Decode<'de>>() -> Self {
        Self {
            lax: lax::<T>,
            strict: strict::<T>,
        }
    }
}

fn refused<T>(outcome: Result<T, cbor_static::Error>) -> Option<Refused> {
    outcome.err().map(|error| (error.kind, error.offset))
}

fn lax<T: for<'de> Deserialize<'de> + for<'de> Decode<'de>>(input: &[u8]) -> [Option<Refused>; 3] {
    use core::mem::MaybeUninit;

    use cbor_static::Decoder;

    [
        refused(cbor_static::from_slice::<T>(input)),
        refused(bytewise(
            Decoder::<T>::new(&mut MaybeUninit::uninit()),
            input,
        )),
        refused(cbor_static::serde::from_slice::<T>(input)),
    ]
}

fn strict<T: for<'de> Deserialize<'de> + for<'de> Decode<'de>>(
    input: &[u8],
) -> [Option<Refused>; 3] {
    use core::mem::MaybeUninit;

    use cbor_static::Decoder;
    use cbor_static::serde::Deserializer;

    [
        refused(cbor_static::decode_strict_into::<T>(
            input,
            &mut MaybeUninit::uninit(),
        )),
        refused(bytewise(
            Decoder::<T>::new_strict(&mut MaybeUninit::uninit()),
            input,
        )),
        refused(Deserializer::new_strict(input).decode::<T>()),
    ]
}

fn bytewise<'de, T: Decode<'de>>(
    mut decoder: cbor_static::Decoder<'de, '_, T>,
    input: &'de [u8],
) -> Result<(), cbor_static::Error> {
    input
        .chunks(1)
        .try_for_each(|byte| decoder.feed(byte).map(drop))?;
    decoder.finish().map(drop)
}

#[rstest]
#[case::empty(b"\x80", 1)]
#[case::short(b"\x81\x01", 1)]
#[case::long(b"\x83\x01\x02\x03", 1)]
#[case::long_and_cut_short(b"\x83\x01", 1)]
#[case::long_before_a_malformed_element(b"\x83\x01\x02\x7e", 1)]
#[case::counted_2_32(b"\x9b\x00\x00\x00\x01\x00\x00\x00\x00", 9)]
#[case::counted_2_32_and_2(b"\x9b\x00\x00\x00\x01\x00\x00\x00\x02\x01\x02", 9)]
#[case::counted_2_63(b"\x9b\x80\x00\x00\x00\x00\x00\x00\x00", 9)]
#[case::counted_2_64_minus_2(b"\x9b\xff\xff\xff\xff\xff\xff\xff\xfe", 9)]
fn a_wrong_count_is_refused_at_the_head(
    #[values(
        Decoding::of::<(u8, u8)>(),
        Decoding::of::<(u8, Option<u8>)>(),
        Decoding::of::<[u8; 2]>()
    )]
    decoding: Decoding,
    #[case] input: &[u8],
    #[case] head: u32,
) {
    assert_eq!(
        [(decoding.lax)(input), (decoding.strict)(input)],
        [[Some((ErrorKind::TypeMismatch, head)); 3]; 2]
    );
}

#[rstest]
#[case::an_unsigned(0x1b)]
#[case::a_negative(0x3b)]
#[case::a_byte_string(0x5b)]
#[case::a_text(0x7b)]
#[case::a_map(0xbb)]
#[case::a_tag(0xdb)]
fn another_items_head_holding_2_64_minus_1_is_a_type_mismatch(
    #[values(
        Decoding::of::<(u8, u8)>(),
        Decoding::of::<(u8, Option<u8>)>(),
        Decoding::of::<[u8; 2]>(),
        Decoding::of::<[u8; 0]>()
    )]
    decoding: Decoding,
    #[case] initial: u8,
) {
    let input = [&[initial], &[0xff; 8][..]].concat();
    assert_eq!(
        [(decoding.lax)(&input), (decoding.strict)(&input)],
        [[Some((ErrorKind::TypeMismatch, 9)); 3]; 2]
    );
}

#[rstest]
fn a_float_holding_2_64_minus_1_is_a_type_mismatch_and_not_deterministic_to_strict_decoding(
    #[values(
        Decoding::of::<(u8, u8)>(),
        Decoding::of::<(u8, Option<u8>)>(),
        Decoding::of::<[u8; 2]>(),
        Decoding::of::<[u8; 0]>()
    )]
    decoding: Decoding,
) {
    let input = b"\xfb\xff\xff\xff\xff\xff\xff\xff\xff";
    assert_eq!(
        [(decoding.lax)(input), (decoding.strict)(input)],
        [
            [Some((ErrorKind::TypeMismatch, 9)); 3],
            [Some((ErrorKind::NotDeterministic, 9)); 3]
        ]
    );
}

#[rstest]
#[case::a_short_count_in_a_longer_head(b"\x98\x01\x01", 2, 2)]
#[case::an_empty_indefinite_array(b"\x9f\xff", 2, 1)]
#[case::a_short_indefinite_array(b"\x9f\x01\xff", 3, 1)]
#[case::a_long_indefinite_array(b"\x9f\x01\x02\x03\xff", 3, 1)]
fn a_wrong_length_is_refused_where_it_shows_and_the_form_by_strict_decoding(
    #[values(
        Decoding::of::<(u8, u8)>(),
        Decoding::of::<(u8, Option<u8>)>(),
        Decoding::of::<[u8; 2]>()
    )]
    decoding: Decoding,
    #[case] input: &[u8],
    #[case] shown: u32,
    #[case] head: u32,
) {
    assert_eq!(
        (decoding.lax)(input),
        [Some((ErrorKind::TypeMismatch, shown)); 3]
    );
    assert_eq!(
        (decoding.strict)(input),
        [Some((ErrorKind::NotDeterministic, head)); 3]
    );
}

fn accepted<T>(input: &[u8], value: &T)
where
    T: for<'de> Deserialize<'de> + for<'de> Decode<'de> + Copy + core::fmt::Debug + PartialEq,
{
    use common::chunked_decode;

    assert_eq!(cbor_static::from_slice(input).as_ref(), Ok(value));
    assert_eq!(chunked_decode(input, 1).as_ref(), Ok(value));
    assert_eq!(cbor_static::serde::from_slice(input).as_ref(), Ok(value));
}

#[rstest]
#[case::definite(b"\x82\x01\x02")]
#[case::in_a_longer_head(b"\x98\x02\x01\x02")]
#[case::indefinite(b"\x9f\x01\x02\xff")]
fn the_right_length_is_accepted(#[case] input: &[u8]) {
    accepted(input, &(1u8, 2u8));
    accepted(input, &(1u8, Some(2u8)));
    accepted(input, &[1u8, 2]);
}

#[rstest]
#[case::definite(b"\x82\x01\xf6")]
#[case::in_a_longer_head(b"\x98\x02\x01\xf6")]
#[case::indefinite(b"\x9f\x01\xf6\xff")]
fn the_right_length_is_accepted_with_a_none(#[case] input: &[u8]) {
    accepted(input, &(1u8, None::<u8>));
}

#[test]
fn strict_decoding_accepts_the_right_count() {
    assert_eq!(strict::<(u8, u8)>(b"\x82\x01\x02"), [None; 3]);
    assert_eq!(strict::<(u8, Option<u8>)>(b"\x82\x01\x02"), [None; 3]);
    assert_eq!(strict::<(u8, Option<u8>)>(b"\x82\x01\xf6"), [None; 3]);
    assert_eq!(strict::<[u8; 2]>(b"\x82\x01\x02"), [None; 3]);
}

#[derive(Deserialize, Decode)]
#[allow(dead_code)]
struct Pair(u8, u8);

/// A tuple struct is an `array` struct, which fills in what a short array leaves out.
#[rstest]
#[case::short(b"\x81\x01", ErrorKind::MissingField, 2)]
#[case::short_and_indefinite(b"\x9f\x01\xff", ErrorKind::MissingField, 3)]
#[case::long(b"\x83\x01\x02\x03", ErrorKind::TypeMismatch, 3)]
#[case::long_and_cut_short(b"\x83\x01", ErrorKind::UnexpectedEnd, 2)]
fn a_tuple_structs_wrong_length_is_refused_after_its_elements(
    #[case] input: &[u8],
    #[case] kind: ErrorKind,
    #[case] offset: u32,
) {
    assert_eq!(lax::<Pair>(input), [Some((kind, offset)); 3]);
}

/// The first two elements of a tuple whose hand-written visitor asks for three.
#[derive(Debug, PartialEq)]
struct TwoOfThree(u8, u8);

impl<'de> Deserialize<'de> for TwoOfThree {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = TwoOfThree;

            fn expecting(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
                formatter.write_str("three elements")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut items: A,
            ) -> Result<TwoOfThree, A::Error> {
                use serde::de::Error as _;

                items
                    .next_element()?
                    .zip(items.next_element()?)
                    .map(|(first, second)| TwoOfThree(first, second))
                    .ok_or_else(|| A::Error::custom("two elements"))
            }
        }

        deserializer.deserialize_tuple(3, Visitor)
    }
}

/// The elements of a tuple of two, whose hand-written visitor asks for more until there are none.
#[derive(Debug, PartialEq)]
struct UntilNone(Vec<u8>);

impl<'de> Deserialize<'de> for UntilNone {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = UntilNone;

            fn expecting(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
                formatter.write_str("two elements")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut items: A,
            ) -> Result<UntilNone, A::Error> {
                core::iter::from_fn(|| items.next_element().transpose())
                    .collect::<Result<_, _>>()
                    .map(UntilNone)
            }
        }

        deserializer.deserialize_tuple(2, Visitor)
    }
}

#[rstest]
#[case::whole(b"\x82\x01\x02", None)]
#[case::whole_and_indefinite(b"\x9f\x01\x02\xff", None)]
#[case::long(b"\x83\x01\x02\x03", Some(1))]
#[case::long_and_indefinite(b"\x9f\x01\x02\x03\xff", Some(3))]
#[case::short_and_indefinite(b"\x9f\x01\xff", Some(3))]
fn a_visitor_that_reads_until_there_are_no_more_gets_no_more_than_it_asks_for(
    #[case] input: &[u8],
    #[case] refused_at: Option<u32>,
) {
    assert_eq!(
        cbor_static::serde::from_slice::<UntilNone>(input)
            .map_err(|error| (error.kind, error.offset)),
        refused_at.map_or_else(
            || Ok(UntilNone(vec![1, 2])),
            |at| { Err((ErrorKind::TypeMismatch, at)) }
        )
    );
}

#[rstest]
#[case::the_two_it_takes(b"\x82\x01\x02", 1)]
#[case::the_two_it_takes_in_a_longer_head(b"\x98\x02\x01\x02", 2)]
#[case::the_two_it_takes_in_an_indefinite_array(b"\x9f\x01\x02\xff", 4)]
#[case::the_three_it_asks_for(b"\x83\x01\x02\x03", 3)]
#[case::the_three_it_asks_for_in_an_indefinite_array(b"\x9f\x01\x02\x03\xff", 3)]
#[case::one(b"\x81\x01", 1)]
#[case::one_in_an_indefinite_array(b"\x9f\x01\xff", 3)]
fn a_visitor_that_takes_two_of_the_three_elements_it_asks_for_is_refused(
    #[case] input: &[u8],
    #[case] offset: u32,
) {
    assert_eq!(
        refused(cbor_static::serde::from_slice::<TwoOfThree>(input)),
        Some((ErrorKind::TypeMismatch, offset))
    );
}

#[rstest]
#[case::the_two_it_takes(b"\x82\x01\x02", ErrorKind::TypeMismatch, 1)]
#[case::the_two_it_takes_in_an_indefinite_array(
    b"\x9f\x01\x02\xff",
    ErrorKind::NotDeterministic,
    1
)]
#[case::the_three_it_asks_for(b"\x83\x01\x02\x03", ErrorKind::TypeMismatch, 3)]
#[case::one(b"\x81\x01", ErrorKind::TypeMismatch, 1)]
fn strict_decoding_refuses_a_visitor_that_takes_two_of_the_three_elements_it_asks_for(
    #[case] input: &[u8],
    #[case] kind: ErrorKind,
    #[case] offset: u32,
) {
    use cbor_static::serde::Deserializer;

    assert_eq!(
        refused(Deserializer::new_strict(input).decode::<TwoOfThree>()),
        Some((kind, offset))
    );
}

#[rstest]
#[case::whole(b"\x82\x01\x02", None)]
#[case::whole_and_indefinite(b"\x9f\x01\x02\xff", Some((ErrorKind::NotDeterministic, 1)))]
#[case::long(b"\x83\x01\x02\x03", Some((ErrorKind::TypeMismatch, 1)))]
#[case::short(b"\x81\x01", Some((ErrorKind::TypeMismatch, 1)))]
fn strict_decoding_gives_a_visitor_that_reads_until_there_are_no_more_no_more_than_it_asks_for(
    #[case] input: &[u8],
    #[case] expected: Option<Refused>,
) {
    use cbor_static::serde::Deserializer;

    assert_eq!(
        Deserializer::new_strict(input)
            .decode()
            .map_err(|error| (error.kind, error.offset)),
        expected.map_or_else(|| Ok(UntilNone(vec![1, 2])), Err)
    );
}
