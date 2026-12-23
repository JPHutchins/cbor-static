//! A type whose codec comes from a description that no derive wrote, as a front end other than the
//! derive would emit it, codes as the derived type does.

#![expect(
    unsafe_code,
    reason = "a front end's output implements the codec traits"
)]

use cbor_static::{Cbor, Decode, Encode, Error, from_slice, to_slice};

/// What the front end's schema says: `{ id: uint, ? note: text, at: [ x: int, y: int ] }`.
#[derive(Debug, PartialEq)]
struct Reading<'a> {
    id: u32,
    note: Option<&'a str>,
    at: Place,
}

#[derive(Debug, PartialEq, Cbor)]
#[cbor(array)]
struct Place {
    x: i16,
    y: i16,
}

#[derive(Debug, PartialEq, Cbor)]
struct Derived<'a> {
    id: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
    at: Place,
}

const _: () = {
    use cbor_static::__private as p;
    use cbor_static::__private::description as d;
    use core::mem::offset_of;

    const KEYS: &[p::Key] = &[p::Key::Text("id"), p::Key::Text("note"), p::Key::Text("at")];
    const NAMES: [u8; p::names_len(KEYS)] = p::names(KEYS);
    const PLACES: [p::FieldLayout; KEYS.len()] = p::name_places(KEYS);

    macro_rules! described {
        ([$($generics:tt)*], $of:lifetime, $direction:ty, $kind:ty, $glue:expr, $checked:expr) => {
            impl<$($generics)*> d::Described<$direction> for Reading<$of> {
                const FIELDS: d::FieldsOf<$direction> = &[
                    d::Field {
                        name: "id",
                        at: offset_of!(Self, id),
                        omission: d::Omission::Never,
                        coding: <u32 as d::Coded<$direction>>::CODING,
                    },
                    d::Field {
                        name: "note",
                        at: offset_of!(Self, note),
                        omission: d::Omission::Absent,
                        coding: <Option<&$of str> as d::Coded<$direction>>::CODING,
                    },
                    d::Field {
                        name: "at",
                        at: offset_of!(Self, at),
                        omission: d::Omission::Never,
                        coding: <Place as d::Coded<$direction>>::CODING,
                    },
                ];
                const SHAPE: d::Shape<$direction> = d::Shape {
                    form: d::Form::Map { deny: false },
                    table: d::Table {
                        layout: &p::Layout {
                            names: &NAMES,
                            fields: &const {
                                d::places::<_, _, [p::FieldLayout; 3]>(
                                    (NAMES.len(), &PLACES),
                                    <Self as d::Described<$direction>>::FIELDS,
                                    &[],
                                )
                            },
                        },
                        kinds: &const {
                            d::kinds::<_, _, [&'static $kind; 3]>(
                                <Self as d::Described<$direction>>::FIELDS,
                                &[],
                            )
                        },
                    },
                    order: p::Order::Declared,
                    glue: $glue,
                    leads: None,
                };
                const CHECKED: () = $checked;
            }
        };
    }

    described!(['a], 'a, p::Encoding, p::EncKind, None, d::encodes::<Self, 0>());

    unsafe impl Encode for Reading<'_> {
        const ENCODE: &'static p::EncKind = d::struct_encoding::<Self, 0>().kind;
        type Stack = p::Level<<Place as Encode>::Stack>;
        const MAX_DEPTH: usize = d::struct_encoding::<Self, 0>().depth;
        const ORDER: p::Order = d::struct_encoding::<Self, 0>().facts;
    }

    described!(['de: 'a, 'a], 'a, p::Decoding<'de>, p::DecKind, p::drop_fn::<Self>(), d::decodes::<'de, Self, 0>());

    unsafe impl<'de: 'a, 'a> Decode<'de> for Reading<'a> {
        const DECODE: &'static p::DecKind = d::struct_decoding::<'de, Self, 0>().kind;
        type Stack = p::Level<<Place as Decode<'de>>::Stack>;
        type OptionStack = p::Level<Self::Stack>;
        const MAX_DEPTH: usize = d::struct_decoding::<'de, Self, 0>().depth;
        const NESTED_DECODERS: usize = d::struct_facts::<'de, Self, 0>().nested;
        const LEAD: p::Lead = p::Lead::MAP;
        const CONTIGUOUS: bool = d::struct_facts::<'de, Self, 0>().contiguous;
        const DENIES_UNKNOWN: bool = d::struct_facts::<'de, Self, 0>().denies_unknown;
    }
};

fn both(id: u32, note: Option<&str>) -> (Reading<'_>, Derived<'_>) {
    (
        Reading {
            id,
            note,
            at: Place { x: -1, y: 300 },
        },
        Derived {
            id,
            note,
            at: Place { x: -1, y: 300 },
        },
    )
}

#[test]
fn it_encodes_and_decodes_as_the_derived_type_does() -> Result<(), Error> {
    for note in [None, Some("hi")] {
        let (described, derived) = both(70_000, note);
        let (mut own, mut expected) = ([0; 64], [0; 64]);
        let len = to_slice(&described, &mut own)?;
        let expected_len = to_slice(&derived, &mut expected)?;
        assert_eq!(own[..len], expected[..expected_len]);
        assert_eq!(from_slice::<Reading>(&own[..len])?, described);
    }
    Ok(())
}

#[test]
fn it_refuses_what_the_derived_type_refuses() {
    for input in [
        b"\xa0".as_slice(),
        b"\xa1\x62id\x61x",
        b"\xa1\x62id\x01",
        b"\xa3",
    ] {
        assert_eq!(
            from_slice::<Reading>(input).unwrap_err(),
            from_slice::<Derived>(input).unwrap_err()
        );
    }
}
