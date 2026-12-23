#![cfg(feature = "serde")]
//! A tuple and `[T; N]` are arrays of exactly their length.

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
