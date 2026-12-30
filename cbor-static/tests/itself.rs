#![forbid(unsafe_code)]
//! `Self` in a definition is the type itself, wherever derived code writes it again.
#![cfg(feature = "alloc")]

mod common;

use cbor_static::{Cbor, ErrorKind};
use common::{decode, golden, golden_in_place};
use rstest::rstest;

#[test]
fn in_a_variants_field_type() {
    #[derive(Cbor, Debug, PartialEq)]
    enum Tree {
        Leaf {
            a: u8,
            #[serde(skip)]
            parent: Option<Box<Self>>,
        },
        Sized([u8; Self::LEN]),
    }

    impl Tree {
        const LEN: usize = 2;
    }

    golden_in_place(
        &Tree::Leaf { a: 1, parent: None },
        b"\xa1\x64Leaf\xa1\x61a\x01",
    );
    golden_in_place(&Tree::Sized([1, 2]), b"\xa1\x65Sized\x82\x01\x02");
}

#[test]
fn in_a_discriminant() {
    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(index)]
    enum Level {
        High = Self::HIGHEST,
        Low = 1,
    }

    impl Level {
        const HIGHEST: isize = 3;
    }

    golden(&Level::High, b"\x03");
    golden(&Level::Low, b"\x01");
}

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
struct Bounded<'a> {
    #[cbor(max_len = Self::LEN)]
    text: &'a str,
    #[cbor(range = Self::LEAST..=9)]
    ranged: u8,
    #[cbor(literal = Self::LEAST)]
    literal: u8,
}

impl Bounded<'_> {
    const LEN: usize = 1;
    const LEAST: u8 = 3;
}

#[rstest]
#[case::within(b"\xa3\x64text\x61x\x66ranged\x03\x67literal\x03", Ok(Bounded { text: "x", ranged: 3, literal: 3 }))]
#[case::longer(
    b"\xa3\x64text\x62xx\x66ranged\x03\x67literal\x03",
    Err(ErrorKind::LimitExceeded)
)]
#[case::outside(
    b"\xa3\x64text\x61x\x66ranged\x02\x67literal\x03",
    Err(ErrorKind::OutOfRange)
)]
#[case::other(
    b"\xa3\x64text\x61x\x66ranged\x03\x67literal\x04",
    Err(ErrorKind::OutOfRange)
)]
fn in_a_bound(#[case] bytes: &'static [u8], #[case] decoded: Result<Bounded<'static>, ErrorKind>) {
    assert_eq!(decode(bytes), decoded);
}

#[test]
fn in_a_with_fields_type() {
    use common::golden_contiguous;

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Raw {
        #[cbor(with = bytes)]
        a: [u8; Self::LEN],
    }

    impl Raw {
        const LEN: usize = 2;
    }

    golden_contiguous(&Raw { a: [1, 2] }, b"\xa1\x61a\x42\x01\x02");
}

#[test]
fn as_a_with_module() {
    use cbor_static::{Error, TokenWriter, Tokens};
    use common::golden_contiguous;

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Own {
        #[cbor(with = Self)]
        a: [u8; 2],
    }

    impl Own {
        #[expect(
            clippy::trivially_copy_pass_by_ref,
            reason = "a module's `encode` takes the signature a `with` field calls"
        )]
        fn encode(value: &[u8; 2], writer: &mut TokenWriter<'_>) -> Result<(), Error> {
            bytes::encode(value, writer)
        }

        fn decode(tokens: &mut Tokens<'_>) -> Result<[u8; 2], Error> {
            bytes::decode(tokens)
        }
    }

    golden_contiguous(&Own { a: [1, 2] }, b"\xa1\x61a\x42\x01\x02");
}

#[test]
fn as_the_holder_of_a_traits_default() {
    trait Made {
        fn make() -> u8;
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Own {
        #[serde(default = "Self::make")]
        a: u8,
    }

    impl Made for Own {
        fn make() -> u8 {
            9
        }
    }

    assert_eq!(decode(b"\xa0"), Ok(Own { a: 9 }));
}

#[test]
fn as_a_with_module_of_a_traits_functions() {
    use cbor_static::{Error, TokenWriter, Tokens};
    use common::golden_contiguous;

    trait Coded {
        #[expect(
            clippy::trivially_copy_pass_by_ref,
            reason = "a module's `encode` takes the signature a `with` field calls"
        )]
        fn encode(value: &[u8; 2], writer: &mut TokenWriter<'_>) -> Result<(), Error>;
        fn decode(tokens: &mut Tokens<'_>) -> Result<[u8; 2], Error>;
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    struct Own {
        #[cbor(with = Self)]
        a: [u8; 2],
    }

    impl Coded for Own {
        fn encode(value: &[u8; 2], writer: &mut TokenWriter<'_>) -> Result<(), Error> {
            bytes::encode(value, writer)
        }

        fn decode(tokens: &mut Tokens<'_>) -> Result<[u8; 2], Error> {
            bytes::decode(tokens)
        }
    }

    golden_contiguous(&Own { a: [1, 2] }, b"\xa1\x61a\x42\x01\x02");
}

/// Two bytes as a byte string.
mod bytes {
    use cbor_static::{Error, ErrorKind, Token, TokenWriter, Tokens};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a module's `encode` takes the signature a `with` field calls"
    )]
    pub fn encode(value: &[u8; 2], writer: &mut TokenWriter<'_>) -> Result<(), Error> {
        writer.write(Token::Bytes(value)).map(|_| ())
    }

    pub fn decode(tokens: &mut Tokens<'_>) -> Result<[u8; 2], Error> {
        match tokens.next() {
            Some(Ok(Token::Bytes(value))) => {
                value.try_into().map_err(|_| ErrorKind::OutOfRange.into())
            }
            Some(Err(error)) => Err(error),
            _ => Err(ErrorKind::TypeMismatch.into()),
        }
    }
}
