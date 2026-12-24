#![forbid(unsafe_code)]
#![cfg(feature = "alloc")]
#![expect(unused_parens, reason = "a type in parentheses is one of the cases")]
//! Field types that a macro passes as a `ty`, which reach the derive in an invisible group, bare or
//! in parentheses: each codes as the type written out does.

mod common;

use cbor_static::Cbor;

#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[cbor(array)]
pub struct Mark {
    at: u8,
}

macro_rules! coded_as_written_out {
    ($module:ident, $byte:ty, $bytes:ty, $marks:ty) => {
        mod $module {
            use cbor_static::{Cbor, Nullable, from_sequence, from_slice, to_sequence};

            use super::Mark;
            use super::common::{encode, golden};

            #[test]
            fn a_trailing_none_is_left_out() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                #[cbor(array)]
                struct Point {
                    x: u8,
                    y: $byte,
                }

                golden(&Point { x: 1, y: None }, b"\x81\x01");
            }

            #[test]
            fn a_variants_trailing_none_is_left_out() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                enum Shape {
                    #[cbor(array)]
                    Point { x: u8, y: $byte },
                }

                golden(&Shape::Point { x: 1, y: None }, b"\xa1\x65Point\x81\x01");
            }

            #[test]
            fn a_none_is_skipped() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                struct Point {
                    #[serde(skip_serializing_if = "Option::is_none")]
                    x: $byte,
                    y: u8,
                }

                golden(&Point { x: None, y: 1 }, b"\xa1\x61y\x01");
            }

            #[test]
            fn an_option_with_a_minimum_defaults_to_none() {
                #[derive(Cbor, Debug, PartialEq)]
                struct Named {
                    #[cbor(default, min_len = 1)]
                    name: $bytes,
                }

                assert_eq!(from_slice(b"\xa0"), Ok(Named { name: None }));
                assert_eq!(encode(&Named { name: None }), b"\xa1\x64name\xf6");
            }

            #[test]
            fn an_options_own_lead_decides_whether_it_is_present() {
                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                #[cbor(sequence)]
                struct Items {
                    #[serde(skip_serializing_if = "Option::is_none")]
                    count: $byte,
                    on: Nullable<bool>,
                }

                assert_eq!(
                    from_sequence(b"\xf6"),
                    Ok(Items {
                        count: None,
                        on: Nullable(None)
                    })
                );
            }

            #[test]
            fn a_flattened_vec_repeats_its_elements() {
                #[derive(Cbor, Debug, PartialEq)]
                #[cbor(sequence)]
                struct Marked {
                    on: bool,
                    #[serde(flatten)]
                    marks: $marks,
                }

                let marked = Marked {
                    on: true,
                    marks: vec![Mark { at: 1 }, Mark { at: 2 }],
                };
                let mut out = [0; 3];
                assert_eq!(to_sequence(&marked, &mut out), Ok(3));
                assert_eq!(out, *b"\xf5\x01\x02");
                assert_eq!(from_sequence(&out), Ok(marked));
            }
        }
    };
}

coded_as_written_out!(grouped, Option<u8>, Option<Vec<u8>>, Vec<Mark>);
coded_as_written_out!(parenthesized, (Option<u8>), (Option<Vec<u8>>), (Vec<Mark>));
