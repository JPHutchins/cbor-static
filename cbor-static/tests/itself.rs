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
