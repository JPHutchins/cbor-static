#![forbid(unsafe_code)]
#![cfg(feature = "alloc")]
#![expect(
    clippy::upper_case_acronyms,
    non_upper_case_globals,
    reason = "the names that the derive gave its constants and bindings"
)]
//! Constants of the user's, named as the derive once named its own constants and bindings: each type
//! codes as it does without them.

mod common;

use cbor_static::{Cbor, ErrorKind, from_slice, to_slice};
use common::{encode, golden};
use rstest::rstest;

const LAYOUT: usize = 3;
const LAYOUT_KEYS: [u8; 3] = [0; 3];
const LAYOUT_NAMES: [u8; 3] = [0; 3];
const LAYOUT_SORTED: [u8; 3] = [0; 3];
const LAYOUT_ON_KEYS: [u8; 3] = [0; 3];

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
fn a_length_is_bounded_by_the_users_constant<T: From<Vec<u8>> + cbor_static::Encode>(
    #[case] made: fn(Vec<u8>) -> T,
) {
    let mut out = [0; 16];
    for (len, written) in [
        (2, Err(ErrorKind::OutOfRange)),
        (3, Ok(7)),
        (4, Err(ErrorKind::LimitExceeded)),
    ] {
        assert_eq!(
            to_slice(&made(vec![0; len]), &mut out).map_err(|error| error.kind),
            written,
            "{len} items"
        );
    }
}

#[test]
fn a_variants_length_is_bounded_by_the_users_constant() {
    #[derive(Cbor, Debug, PartialEq)]
    enum Switch {
        ON {
            #[cbor(max_len = LAYOUT_ON_KEYS.len())]
            a: Vec<u8>,
        },
    }

    let on = Switch::ON { a: vec![1, 2, 3] };
    assert_eq!(from_slice(&encode(&on)), Ok(on));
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
fn a_value_is_checked_against_the_users_constant() {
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

#[test]
fn a_discriminant_is_the_users_constant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(index)]
    enum Level {
        High = LAYOUT_NAMES.len().cast_signed(),
    }

    golden(&Level::High, b"\x03");
}

#[test]
fn a_flattening_structs_length_is_bounded_by_the_users_constants() {
    const layout: usize = 2;
    const kinds: usize = 3;

    #[derive(Cbor, Debug, PartialEq)]
    struct Inner {
        b: u8,
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Outer {
        #[cbor(min_len = layout, max_len = kinds)]
        a: Vec<u8>,
        #[serde(flatten)]
        inner: Inner,
    }

    let outer = Outer {
        a: vec![1, 2, 3],
        inner: Inner { b: 4 },
    };
    assert_eq!(from_slice(&encode(&outer)), Ok(outer));
}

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

#[test]
fn a_payload_is_not_compared_with_a_constant_of_its_type() {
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

    for (msg, bytes) in [
        (Msg::Text("yy"), b"\xa1\x64Text\x62yy".as_slice()),
        (Msg::Text(value), b"\xa1\x64Text\x61x"),
        (
            Msg::Named { text: "yy" },
            b"\xa1\x65Named\xa1\x64text\x62yy",
        ),
        (Msg::Listed { text: "yy" }, b"\xa1\x66Listed\x81\x62yy"),
    ] {
        assert_eq!(encode(&msg), bytes);
        assert_eq!(from_slice(bytes), Ok(msg));
    }
}

mod pair {
    use cbor_static::{Error, ErrorKind, Token, TokenWriter, Tokens};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a module's `encode` takes the signature `with` gives it"
    )]
    pub fn encode(bytes: &(u8, u8), out: &mut TokenWriter<'_>) -> Result<(), Error> {
        out.write(Token::Bytes(&[bytes.0, bytes.1])).map(|_| ())
    }

    pub fn decode(input: &mut Tokens<'_>) -> Result<(u8, u8), Error> {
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

            use super::common::{golden, golden_contiguous};
            use super::pair;

            const $name: u8 = 9;

            #[test]
            fn a_field_through_a_module() {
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
