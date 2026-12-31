//! `Strict` over raw items and fixed-capacity maps: a raw item's every head is
//! deterministic and its every map's keys rise bytewise, at any depth, and a `LinearMap`'s decoded
//! keys differ and rise bytewise by their encodings, chunk by chunk.

mod common;

use cbor_static::{ErrorKind, RawCbor};

fn strict<'de, T: cbor_static::Decode<'de>>(bytes: &'de [u8]) -> Result<(), ErrorKind> {
    use core::mem::MaybeUninit;

    let mut slot = MaybeUninit::<T>::uninit();
    cbor_static::decode_strict_into(bytes, &mut slot)
        .map(|_| ())
        .map_err(|e| e.kind)
}

/// `depth` arrays, each holding the next, around `innermost`.
fn nested(depth: usize, innermost: &[u8]) -> Vec<u8> {
    [vec![0x81; depth].as_slice(), innermost].concat()
}

#[test]
fn a_raw_item_is_deterministic_throughout() {
    for (bytes, expected) in [
        (b"\xa2\x01\x00\x61a\x00".as_slice(), Ok(())),
        (b"\xa2\x61a\x00\x01\x00", Err(ErrorKind::NotDeterministic)),
        (b"\xa2\x61b\x00\x62aa\x00", Ok(())),
        (b"\xa2\x62aa\x00\x61b\x00", Err(ErrorKind::NotDeterministic)),
        (b"\xa2\x01\x00\x01\x00", Err(ErrorKind::NotDeterministic)),
        (
            b"\x82\xa2\x02\x00\x01\x00\x00",
            Err(ErrorKind::NotDeterministic),
        ),
        (b"\xa1\x01\xa2\x01\x00\x02\x00", Ok(())),
        (
            b"\xa1\x01\xa2\x02\x00\x01\x00",
            Err(ErrorKind::NotDeterministic),
        ),
        (b"\xa2\xc1\x01\x00\xc1\x02\x00", Ok(())),
        (
            b"\xa2\xc1\x02\x00\xc1\x01\x00",
            Err(ErrorKind::NotDeterministic),
        ),
        (b"\x82\x18\x01\x00", Err(ErrorKind::NotDeterministic)),
        (b"\x82\x9f\xff\x00", Err(ErrorKind::NotDeterministic)),
        (
            b"\x81\xfa\x3f\x80\x00\x00",
            Err(ErrorKind::NotDeterministic),
        ),
    ] {
        assert_eq!(strict::<RawCbor>(bytes), expected, "{bytes:x?}");
        assert_eq!(
            common::decode::<RawCbor>(bytes).map(|_| ()),
            Ok(()),
            "not strict: {bytes:x?}"
        );
    }
}

#[test]
fn a_raw_item_nests_to_any_depth_under_strict_and_its_deepest_keys_still_rise() {
    for depth in [9, 64] {
        assert_eq!(
            strict::<RawCbor>(&nested(depth, b"\xa2\x01\x00\x02\x00")),
            Ok(()),
            "{depth}"
        );
        assert_eq!(
            strict::<RawCbor>(&nested(depth, b"\xa2\x02\x00\x01\x00")),
            Err(ErrorKind::NotDeterministic),
            "{depth}"
        );
    }
}

#[test]
fn a_map_ref_needs_rising_keys_under_strict() {
    use cbor_static::MapRef;

    assert_eq!(
        strict::<MapRef<&str, u8>>(b"\xa2\x61a\x01\x61b\x02"),
        Ok(())
    );
    assert_eq!(
        strict::<MapRef<&str, u8>>(b"\xa2\x61b\x01\x61a\x02"),
        Err(ErrorKind::NotDeterministic)
    );
}

#[cfg(feature = "heapless")]
mod linear_map {
    use cbor_static::{ErrorKind, RawCbor};
    use heapless::LinearMap;
    use proptest::prelude::*;
    use rstest::rstest;

    type KindAndOffset = (ErrorKind, u32);

    fn strict_in_chunks<T>(chunk: usize, bytes: &[u8]) -> Result<(), KindAndOffset>
    where
        T: for<'de> cbor_static::Decode<'de>,
    {
        use cbor_static::Decoder;

        let mut slot = core::mem::MaybeUninit::<T>::uninit();
        let mut decoder = Decoder::new_strict(&mut slot);
        bytes
            .chunks(chunk)
            .try_for_each(|piece| decoder.feed(piece).map(|_| ()))
            .and_then(|()| decoder.finish().map(|_| ()))
            .map_err(|e| (e.kind, e.offset))
    }

    type Ints = LinearMap<i32, bool, 4>;
    type Texts = LinearMap<heapless::String<4>, u8, 4>;

    #[rstest]
    #[case::rising_ints(strict_in_chunks::<Ints>, b"\xa3\x01\xf5\x18\x18\xf4\x20\xf5", Ok(()))]
    #[case::falling_ints(
        strict_in_chunks::<Ints>,
        b"\xa2\x20\xf5\x01\xf4",
        Err((ErrorKind::NotDeterministic, 4))
    )]
    #[case::equal_ints(
        strict_in_chunks::<Ints>,
        b"\xa2\x01\xf5\x01\xf4",
        Err((ErrorKind::NotDeterministic, 4))
    )]
    #[case::rising_texts(strict_in_chunks::<Texts>, b"\xa2\x61b\x01\x62aa\x02", Ok(()))]
    #[case::falling_texts(
        strict_in_chunks::<Texts>,
        b"\xa2\x62aa\x02\x61b\x01",
        Err((ErrorKind::NotDeterministic, 7))
    )]
    fn its_keys_rise_by_their_encoding_in_any_chunks(
        #[values(1, 2, 3, 4, 5, 6, 7, 8)] chunk: usize,
        #[case] strictly: fn(usize, &[u8]) -> Result<(), KindAndOffset>,
        #[case] bytes: &[u8],
        #[case] expected: Result<(), KindAndOffset>,
    ) {
        assert_eq!(strictly(chunk, bytes), expected);
    }

    #[test]
    fn a_key_with_nesting_is_compared_on_the_map_own_spare_frames() {
        use super::strict;

        type Pairs = LinearMap<(u8, u8), u8, 4>;
        assert_eq!(
            strict::<Pairs>(b"\xa2\x82\x01\x02\x00\x82\x01\x03\x00"),
            Ok(())
        );
        assert_eq!(
            strict::<Pairs>(b"\xa2\x82\x01\x03\x00\x82\x01\x02\x00"),
            Err(ErrorKind::NotDeterministic)
        );
        let mut slot = core::mem::MaybeUninit::<Pairs>::uninit();
        assert_eq!(
            cbor_static::decode_into(b"\xa2\x82\x01\x03\x00\x82\x01\x02\x00", &mut slot)
                .map(|map| map.len())
                .map_err(|e| e.kind),
            Ok(2)
        );
    }

    /// How many entries a map keeps, or its error's kind and offset.
    type Kept = Result<usize, (ErrorKind, u32)>;

    fn kept(decoded: Result<&LinearMap<RawCbor<'_>, u8, 6>, cbor_static::Error>) -> Kept {
        decoded.map(LinearMap::len).map_err(|e| (e.kind, e.offset))
    }

    fn by_default(bytes: &[u8]) -> Kept {
        kept(cbor_static::from_slice(bytes).as_ref().map_err(|e| *e))
    }

    fn strictly_into(bytes: &[u8]) -> Kept {
        let mut slot = core::mem::MaybeUninit::uninit();
        kept(cbor_static::decode_strict_into(bytes, &mut slot).map(|map| &*map))
    }

    fn strictly_partial(bytes: &[u8]) -> Kept {
        kept(
            cbor_static::from_slice_partial_strict(bytes)
                .as_ref()
                .map(|(map, _)| map)
                .map_err(|e| *e),
        )
    }

    fn strictly_by_item(bytes: &[u8]) -> Kept {
        use cbor_static::{Decoder, from_slice_partial};

        let mut slot = core::mem::MaybeUninit::uninit();
        let mut decoder = Decoder::new_strict(&mut slot);
        kept(
            core::iter::successors(Some(bytes.split_at(1)), |&(_, rest)| {
                from_slice_partial::<RawCbor>(rest)
                    .ok()
                    .map(|(item, rest)| (item.as_bytes(), rest))
            })
            .try_for_each(|(item, _)| decoder.feed(item).map(|_| ()))
            .and_then(|()| decoder.finish().map(|map| &*map)),
        )
    }

    #[rstest]
    #[case::neighbours(b"\xa2\xf9\x00\x00\x00\xf9\x80\x00\x01", 8)]
    #[case::one_apart(b"\xa3\xf9\x00\x00\x00\xf9\x3c\x00\x01\xf9\x80\x00\x02", 12)]
    #[case::in_arrays(b"\xa2\x81\xf9\x00\x00\x00\x81\xf9\x80\x00\x01", 10)]
    #[case::in_arrays_one_apart(
        b"\xa3\x81\xf9\x00\x00\x00\x81\xf9\x3c\x00\x01\x81\xf9\x80\x00\x02",
        15
    )]
    fn zeros_of_both_signs_are_one_key_though_their_encodings_rise(
        #[values(strictly_into, strictly_partial, strictly_by_item)] strictly: fn(&[u8]) -> Kept,
        #[case] bytes: &[u8],
        #[case] offset: u32,
    ) {
        let refused = Err((ErrorKind::DuplicateKey, offset));
        assert_eq!((strictly(bytes), by_default(bytes)), (refused, refused));
    }

    #[rstest]
    fn different_keys_whose_encodings_rise_are_all_kept(
        #[values(strictly_into, strictly_partial, strictly_by_item)] strictly: fn(&[u8]) -> Kept,
    ) {
        assert_eq!(
            strictly(b"\xa3\xf9\x00\x00\x00\xf9\x3c\x00\x01\xf9\x40\x00\x02"),
            Ok(3)
        );
    }

    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    struct Number(f64);

    impl Eq for Number {}

    #[rstest]
    #[case::neighbours(b"\xa2\xf9\x00\x00\x00\xf9\x80\x00\x01")]
    #[case::one_apart(b"\xa3\xf9\x00\x00\x00\xf9\x3c\x00\x01\xf9\x80\x00\x02")]
    fn a_users_equal_keys_are_one_in_any_chunks(
        #[values(1, 2, 3, 13)] chunk: usize,
        #[case] bytes: &[u8],
    ) {
        use cbor_static::Decoder;

        let mut slot = core::mem::MaybeUninit::<LinearMap<Number, u8, 4>>::uninit();
        let mut decoder = Decoder::new_strict(&mut slot);
        assert_eq!(
            bytes
                .chunks(chunk)
                .try_for_each(|piece| decoder.feed(piece).map(|_| ()))
                .map_err(|e| e.kind),
            Err(ErrorKind::DuplicateKey)
        );
    }

    /// 0.0, 1.0 and -0.0, in an array of one and alone, in the order that their encodings rise.
    const RISING: [&[u8]; 6] = [
        b"\x81\xf9\x00\x00",
        b"\x81\xf9\x3c\x00",
        b"\x81\xf9\x80\x00",
        b"\xf9\x00\x00",
        b"\xf9\x3c\x00",
        b"\xf9\x80\x00",
    ];

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: if cfg!(miri) { 4 } else { 256 },
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        #[test]
        fn of_rising_zeros_and_ones_strict_keeps_and_refuses_what_the_default_does(
            keys in proptest::sample::subsequence(&RISING, 0..=RISING.len()),
        ) {
            let bytes = keys.iter().zip(0u8..).fold(
                vec![0xa0 + u8::try_from(keys.len()).expect("at most 6 keys")],
                |map, (key, value)| [map.as_slice(), key, &[value]].concat(),
            );
            prop_assert_eq!(strictly_into(&bytes), by_default(&bytes));
        }
    }
}
