#![forbid(unsafe_code)]
//! Keys as long as a key may be, alike but for their last byte.

mod common;

use cbor_static::Cbor;
use common::{decode, encode};
use rstest::rstest;

macro_rules! keyed_by {
    ($b:expr, $c:expr) => {
        const B: &str = $b;
        const C: &str = $c;

        #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
        #[cbor(deterministic)]
        struct Sorted {
            #[cbor(key = $c)]
            c: u8,
            #[cbor(key = $b)]
            b: u8,
        }

        #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
        struct Inner {
            #[cbor(key = $c)]
            c: u8,
        }

        #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
        struct Outer {
            #[cbor(key = $b)]
            b: u8,
            #[cbor(flatten)]
            inner: Inner,
        }

        #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
        #[cbor(untagged, by_keys)]
        enum Either {
            B {
                #[cbor(key = $b)]
                b: u8,
            },
            C {
                #[cbor(key = $c)]
                c: u8,
            },
        }

        #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
        #[cbor(tag = $b)]
        enum Tagged {
            Inner(Inner),
        }
    };
}

keyed_by!(
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab",
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaac"
);

const _: () = assert!(B.len() == 255 && C.len() == 255);

fn entry(key: &str, value: u8) -> Vec<u8> {
    [b"\x78\xff", key.as_bytes(), &[value]].concat()
}

#[test]
fn a_deterministic_struct_sorts_them_by_the_last_byte() {
    let value = Sorted { c: 2, b: 1 };
    let bytes = [b"\xa2".as_slice(), &entry(B, 1), &entry(C, 2)].concat();
    assert_eq!(encode(&value), bytes);
    assert_eq!(decode(&bytes), Ok(value));
}

#[test]
fn a_struct_and_the_one_it_flattens_hold_one_each() {
    let value = Outer {
        b: 1,
        inner: Inner { c: 2 },
    };
    let bytes = [b"\xa2".as_slice(), &entry(B, 1), &entry(C, 2)].concat();
    assert_eq!(encode(&value), bytes);
    assert_eq!(decode(&bytes), Ok(value));
}

#[test]
fn an_internally_tagged_enum_tells_its_tag_from_a_payloads_key() {
    let value = Tagged::Inner(Inner { c: 2 });
    let bytes = [b"\xa2\x78\xff", B.as_bytes(), b"\x65Inner", &entry(C, 2)].concat();
    assert_eq!(encode(&value), bytes);
    assert_eq!(decode(&bytes), Ok(value));
}

#[rstest]
#[case(Either::B { b: 1 }, &entry(B, 1))]
#[case(Either::C { c: 2 }, &entry(C, 2))]
fn a_by_keys_enum_tells_its_variants_apart_by_them(#[case] value: Either, #[case] entry: &[u8]) {
    let bytes = [b"\xa1", entry].concat();
    assert_eq!(encode(&value), bytes);
    assert_eq!(decode(&bytes), Ok(value));
}
