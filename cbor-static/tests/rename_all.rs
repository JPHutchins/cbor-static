#![forbid(unsafe_code)]
#![cfg(all(feature = "serde", feature = "alloc"))]
//! Under each of `rename_all`'s rules, a type is named as serde's own derive names it.

use core::fmt::Debug;

use cbor_static::{Cbor, Decode, Encode};
use rstest::rstest;
use serde::Serialize;

/// `value` has the names that serde gives it, by which it is read again.
fn named_as_by_serde<T>(value: &T)
where
    T: Serialize + Encode + for<'de> Decode<'de> + Debug + PartialEq,
{
    let bytes = cbor_static::to_vec(value).expect("a value with an encoding");
    assert_eq!(cbor_static::serde::to_vec(value), Ok(bytes.clone()));
    assert_eq!(cbor_static::from_slice::<T>(&bytes).as_ref(), Ok(value));
}

macro_rules! rules {
    ($($name:ident: $rule:literal,)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn fields() {
                #[expect(non_snake_case, reason = "serde keeps such a name's capitals")]
                #[derive(Cbor, Serialize, Debug, PartialEq)]
                #[serde(rename_all = $rule)]
                struct Fields {
                    outcome: u8,
                    very_tasty: u8,
                    keyOps: u8,
                    _led: u8,
                    two__gaps: u8,
                    r#type: u8,
                    maß_über: u8,
                }

                named_as_by_serde(&Fields {
                    outcome: 1,
                    very_tasty: 2,
                    keyOps: 3,
                    _led: 4,
                    two__gaps: 5,
                    r#type: 6,
                    maß_über: 7,
                });
            }

            #[expect(non_camel_case_types, reason = "serde keeps such a name's underscore")]
            #[derive(Cbor, Serialize, Debug, PartialEq)]
            #[serde(rename_all = $rule)]
            enum Variants {
                Outcome,
                VeryTasty,
                HTTPServer,
                Key_Ops,
                MaßÜber,
            }

            #[rstest]
            #[case::one_word(Variants::Outcome)]
            #[case::two_words(Variants::VeryTasty)]
            #[case::initials(Variants::HTTPServer)]
            #[case::underscore(Variants::Key_Ops)]
            #[case::not_ascii(Variants::MaßÜber)]
            fn a_variant(#[case] variant: Variants) {
                named_as_by_serde(&variant);
            }
        }
    )*};
}

rules! {
    lower: "lowercase",
    upper: "UPPERCASE",
    pascal: "PascalCase",
    camel: "camelCase",
    snake: "snake_case",
    screaming_snake: "SCREAMING_SNAKE_CASE",
    kebab: "kebab-case",
    screaming_kebab: "SCREAMING-KEBAB-CASE",
}
