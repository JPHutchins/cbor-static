#![forbid(unsafe_code)]
//! `#[cbor(other)]`: a map's entries that no field claims go to the struct's one
//! `other` field, which counts them (`Skipped`) or captures each whole (`Vec<RawEntry>`), and writes
//! the captured ones back in its place, verbatim.

mod common;

use cbor_static::{Cbor, ErrorKind, Skipped};
use common::{chunked_decode, decode, encode};

/// `id`, an integer key, `seq`, an array key and a text key: three entries no field claims.
const UNKNOWN: &[u8] = b"\xa5\x62id\x01\x05\x06\x63seq\x02\x81\x01\x61v\x61x\xf5";

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Counting {
    id: u8,
    #[cbor(other)]
    unknown: Skipped,
    seq: u8,
}

#[test]
fn skipped_counts_unknown_entries_in_any_chunks_and_is_never_written() {
    for chunk in 1..=UNKNOWN.len() {
        let counted = chunked_decode::<Counting>(UNKNOWN, chunk).expect("decodes");
        assert_eq!(
            (counted.id, counted.seq, counted.unknown.count()),
            (1, 2, 3),
            "chunks of {chunk}"
        );
    }
    assert_eq!(
        decode::<Counting>(b"\xa2\x62id\x01\x63seq\x02").map(|c| c.unknown.count()),
        Ok(0)
    );
    assert_eq!(
        encode(&decode::<Counting>(UNKNOWN).expect("decodes")),
        b"\xa2\x62id\x01\x63seq\x02"
    );
}

/// A counted entry's value is checked alike whether one chunk holds the entry, which is then walked
/// once, or chunks split it, which the chunked skip then walks.
#[test]
fn a_counted_entrys_malformed_value_fails_alike_in_any_chunks() {
    let cases: [(&[u8], ErrorKind); 6] = [
        (b"\x62\xff\xfe", ErrorKind::InvalidUtf8),
        (b"\x7f\x62\xff\xfe\xff", ErrorKind::InvalidUtf8),
        (b"\x7f\x41a\xff", ErrorKind::NotWellFormed),
        (b"\x7f\x61a\x7f\x61b\xff\xff", ErrorKind::NotWellFormed),
        (b"\x1c", ErrorKind::NotWellFormed),
        (b"\xf8\x10", ErrorKind::NotWellFormed),
    ];
    for (value, error) in cases {
        let input = [b"\xa3\x62id\x01\x61z".as_slice(), value, b"\x63seq\x02"].concat();
        for chunk in 1..=input.len() {
            assert_eq!(
                chunked_decode::<Counting>(&input, chunk),
                Err(error),
                "{value:02x?} in chunks of {chunk}"
            );
        }
    }
}

/// A `skip`ped field and an `other` field have reserved names no key matches, so neither clashes
/// with the other, nor two `skip`ped fields with each other.
#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Reserved {
    id: u8,
    #[serde(skip)]
    cache: u8,
    #[cbor(other)]
    unknown: Skipped,
    #[serde(skip)]
    spare: u8,
}

#[test]
fn skipped_and_other_fields_share_no_key() {
    let reserved = decode::<Reserved>(UNKNOWN).expect("decodes");
    assert_eq!(
        (
            reserved.id,
            reserved.cache,
            reserved.spare,
            reserved.unknown.count()
        ),
        (1, 0, 0, 4)
    );
    assert_eq!(encode(&reserved), b"\xa1\x62id\x01");
}

#[test]
fn strict_rejects_an_unknown_entry_though_other_would_take_it() {
    use common::decode_strict;

    assert_eq!(
        decode_strict::<Counting>(b"\xa3\x61z\x03\x62id\x01\x63seq\x02"),
        Err(ErrorKind::UnknownField)
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(deterministic)]
struct SortedCounting {
    seq: u8,
    #[cbor(other)]
    unknown: Skipped,
    id: u8,
}

#[test]
fn a_deterministic_struct_may_count_what_it_never_writes() {
    let counted = decode::<SortedCounting>(UNKNOWN).expect("decodes");
    assert_eq!(counted.unknown.count(), 3);
    assert_eq!(encode(&counted), b"\xa2\x62id\x01\x63seq\x02");
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Labelled {
    #[cbor(key = 1)]
    alg: i8,
    #[cbor(other)]
    unknown: Skipped,
}

#[test]
fn integer_keyed_and_mixed_maps_take_unknown_entries_too() {
    assert_eq!(
        decode::<Labelled>(b"\xa3\x01\x26\x61a\x00\x02\x00").map(|l| (l.alg, l.unknown.count())),
        Ok((-7, 2))
    );
}

#[cfg(feature = "heapless")]
mod captured {
    use core::mem::MaybeUninit;

    use cbor_static::{Cbor, ErrorKind, RawEntry, decode_into};
    use heapless::Vec;

    use super::UNKNOWN;
    use super::common::encode;

    #[derive(Cbor, Debug, PartialEq)]
    struct Header<'a> {
        id: u8,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>, 3>,
        seq: u8,
    }

    fn entries<'a>(header: &Header<'a>) -> std::vec::Vec<(&'a [u8], &'a [u8])> {
        header
            .rest
            .iter()
            .map(|entry| (entry.key.as_bytes(), entry.value.as_bytes()))
            .collect()
    }

    #[test]
    fn captured_entries_keep_their_bytes_and_are_written_in_their_fields_place() {
        use super::common::chunked_encode;

        let mut slot = MaybeUninit::uninit();
        let header: &mut Header = decode_into(UNKNOWN, &mut slot).expect("decodes");
        assert_eq!((header.id, header.seq), (1, 2));
        assert_eq!(
            entries(header),
            [
                (b"\x05".as_slice(), b"\x06".as_slice()),
                (b"\x81\x01", b"\x61v"),
                (b"\x61x", b"\xf5"),
            ]
        );
        let written = b"\xa5\x62id\x01\x05\x06\x81\x01\x61v\x61x\xf5\x63seq\x02";
        for chunk in 1..=written.len() {
            assert_eq!(
                chunked_encode(&*header, chunk),
                written,
                "chunks of {chunk}"
            );
        }
        let mut slot = MaybeUninit::uninit();
        let again: &mut Header = decode_into(written, &mut slot).expect("decodes");
        assert_eq!(encode(&*again), written);
    }

    #[test]
    fn a_captured_entry_split_across_chunks_needs_contiguous_input() {
        use cbor_static::Decoder;

        let mut slot = MaybeUninit::<Header>::uninit();
        let mut decoder = Decoder::new(&mut slot);
        assert_eq!(
            decoder.feed(&UNKNOWN[..6]).map_err(|e| e.kind),
            Err(ErrorKind::NeedContiguous)
        );
    }

    #[test]
    fn one_entry_more_than_the_vec_holds_exceeds_its_limit() {
        let mut slot = MaybeUninit::<Header>::uninit();
        assert_eq!(
            decode_into(
                b"\xa6\x62id\x01\x63seq\x02\x00\x00\x01\x00\x02\x00\x03\x00",
                &mut slot
            )
            .map(|_| ())
            .map_err(|e| e.kind),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Body<'a> {
        a: u8,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>, 2>,
    }

    #[derive(Cbor, Debug, PartialEq)]
    #[serde(tag = "t", content = "c")]
    enum Adjacent<'a> {
        V(Body<'a>),
    }

    #[derive(Cbor, Debug, PartialEq)]
    enum External<'a> {
        V(Body<'a>),
    }

    #[derive(Cbor, Debug, PartialEq)]
    #[serde(untagged)]
    enum Untagged<'a> {
        Flag(bool),
        V(Body<'a>),
    }

    /// A payload whose own map holds its entries captures only its own unknown entry, and writes a
    /// head that counts it, whichever enum carries it; only an internally tagged enum, whose tag
    /// joins the payload's map, takes no `other` payload.
    #[test]
    fn a_payload_with_its_own_map_captures_only_its_own_unknown_entries() {
        let payload = b"\xa2\x61a\x01\x61z\x02";
        let cases: [std::vec::Vec<u8>; 3] = [
            [b"\xa2\x61t\x61V\x61c".as_slice(), payload].concat(),
            [b"\xa1\x61V".as_slice(), payload].concat(),
            payload.to_vec(),
        ];
        let mut slot = MaybeUninit::uninit();
        let adjacent: &mut Adjacent = decode_into(&cases[0], &mut slot).expect("decodes");
        let Adjacent::V(body) = &*adjacent;
        assert_eq!((body.a, body.rest.len()), (1, 1));
        assert_eq!(encode(&*adjacent), cases[0]);
        let mut slot = MaybeUninit::uninit();
        let external: &mut External = decode_into(&cases[1], &mut slot).expect("decodes");
        let External::V(body) = &*external;
        assert_eq!((body.a, body.rest.len()), (1, 1));
        assert_eq!(encode(&*external), cases[1]);
        let mut slot = MaybeUninit::uninit();
        let untagged: &mut Untagged = decode_into(&cases[2], &mut slot).expect("decodes");
        let Untagged::V(body) = &*untagged else {
            panic!("the payload's variant");
        };
        assert_eq!((body.a, body.rest.len()), (1, 1));
        assert_eq!(encode(&*untagged), cases[2]);
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Extra<'a> {
        tag: u8,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>, 2>,
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Parent<'a> {
        id: u8,
        #[serde(flatten)]
        extra: Extra<'a>,
    }

    #[test]
    fn a_flattened_structs_other_field_takes_its_parents_unknown_entries() {
        let mut slot = MaybeUninit::uninit();
        let parent: &mut Parent =
            decode_into(b"\xa3\x62id\x01\x61z\x03\x63tag\x02", &mut slot).expect("decodes");
        assert_eq!((parent.id, parent.extra.tag), (1, 2));
        assert_eq!(parent.extra.rest[0].key.as_bytes(), b"\x61z");
        assert_eq!(encode(&*parent), b"\xa3\x62id\x01\x63tag\x02\x61z\x03");
    }
}

/// An `other` capture refuses a key it already holds, compared as a field's key is.
#[cfg(feature = "heapless")]
mod repeated {
    use core::mem::MaybeUninit;

    use cbor_static::{Cbor, Decoder, ErrorKind, RawEntry, decode_into};
    use heapless::Vec;

    /// An integer-keyed map, whose text keys are unknown entries too.
    #[derive(Cbor, Debug)]
    struct Labels<'a> {
        #[cbor(key = 1)]
        alg: Option<i8>,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>, 4>,
    }

    /// A text-keyed map, whose text keys are matched before they are captured.
    #[derive(Cbor, Debug)]
    struct Named<'a> {
        id: Option<u8>,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>, 4>,
    }

    const REST: u16 = crate::common::lean::field(1);

    fn labels(bytes: &[u8]) -> Result<usize, (ErrorKind, u16, u32)> {
        let mut slot = MaybeUninit::uninit();
        decode_into::<Labels>(bytes, &mut slot)
            .map(|labels| labels.rest.len())
            .map_err(|e| (e.kind, e.field, e.offset))
    }

    fn named(bytes: &[u8]) -> Result<usize, (ErrorKind, u16, u32)> {
        let mut slot = MaybeUninit::uninit();
        decode_into::<Named>(bytes, &mut slot)
            .map(|named| named.rest.len())
            .map_err(|e| (e.kind, e.field, e.offset))
    }

    /// `bytes` fed one piece per `cut`, each entry whole in its piece.
    fn labels_in_pieces(bytes: &[u8], cuts: &[usize]) -> Result<usize, (ErrorKind, u16, u32)> {
        use cbor_static::Fed;

        let mut slot = MaybeUninit::<Labels>::uninit();
        let mut decoder = Decoder::new(&mut slot);
        [0].iter()
            .chain(cuts)
            .zip(cuts.iter().chain([&bytes.len()]))
            .try_for_each(|(&start, &end)| decoder.feed(&bytes[start..end]).map(|_: Fed| ()))
            .and_then(|()| decoder.finish().map(|labels| labels.rest.len()))
            .map_err(|e| (e.kind, e.field, e.offset))
    }

    macro_rules! cases {
        ($decode:ident: $($name:ident: $bytes:expr => $expected:expr;)*) => {$(
            #[test]
            fn $name() {
                assert_eq!($decode($bytes), $expected);
            }
        )*};
    }

    mod refused {
        use super::{ErrorKind, REST, labels, named};

        cases! { labels:
            a_negative_label: b"\xa2\x20\x01\x20\x02" => Err((ErrorKind::DuplicateKey, REST, 4));
            a_label_in_a_wider_head: b"\xa2\x20\x01\x38\x00\x02" => Err((ErrorKind::DuplicateKey, REST, 5));
            a_text_key: b"\xa2\x61z\x01\x61z\x02" => Err((ErrorKind::DuplicateKey, REST, 6));
            a_text_key_of_a_wider_length: b"\xa2\x61z\x01\x78\x01z\x02" => Err((ErrorKind::DuplicateKey, REST, 7));
            an_array_key: b"\xa2\x81\x01\x01\x81\x01\x02" => Err((ErrorKind::DuplicateKey, REST, 6));
            an_indefinite_text_key: b"\xa2\x7f\x61z\xff\x01\x7f\x61z\xff\x02" => Err((ErrorKind::DuplicateKey, REST, 10));
            a_label_past_a_named_one: b"\xa3\x20\x01\x01\x26\x20\x02" => Err((ErrorKind::DuplicateKey, REST, 6));
            a_label_once_the_capture_is_full: b"\xa5\x20\x00\x21\x00\x22\x00\x23\x00\x20\x00" => Err((ErrorKind::DuplicateKey, REST, 10));
            a_non_preferred_head_nested_in_a_key: b"\xa2\x81\x01\x01\x81\x18\x01\x02" => Err((ErrorKind::DuplicateKey, REST, 7));
            one_float_in_two_widths: b"\xa2\xf9\x3c\x00\x01\xfa\x3f\x80\x00\x00\x02" => Err((ErrorKind::DuplicateKey, REST, 10));
            negative_and_positive_zero: b"\xa2\xf9\x80\x00\x01\xf9\x00\x00\x02" => Err((ErrorKind::DuplicateKey, REST, 8));
            definite_and_indefinite_text: b"\xa2\x61z\x01\x7f\x61z\xff\x02" => Err((ErrorKind::DuplicateKey, REST, 8));
            definite_and_indefinite_empty_arrays: b"\xa2\x80\x01\x9f\xff\x02" => Err((ErrorKind::DuplicateKey, REST, 5));
            maps_of_one_count_in_another_order: b"\xa2\xa2\x00\x00\x01\x01\x01\xa2\x01\x01\x00\x00\x02" => Err((ErrorKind::Unsupported, REST, 12));
        }

        cases! { named:
            a_matched_text_key: b"\xa2\x61z\x01\x61z\x02" => Err((ErrorKind::DuplicateKey, REST, 6));
            a_matched_text_key_past_a_named_one: b"\xa3\x61z\x01\x62id\x07\x61z\x02" => Err((ErrorKind::DuplicateKey, REST, 10));
        }
    }

    mod refused_in_pieces {
        use super::{ErrorKind, REST, labels_in_pieces};

        #[test]
        fn a_text_key_one_piece_per_entry() {
            assert_eq!(
                labels_in_pieces(b"\xa2\x61z\x01\x61z\x02", &[4]),
                Err((ErrorKind::DuplicateKey, REST, 6))
            );
        }

        /// A capture takes an entry only from a chunk that holds it whole.
        #[test]
        fn a_cut_inside_a_text_key_needs_contiguous_input() {
            assert_eq!(
                labels_in_pieces(b"\xa2\x61z\x01\x61z\x02", &[2]),
                Err((ErrorKind::NeedContiguous, REST, 2))
            );
        }

        #[test]
        fn a_negative_label_one_piece_per_entry() {
            assert_eq!(
                labels_in_pieces(b"\xa2\x20\x01\x20\x02", &[3]),
                Err((ErrorKind::DuplicateKey, REST, 4))
            );
        }
    }

    /// Distinct keys.
    mod captured {
        use super::labels;

        cases! { labels:
            distinct_labels: b"\xa2\x20\x01\x21\x02" => Ok(2);
            an_unsigned_and_a_negative_label_of_one_argument: b"\xa2\x00\x01\x20\x02" => Ok(2);
            text_and_bytes_of_one_content: b"\xa2\x61z\x01\x41z\x02" => Ok(2);
            false_and_the_half_float_of_its_bits: b"\xa2\xf4\x01\xf9\x00\x14\x02" => Ok(2);
            maps_of_other_counts: b"\xa2\xa1\x00\x00\x01\xa2\x00\x00\x01\x01\x02" => Ok(2);
        }
    }

    /// A text key that overflows the capture is reported past the whole key.
    #[test]
    fn an_overflowing_text_key_is_reported_past_it() {
        assert_eq!(
            named(b"\xa5\x61a\x00\x61b\x00\x61c\x00\x61d\x00\x61e\x00"),
            Err((ErrorKind::LimitExceeded, REST, 15))
        );
    }

    /// Strict refuses the first unknown entry before any can repeat.
    mod strict {
        use super::{ErrorKind, Labels, MaybeUninit};

        /// Its key's head is all of the entry this chunk holds.
        #[test]
        fn a_text_key_whose_value_is_still_to_come() {
            use super::Decoder;

            let mut slot = MaybeUninit::<Labels>::uninit();
            assert_eq!(
                Decoder::new_strict(&mut slot)
                    .feed(b"\xa2\x61z")
                    .map(|_| ())
                    .map_err(|e| (e.kind, e.offset)),
                Err((ErrorKind::UnknownField, 2))
            );
        }

        fn strict(bytes: &[u8]) -> Result<usize, (ErrorKind, u32)> {
            use cbor_static::decode_strict_into;

            let mut slot = MaybeUninit::uninit();
            decode_strict_into::<Labels>(bytes, &mut slot)
                .map(|labels| labels.rest.len())
                .map_err(|e| (e.kind, e.offset))
        }

        cases! { strict:
            a_negative_label: b"\xa2\x20\x01\x20\x02" => Err((ErrorKind::UnknownField, 2));
            a_label_in_a_wider_head: b"\xa2\x20\x01\x38\x00\x02" => Err((ErrorKind::UnknownField, 2));
            a_text_key: b"\xa2\x61z\x01\x61z\x02" => Err((ErrorKind::UnknownField, 2));
        }
    }
}

#[cfg(feature = "alloc")]
mod allocated {
    use cbor_static::{Cbor, ErrorKind, RawEntry, from_slice};

    use super::UNKNOWN;
    use super::common::encode;

    #[derive(Cbor, Debug, PartialEq)]
    struct Header<'a> {
        id: u8,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>>,
        seq: u8,
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Extra<'a> {
        tag: u8,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>>,
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Parent<'a> {
        id: u8,
        #[serde(flatten)]
        extra: Extra<'a>,
    }

    #[test]
    fn every_unknown_entry_is_captured_and_written_in_its_fields_place() {
        use super::common::chunked_encode;

        let header: Header = from_slice(UNKNOWN).expect("decodes");
        assert_eq!(
            header
                .rest
                .iter()
                .map(|entry| (entry.key.as_bytes(), entry.value.as_bytes()))
                .collect::<Vec<_>>(),
            [
                (b"\x05".as_slice(), b"\x06".as_slice()),
                (b"\x81\x01", b"\x61v"),
                (b"\x61x", b"\xf5"),
            ]
        );
        let written = b"\xa5\x62id\x01\x05\x06\x81\x01\x61v\x61x\xf5\x63seq\x02";
        for chunk in 1..=written.len() {
            assert_eq!(chunked_encode(&header, chunk), written, "chunks of {chunk}");
        }
        assert_eq!(
            from_slice::<Header>(written).as_ref().map(encode),
            Ok(written.to_vec())
        );
        let many: Header = from_slice(b"\xa6\x62id\x01\x63seq\x02\x00\x00\x01\x00\x02\x00\x03\x00")
            .expect("decodes");
        assert_eq!(many.rest.len(), 4);
    }

    #[test]
    fn a_captured_entry_split_across_chunks_needs_contiguous_input() {
        use cbor_static::{Decode, Decoder};
        use core::mem::MaybeUninit;

        const { assert!(<Header<'_> as Decode<'_>>::CONTIGUOUS) };
        let mut slot = MaybeUninit::<Header>::uninit();
        let mut decoder = Decoder::new(&mut slot);
        assert_eq!(
            decoder.feed(&UNKNOWN[..6]).map_err(|e| e.kind),
            Err(ErrorKind::NeedContiguous)
        );
    }

    #[derive(Cbor, Debug)]
    struct Labels<'a> {
        #[cbor(key = 1)]
        alg: Option<i8>,
        #[cbor(other)]
        rest: Vec<RawEntry<'a>>,
    }

    const REST: u16 = crate::common::lean::field(1);

    fn labels(bytes: &[u8]) -> Result<usize, (ErrorKind, u16, u32)> {
        from_slice::<Labels>(bytes)
            .map(|labels| labels.rest.len())
            .map_err(|e| (e.kind, e.field, e.offset))
    }

    /// `count` distinct unsigned labels from 2 in three-byte heads, then `last`, in a map of them all.
    fn many_labels(count: u16, last: &[u8]) -> Vec<u8> {
        [
            [0xb9].as_slice(),
            &(count + 1).to_be_bytes(),
            &(2..count + 2)
                .flat_map(|label| [[0x19].as_slice(), &label.to_be_bytes(), &[0xf6]].concat())
                .collect::<Vec<u8>>(),
            last,
            &[0xf6],
        ]
        .concat()
    }

    const MANY: u16 = if cfg!(miri) { 64 } else { 2048 };

    macro_rules! cases {
        ($($name:ident: $bytes:expr => $expected:expr;)*) => {$(
            #[test]
            fn $name() {
                assert_eq!(labels($bytes), $expected);
            }
        )*};
    }

    /// Each key is refused when the capture already holds it, compared as a field's key is,
    /// and what the capture took is dropped.
    mod refused {
        use super::{ErrorKind, REST, labels};

        cases! {
            a_negative_label: b"\xa2\x20\x01\x20\x02" => Err((ErrorKind::DuplicateKey, REST, 4));
            a_label_in_a_wider_head: b"\xa2\x20\x01\x38\x00\x02" => Err((ErrorKind::DuplicateKey, REST, 5));
            a_text_key: b"\xa2\x61z\x01\x61z\x02" => Err((ErrorKind::DuplicateKey, REST, 6));
            an_array_key_after_others: b"\xa4\x81\x01\x01\x61z\x02\x20\x03\x81\x01\x04" => Err((ErrorKind::DuplicateKey, REST, 11));
        }
    }

    /// The capture is unbounded, and checks each key against every key it holds before it.
    #[test]
    fn an_unbounded_capture_checks_each_key_against_every_earlier_one() {
        assert_eq!(
            labels(&many_labels(MANY, b"\x20")),
            Ok(usize::from(MANY) + 1)
        );
        let repeated = many_labels(MANY, b"\x02");
        assert_eq!(
            labels(&repeated),
            Err((
                ErrorKind::DuplicateKey,
                REST,
                u32::try_from(repeated.len() - 1).expect("fits")
            ))
        );
    }

    #[test]
    fn a_flattened_structs_other_field_takes_its_parents_unknown_entries() {
        let parent: Parent =
            from_slice(b"\xa4\x62id\x01\x61z\x03\x63tag\x02\x61y\x04").expect("decodes");
        assert_eq!(
            (parent.id, parent.extra.tag, parent.extra.rest.len()),
            (1, 2, 2)
        );
        assert_eq!(
            encode(&parent),
            b"\xa4\x62id\x01\x63tag\x02\x61z\x03\x61y\x04"
        );
    }
}

#[cfg(any(feature = "heapless", feature = "alloc"))]
macro_rules! written_cases {
    ($encode:ident: $($name:ident: $field:expr, $entries:expr => $expected:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!($encode($field, $entries), $expected);
        }
    )*};
}

#[cfg(any(feature = "heapless", feature = "alloc"))]
macro_rules! agreed_cases {
    ($($name:ident: $field:expr, $entries:expr => $written:expr;)*) => {$(
        #[test]
        fn $name() {
            let entries: &[(&[u8], &[u8])] = $entries;
            let written = labels($field, entries).expect("encodes");
            assert_eq!(
                (written.as_slice(), decoded_again(&written)),
                ($written.as_slice(), Ok(entries.len()))
            );
        }
    )*};
}

/// A struct refuses to write a captured entry whose key one of its fields claims or an earlier
/// captured entry holds, compared as the decoder compares them.
#[cfg(any(feature = "heapless", feature = "alloc"))]
macro_rules! written_keys {
    () => {
        use cbor_static::{Cbor, Encoder, ErrorKind, Progress, RawCbor, RawEntry, to_slice};

        use crate::common::decode;

        #[derive(Cbor, Debug)]
        struct Labels<'a> {
            #[cbor(key = 1)]
            #[serde(skip_serializing_if = "Option::is_none")]
            alg: Option<i8>,
            #[cbor(other)]
            rest: Rest<'a>,
        }

        #[derive(Cbor, Debug)]
        struct Named<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            id: Option<u8>,
            #[cbor(other)]
            rest: Rest<'a>,
        }

        #[derive(Cbor, Debug)]
        struct Trailing<'a> {
            #[cbor(other)]
            rest: Rest<'a>,
            #[cbor(key = 1)]
            alg: i8,
        }

        #[derive(Cbor, Debug)]
        struct Nullable<'a> {
            #[cbor(key = 1)]
            alg: Option<i8>,
            #[cbor(other)]
            rest: Rest<'a>,
        }

        /// An integer-keyed map, whose text keys are unknown entries too.
        #[derive(Cbor, Debug)]
        struct SkippingLabels<'a> {
            #[cbor(key = 1)]
            #[serde(skip_serializing_if = "Option::is_none")]
            alg: Option<i8>,
            #[serde(skip)]
            cache: u8,
            #[cbor(other)]
            rest: Rest<'a>,
        }

        #[derive(Cbor, Debug)]
        struct Skipping<'a> {
            #[serde(skip)]
            cache: u8,
            #[cbor(other)]
            rest: Rest<'a>,
        }

        #[derive(Cbor, Debug)]
        struct Extra<'a> {
            tag: u8,
            #[cbor(other)]
            rest: Rest<'a>,
        }

        #[derive(Cbor, Debug)]
        struct Parent<'a> {
            id: u8,
            #[serde(flatten)]
            extra: Extra<'a>,
        }

        #[derive(Cbor, Debug)]
        enum External<'a> {
            V(Extra<'a>),
        }

        const REST: u16 = crate::common::lean::field(1);

        fn raw(bytes: &'static [u8]) -> RawCbor<'static> {
            decode(bytes).expect("an item")
        }

        fn rest(entries: &[(&'static [u8], &'static [u8])]) -> Rest<'static> {
            entries
                .iter()
                .map(|&(key, value)| RawEntry {
                    key: raw(key),
                    value: raw(value),
                })
                .collect()
        }

        fn written<T: cbor_static::Encode>(value: &T) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            let mut out = [0u8; 64];
            to_slice(value, &mut out)
                .map(|len| out[..len].to_vec())
                .map_err(|e| (e.kind, e.field, e.offset))
        }

        fn labels(
            alg: Option<i8>,
            entries: &[(&'static [u8], &'static [u8])],
        ) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            written(&Labels {
                alg,
                rest: rest(entries),
            })
        }

        fn named(
            id: Option<u8>,
            entries: &[(&'static [u8], &'static [u8])],
        ) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            written(&Named {
                id,
                rest: rest(entries),
            })
        }

        fn trailing(
            alg: i8,
            entries: &[(&'static [u8], &'static [u8])],
        ) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            written(&Trailing {
                rest: rest(entries),
                alg,
            })
        }

        fn nullable(
            alg: Option<i8>,
            entries: &[(&'static [u8], &'static [u8])],
        ) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            written(&Nullable {
                alg,
                rest: rest(entries),
            })
        }

        fn flattened(
            id: u8,
            entries: &[(&'static [u8], &'static [u8])],
        ) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            written(&Parent {
                id,
                extra: Extra {
                    tag: 2,
                    rest: rest(entries),
                },
            })
        }

        fn external(
            tag: u8,
            entries: &[(&'static [u8], &'static [u8])],
        ) -> Result<Vec<u8>, (ErrorKind, u16, u32)> {
            written(&External::V(Extra {
                tag,
                rest: rest(entries),
            }))
        }

        fn decoded_again(bytes: &[u8]) -> Result<usize, ErrorKind> {
            cbor_static::from_slice::<Labels>(bytes)
                .map(|labels| labels.rest.len())
                .map_err(|e| e.kind)
        }

        mod refused {
            use super::{ErrorKind, REST, external, flattened, labels, named, nullable, trailing};

            written_cases! { labels:
                a_written_label: Some(-7), &[(b"\x01", b"\x26")] => Err((ErrorKind::DuplicateKey, REST, 3));
                the_label_of_a_field_not_written: None, &[(b"\x01", b"\x26")] => Err((ErrorKind::DuplicateKey, REST, 1));
                a_written_label_in_a_wider_head: Some(-7), &[(b"\x18\x01", b"\x26")] => Err((ErrorKind::DuplicateKey, REST, 3));
                a_captured_label: None, &[(b"\x20", b"\x01"), (b"\x20", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 3));
                a_captured_label_in_a_wider_head: None, &[(b"\x20", b"\x01"), (b"\x38\x00", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 3));
                a_captured_label_past_others: Some(-7), &[(b"\x20", b"\x01"), (b"\x61z", b"\x02"), (b"\x20", b"\x03")] => Err((ErrorKind::DuplicateKey, REST, 8));
                a_captured_text_key_of_a_wider_length: None, &[(b"\x61z", b"\x01"), (b"\x78\x01z", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 4));
                a_non_preferred_head_nested_in_a_key: None, &[(b"\x81\x01", b"\x01"), (b"\x81\x18\x01", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 4));
                one_float_in_two_widths: None, &[(b"\xf9\x3c\x00", b"\x01"), (b"\xfa\x3f\x80\x00\x00", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 5));
                definite_and_indefinite_text: None, &[(b"\x61z", b"\x01"), (b"\x7f\x61z\xff", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 4));
                definite_and_indefinite_empty_arrays: None, &[(b"\x80", b"\x01"), (b"\x9f\xff", b"\x02")] => Err((ErrorKind::DuplicateKey, REST, 3));
                maps_of_one_count_in_another_order: None, &[(b"\xa2\x00\x00\x01\x01", b"\x01"), (b"\xa2\x01\x01\x00\x00", b"\x02")] => Err((ErrorKind::Unsupported, REST, 1));
            }

            written_cases! { named:
                a_written_text_key: Some(7), &[(b"\x62id", b"\x08")] => Err((ErrorKind::DuplicateKey, REST, 5));
                a_written_text_key_in_chunks: Some(7), &[(b"\x7f\x61i\x61d\xff", b"\x08")] => Err((ErrorKind::DuplicateKey, REST, 5));
            }

            written_cases! { trailing:
                a_label_written_after_the_capture: -7, &[(b"\x01", b"\x26")] => Err((ErrorKind::DuplicateKey, 0, 1));
            }

            written_cases! { nullable:
                a_label_written_as_null: None, &[(b"\x01", b"\x26")] => Err((ErrorKind::DuplicateKey, REST, 3));
            }

            written_cases! { flattened:
                a_key_of_the_struct_it_is_flattened_into: 1, &[(b"\x62id", b"\x03")] => Err((ErrorKind::DuplicateKey, crate::common::lean::field(2), 10));
            }

            written_cases! { external:
                a_key_of_a_variants_payload: 2, &[(b"\x63tag", b"\x03")] => Err((ErrorKind::DuplicateKey, REST, 9));
            }
        }

        /// What decoding accepts as distinct keys, encoding writes.
        mod agreed {
            use super::{decoded_again, labels};

            agreed_cases! {
                a_distinct_label: Some(-7), &[(b"\x02", b"\x01")] => b"\xa2\x01\x26\x02\x01";
                an_unsigned_and_a_negative_label_of_one_argument: Some(-7), &[(b"\x20", b"\x01")] => b"\xa2\x01\x26\x20\x01";
                text_and_bytes_of_one_content: None, &[(b"\x61z", b"\x01"), (b"\x41z", b"\x02")] => b"\xa2\x61z\x01\x41z\x02";
                maps_of_other_counts: None, &[(b"\xa1\x00\x00", b"\x01"), (b"\xa2\x00\x00\x01\x01", b"\x02")] => b"\xa2\xa1\x00\x00\x01\xa2\x00\x00\x01\x01\x02";
            }
        }

        /// A field skipped from decoding claims no key, so a captured entry may take its name.
        #[test]
        fn the_name_of_a_skipped_field() {
            let written = written(&Skipping {
                cache: 1,
                rest: rest(&[(b"\x65cache", b"\x02")]),
            })
            .expect("encodes");
            assert_eq!(
                (
                    written.as_slice(),
                    cbor_static::from_slice::<Skipping>(&written)
                        .map(|skipping| (skipping.cache, skipping.rest.len()))
                        .map_err(|e| e.kind)
                ),
                (b"\xa1\x65cache\x02".as_slice(), Ok((0, 1)))
            );
        }

        /// No captured key is the reserved name of an `other` or a `skip`ped field, which is no
        /// UTF-8 text, so neither name is a key any field claims.
        mod reserved {
            use super::{ErrorKind, SkippingLabels};

            fn captured(bytes: &[u8]) -> Result<usize, (ErrorKind, u16, u32)> {
                cbor_static::from_slice::<SkippingLabels>(bytes)
                    .map(|labels| labels.rest.len())
                    .map_err(|e| (e.kind, e.field, e.offset))
            }

            #[test]
            fn the_name_of_the_other_field() {
                assert_eq!(captured(b"\xa1\x61\xfe\x00"), Err((ErrorKind::InvalidUtf8, crate::common::lean::field(1), 2)));
            }

            #[test]
            fn the_name_of_a_skipped_field() {
                assert_eq!(captured(b"\xa1\x61\xff\x00"), Err((ErrorKind::InvalidUtf8, crate::common::lean::field(1), 2)));
            }
        }

        /// The refusal stops the encoding at the repeated key, the entries before it written: each
        /// later resume returns it again and writes nothing.
        #[test]
        fn a_refused_encoding_stays_stopped() {
            let value = Labels {
                alg: Some(-7),
                rest: rest(&[(b"\x02", b"\x01"), (b"\x01", b"\x26")]),
            };
            let refused = Err((ErrorKind::DuplicateKey, REST, 5));
            assert_eq!(
                resumed(&value),
                [
                    (refused, *b"\xa3\x01\x26\x02\x01\x00\x00\x00"),
                    (refused, [0; 8]),
                    (refused, [0; 8]),
                ]
            );
        }

        type Resumed = (Result<usize, (ErrorKind, u16, u32)>, [u8; 8]);

        /// What each of three resumes returns, and writes.
        fn resumed<T: cbor_static::Encode>(value: &T) -> [Resumed; 3] {
            let mut encoder = Encoder::new(value);
            [(); 3].map(|()| {
                let mut out = [0u8; 8];
                (
                    encoder
                        .resume(&mut out)
                        .map(|progress| match progress {
                            Progress::Done(n) | Progress::NeedSpace(n) => n,
                        })
                        .map_err(|e| (e.kind, e.field, e.offset)),
                    out,
                )
            })
        }

        /// Two keys that are maps of the same pairs in other orders, which can't be compared.
        const SAME_PAIRS: [(&[u8], &[u8]); 2] =
            [(b"\xa2\x00\x00\x01\x01", b"\x01"), (b"\xa2\x01\x01\x00\x00", b"\x02")];

        /// The entries are refused before any is written, though a field follows them.
        #[test]
        fn refused_captured_entries_are_refused_again() {
            let refused = Err((ErrorKind::Unsupported, crate::common::lean::field(0), 1));
            assert_eq!(
                resumed(&Trailing {
                    rest: rest(&SAME_PAIRS),
                    alg: -7,
                }),
                [
                    (refused, *b"\xa3\0\0\0\0\0\0\0"),
                    (refused, [0; 8]),
                    (refused, [0; 8]),
                ]
            );
        }

        #[test]
        fn refused_captured_entries_under_max_len_are_refused_again() {
            #[derive(cbor_static::Encode)]
            struct Capped<'a> {
                #[cbor(other, max_len = 3)]
                rest: Rest<'a>,
                #[cbor(key = 1)]
                alg: i8,
            }

            let refused = Err((ErrorKind::Unsupported, crate::common::lean::field(0), 1));
            assert_eq!(
                resumed(&Capped {
                    rest: rest(&SAME_PAIRS),
                    alg: -7,
                }),
                [
                    (refused, *b"\xa3\0\0\0\0\0\0\0"),
                    (refused, [0; 8]),
                    (refused, [0; 8]),
                ]
            );
        }
    };
}

#[cfg(feature = "heapless")]
mod written_once_into_heapless {
    type Rest<'a> = heapless::Vec<cbor_static::RawEntry<'a>, 4>;

    written_keys!();
}

#[cfg(feature = "alloc")]
mod written_once_into_alloc {
    type Rest<'a> = Vec<cbor_static::RawEntry<'a>>;

    written_keys!();
}
