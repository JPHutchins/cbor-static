//! Map structs keyed by integers on the direct path, against the engine: the same accept or
//! refuse, value, bytes and `Error`, entries in any order, each field once, unknown entries skipped
//! or refused.

use cbor_static::{Cbor, Decode, Encode, ErrorKind};

use super::common::{Borrowed, agrees, agrees_borrowed, differs, pinned, pinned_encode};
use super::lean::field;
use super::{Inner, seven};

#[derive(Cbor, Debug)]
struct IntKeyed<'a> {
    #[cbor(key = 0)]
    a: u32,
    #[cbor(key = 1)]
    b: &'a str,
    #[cbor(key = 5, default, skip_serializing_if = "Option::is_none")]
    c: Option<u32>,
    #[cbor(key = -3)]
    d: bool,
    #[cbor(key = 30)]
    e: Inner<'a>,
    #[cbor(key = 1000, default, skip_serializing_if = "Option::is_none")]
    f: Option<Inner<'a>>,
}

/// A map of 24 entries, whose head takes a byte past its initial byte.
#[derive(Cbor, Debug)]
struct TwentyFourKeyed {
    #[cbor(key = 0)]
    a: u8,
    #[cbor(key = 1)]
    b: u8,
    #[cbor(key = 2)]
    c: u8,
    #[cbor(key = 3)]
    d: u8,
    #[cbor(key = 4)]
    e: u8,
    #[cbor(key = 5)]
    f: u8,
    #[cbor(key = 6)]
    g: u8,
    #[cbor(key = 7)]
    h: u8,
    #[cbor(key = 8)]
    i: u8,
    #[cbor(key = 9)]
    j: u8,
    #[cbor(key = 10)]
    k: u8,
    #[cbor(key = 11)]
    l: u8,
    #[cbor(key = 12)]
    m: u8,
    #[cbor(key = 13)]
    n: u8,
    #[cbor(key = 14)]
    o: u8,
    #[cbor(key = 15)]
    p: u8,
    #[cbor(key = 16)]
    q: u8,
    #[cbor(key = 17)]
    r: u8,
    #[cbor(key = 18)]
    s: u8,
    #[cbor(key = 19)]
    t: u8,
    #[cbor(key = 20)]
    u: u8,
    #[cbor(key = 21)]
    v: u8,
    #[cbor(key = 22)]
    w: u8,
    #[cbor(key = 23)]
    x: u8,
}

#[derive(Cbor, Debug)]
#[cbor(deny_unknown_fields)]
pub struct IntDeny<'a> {
    #[cbor(key = 0)]
    a: u32,
    #[cbor(key = 1)]
    b: &'a [u8],
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")]
    c: Option<i64>,
}

#[derive(Cbor, Debug)]
struct IntDefaults {
    #[cbor(key = 0)]
    a: u8,
    #[cbor(skip)]
    skipped: u32,
    #[cbor(key = 2, default)]
    b: u16,
    #[cbor(key = 3, default = "seven")]
    c: u32,
    #[cbor(key = 4)]
    d: Option<u8>,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct HoldsKeyed<'a> {
    flag: bool,
    keyed: IntDeny<'a>,
    maybe: Option<IntDefaults>,
}

#[derive(Cbor, Debug)]
#[cbor(index)]
enum KeyedVariant<'a> {
    A,
    B(u32),
    C {
        #[cbor(key = 0)]
        x: u32,
        #[cbor(key = 1)]
        y: bool,
    },
    D {
        #[cbor(key = 7, default, skip_serializing_if = "Option::is_none")]
        name: Option<&'a str>,
        #[cbor(key = 8)]
        inner: Inner<'a>,
    },
}

#[derive(Cbor, Debug)]
struct HoldsVariant<'a> {
    #[cbor(key = 1)]
    v: KeyedVariant<'a>,
    #[cbor(key = 2)]
    list: HoldsKeyed<'a>,
}

borrowed!(IntKeyed, IntDeny, HoldsKeyed, KeyedVariant, HoldsVariant);

#[cfg(not(miri))]
#[test]
fn integer_keys() {
    agrees_borrowed(&[
        IntKeyed {
            a: 1,
            b: "x",
            c: Some(3),
            d: true,
            e: Inner { id: 9, name: "n" },
            f: Some(Inner { id: 2, name: "" }),
        },
        IntKeyed {
            a: 70000,
            b: "",
            c: None,
            d: false,
            e: Inner { id: 0, name: "abc" },
            f: None,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn a_map_of_24_entries() {
    agrees(&[TwentyFourKeyed {
        a: 0,
        b: 11,
        c: 22,
        d: 33,
        e: 44,
        f: 55,
        g: 66,
        h: 77,
        i: 88,
        j: 99,
        k: 110,
        l: 121,
        m: 132,
        n: 143,
        o: 154,
        p: 165,
        q: 176,
        r: 187,
        s: 198,
        t: 209,
        u: 220,
        v: 231,
        w: 242,
        x: 253,
    }]);
}

#[test]
fn deny_unknown_fields() {
    agrees_borrowed(&[
        IntDeny {
            a: 1,
            b: b"xy",
            c: Some(-3),
        },
        IntDeny {
            a: 0,
            b: b"",
            c: None,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn defaulted_and_skipped_fields() {
    agrees(&[
        IntDefaults {
            a: 1,
            skipped: 0,
            b: 2,
            c: 3,
            d: Some(4),
        },
        IntDefaults {
            a: 1,
            skipped: 0,
            b: 0,
            c: 7,
            d: None,
        },
    ]);
}

#[test]
fn held_in_an_array_struct() {
    agrees_borrowed(&[HoldsKeyed {
        flag: true,
        keyed: IntDeny {
            a: 5,
            b: b"q",
            c: None,
        },
        maybe: Some(IntDefaults {
            a: 1,
            skipped: 0,
            b: 2,
            c: 3,
            d: None,
        }),
    }]);
}

#[cfg(not(miri))]
#[test]
fn index_enum_struct_variants() {
    agrees_borrowed(&[
        KeyedVariant::A,
        KeyedVariant::B(4),
        KeyedVariant::C { x: 3, y: true },
        KeyedVariant::D {
            name: Some("z"),
            inner: Inner { id: 1, name: "i" },
        },
        KeyedVariant::D {
            name: None,
            inner: Inner { id: 1, name: "" },
        },
    ]);
    agrees_borrowed(&[HoldsVariant {
        v: KeyedVariant::C { x: 1, y: false },
        list: HoldsKeyed {
            flag: false,
            keyed: IntDeny {
                a: 5,
                b: b"q",
                c: None,
            },
            maybe: None,
        },
    }]);
}

#[derive(Clone, Copy)]
enum Label {
    Alg = 1,
    Crv = -1,
    Big = 70000,
}

#[derive(Cbor, Debug)]
#[cbor(keys = Label)]
struct Labelled {
    alg: i32,
    crv: Option<u32>,
    big: bool,
}

#[derive(Cbor, Debug)]
struct GenericKeyed<'a, T> {
    #[cbor(key = 3)]
    first: T,
    #[cbor(key = 4, default, skip_serializing_if = "Option::is_none")]
    second: Option<T>,
    #[cbor(key = -20)]
    name: &'a str,
}

impl<'de> Borrowed<'de> for GenericKeyed<'_, u16> {
    fn differs(bytes: &'de [u8]) -> Option<String> {
        const { assert!(<GenericKeyed<'de, u16> as Decode<'de>>::DIRECT_DECODE) };
        differs::<GenericKeyed<'de, u16>>(bytes)
    }
}

#[cfg(not(miri))]
#[test]
fn label_keys() {
    agrees(&[
        Labelled {
            alg: -7,
            crv: Some(1),
            big: true,
        },
        Labelled {
            alg: 0,
            crv: None,
            big: false,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn generic() {
    agrees_borrowed(&[
        GenericKeyed {
            first: 1u16,
            second: Some(2),
            name: "g",
        },
        GenericKeyed {
            first: 0u16,
            second: None,
            name: "",
        },
    ]);
}

#[derive(Cbor, Debug)]
struct NoKeys {
    #[cbor(skip)]
    skipped: u8,
}

#[derive(Cbor, Debug)]
struct EmptyMap {}

#[derive(Cbor, Debug)]
struct MixedKeys {
    #[cbor(key = 0)]
    id: u32,
    name: u32,
}

#[derive(Cbor, Debug)]
struct Bounded<'a> {
    #[cbor(key = 0, max_len = 4)]
    name: &'a str,
}

#[derive(Cbor, Debug)]
#[cbor(streaming)]
struct Streamed {
    #[cbor(key = 0)]
    id: u32,
}

#[test]
fn a_streaming_map_stays_on_the_engine() {
    const {
        assert!(!<Streamed as Decode<'_>>::DIRECT_DECODE && !<Streamed as Encode>::DIRECT_ENCODE);
    }
}

#[derive(Cbor, Debug)]
#[cbor(deterministic)]
struct Deterministic {
    #[cbor(key = 0)]
    id: u32,
}

#[derive(Cbor, Debug)]
#[cbor(length_first)]
struct LengthFirst {
    #[cbor(key = 0)]
    id: u32,
}

#[test]
fn a_map_with_a_key_order_stays_on_the_engine() {
    const {
        assert!(
            !<Deterministic as Decode<'_>>::DIRECT_DECODE
                && !<Deterministic as Encode>::DIRECT_ENCODE
        );
        assert!(
            !<LengthFirst as Decode<'_>>::DIRECT_DECODE && !<LengthFirst as Encode>::DIRECT_ENCODE
        );
    }
}

#[test]
fn a_map_without_only_integer_keys_or_with_a_bound_stays_on_the_engine() {
    const {
        assert!(!<NoKeys as Decode<'_>>::DIRECT_DECODE && !<NoKeys as Encode>::DIRECT_ENCODE);
        assert!(!<EmptyMap as Decode<'_>>::DIRECT_DECODE && !<EmptyMap as Encode>::DIRECT_ENCODE);
        assert!(!<MixedKeys as Decode<'_>>::DIRECT_DECODE && !<MixedKeys as Encode>::DIRECT_ENCODE);
        assert!(
            !<Bounded<'_> as Decode<'_>>::DIRECT_DECODE && !<Bounded<'_> as Encode>::DIRECT_ENCODE
        );
    }
}

#[test]
fn a_duplicate_key_is_refused_before_its_value_naming_the_field_read_before_it() {
    pinned::<IntDeny<'_>>(
        b"\xa3\x00\x01\x01\x41x\x00\x02",
        (ErrorKind::DuplicateKey, field(1), 7),
    );
}

#[test]
fn a_missing_field_is_reported_at_its_own_index_after_the_map() {
    pinned::<IntDeny<'_>>(b"\xa1\x01\x40", (ErrorKind::MissingField, 0, 3));
    pinned::<IntDeny<'_>>(b"\xbf\x01\x40\xff", (ErrorKind::MissingField, 0, 4));
}

#[test]
fn a_default_or_none_fills_a_missing_field() {
    assert_eq!(differs::<IntDefaults>(b"\xa1\x00\x05"), None);
    assert!(matches!(
        cbor_static::from_slice::<IntDefaults>(b"\xa1\x00\x05"),
        Ok(IntDefaults {
            a: 5,
            skipped: 0,
            b: 0,
            c: 7,
            d: None
        })
    ));
}

#[test]
fn an_unknown_entry_is_skipped_whole_its_text_validated() {
    assert_eq!(
        differs::<IntDefaults>(b"\xa2\x00\x05\x18\x64\x82\x61a\xa1\x00\x00"),
        None
    );
    pinned::<IntDefaults>(
        b"\xa2\x00\x05\x18\x64\x62\xc3\x28",
        (ErrorKind::InvalidUtf8, 0, 8),
    );
}

#[test]
fn an_error_inside_a_skipped_entry_is_reported_where_the_skip_reached_it() {
    pinned::<IntDefaults>(
        b"\xa2\x18\x64\x82\x01\x62\xc3\x28\x00\x05",
        (ErrorKind::InvalidUtf8, 0, 8),
    );
    pinned::<IntDefaults>(
        b"\xa2\x00\x05\x18\x64\x82\x01",
        (ErrorKind::UnexpectedEnd, 0, 7),
    );
}

#[test]
fn the_input_ending_inside_a_skipped_entry_is_reported_at_its_end_under_no_field() {
    pinned::<IntDefaults>(
        b"\xa2\x03\x05\x18\x64\x82\x01",
        (ErrorKind::UnexpectedEnd, 0, 7),
    );
}

#[test]
fn a_skipped_string_cut_short_ends_the_input_or_under_one_shot_stops_after_the_last_field() {
    pinned::<IntDefaults>(
        b"\xa2\x03\x05\x18\x64\x62a",
        (
            ErrorKind::UnexpectedEnd,
            field(if cfg!(cbor_static_oneshot) { 2 } else { 0 }),
            7,
        ),
    );
}

#[test]
fn trailing_input_after_a_map_is_refused_where_it_ends_under_no_field() {
    pinned::<IntDeny<'_>>(
        b"\xa2\x00\x01\x01\x40\x00",
        (ErrorKind::TrailingInput, 0, 5),
    );
}

#[test]
fn under_deny_an_unknown_entry_is_refused_once_its_keys_head_is_read() {
    pinned::<IntDeny<'_>>(b"\xa2\x00\x01\x18\x64\x00", (ErrorKind::UnknownField, 0, 5));
    pinned::<IntDeny<'_>>(b"\xa1\x61a\x00", (ErrorKind::UnknownField, 0, 2));
}

#[test]
fn a_key_matches_in_any_encoding() {
    assert_eq!(
        differs::<IntDeny<'_>>(b"\xa2\x18\x00\x01\x19\x00\x01\x40"),
        None
    );
    assert!(cbor_static::from_slice::<IntDeny<'_>>(b"\xa2\x18\x00\x01\x19\x00\x01\x40").is_ok());
}

#[test]
fn a_break_where_a_key_goes_in_a_definite_map_is_not_well_formed_but_under_lean_errors() {
    use super::lean::break_where;

    pinned::<IntDeny<'_>>(b"\xa1\xff", (break_where(ErrorKind::UnknownField), 0, 2));
}

#[test]
fn an_indefinite_map_cut_before_its_break_ends_the_input() {
    pinned::<IntDeny<'_>>(b"\xbf\x00\x01\x01\x40", (ErrorKind::UnexpectedEnd, 0, 5));
}

#[test]
fn keys_are_written_in_declared_order_under_the_count_of_present_fields() {
    let mut value = IntDeny {
        a: 1,
        b: b"x",
        c: None,
    };
    pinned_encode(&value, 6, (Ok(6), b"\xa2\x00\x01\x01\x41x"));
    value.c = Some(-1);
    pinned_encode(&value, 8, (Ok(8), b"\xa3\x00\x01\x01\x41x\x02\x20"));
}

#[test]
fn a_key_or_value_that_does_not_fit_writes_what_fits_or_under_one_shot_nothing() {
    use super::common::Outcome;

    let expected: (Outcome<usize>, &[u8]) = if cfg!(cbor_static_oneshot) {
        (Err((ErrorKind::BufferTooSmall, 0, 2)), b"\xa2\x00\xaa")
    } else {
        (Err((ErrorKind::BufferTooSmall, 0, 3)), b"\xa2\x00\x19")
    };
    pinned_encode(
        &IntDeny {
            a: 1000,
            b: b"",
            c: None,
        },
        3,
        expected,
    );
}

#[test]
fn a_struct_variants_map_is_read_under_its_own_fields_then_the_variants_position() {
    pinned::<KeyedVariant<'_>>(b"\x82\x02\xa1\x00\xf5", (ErrorKind::TypeMismatch, 0, 5));
    pinned::<KeyedVariant<'_>>(
        b"\x82\x02\xa1\x00\x01",
        (ErrorKind::MissingField, field(1), 5),
    );
    pinned::<KeyedVariant<'_>>(
        b"\x83\x02\xa2\x00\x01\x01\xf5\x00",
        (ErrorKind::TypeMismatch, field(2), 7),
    );
}
