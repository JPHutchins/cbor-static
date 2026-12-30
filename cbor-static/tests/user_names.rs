#![forbid(unsafe_code)]
#![cfg(feature = "alloc")]
#![cfg_attr(feature = "nightly", feature(offset_of_enum))]
#![expect(
    clippy::upper_case_acronyms,
    non_upper_case_globals,
    reason = "the names that the derive gave its constants and bindings"
)]
//! Names of the user's that derived code gives, or once gave, its own or the prelude's: each type
//! codes as it does without them.

mod common;

use std::fmt::Debug;

use cbor_static::{Cbor, Decode, Encode, ErrorKind};
use common::golden;
use rstest::rstest;

const LAYOUT: usize = 3;
const LAYOUT_KEYS: [u8; 3] = [0; 3];
const LAYOUT_NAMES: [u8; 3] = [0; 3];
const LAYOUT_SORTED: [u8; 3] = [0; 3];
const LAYOUT_ON_KEYS: [u8; 3] = [0; 3];

fn assert_coded_or_refused<T: Encode + for<'de> Decode<'de> + Debug + PartialEq>(
    made: &T,
    bytes: &[u8],
    coded: Result<(), ErrorKind>,
) {
    use cbor_static::{from_slice, to_slice};

    let mut out = [0; 32];
    assert_eq!(
        to_slice(made, &mut out)
            .map(|len| &out[..len])
            .map_err(|error| error.kind),
        coded.map(|()| bytes)
    );
    assert_eq!(
        from_slice::<T>(bytes).as_ref().map_err(|error| error.kind),
        coded.map(|()| made)
    );
}

fn array_counting_to(len: u8) -> Vec<u8> {
    core::iter::once(0x80 + len).chain(1..=len).collect()
}

macro_rules! bounded {
    ($name:ident, $limit:expr) => {
        #[derive(Cbor, Debug, PartialEq)]
        #[cbor(deterministic)]
        struct $name {
            #[cbor(min_len = $limit, max_len = $limit)]
            a: Vec<u8>,
        }

        impl From<Vec<u8>> for $name {
            fn from(a: Vec<u8>) -> Self {
                Self { a }
            }
        }
    };
}

bounded!(ByLayout, LAYOUT);
bounded!(ByKeys, LAYOUT_KEYS.len());
bounded!(ByNames, LAYOUT_NAMES.len());
bounded!(BySorted, LAYOUT_SORTED.len());

#[rstest]
#[case::layout(ByLayout::from)]
#[case::keys(ByKeys::from)]
#[case::names(ByNames::from)]
#[case::sorted(BySorted::from)]
fn a_length_is_bounded_by_the_users_constant<
    T: From<Vec<u8>> + Encode + for<'de> Decode<'de> + Debug + PartialEq,
>(
    #[case] made: fn(Vec<u8>) -> T,
    #[values(2, 3, 4)] len: u8,
) {
    use std::cmp::Ordering;

    assert_coded_or_refused(
        &made((1..=len).collect()),
        &[b"\xa1\x61a".as_slice(), &array_counting_to(len)].concat(),
        match len.cmp(&3) {
            Ordering::Less => Err(ErrorKind::OutOfRange),
            Ordering::Equal => Ok(()),
            Ordering::Greater => Err(ErrorKind::LimitExceeded),
        },
    );
}

#[rstest]
#[case::at_the_limit(3, Ok(()))]
#[case::above(4, Err(ErrorKind::LimitExceeded))]
fn a_variants_length_is_bounded_by_the_users_constant(
    #[case] len: u8,
    #[case] coded: Result<(), ErrorKind>,
) {
    #[derive(Cbor, Debug, PartialEq)]
    enum Switch {
        ON {
            #[cbor(max_len = LAYOUT_ON_KEYS.len())]
            a: Vec<u8>,
        },
    }

    assert_coded_or_refused(
        &Switch::ON {
            a: (1..=len).collect(),
        },
        &[b"\xa1\x62ON\xa1\x61a".as_slice(), &array_counting_to(len)].concat(),
        coded,
    );
}

#[test]
fn an_arrays_length_is_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Shorter {
        a: [u32; LAYOUT_NAMES.len()],
        long_name: u8,
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Longer {
        a: [u8; LAYOUT_KEYS.len()],
    }

    golden(
        &Shorter {
            a: [1, 2, 3],
            long_name: 4,
        },
        b"\xa2\x61a\x83\x01\x02\x03\x69long_name\x04",
    );
    golden(&Longer { a: [1, 2, 3] }, b"\xa1\x61a\x83\x01\x02\x03");
}

#[test]
fn a_range_and_a_literal_admit_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Checked {
        #[cbor(range = 0..=LAYOUT_NAMES.len())]
        ranged: usize,
        #[cbor(literal = LAYOUT_NAMES.len())]
        literal: usize,
    }

    golden(
        &Checked {
            ranged: 3,
            literal: 3,
        },
        b"\xa2\x66ranged\x03\x67literal\x03",
    );
}

#[rstest]
#[case::at_the_limit(3, Ok(()))]
#[case::above(4, Err(ErrorKind::OutOfRange))]
fn a_range_ends_at_the_users_constant(#[case] ranged: u8, #[case] coded: Result<(), ErrorKind>) {
    #[derive(Cbor, Debug, PartialEq)]
    struct Ranged {
        #[cbor(range = 0..=LAYOUT_NAMES.len())]
        ranged: usize,
    }

    assert_coded_or_refused(
        &Ranged {
            ranged: ranged.into(),
        },
        &[b"\xa1\x66ranged".as_slice(), &[ranged]].concat(),
        coded,
    );
}

#[rstest]
#[case::below(2, Err(ErrorKind::OutOfRange))]
#[case::equal(3, Ok(()))]
#[case::above(4, Err(ErrorKind::OutOfRange))]
fn a_literal_is_the_users_constant(#[case] literal: u8, #[case] coded: Result<(), ErrorKind>) {
    #[derive(Cbor, Debug, PartialEq)]
    struct Literal {
        #[cbor(literal = LAYOUT_NAMES.len())]
        literal: usize,
    }

    assert_coded_or_refused(
        &Literal {
            literal: literal.into(),
        },
        &[b"\xa1\x67literal".as_slice(), &[literal]].concat(),
        coded,
    );
}

#[test]
fn a_discriminant_is_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(index)]
    enum Level {
        High = LAYOUT_NAMES.len().cast_signed(),
    }

    golden(&Level::High, b"\x03");
}

macro_rules! flattening {
    ($name:ident, $(#[$form:meta])?, $before:literal, $after:literal) => {
        #[rstest]
        #[case::below(1, Err(ErrorKind::OutOfRange))]
        #[case::at_the_minimum(2, Ok(()))]
        #[case::at_the_limit(3, Ok(()))]
        #[case::above(4, Err(ErrorKind::LimitExceeded))]
        fn $name(#[case] len: u8, #[case] coded: Result<(), ErrorKind>) {
            const layout: usize = 2;
            const kinds: usize = 3;

            #[derive(Cbor, Debug, PartialEq)]
            $(#[$form])?
            struct Inner {
                b: u8,
            }

            #[derive(Cbor, Debug, PartialEq)]
            $(#[$form])?
            struct Outer {
                #[cbor(min_len = layout, max_len = kinds)]
                a: Vec<u8>,
                #[serde(flatten)]
                inner: Inner,
            }

            assert_coded_or_refused(
                &Outer {
                    a: (1..=len).collect(),
                    inner: Inner { b: 4 },
                },
                &[$before.as_slice(), &array_counting_to(len), $after].concat(),
                coded,
            );
        }
    };
}

flattening!(
    a_flattening_maps_length_is_bounded_by_the_users_constants,,
    b"\xa2\x61a",
    b"\x61b\x04"
);
flattening!(
    a_flattening_arrays_length_is_bounded_by_the_users_constants,
    #[cbor(array)],
    b"\x82",
    b"\x04"
);

#[test]
fn a_variant_may_be_named_as_a_part_of_a_layout() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(deterministic)]
    enum Part {
        LAYOUT { a: u8 },
        KEYS { a: u8 },
        NAMES { a: u8 },
        SORTED { a: u8 },
    }

    golden(&Part::LAYOUT { a: 1 }, b"\xa1\x66LAYOUT\xa1\x61a\x01");
    golden(&Part::KEYS { a: 1 }, b"\xa1\x64KEYS\xa1\x61a\x01");
    golden(&Part::NAMES { a: 1 }, b"\xa1\x65NAMES\xa1\x61a\x01");
    golden(&Part::SORTED { a: 1 }, b"\xa1\x66SORTED\xa1\x61a\x01");
}

mod beside_a_text {
    use cbor_static::Cbor;
    use rstest::rstest;

    const value: &str = "x";

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    enum Msg<'a> {
        Text(&'a str),
        Named {
            text: &'a str,
        },
        #[cbor(array)]
        Listed {
            text: &'a str,
        },
    }

    #[rstest]
    #[case::newtype(Msg::Text("yy"), b"\xa1\x64Text\x62yy")]
    #[case::the_constant(Msg::Text(value), b"\xa1\x64Text\x61x")]
    #[case::named(Msg::Named { text: "yy" }, b"\xa1\x65Named\xa1\x64text\x62yy")]
    #[case::listed(Msg::Listed { text: "yy" }, b"\xa1\x66Listed\x81\x62yy")]
    fn a_payload_is_not_compared_with_the_constant(
        #[case] msg: Msg<'static>,
        #[case] bytes: &'static [u8],
    ) {
        use cbor_static::from_slice;

        use super::common::encode;

        assert_eq!(encode(&msg), bytes);
        assert_eq!(from_slice(bytes), Ok(msg));
    }
}

mod named_as_the_decoders_lifetime {
    use cbor_static::Cbor;

    #[test]
    fn a_types_lifetime() {
        use cbor_static::from_slice;

        use super::common::encode;

        #[derive(Cbor, Debug, PartialEq)]
        struct Text<'de> {
            a: &'de str,
        }

        assert_eq!(encode(&Text { a: "x" }), b"\xa1\x61a\x61x");
        assert_eq!(from_slice(b"\xa1\x61a\x61x"), Ok(Text { a: "x" }));
    }

    #[test]
    fn a_function_pointers_lifetime() {
        use std::marker::PhantomData;

        use super::common::golden;

        #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
        struct Hooked {
            a: u8,
            #[serde(skip)]
            hook: PhantomData<for<'de> fn(&'de str) -> &'de str>,
        }

        golden(
            &Hooked {
                a: 1,
                hook: PhantomData,
            },
            b"\xa1\x61a\x01",
        );
    }
}

#[test]
fn a_variant_may_be_named_as_an_associated_type() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    enum Associated {
        Stack,
        Shadow { a: u8 },
    }

    golden(&Associated::Stack, b"\x65Stack");
    golden(&Associated::Shadow { a: 1 }, b"\xa1\x66Shadow\xa1\x61a\x01");
}

#[test]
fn a_field_may_be_named_tag_beside_a_repr() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[repr(u8)]
    enum Command {
        Set { tag: u8, value: u8 },
    }

    golden(
        &Command::Set { tag: 1, value: 2 },
        b"\xa1\x63Set\xa2\x63tag\x01\x65value\x02",
    );
}

#[test]
fn variants_may_differ_in_case_alone() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[repr(C, u8)]
    enum Cased {
        Ab(u8),
        AB(u16),
    }

    golden(&Cased::Ab(1), b"\xa1\x62Ab\x01");
    golden(&Cased::AB(2), b"\xa1\x62AB\x02");
}

#[test]
fn a_variant_may_be_named_as_a_type_that_the_derive_made() {
    use common::golden_contiguous;

    #[expect(
        non_camel_case_types,
        reason = "the names that the derive gave its types"
    )]
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    enum Named {
        A {
            #[serde(default = "nine")]
            a: u8,
            #[cbor(with = pair)]
            b: (u8, u8),
        },
        ADefault0(u8),
        AWithEncode_b {
            c: u8,
        },
        AWithDecode_b {
            c: u8,
        },
    }

    const fn nine() -> u8 {
        9
    }

    golden_contiguous(
        &Named::A { a: 1, b: (2, 3) },
        b"\xa1\x61A\xa2\x61a\x01\x61b\x42\x02\x03",
    );
    golden_contiguous(&Named::ADefault0(1), b"\xa1\x69ADefault0\x01");
    golden_contiguous(
        &Named::AWithEncode_b { c: 1 },
        b"\xa1\x6dAWithEncode_b\xa1\x61c\x01",
    );
    golden_contiguous(
        &Named::AWithDecode_b { c: 1 },
        b"\xa1\x6dAWithDecode_b\xa1\x61c\x01",
    );
}

#[test]
fn a_variant_may_be_named_as_a_layout_of_the_derives() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[repr(C, u8)]
    enum Mirrored {
        __Mirror(u8),
        __Payload(u8),
    }

    golden(&Mirrored::__Mirror(1), b"\xa1\x68__Mirror\x01");
    golden(&Mirrored::__Payload(1), b"\xa1\x69__Payload\x01");
}

/// Every shape the derive writes for, where no name means what the prelude means by it: a path that
/// derived code leaves out does not compile here.
#[allow(
    dead_code,
    clippy::wrong_self_convention,
    non_camel_case_types,
    unused_imports,
    unused_macros,
    reason = "derived code would find these names if it named its own without a path"
)]
mod hostile {
    #![no_implicit_prelude]

    use ::cbor_static::{AnyTag, Cbor, Skipped, Tagged};
    use ::std::vec::Vec;

    use super::{Byte, pair};
    use Level::{Copy, Err, None, Ok, Some};
    use {refused as assert, refused as compile_error, refused as offset_of, refused as panic};

    macro_rules! refused {
        ($($_:tt)*) => {
            ::core::compile_error!("the user's macro")
        };
    }
    use refused;

    enum Level {
        Copy,
        Err,
        None,
        Ok,
        Some,
    }

    macro_rules! named {
        ($($primitive:ident)*) => { $(struct $primitive([Byte]);)* };
    }

    named!(bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize);

    macro_rules! taken {
        ($($method:ident)*; $($constant:ident)*) => {
            trait Taken: ::core::marker::Sized {
                $(fn $method(self) {})*
                $(const $constant: () = ();)*
            }
        };
    }

    taken!(
        admits array cast contains direct_absent direct_read direct_write dispatches_before
        dropped_by field fields finish
        finish_before_skipped get holds_other_tags holds_tags is_none_or join keyed kinds layout len
        map name or_absent payload payload_layout union value variant variant_array;
        CAPACITY CHOICE CONTIGUOUS COUNTED DECODE DECODE_BYTES DENIES_UNKNOWN DIRECT_DECODE
        DIRECT_ENCODE ENCODE ENCODE_BYTES GROUP_LEAD LEAD MAX_DEPTH MAX_ENCODED_LEN NESTED_DECODERS
        ORDER SKIPS SPLICED_DECODE SPLICED_ENCODE
    );

    impl<T> Taken for T {}

    macro_rules! coded {
        ($($item:item)*) => { $(
            #[derive(Cbor, ::core::fmt::Debug, ::core::cmp::PartialEq)]
            $item
        )* };
    }

    coded! {
        #[cbor(max_encoded_len)]
        struct Unit;

        #[cbor(max_encoded_len)]
        struct Newtype(Byte);

        struct BoundedNewtype(#[cbor(range = 1..=9)] Byte);

        struct Through(#[cbor(with = pair)] (Byte, Byte));

        #[cbor(array, max_encoded_len)]
        struct Row {
            a: Byte,
            #[serde(skip)]
            b: Byte,
            c: ::core::option::Option<Byte>,
        }

        #[cbor(array)]
        struct Filled {
            #[serde(default)]
            a: Byte,
            #[serde(default = "nine")]
            b: Byte,
            #[serde(skip, default = "nine")]
            c: Byte,
        }

        #[cbor(array)]
        struct RangedRow {
            #[cbor(range = 1..=9)]
            a: Byte,
        }

        #[cbor(array)]
        struct Counted {
            a: Byte,
            #[serde(skip_serializing_if = "Option::is_none")]
            b: ::core::option::Option<Byte>,
            #[serde(skip_serializing_if = "Option::is_none")]
            c: ::core::option::Option<Byte>,
        }

        #[cbor(array)]
        struct Omissible {
            #[serde(skip_serializing_if = "Option::is_none")]
            a: ::core::option::Option<Byte>,
        }

        #[cbor(max_encoded_len)]
        struct Named {
            a: Byte,
            b: ::core::option::Option<Byte>,
            #[serde(skip)]
            c: Byte,
        }

        struct Keyed {
            #[cbor(key = 1)]
            a: Byte,
            #[cbor(key = 2, default)]
            b: Byte,
            #[cbor(key = 3, default = "nine")]
            c: Byte,
            #[serde(skip)]
            d: Byte,
            #[cbor(key = 4)]
            #[serde(skip_serializing_if = "Option::is_none")]
            e: ::core::option::Option<Byte>,
        }

        #[cbor(keys = Label)]
        struct Labelled {
            alg: Byte,
        }

        #[cbor(deterministic)]
        struct Sorted {
            b: Byte,
            a: Byte,
        }

        struct Checked {
            #[cbor(max_len = 2)]
            most: Vec<Byte>,
            #[cbor(min_len = 1)]
            least: Vec<Byte>,
            #[cbor(min_len = 1, max_len = 2)]
            between: Vec<Byte>,
            #[cbor(bytes)]
            bytes: Vec<Byte>,
            #[cbor(bytes, max_len = 2)]
            most_bytes: Vec<Byte>,
            #[cbor(bytes, min_len = 1)]
            least_bytes: Vec<Byte>,
            #[cbor(range = 1..=9)]
            ranged: Byte,
            #[cbor(literal = 1)]
            literal: Byte,
            #[cbor(with = pair)]
            through: (Byte, Byte),
        }

        #[cbor(max_encoded_len)]
        struct Digest {
            #[cbor(bytes)]
            a: [Byte; 2],
        }

        #[cbor(max_encoded_len)]
        struct Counting {
            a: Byte,
            #[cbor(other)]
            rest: Skipped,
        }

        #[cbor(max_encoded_len)]
        struct Generic<T> {
            a: T,
        }

        #[cbor(array)]
        struct GenericRow<T> {
            a: T,
        }

        #[serde(deny_unknown_fields)]
        #[cbor(max_encoded_len)]
        struct Holder {
            z: Byte,
            #[serde(flatten)]
            inner: Named,
        }

        #[cbor(deterministic)]
        struct SortedHolder {
            c: Byte,
            #[serde(flatten)]
            inner: Sorted,
        }

        #[cbor(deterministic)]
        struct SortedCounting {
            a: Byte,
            #[cbor(other)]
            rest: Skipped,
        }

        #[cbor(array)]
        struct RowHolder {
            z: Byte,
            #[serde(flatten)]
            inner: GenericRow<Byte>,
        }

        struct Choosing {
            z: Byte,
            #[serde(flatten)]
            choice: Newtypes,
        }

        #[cbor(max_encoded_len)]
        enum Newtypes {
            A(Byte),
            B(Byte),
        }

        enum External {
            Unit,
            Newtype(Byte),
            Struct {
                #[serde(default = "nine")]
                a: Byte,
                #[cbor(with = pair)]
                b: (Byte, Byte),
            },
            #[cbor(array)]
            Row { a: Byte },
            Pair(Byte, ::core::option::Option<Byte>),
        }

        #[cbor(deterministic)]
        enum SortedVariants {
            Unit,
            Newtype(Byte),
            Struct { b: Byte, a: Byte },
        }

        #[cbor(index, max_encoded_len)]
        enum Indexed {
            Unit,
            Newtype(Byte),
            #[cbor(array)]
            Row { a: Byte, b: ::core::option::Option<Byte> },
            Keyed {
                #[cbor(key = 1)]
                a: Byte,
            },
        }

        #[cbor(index)]
        enum Discriminated {
            High = 5,
            Low = 1,
        }

        #[repr(u8)]
        #[cbor(index)]
        enum DiscriminatedByte {
            High(Byte) = 5,
            Low = 1,
        }

        enum Associated {
            Shadow(Byte),
            Stack,
        }

        #[repr(u8)]
        enum Primitive {
            Unit,
            Newtype(Byte),
            Struct { a: Byte },
        }

        #[cfg(feature = "nightly")]
        #[repr(u8)]
        #[cbor(offset_of_enum)]
        enum OffsetOfEnum {
            Struct { a: Byte },
        }

        #[repr(C, u8)]
        enum Union {
            Unit,
            Newtype(Byte),
            Struct { a: Byte },
        }

        #[repr(C, u8)]
        enum GenericUnion<T> {
            Unit,
            Newtype(T),
        }

        #[serde(tag = "t")]
        #[cbor(max_encoded_len)]
        enum Internal {
            Unit,
            Newtype(Named),
            Struct { a: Byte },
        }

        #[serde(tag = "t", content = "c")]
        #[cbor(max_encoded_len)]
        enum Adjacent {
            Unit,
            Newtype(Byte),
            Struct { a: Byte },
        }

        #[serde(untagged)]
        #[cbor(max_encoded_len)]
        enum Untagged {
            Newtype(Byte),
            Struct { a: Byte },
        }

        #[serde(untagged)]
        enum Claiming {
            First(Tagged<61, Byte>),
            Rest(AnyTag<Byte>),
        }

        #[serde(untagged)]
        #[cbor(by_keys)]
        enum ByKeys {
            Code(Byte),
            First { a: Byte },
            Second(OnlyB),
        }

        #[serde(untagged)]
        #[cbor(by_keys)]
        enum GenericByKeys<T> {
            First(OnlyB),
            Second(T),
        }

        #[serde(deny_unknown_fields)]
        struct OnlyA {
            a: Byte,
        }

        #[serde(deny_unknown_fields)]
        struct OnlyB {
            b: Byte,
        }

        #[cbor(sequence)]
        struct Sequence {
            a: Byte,
            #[serde(flatten)]
            rest: Vec<Element>,
        }

        #[cbor(array)]
        struct Element {
            a: Byte,
            #[serde(skip_serializing_if = "Option::is_none")]
            b: ::core::option::Option<Tagged<61, Byte>>,
        }

        #[cbor(sequence)]
        struct ClaimingSequence {
            #[serde(skip_serializing_if = "Option::is_none")]
            a: ::core::option::Option<Tagged<61, Byte>>,
            #[serde(skip_serializing_if = "Option::is_none")]
            b: ::core::option::Option<AnyTag<Byte>>,
            c: Byte,
        }

        #[cbor(sequence)]
        struct SplicingSequence {
            a: Byte,
            #[serde(flatten)]
            inner: GenericRow<Byte>,
        }

        enum Tags {
            #[cbor(cbor_tag = 1)]
            A(Byte),
            #[cbor(cbor_tag = 2)]
            B { a: Byte },
        }
    }

    enum Label {
        Alg = 1,
    }

    fn nine() -> Byte {
        9
    }

    mod coded {
        use ::cbor_static::{
            AnyTag, Decode, Encode, SequenceDecode, SequenceEncode, from_sequence, from_slice,
            to_sequence,
        };
        use ::rstest::rstest;
        use ::std::fmt::Debug;
        use ::std::prelude::v1::*;
        use ::std::{assert_eq, vec};

        use super::super::common::encode;
        use super::{
            Adjacent, Associated, BoundedNewtype, ByKeys, Checked, Choosing, Claiming,
            ClaimingSequence, Counted, Digest, Discriminated, DiscriminatedByte, Element, External,
            Filled, Generic, GenericByKeys, GenericRow, GenericUnion, Holder, Indexed, Internal,
            Keyed, Labelled, Named, Newtype, Newtypes, Omissible, OnlyA, OnlyB, Primitive,
            RangedRow, Row, RowHolder, Sequence, Sorted, SortedHolder, SortedVariants,
            SplicingSequence, Tags, Through, Union, Unit, Untagged,
        };

        #[rstest]
        #[case::unit(Unit, b"\xf6")]
        #[case::newtype(Newtype(1), b"\x01")]
        #[case::bounded_newtype(BoundedNewtype(1), b"\x01")]
        #[case::through(Through((1, 2)), b"\x42\x01\x02")]
        #[case::row(Row { a: 1, b: 0, c: Some(2) }, b"\x82\x01\x02")]
        #[case::filled(Filled { a: 1, b: 2, c: 9 }, b"\x82\x01\x02")]
        #[case::ranged_row(RangedRow { a: 1 }, b"\x81\x01")]
        #[case::counted(Counted { a: 1, b: Some(2), c: None }, b"\x82\x01\x02")]
        #[case::omissible(Omissible { a: None }, b"\x80")]
        #[case::named(Named { a: 1, b: None, c: 0 }, b"\xa2\x61a\x01\x61b\xf6")]
        #[case::keyed(Keyed { a: 1, b: 2, c: 3, d: 0, e: None }, b"\xa3\x01\x01\x02\x02\x03\x03")]
        #[case::labelled(Labelled { alg: 2 }, b"\xa1\x01\x02")]
        #[case::sorted(Sorted { b: 1, a: 2 }, b"\xa2\x61a\x02\x61b\x01")]
        #[case::checked(
            Checked {
                most: vec![],
                least: vec![1],
                between: vec![1, 2],
                bytes: vec![1],
                most_bytes: vec![],
                least_bytes: vec![1],
                ranged: 9,
                literal: 1,
                through: (1, 2),
            },
            b"\xa9\x64most\x80\x65least\x81\x01\x67between\x82\x01\x02\x65bytes\x41\x01\
              \x6amost_bytes\x40\x6bleast_bytes\x41\x01\x66ranged\x09\x67literal\x01\
              \x67through\x42\x01\x02"
        )]
        #[case::digest(Digest { a: [1, 2] }, b"\xa1\x61a\x42\x01\x02")]
        #[case::generic(Generic { a: 1 }, b"\xa1\x61a\x01")]
        #[case::generic_row(GenericRow { a: 1 }, b"\x81\x01")]
        #[case::holder(
            Holder { z: 1, inner: Named { a: 2, b: None, c: 0 } },
            b"\xa3\x61z\x01\x61a\x02\x61b\xf6"
        )]
        #[case::sorted_holder(
            SortedHolder { c: 1, inner: Sorted { b: 2, a: 3 } },
            b"\xa3\x61a\x03\x61b\x02\x61c\x01"
        )]
        #[case::row_holder(RowHolder { z: 1, inner: GenericRow { a: 2 } }, b"\x82\x01\x02")]
        #[case::choosing(
            Choosing { z: 1, choice: Newtypes::B(2) },
            b"\xa2\x61z\x01\x61B\x02"
        )]
        #[case::external_unit(External::Unit, b"\x64Unit")]
        #[case::external_newtype(External::Newtype(1), b"\xa1\x67Newtype\x01")]
        #[case::external_struct(
            External::Struct { a: 1, b: (2, 3) },
            b"\xa1\x66Struct\xa2\x61a\x01\x61b\x42\x02\x03"
        )]
        #[case::external_row(External::Row { a: 1 }, b"\xa1\x63Row\x81\x01")]
        #[case::external_pair(External::Pair(1, None), b"\xa1\x64Pair\x82\x01\xf6")]
        #[case::sorted_unit(SortedVariants::Unit, b"\x64Unit")]
        #[case::sorted_newtype(SortedVariants::Newtype(1), b"\xa1\x67Newtype\x01")]
        #[case::sorted_variant(
            SortedVariants::Struct { b: 1, a: 2 },
            b"\xa1\x66Struct\xa2\x61a\x02\x61b\x01"
        )]
        #[case::indexed_unit(Indexed::Unit, b"\x00")]
        #[case::indexed_newtype(Indexed::Newtype(1), b"\x82\x01\x01")]
        #[case::indexed_row(Indexed::Row { a: 1, b: None }, b"\x82\x02\x01")]
        #[case::indexed_keyed(Indexed::Keyed { a: 1 }, b"\x82\x03\xa1\x01\x01")]
        #[case::discriminated(Discriminated::High, b"\x05")]
        #[case::discriminated_byte(DiscriminatedByte::High(1), b"\x82\x05\x01")]
        #[case::associated(Associated::Shadow(1), b"\xa1\x66Shadow\x01")]
        #[case::primitive(Primitive::Struct { a: 1 }, b"\xa1\x66Struct\xa1\x61a\x01")]
        #[case::union(Union::Struct { a: 1 }, b"\xa1\x66Struct\xa1\x61a\x01")]
        #[case::generic_union(GenericUnion::Newtype(1), b"\xa1\x67Newtype\x01")]
        #[case::internal_unit(Internal::Unit, b"\xa1\x61t\x64Unit")]
        #[case::internal_newtype(
            Internal::Newtype(Named { a: 1, b: None, c: 0 }),
            b"\xa3\x61t\x67Newtype\x61a\x01\x61b\xf6"
        )]
        #[case::adjacent(Adjacent::Newtype(1), b"\xa2\x61t\x67Newtype\x61c\x01")]
        #[case::untagged(Untagged::Struct { a: 1 }, b"\xa1\x61a\x01")]
        #[case::claiming(Claiming::Rest(AnyTag::new(62, 1)), b"\xd8\x3e\x01")]
        #[case::by_keys(ByKeys::Second(OnlyB { b: 1 }), b"\xa1\x61b\x01")]
        #[case::generic_by_keys(
            GenericByKeys::<OnlyA>::Second(OnlyA { a: 1 }),
            b"\xa1\x61a\x01"
        )]
        #[case::tags(Tags::B { a: 1 }, b"\xc2\xa1\x61a\x01")]
        fn every_shape_as_beside_the_prelude<
            T: Encode + for<'de> Decode<'de> + Debug + PartialEq,
        >(
            #[case] value: T,
            #[case] bytes: &[u8],
        ) {
            assert_eq!(encode(&value), bytes);
            assert_eq!(from_slice::<T>(bytes), Ok(value));
        }

        #[rstest]
        #[case::repeated(
            Sequence { a: 1, rest: vec![Element { a: 2, b: None }] },
            b"\x01\x02"
        )]
        #[case::claiming(
            ClaimingSequence { a: None, b: Some(AnyTag::new(62, 1)), c: 2 },
            b"\xd8\x3e\x01\x02"
        )]
        #[case::splicing(
            SplicingSequence { a: 1, inner: GenericRow { a: 2 } },
            b"\x01\x02"
        )]
        fn every_sequence_as_beside_the_prelude<
            T: SequenceEncode + for<'de> SequenceDecode<'de> + Debug + PartialEq,
        >(
            #[case] value: T,
            #[case] bytes: &[u8],
        ) {
            let mut out = [0; 16];
            assert_eq!(
                to_sequence(&value, &mut out).map(|len| &out[..len]),
                Ok(bytes)
            );
            assert_eq!(from_sequence::<T>(bytes), Ok(value));
        }
    }
}

type Byte = u8;

mod pair {
    use cbor_static::{Error, Token, TokenWriter, Tokens};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a module's `encode` takes the signature `with` gives it"
    )]
    pub fn encode(bytes: &(u8, u8), out: &mut TokenWriter<'_>) -> Result<(), Error> {
        out.write(Token::Bytes(&[bytes.0, bytes.1])).map(|_| ())
    }

    pub fn decode(input: &mut Tokens<'_>) -> Result<(u8, u8), Error> {
        use cbor_static::ErrorKind;

        match input.next() {
            Some(Ok(Token::Bytes(&[a, b]))) => Ok((a, b)),
            Some(Err(error)) => Err(error),
            _ => Err(ErrorKind::TypeMismatch.into()),
        }
    }
}

macro_rules! coded_beside {
    ($($name:ident)*) => { $(
        mod $name {
            use cbor_static::Cbor;

            use super::common::golden;

            const $name: u8 = 9;

            #[test]
            fn a_field_through_a_module() {
                use super::common::golden_contiguous;
                use super::pair;

                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                struct Through {
                    #[cbor(with = pair)]
                    a: (u8, u8),
                }

                golden_contiguous(&Through { a: (1, 2) }, b"\xa1\x61a\x42\x01\x02");
            }

            #[test]
            fn an_enum() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                #[cbor(deterministic)]
                enum Named {
                    Unit,
                    Newtype(u8),
                    Struct { b: u8, a: u8 },
                }

                golden(&Named::Unit, b"\x64Unit");
                golden(&Named::Newtype(1), b"\xa1\x67Newtype\x01");
                golden(
                    &Named::Struct { b: 1, a: 2 },
                    b"\xa1\x66Struct\xa2\x61a\x02\x61b\x01",
                );
            }

            #[test]
            fn an_index_enum() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                #[cbor(index)]
                enum Indexed {
                    Unit,
                    Newtype(u8),
                    #[cbor(array)]
                    Positional { a: u8, b: Option<u8> },
                    Keyed {
                        #[cbor(key = 1)]
                        a: u8,
                    },
                }

                golden(&Indexed::Unit, b"\x00");
                golden(&Indexed::Newtype(1), b"\x82\x01\x01");
                golden(&Indexed::Positional { a: 1, b: None }, b"\x82\x02\x01");
                golden(&Indexed::Keyed { a: 1 }, b"\x82\x03\xa1\x01\x01");
            }

            #[test]
            fn structs() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                #[cbor(array)]
                struct Row {
                    a: u8,
                    b: Option<u8>,
                }

                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                struct Keyed {
                    #[cbor(key = 1)]
                    a: u8,
                }

                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                struct Newtype(u8);

                golden(&Row { a: 1, b: None }, b"\x81\x01");
                golden(&Keyed { a: 1 }, b"\xa1\x01\x01");
                golden(&Newtype($name), b"\x09");
            }
        }
    )* };
}

coded_beside!(value);
#[cfg(not(miri))]
coded_beside!(writer len shadow field tokens);
