#![forbid(unsafe_code)]
#![cfg(feature = "alloc")]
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

/// Variants, macros and methods of the user's that have the names of the prelude's.
#[allow(
    dead_code,
    unused_imports,
    unused_macros,
    reason = "derived code would find them if it named the prelude's without a path"
)]
mod named_as_the_preludes {
    use cbor_static::Cbor;

    use super::common::golden;

    use Level::{Copy, None, Some};
    use {refused as assert, refused as panic};

    macro_rules! refused {
        ($($_:tt)*) => {
            compile_error!("the user's macro")
        };
    }
    use refused;

    enum Level {
        None,
        Some,
        Copy,
    }

    trait Method: Sized {
        fn contains(self) {}
        fn field(self) {}
        fn fields(self) {}
        fn get(self) {}
        fn len(self) {}
        fn payload(self) {}
    }

    impl<T> Method for T {}

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Newtype(u8);

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(array)]
    struct Row {
        a: u8,
        #[cbor(range = 1..=9)]
        b: u8,
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Keyed {
        #[cbor(key = 1)]
        a: u8,
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Holder {
        a: u8,
        #[serde(flatten)]
        inner: Keyed,
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(deterministic)]
    enum Choice {
        Unit,
        Newtype(u8),
        Struct { b: u8, a: u8 },
    }

    #[test]
    fn every_shape_codes_as_beside_the_preludes() {
        golden(&Newtype(1), b"\x01");
        golden(&Row { a: 1, b: 2 }, b"\x82\x01\x02");
        golden(&Keyed { a: 1 }, b"\xa1\x01\x01");
        golden(
            &Holder {
                a: 1,
                inner: Keyed { a: 2 },
            },
            b"\xa2\x61a\x01\x01\x02",
        );
        golden(&Choice::Unit, b"\x64Unit");
        golden(&Choice::Newtype(1), b"\xa1\x67Newtype\x01");
        golden(
            &Choice::Struct { b: 1, a: 2 },
            b"\xa1\x66Struct\xa2\x61a\x02\x61b\x01",
        );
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
fn a_variant_may_be_named_as_a_type_of_the_derives() {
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

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[repr(C, u8)]
    enum Mirrored {
        __Mirror(u8),
        __Payload(u8),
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
    golden(&Mirrored::__Mirror(1), b"\xa1\x68__Mirror\x01");
    golden(&Mirrored::__Payload(1), b"\xa1\x69__Payload\x01");
}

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
