use core::cell::Cell;
use core::mem::MaybeUninit;
use std::vec::Vec;

use super::leaf::store;
use super::{Decoder, Item, Next, drop_fn, index_tag};
use crate::error::{Error, ErrorKind};
use crate::schema::{DecKind, Decode, EncKind, Encode, Layout, Payload};

mod drops;

std::thread_local! {
    static DROPS: Cell<usize> = const { Cell::new(0) };
}

#[derive(Default)]
struct Tracked;

impl Drop for Tracked {
    fn drop(&mut self) {
        DROPS.with(|drops| drops.set(drops.get() + 1));
    }
}

unsafe fn decode_tracked(dst: *mut u8, item: &Item<'_>) -> Result<Next, ErrorKind> {
    use crate::scalar::Scalar;

    u32::decode(item)
        .map(|_| Tracked)
        .map(unsafe { store::<Tracked>(dst) })
}

unsafe impl Decode<'_> for Tracked {
    const DECODE: &'static DecKind = &DecKind::Leaf {
        decode: decode_tracked,
        default: None,
        drop: drop_fn::<Self>(),
        payload: Payload::Refused,
    };
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = crate::stack::Level<()>;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
}

/// A text leaf that knows nothing of indefinite strings: it takes any text payload whole.
struct Naive;

unsafe fn decode_naive(dst: *mut u8, item: &Item<'_>) -> Result<Next, ErrorKind> {
    match item.header.major {
        crate::wire::Major::Text => Ok(unsafe { store::<Naive>(dst) }(Naive)),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

/// A leaf that claims to have taken chunks whatever it is given.
struct Greedy;

#[expect(clippy::unnecessary_wraps, reason = "a DecodeFn")]
unsafe fn decode_greedy(dst: *mut u8, _: &Item<'_>) -> Result<Next, ErrorKind> {
    unsafe { dst.cast::<Greedy>().write(Greedy) };
    Ok(Next::Took(0))
}

unsafe impl Decode<'_> for Naive {
    const DECODE: &'static DecKind = &DecKind::Leaf {
        decode: decode_naive,
        default: None,
        drop: None,
        payload: Payload::Taken,
    };
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = crate::stack::Level<()>;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
}

unsafe impl Decode<'_> for Greedy {
    const DECODE: &'static DecKind = &DecKind::Leaf {
        decode: decode_greedy,
        default: None,
        drop: None,
        payload: Payload::Taken,
    };
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = crate::stack::Level<()>;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
}

fn kind_of<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Option<ErrorKind> {
    crate::decode_into(bytes, &mut MaybeUninit::<T>::uninit())
        .err()
        .map(|e| e.kind)
}

#[test]
fn only_a_leaf_that_takes_its_payload_or_a_view_keeps_the_chunk() {
    use super::{DEC_CHAR, DEC_STR, RawCbor};

    const {
        assert!(<Naive as Decode>::CONTIGUOUS);
        assert!(<Greedy as Decode>::CONTIGUOUS);
        assert!(!<Tracked as Decode>::CONTIGUOUS);
    };
    assert!(DEC_STR.takes_payload());
    assert!(<RawCbor as Decode>::DECODE.takes_payload());
    assert!(!DEC_CHAR.takes_payload());
    assert!(!<u32 as Decode>::DECODE.takes_payload());
}

#[test]
fn by_value_moves_out_only_what_its_own_slot_holds() {
    use std::boxed::Box;

    let elsewhere = Box::into_raw(Box::new(7u32));
    assert_eq!(
        super::by_value::<u32, (), Error>(
            |_| Ok((unsafe { &mut *elsewhere }, ())),
            core::convert::identity
        )
        .map_err(|e| e.kind),
        Err(ErrorKind::Unsupported)
    );
    drop(unsafe { Box::from_raw(elsewhere) });
    assert_eq!(
        super::by_value::<u32, (), Error>(|slot| Ok((slot.write(9), ())), core::convert::identity),
        Ok((9, ()))
    );
}

#[test]
fn only_a_leaf_that_took_its_chunks_finishes_an_indefinite_string() {
    assert_eq!(kind_of::<Naive>(b"\x61a"), None);
    assert_eq!(
        kind_of::<Naive>(b"\x7f\x61a\xff"),
        Some(ErrorKind::IndefiniteString)
    );
    assert_eq!(kind_of::<Greedy>(b"\x61a"), Some(ErrorKind::Unsupported));
    assert_eq!(
        kind_of::<Greedy>(b"\x7f\xff"),
        Some(ErrorKind::TrailingInput)
    );
}

#[derive(crate::Decode)]
struct Pair {
    a: Tracked,
    b: Tracked,
    c: u32,
}

#[derive(crate::Decode)]
struct Outer {
    first: Pair,
    second: Pair,
}

#[derive(crate::Decode)]
#[cbor(array)]
struct Positional {
    a: Tracked,
    b: Tracked,
    c: u32,
}

#[derive(crate::Decode)]
struct Maybe {
    first: Option<Pair>,
    after: u32,
}

const MAYBE: &[u8] = b"\xa2\x65first\xa3\x61a\x01\x61b\x02\x61c\x03\x65after\x07";
/// Where `MAYBE` holds the values of `a`, `b`, `c` and `after`, and the drops failing there.
const MAYBE_DROPS: [(usize, usize); 4] = [(10, 0), (13, 1), (16, 2), (23, 2)];

#[derive(crate::Decode)]
#[serde(untagged)]
#[expect(dead_code, reason = "decoded only for the drops it counts")]
enum Choice {
    Count(u32),
    Pair(Pair),
}

const CHOICE: &[u8] = b"\xa3\x61a\x01\x61b\x02\x61c\x03";
/// Where `CHOICE` holds the values of `a`, `b` and `c`, and the drops failing there.
const CHOICE_DROPS: [(usize, usize); 3] = [(3, 0), (6, 1), (9, 2)];

#[derive(crate::Decode)]
#[cbor(index)]
#[expect(dead_code, reason = "decoded only for the drops it counts")]
enum Indexed {
    Unit,
    Pair(Pair),
}

#[derive(crate::Decode)]
#[expect(dead_code, reason = "decoded only for the drops it counts")]
enum CborTagged {
    #[cbor(cbor_tag = 5)]
    Pair(Pair),
}

#[derive(crate::Decode)]
#[serde(tag = "t", content = "c")]
#[expect(dead_code, reason = "decoded only for the drops it counts")]
enum Adjacent {
    Pair(Pair),
}

#[derive(crate::Decode)]
#[serde(tag = "t")]
#[expect(dead_code, reason = "decoded only for the drops it counts")]
enum Internal {
    Pair(Pair),
}

/// An adjacently tagged map's entries up to its content, `CHOICE`.
const ADJACENT_PAIR: &[u8] = b"\xa2\x61t\x64Pair\x61c";

/// `CHOICE`'s entries after an internal tag entry, which moves each value 7 bytes on.
const INTERNAL_PAIR: &[u8] = b"\xa4\x61t\x64Pair\x61a\x01\x61b\x02\x61c\x03";

/// `Positional`, `(Tracked, Tracked, u32)` and `[Tracked; 3]` alike: elements 1 and 2 decode to
/// `Tracked`.
const POSITIONAL: &[u8] = b"\x83\x01\x02\x03";

const COMPLETE: &[u8] =
    b"\xa2\x65first\xa3\x61a\x01\x61b\x02\x61c\x03\x66second\xa3\x61a\x04\x61b\x05\x61c\x06";
const DUPLICATE_A: &[u8] = b"\xa2\x65first\xa3\x61a\x01\x61a\x02";
const DROPS_BEFORE_EACH_VALUE: [usize; 8] = [0, 0, 1, 2, 2, 2, 3, 4];

/// Where each value in `COMPLETE` starts, each `Pair` and its fields alike. Every value there is
/// one byte, so the next key follows it.
fn value_offsets() -> impl Iterator<Item = usize> {
    core::iter::successors(Some(after_key(1)), |&value| {
        Some(value + 1)
            .filter(|&key| key < COMPLETE.len())
            .map(after_key)
    })
}

fn after_key(key: usize) -> usize {
    key + 1 + usize::from(COMPLETE[key] & 0x1f)
}

fn drops_after<T: for<'de> Decode<'de>>(bytes: &[u8], chunk: usize) -> (Option<ErrorKind>, usize) {
    DROPS.with(|drops| drops.set(0));
    let mut slot = MaybeUninit::<T>::uninit();
    let mut decoder = Decoder::new(&mut slot);
    let error = bytes
        .chunks(chunk)
        .find_map(|piece| decoder.feed(piece).err())
        .map(|e| e.kind);
    drop(decoder);
    (error, DROPS.with(Cell::get))
}

#[test]
fn an_error_drops_exactly_the_initialized_fields() {
    for chunk in [1, 7, 64] {
        assert_eq!(
            value_offsets()
                .map(|value| drops_after::<Outer>(&[&COMPLETE[..value], b"\xf5"].concat(), chunk))
                .collect::<Vec<_>>(),
            DROPS_BEFORE_EACH_VALUE.map(|drops| (Some(ErrorKind::TypeMismatch), drops))
        );
        assert_eq!(
            drops_after::<Outer>(DUPLICATE_A, chunk),
            (Some(ErrorKind::DuplicateKey), 1)
        );
    }
}

#[test]
fn an_abandoned_decoder_drops_what_it_initialized() {
    for chunk in [1, 7, 64] {
        assert_eq!(
            value_offsets()
                .map(|value| drops_after::<Outer>(&COMPLETE[..value], chunk))
                .collect::<Vec<_>>(),
            DROPS_BEFORE_EACH_VALUE.map(|drops| (None, drops))
        );
        assert_eq!(drops_after::<Outer>(COMPLETE, chunk), (None, 4));
    }
}

#[test]
fn positional_forms_drop_exactly_the_initialized_elements() {
    for chunk in [1, 2, 64] {
        for (element, drops) in [(1, 0), (2, 1), (3, 2)] {
            let failing = [&POSITIONAL[..element], b"\xf5"].concat();
            for outcome in [
                drops_after::<Positional>(&failing, chunk),
                drops_after::<(Tracked, Tracked, u32)>(&failing, chunk),
                drops_after::<[Tracked; 3]>(&failing, chunk),
            ] {
                assert_eq!(outcome, (Some(ErrorKind::TypeMismatch), drops));
            }
            for outcome in [
                drops_after::<Positional>(&POSITIONAL[..element], chunk),
                drops_after::<(Tracked, Tracked, u32)>(&POSITIONAL[..element], chunk),
                drops_after::<[Tracked; 3]>(&POSITIONAL[..element], chunk),
            ] {
                assert_eq!(outcome, (None, drops));
            }
        }
    }
}

#[test]
fn an_option_drops_its_payload_pending_or_moved_into_some() {
    for chunk in [1, 5, 64] {
        for (value, drops) in MAYBE_DROPS {
            assert_eq!(
                drops_after::<Maybe>(&[&MAYBE[..value], b"\xf5"].concat(), chunk),
                (Some(ErrorKind::TypeMismatch), drops)
            );
            assert_eq!(drops_after::<Maybe>(&MAYBE[..value], chunk), (None, drops));
        }
        assert_eq!(drops_after::<Maybe>(MAYBE, chunk), (None, 2));
    }
}

/// Failing or abandoning `T`'s decoding of `complete` at each value drops exactly the given count.
fn drops_at<T: for<'de> Decode<'de>>(complete: &[u8], values: [(usize, usize); 3], chunk: usize) {
    for (at, drops) in values {
        assert_eq!(
            drops_after::<T>(&[&complete[..at], b"\xf5"].concat(), chunk),
            (Some(ErrorKind::TypeMismatch), drops)
        );
        assert_eq!(drops_after::<T>(&complete[..at], chunk), (None, drops));
    }
}

/// `drops_at` for a form that scans its whole map before decoding it: a value that fails drops what
/// came before it, and a map cut short fails the scan before anything is initialized.
fn scanned_drops_at<T: for<'de> Decode<'de>>(
    complete: &[u8],
    values: [(usize, usize); 3],
    chunk: usize,
) {
    for (at, drops) in values {
        assert_eq!(
            drops_after::<T>(
                &[&complete[..at], b"\xf5", &complete[at + 1..]].concat(),
                chunk
            ),
            (Some(ErrorKind::TypeMismatch), drops)
        );
        assert_eq!(
            drops_after::<T>(&complete[..at], chunk),
            (Some(ErrorKind::NeedContiguous), 0)
        );
    }
}

/// `drops_at` for `CHOICE` decoded as a `Pair` payload after `prefix`.
fn drops_inside_payload<T: for<'de> Decode<'de>>(prefix: &[u8], chunk: usize) {
    drops_at::<T>(
        &[prefix, CHOICE].concat(),
        CHOICE_DROPS.map(|(value, drops)| (prefix.len() + value, drops)),
        chunk,
    );
}

#[test]
fn enum_variants_drop_what_their_payload_initialized() {
    for chunk in [1, 4, 64] {
        drops_inside_payload::<Choice>(b"", chunk);
        drops_inside_payload::<Indexed>(b"\x82\x01", chunk);
        drops_inside_payload::<CborTagged>(b"\xc5", chunk);
        assert_eq!(drops_after::<Choice>(CHOICE, chunk), (None, 2));
        if chunk >= INTERNAL_PAIR.len() {
            scanned_drops_at::<Adjacent>(
                &[ADJACENT_PAIR, CHOICE].concat(),
                CHOICE_DROPS.map(|(value, drops)| (value + ADJACENT_PAIR.len(), drops)),
                chunk,
            );
            scanned_drops_at::<Internal>(
                INTERNAL_PAIR,
                CHOICE_DROPS.map(|(value, drops)| (value + 7, drops)),
                chunk,
            );
        }
        assert_eq!(
            drops_after::<Indexed>(&[b"\x83\x01".as_slice(), CHOICE, b"\x00"].concat(), chunk),
            (Some(ErrorKind::TypeMismatch), 2)
        );
    }
}

#[test]
fn a_finished_value_belongs_to_the_caller() {
    DROPS.with(|drops| drops.set(0));
    let mut slot = MaybeUninit::<Outer>::uninit();
    let mut decoder = Decoder::new(&mut slot);
    assert!(decoder.feed(COMPLETE).is_ok());
    assert!(decoder.finish().is_ok());
    drop(decoder);
    assert_eq!(DROPS.with(Cell::get), 0);
    unsafe { slot.assume_init_drop() };
    assert_eq!(DROPS.with(Cell::get), 4);
}

#[repr(u8)]
enum Unlisted {
    Variant,
}

unsafe impl Encode for Unlisted {
    const ENCODE: &'static EncKind = &EncKind::Enum {
        ops: &super::ENCODE_EXTERNAL,
        layout: &Layout {
            names: b"",
            fields: &[],
        },
        payloads: &[],
        index: index_tag,
        field_ptr: None,
    };
    type Stack = ();
    const MAX_DEPTH: usize = 0;
}

#[derive(crate::Encode)]
struct Carrier {
    a: u32,
    b: Unlisted,
}

#[test]
fn an_encode_error_reports_its_field_and_its_offset_across_buffers() {
    use super::Encoder;
    use crate::lean::field;

    for chunk in [1, 7, 64] {
        let mut encoder = Encoder::new(&Carrier {
            a: 1,
            b: Unlisted::Variant,
        });
        assert_eq!(
            [0u8; 64]
                .chunks_mut(chunk)
                .find_map(|piece| encoder.resume(piece).err()),
            Some(Error {
                kind: ErrorKind::UnknownVariant,
                field: field(1),
                offset: 6
            })
        );
    }
}

#[derive(crate::Decode)]
struct Defaulted {
    #[serde(default)]
    early: Tracked,
    required: Tracked,
    #[serde(default)]
    late: Tracked,
}

#[test]
fn a_default_written_before_a_missing_field_is_dropped() {
    for chunk in [1, 64] {
        assert_eq!(
            drops_after::<Defaulted>(b"\xa0", chunk),
            (Some(ErrorKind::MissingField), 1)
        );
        assert_eq!(
            drops_after::<Defaulted>(b"\xa1\x68required\x01", chunk),
            (None, 3)
        );
        assert_eq!(
            drops_after::<Defaulted>(b"\xa2\x68required\x01\x64late\xf5", chunk),
            (Some(ErrorKind::TypeMismatch), 1)
        );
    }
}

#[derive(crate::Decode)]
struct Skipping {
    #[serde(skip)]
    cached: Tracked,
    a: Tracked,
}

#[derive(crate::Decode)]
struct Holder {
    inner: Skipping,
    after: u32,
}

#[test]
fn a_skipped_default_is_dropped_with_its_struct() {
    for chunk in [1, 64] {
        assert_eq!(
            drops_after::<Holder>(b"\xa2\x65inner\xa1\x61a\x01\x65after\xf5", chunk),
            (Some(ErrorKind::TypeMismatch), 2)
        );
        assert_eq!(
            drops_after::<Holder>(b"\xa1\x65inner\xa0", chunk),
            (Some(ErrorKind::MissingField), 0),
            "the skipped field comes last, so a missing field fails before its default"
        );
    }
}

/// What `from_reader` relies on: a type that keeps nothing of its input holds no reference
/// into a chunk past the feed that delivered it. Each chunk here is its own heap allocation, freed
/// right after its feed, so a kept reference is a use-after-free under Miri.
#[cfg(all(feature = "alloc", any(feature = "embedded-io", feature = "std")))]
mod transient {
    use core::fmt::Debug;
    use std::boxed::Box;
    use std::collections::BTreeMap;
    use std::string::String;
    use std::vec;
    use std::vec::Vec;

    use crate::Skipped;
    use crate::engine::{Decoder, Fed, by_value};
    use crate::error::Error;
    use crate::schema::{Decode, Encode};

    #[derive(crate::Cbor, Debug, PartialEq)]
    struct Record {
        id: u64,
        name: String,
        tags: Vec<String>,
        unit: char,
        big: u128,
        #[cbor(bytes)]
        key: [u8; 4],
        pair: Option<(i8, bool)>,
    }

    fn record() -> Record {
        Record {
            id: 1 << 40,
            name: "thermistor".into(),
            tags: vec!["a".into(), "bé".into()],
            unit: 'é',
            big: u128::MAX,
            key: [1, 2, 3, 4],
            pair: Some((-3, true)),
        }
    }

    #[derive(crate::Cbor, Debug, PartialEq)]
    struct Inner {
        a: u8,
        b: String,
    }

    /// Entries `Narrow` and `Counting` don't claim: a map, an array of an array and an option, and
    /// a definite string, each skipped as it arrives.
    #[derive(crate::Cbor, Debug, PartialEq)]
    struct Wide {
        id: u32,
        inner: Inner,
        list: (u8, [u32; 3], Option<bool>),
        note: String,
        last: i16,
    }

    #[derive(crate::Decode, Debug, PartialEq)]
    struct Narrow {
        id: u32,
        last: i16,
    }

    #[derive(crate::Decode, Debug, PartialEq)]
    struct Counting {
        id: u32,
        last: i16,
        #[cbor(other)]
        rest: Skipped,
    }

    fn wide() -> Wide {
        Wide {
            id: 7,
            inner: Inner {
                a: 1,
                b: "an inner string".into(),
            },
            list: (2, [70_000, 3, 1 << 31], Some(true)),
            note: "a definite string no field claims".into(),
            last: -300,
        }
    }

    #[derive(crate::Cbor, Debug, PartialEq)]
    enum Event {
        Idle,
        Reading(u32),
        Fault { code: i16, text: String },
    }

    #[derive(crate::Cbor, Debug, PartialEq)]
    struct Held {
        boxed: Box<(u8, String)>,
        map: BTreeMap<String, Vec<u16>>,
        events: [Event; 3],
    }

    fn held() -> Held {
        Held {
            boxed: Box::new((9, "boxed".into())),
            map: [("x".into(), vec![1, 500]), ("yy".into(), vec![])].into(),
            events: [
                Event::Idle,
                Event::Reading(70_000),
                Event::Fault {
                    code: -2,
                    text: "overheat".into(),
                },
            ],
        }
    }

    /// `T` fed `pieces`, each copied into a fresh allocation by `chunk` and released after its feed.
    fn fed<'a, T: for<'de> Decode<'de>, C: AsRef<[u8]>>(
        pieces: impl IntoIterator<Item = &'a [u8]>,
        mut chunk: impl FnMut(&[u8]) -> C,
    ) -> Result<T, Error> {
        by_value(
            |slot| {
                let mut decoder = Decoder::<T>::new(slot);
                for piece in pieces {
                    let held = chunk(piece);
                    let fed = decoder.feed_transient(held.as_ref())?;
                    drop(held);
                    if let Fed::Done(_) = fed {
                        break;
                    }
                }
                decoder.finish().map(|value| (value, ()))
            },
            core::convert::identity,
        )
        .map(|(value, ())| value)
    }

    /// `bytes` decoded as `T`, seen through `seen`, at every split into two feeds and in every
    /// chunk size (up to 4 under Miri), each chunk its own allocation, freed right after its feed.
    fn kept_nothing<T: for<'de> Decode<'de>, S: PartialEq + Debug>(
        bytes: &[u8],
        seen: impl Fn(T) -> S,
        expected: &S,
    ) {
        for at in 0..=bytes.len() {
            let (head, tail) = bytes.split_at(at);
            assert_eq!(
                fed::<T, _>([head, tail], |piece| Box::<[u8]>::from(piece))
                    .map(&seen)
                    .as_ref(),
                Ok(expected),
                "split at {at}"
            );
        }
        for size in (1..=bytes.len()).filter(|size| !cfg!(miri) || *size <= 4) {
            assert_eq!(
                fed::<T, _>(bytes.chunks(size), |piece| Box::<[u8]>::from(piece))
                    .map(&seen)
                    .as_ref(),
                Ok(expected),
                "chunks of {size}"
            );
        }
    }

    fn encoded<T: Encode>(value: &T) -> Vec<u8> {
        crate::to_vec(value).expect("encodes")
    }

    #[test]
    fn no_chunk_is_kept_past_its_feed_at_any_split() {
        kept_nothing(&encoded(&record()), |value: Record| value, &record());
    }

    #[test]
    fn unknown_entries_skipped_or_counted_keep_no_chunk() {
        let bytes = encoded(&wide());
        kept_nothing(&bytes, |value: Narrow| value, &Narrow { id: 7, last: -300 });
        kept_nothing(
            &bytes,
            |value: Counting| (value.id, value.last, value.rest.count()),
            &(7, -300, 3),
        );
    }

    #[test]
    fn an_enum_box_and_btree_map_keep_no_chunk() {
        kept_nothing(&encoded(&held()), |value: Held| value, &held());
    }

    #[cfg(feature = "heapless")]
    #[test]
    fn heapless_strings_vecs_and_maps_keep_no_chunk() {
        #[derive(crate::Cbor, Debug, PartialEq)]
        struct Bounded {
            name: heapless::String<8>,
            values: heapless::Vec<u16, 4>,
            map: heapless::LinearMap<heapless::String<4>, u8, 2>,
        }

        let bounded = || Bounded {
            name: heapless::String::try_from("probe").expect("fits"),
            values: heapless::Vec::from_slice(&[1, 500, 70]).expect("fits"),
            map: [(heapless::String::try_from("ab").expect("fits"), 3)]
                .into_iter()
                .collect(),
        };
        kept_nothing(&encoded(&bounded()), |value: Bounded| value, &bounded());
    }

    #[test]
    fn a_buffer_overwritten_between_feeds_leaves_the_value_as_fed() {
        let bytes = encoded(&record());
        for size in 1..=bytes.len() {
            let mut reused = vec![0u8; size];
            let decoded = by_value(
                |slot| {
                    let mut decoder = Decoder::<Record>::new(slot);
                    for piece in bytes.chunks(size) {
                        reused.fill(0xff);
                        reused[..piece.len()].copy_from_slice(piece);
                        if let Fed::Done(_) = decoder.feed_transient(&reused[..piece.len()])? {
                            break;
                        }
                    }
                    decoder.finish().map(|value| (value, ()))
                },
                core::convert::identity,
            )
            .map(|(value, ())| value);
            assert_eq!(decoded, Ok(record()), "chunks of {size}");
        }
    }
}
