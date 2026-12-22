//! `#[cbor(min_len = M)]` bounds a field's `len()` from below, alone or beside `max_len`. Decoding a
//! shorter value fails with `OutOfRange` once its string's payload or its container ends; encoding
//! one fails alike. A longer value is still `max_len`'s `LimitExceeded`.

mod common;

use cbor_static::{Encode, ErrorKind};
use common::decode;

fn encode_kind<T: Encode>(value: &T) -> Result<usize, ErrorKind> {
    use cbor_static::to_slice;

    to_slice(value, &mut [0u8; 64]).map_err(|e| e.kind)
}

/// One test per input, decoded against the outcome.
macro_rules! decodes {
    ($ty:ty: $($name:ident: $bytes:expr => $outcome:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(decode::<$ty>($bytes), $outcome);
        }
    )*};
}

/// One test per value, encoded against the outcome.
macro_rules! encodes {
    ($($name:ident: $value:expr => $outcome:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(encode_kind(&$value).map(|_| ()), $outcome);
        }
    )*};
}

#[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
struct Borrowed<'a> {
    #[cbor(min_len = 2)]
    name: &'a str,
    #[cbor(min_len = 1, max_len = 3)]
    raw: &'a [u8],
    #[cbor(min_len = 2)]
    nick: Option<&'a str>,
}

const SHORTEST: Borrowed = Borrowed {
    name: "ab",
    raw: &[1],
    nick: None,
};

#[test]
fn the_shortest_values_round_trip() {
    use common::encode;

    assert_eq!(encode(&SHORTEST), b"\x82\x62ab\x41\x01");
    assert_eq!(decode::<Borrowed>(b"\x82\x62ab\x41\x01"), Ok(SHORTEST));
}

decodes! {
    Borrowed:
    a_text_string_of_two_decodes: b"\x83\x62ab\x41\x01\x62cd" => Ok(Borrowed { nick: Some("cd"), ..SHORTEST });
    a_text_string_of_one_is_out_of_range: b"\x82\x61a\x41\x01" => Err(ErrorKind::OutOfRange);
    an_empty_byte_string_is_out_of_range: b"\x82\x62ab\x40" => Err(ErrorKind::OutOfRange);
    a_byte_string_past_its_maximum_is_over_the_limit: b"\x82\x62ab\x44\x01\x02\x03\x04" => Err(ErrorKind::LimitExceeded);
    a_short_some_is_out_of_range: b"\x83\x62ab\x41\x01\x61c" => Err(ErrorKind::OutOfRange);
    a_null_is_a_none: b"\x83\x62ab\x41\x01\xf6" => Ok(SHORTEST);
    another_type_is_a_mismatch: b"\x82\x01\x41\x01" => Err(ErrorKind::TypeMismatch);
}

encodes! {
    encoding_a_text_string_of_one_is_out_of_range: Borrowed { name: "a", ..SHORTEST } => Err(ErrorKind::OutOfRange);
    encoding_an_empty_byte_string_is_out_of_range: Borrowed { raw: &[], ..SHORTEST } => Err(ErrorKind::OutOfRange);
    encoding_a_byte_string_past_its_maximum_is_over_the_limit: Borrowed { raw: &[0; 4], ..SHORTEST } => Err(ErrorKind::LimitExceeded);
    encoding_a_short_some_is_out_of_range: Borrowed { nick: Some("c"), ..SHORTEST } => Err(ErrorKind::OutOfRange);
}

#[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
struct Ids<'a>(#[cbor(min_len = 1)] &'a [u8]);

#[test]
fn a_positional_field_of_none_is_out_of_range() {
    assert_eq!(decode::<Ids>(b"\x40"), Err(ErrorKind::OutOfRange));
}

#[test]
fn a_positional_field_at_its_minimum_decodes() {
    assert_eq!(decode::<Ids>(b"\x41\x01"), Ok(Ids(&[1])));
}

#[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
enum Suites<'a> {
    Many(#[cbor(min_len = 2)] &'a [u8]),
}

#[test]
fn a_newtype_variant_field_of_one_is_out_of_range() {
    assert_eq!(
        decode::<Suites>(b"\xa1\x64Many\x41\x06"),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn encoding_a_newtype_variant_field_of_one_is_out_of_range() {
    assert_eq!(
        encode_kind(&Suites::Many(&[6])).map(|_| ()),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_short_value_counts_as_written_until_refused() {
    assert_eq!(
        cbor_static::encoded_len(&Borrowed {
            name: "a",
            ..SHORTEST
        })
        .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

#[cfg(feature = "heapless")]
mod bounded {
    use cbor_static::ErrorKind;
    use heapless::{LinearMap, String, Vec};

    use super::encode_kind;

    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    #[cbor(array)]
    struct Owned {
        #[cbor(min_len = 2)]
        name: String<8>,
        #[cbor(min_len = 1, max_len = 2)]
        values: Vec<u16, 4>,
        #[cbor(bytes, min_len = 2)]
        raw: Vec<u8, 4>,
        #[cbor(min_len = 1)]
        map: LinearMap<u8, bool, 2>,
    }

    fn shortest() -> Owned {
        Owned {
            name: String::try_from("ab").expect("fits"),
            values: Vec::from_slice(&[1]).expect("fits"),
            raw: Vec::from_slice(&[7, 8]).expect("fits"),
            map: [(1, true)].into_iter().collect(),
        }
    }

    const SHORTEST: &[u8] = b"\x84\x62ab\x81\x01\x42\x07\x08\xa1\x01\xf5";

    #[test]
    fn the_shortest_containers_round_trip_in_chunks() {
        use crate::common::golden_in_place;

        golden_in_place(&shortest(), SHORTEST);
    }

    /// The first error feeding `bytes` in `chunk`-byte pieces.
    fn refusal(bytes: &[u8], chunk: usize) -> Option<ErrorKind> {
        use cbor_static::Decoder;

        let mut slot = core::mem::MaybeUninit::<Owned>::uninit();
        let mut decoder = Decoder::new(&mut slot);
        bytes
            .chunks(chunk)
            .find_map(|piece| decoder.feed(piece).err().map(|e| e.kind))
    }

    /// One test per input, refused alike whole and in one-byte chunks.
    macro_rules! refused {
        ($($name:ident: $bytes:expr => $kind:expr;)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(
                    (refusal($bytes, $bytes.len()), refusal($bytes, 1)),
                    (Some($kind), Some($kind))
                );
            }
        )*};
    }

    refused! {
        a_string_of_one_is_out_of_range: b"\x84\x61a\x81\x01\x42\x07\x08\xa1\x01\xf5" => ErrorKind::OutOfRange;
        an_indefinite_string_of_one_is_out_of_range: b"\x84\x7f\x61a\xff\x81\x01\x42\x07\x08\xa1\x01\xf5" => ErrorKind::OutOfRange;
        an_empty_sequence_is_out_of_range: b"\x84\x62ab\x80\x42\x07\x08\xa1\x01\xf5" => ErrorKind::OutOfRange;
        an_empty_indefinite_sequence_is_out_of_range: b"\x84\x62ab\x9f\xff\x42\x07\x08\xa1\x01\xf5" => ErrorKind::OutOfRange;
        a_sequence_past_its_maximum_is_over_the_limit: b"\x84\x62ab\x83\x01\x02\x03\x42\x07\x08\xa1\x01\xf5" => ErrorKind::LimitExceeded;
        a_byte_string_of_one_is_out_of_range: b"\x84\x62ab\x81\x01\x41\x07\xa1\x01\xf5" => ErrorKind::OutOfRange;
        an_empty_map_is_out_of_range: b"\x84\x62ab\x81\x01\x42\x07\x08\xa0" => ErrorKind::OutOfRange;
        an_empty_indefinite_map_is_out_of_range: b"\x84\x62ab\x81\x01\x42\x07\x08\xbf\xff" => ErrorKind::OutOfRange;
    }

    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    struct Tags {
        #[cbor(default, min_len = 1)]
        #[serde(skip_serializing_if = "Option::is_none")]
        tags: Option<Vec<u8, 4>>,
    }

    fn tags(bytes: &[u8]) -> Result<Option<usize>, ErrorKind> {
        let mut slot = core::mem::MaybeUninit::<Tags>::uninit();
        cbor_static::decode_into(bytes, &mut slot)
            .map(|tags| tags.tags.as_deref().map(<[u8]>::len))
            .map_err(|e| e.kind)
    }

    /// An absent `Option` takes its default, `None`, which has no length to bound.
    #[test]
    fn an_absent_defaulted_option_is_none() {
        assert_eq!(tags(b"\xa0"), Ok(None));
    }

    #[test]
    fn an_empty_defaulted_option_is_out_of_range() {
        assert_eq!(tags(b"\xa1\x64tags\x80"), Err(ErrorKind::OutOfRange));
    }

    #[test]
    fn a_defaulted_option_at_its_minimum_decodes() {
        assert_eq!(tags(b"\xa1\x64tags\x81\x07"), Ok(Some(1)));
    }

    #[derive(cbor_static::Cbor)]
    #[cbor(max_encoded_len)]
    struct AtLeast {
        #[cbor(min_len = 1)]
        a: Vec<u8, 4>,
        #[cbor(min_len = 1, max_len = 2)]
        b: Vec<u8, 4>,
    }

    #[derive(cbor_static::Cbor)]
    #[cbor(max_encoded_len)]
    struct Unbounded {
        a: Vec<u8, 4>,
        #[cbor(max_len = 2)]
        b: Vec<u8, 4>,
    }

    /// A minimum leaves the longest encoding as it was: the type's own, or `max_len`'s.
    #[test]
    fn a_minimum_leaves_the_longest_encoding_as_it_was() {
        use cbor_static::MaxEncodedLen;

        const {
            assert!(
                <AtLeast as MaxEncodedLen>::MAX_ENCODED_LEN
                    == <Unbounded as MaxEncodedLen>::MAX_ENCODED_LEN
            );
        };
    }

    #[test]
    fn encoding_a_string_of_one_is_out_of_range() {
        assert_eq!(
            encode_kind(&Owned {
                name: String::try_from("a").expect("fits"),
                ..shortest()
            }),
            Err(ErrorKind::OutOfRange)
        );
    }

    #[test]
    fn encoding_an_empty_sequence_is_out_of_range() {
        assert_eq!(
            encode_kind(&Owned {
                values: Vec::new(),
                ..shortest()
            }),
            Err(ErrorKind::OutOfRange)
        );
    }

    #[test]
    fn encoding_a_sequence_past_its_maximum_is_over_the_limit() {
        assert_eq!(
            encode_kind(&Owned {
                values: Vec::from_slice(&[1, 2, 3]).expect("fits"),
                ..shortest()
            }),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[test]
    fn encoding_an_empty_map_is_out_of_range() {
        assert_eq!(
            encode_kind(&Owned {
                map: LinearMap::new(),
                ..shortest()
            }),
            Err(ErrorKind::OutOfRange)
        );
    }
}

#[cfg(feature = "alloc")]
mod allocated {
    extern crate alloc;

    use alloc::collections::BTreeMap;
    use alloc::string::String;
    use alloc::vec::Vec;

    use cbor_static::ErrorKind;

    use super::encode_kind;

    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    #[cbor(array)]
    struct Owned {
        #[cbor(min_len = 2)]
        names: Vec<String>,
        #[cbor(min_len = 1, max_len = 2)]
        map: BTreeMap<u8, String>,
        #[cbor(bytes, min_len = 1)]
        raw: Vec<u8>,
        #[cbor(min_len = 2, max_len = 3)]
        name: String,
    }

    fn shortest() -> Owned {
        Owned {
            names: alloc::vec!["a".into(), "b".into()],
            map: [(1, "x".into())].into_iter().collect(),
            raw: alloc::vec![7],
            name: "ab".into(),
        }
    }

    const SHORTEST: &[u8] = b"\x84\x82\x61a\x61b\xa1\x01\x61x\x41\x07\x62ab";

    #[test]
    fn the_shortest_containers_round_trip() {
        assert_eq!(cbor_static::to_vec(&shortest()).as_deref(), Ok(SHORTEST));
        assert_eq!(cbor_static::from_slice::<Owned>(SHORTEST), Ok(shortest()));
    }

    /// The first error feeding `bytes` in `chunk`-byte pieces; the decoder drops what it had built.
    fn refusal<T: for<'de> cbor_static::Decode<'de>>(
        bytes: &[u8],
        chunk: usize,
    ) -> Option<ErrorKind> {
        let mut slot = core::mem::MaybeUninit::<T>::uninit();
        let mut decoder = cbor_static::Decoder::new(&mut slot);
        bytes
            .chunks(chunk)
            .find_map(|piece| decoder.feed(piece).err().map(|e| e.kind))
    }

    /// One test per input, refused alike whole and in one-byte chunks.
    macro_rules! refused {
        ($($name:ident: $bytes:expr => $kind:expr;)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(
                    (refusal::<Owned>($bytes, $bytes.len()), refusal::<Owned>($bytes, 1)),
                    (Some($kind), Some($kind))
                );
            }
        )*};
    }

    refused! {
        an_indefinite_sequence_of_one_owned_string_is_out_of_range: b"\x84\x9f\x61a\xff\xa1\x01\x61x\x41\x07\x62ab" => ErrorKind::OutOfRange;
        an_empty_indefinite_ordered_map_is_out_of_range: b"\x84\x82\x61a\x61b\xbf\xff\x41\x07\x62ab" => ErrorKind::OutOfRange;
        an_indefinite_string_of_one_is_out_of_range: b"\x84\x82\x61a\x61b\xa1\x01\x61x\x41\x07\x7f\x61a\xff" => ErrorKind::OutOfRange;
        an_indefinite_byte_string_of_none_is_out_of_range: b"\x84\x82\x61a\x61b\xa1\x01\x61x\x5f\xff\x62ab" => ErrorKind::OutOfRange;
        a_sequence_of_one_owned_string_is_out_of_range: b"\x84\x81\x61a\xa1\x01\x61x\x41\x07\x62ab" => ErrorKind::OutOfRange;
        an_empty_ordered_map_is_out_of_range: b"\x84\x82\x61a\x61b\xa0\x41\x07\x62ab" => ErrorKind::OutOfRange;
        an_ordered_map_past_its_maximum_is_over_the_limit: b"\x84\x82\x61a\x61b\xa3\x01\x61x\x02\x61y\x03\x61z\x41\x07\x62ab" => ErrorKind::LimitExceeded;
        an_empty_byte_string_is_out_of_range: b"\x84\x82\x61a\x61b\xa1\x01\x61x\x40\x62ab" => ErrorKind::OutOfRange;
        a_string_of_one_is_out_of_range: b"\x84\x82\x61a\x61b\xa1\x01\x61x\x41\x07\x61a" => ErrorKind::OutOfRange;
        a_string_past_its_maximum_is_over_the_limit: b"\x84\x82\x61a\x61b\xa1\x01\x61x\x41\x07\x64abcd" => ErrorKind::LimitExceeded;
    }

    #[test]
    fn a_string_between_its_minimum_and_maximum_decodes() {
        assert_eq!(
            cbor_static::from_slice::<Owned>(b"\x84\x82\x61a\x61b\xa1\x01\x61x\x41\x07\x63abc"),
            Ok(Owned {
                name: "abc".into(),
                ..shortest()
            })
        );
    }

    #[test]
    fn a_sequence_above_its_minimum_decodes() {
        assert_eq!(
            cbor_static::from_slice::<Owned>(b"\x84\x83\x61a\x61b\x61c\xa1\x01\x61x\x41\x07\x62ab"),
            Ok(Owned {
                names: alloc::vec!["a".into(), "b".into(), "c".into()],
                ..shortest()
            })
        );
    }

    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    #[cbor(array)]
    struct Pairs {
        #[cbor(min_len = 2)]
        map: BTreeMap<u8, String>,
    }

    /// The one entry's owned value is dropped when the map is refused at its end.
    #[test]
    fn an_ordered_map_of_one_owned_entry_is_out_of_range() {
        assert_eq!(
            (
                refusal::<Pairs>(b"\x81\xa1\x01\x61x", 4),
                refusal::<Pairs>(b"\x81\xa1\x01\x61x", 1)
            ),
            (Some(ErrorKind::OutOfRange), Some(ErrorKind::OutOfRange))
        );
    }

    #[test]
    fn encoding_a_sequence_of_one_is_out_of_range() {
        assert_eq!(
            encode_kind(&Owned {
                names: alloc::vec!["a".into()],
                ..shortest()
            }),
            Err(ErrorKind::OutOfRange)
        );
    }

    #[test]
    fn encoding_an_empty_ordered_map_is_out_of_range() {
        assert_eq!(
            encode_kind(&Owned {
                map: BTreeMap::new(),
                ..shortest()
            }),
            Err(ErrorKind::OutOfRange)
        );
    }
}
