//! `from_slice`/`to_slice` on the direct path, against the engine's streaming `Decoder` and
//! `Encoder` on the same type: the same accept or refuse, value, bytes and `Error`, for every input
//! of a corpus around each type's encodings and every output length.

#![forbid(unsafe_code)]

#[path = "direct/corpus.rs"]
mod corpus;
#[macro_use]
#[path = "direct/common.rs"]
mod common;
#[path = "direct/keys.rs"]
mod keys;
#[path = "common/lean.rs"]
mod lean;

use cbor_static::{Cbor, Decode, Encode, ErrorKind, F16};
use common::{Borrowed, agrees, agrees_borrowed, differs, pinned, pinned_encode};
use lean::field;
use rstest::rstest;

borrowed!(Texts, Optional, Nested, Pair, Commands);

impl<'de> Borrowed<'de> for Generic<'_, u16> {
    fn differs(bytes: &'de [u8]) -> Option<String> {
        const { assert!(<Generic<'de, u16> as Decode<'de>>::DIRECT_DECODE) };
        differs::<Generic<'de, u16>>(bytes)
    }
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Unsigned {
    a: u8,
    b: u16,
    c: u32,
    d: u64,
    e: usize,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Signed {
    a: i8,
    b: i16,
    c: i32,
    d: i64,
    e: isize,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Floats {
    half: F16,
    single: f32,
    double: f64,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Simple {
    flag: bool,
    nothing: (),
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Texts<'a> {
    text: &'a str,
    bytes: &'a [u8],
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Inner<'a> {
    id: u32,
    name: &'a str,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Optional<'a> {
    count: Option<u32>,
    inner: Option<Inner<'a>>,
    name: Option<&'a str>,
    last: Option<u8>,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Nested<'a> {
    flag: bool,
    inner: Inner<'a>,
    pair: Pair<'a>,
}

#[derive(Cbor, Debug)]
struct Pair<'a>(u16, Option<&'a str>, Inner<'a>);

/// An array of 24 elements, whose head takes a byte past its initial byte.
#[derive(Cbor, Debug)]
#[cbor(array)]
struct TwentyFour {
    a: u8,
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    f: u8,
    g: u8,
    h: u8,
    i: u8,
    j: u8,
    k: u8,
    l: u8,
    m: u8,
    n: u8,
    o: u8,
    p: u8,
    q: u8,
    r: u8,
    s: u8,
    t: u8,
    u: u8,
    v: u8,
    w: u8,
    x: u8,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Generic<'a, T> {
    first: T,
    second: Option<T>,
    name: &'a str,
}

#[derive(Cbor, Debug, Clone, Copy)]
struct Id(u32);

#[derive(Cbor, Debug)]
struct Ping;

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Wrappers {
    id: Id,
    ping: Ping,
    maybe: Option<Id>,
}

const fn seven() -> u32 {
    7
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Defaulted {
    a: u8,
    #[cbor(default)]
    b: u16,
    #[cbor(default = "seven")]
    c: u32,
    d: Option<u8>,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Skipping {
    a: u8,
    #[cbor(skip)]
    skipped: u32,
    b: bool,
}

#[test]
fn unsigned() {
    agrees(&[
        Unsigned {
            a: 0,
            b: 24,
            c: 70_000,
            d: u64::MAX,
            e: 1,
        },
        Unsigned {
            a: u8::MAX,
            b: u16::MAX,
            c: u32::MAX,
            d: 0,
            e: 300,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn signed() {
    agrees(&[
        Signed {
            a: -1,
            b: -25,
            c: i32::MIN,
            d: i64::MAX,
            e: -300,
        },
        Signed {
            a: i8::MAX,
            b: 0,
            c: 70_000,
            d: i64::MIN,
            e: 0,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn floats() {
    agrees(&[
        Floats {
            half: F16::from_bits(0x3c00),
            single: 1.5,
            double: 1e300,
        },
        Floats {
            half: F16::from_bits(0x7e00),
            single: f32::NAN,
            double: -0.0,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn simple() {
    agrees(&[
        Simple {
            flag: true,
            nothing: (),
        },
        Simple {
            flag: false,
            nothing: (),
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn texts() {
    agrees_borrowed(&[
        Texts {
            text: "héllo",
            bytes: b"\x00\xff",
        },
        Texts {
            text: "",
            bytes: &[7; 30],
        },
    ]);
}

#[test]
fn optional() {
    let inner = Inner {
        id: 70_000,
        name: "x",
    };
    agrees_borrowed(&[
        Optional {
            count: Some(1),
            inner: Some(inner),
            name: Some("ok"),
            last: Some(9),
        },
        Optional {
            count: None,
            inner: None,
            name: None,
            last: None,
        },
        Optional {
            count: Some(2),
            inner: None,
            name: Some("a"),
            last: None,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn nested() {
    agrees_borrowed(&[Nested {
        flag: true,
        inner: Inner { id: 1, name: "a" },
        pair: Pair(500, Some("b"), Inner { id: 2, name: "c" }),
    }]);
}

#[cfg(not(miri))]
#[test]
fn tuple_struct() {
    agrees_borrowed(&[
        Pair(1, Some("x"), Inner { id: 3, name: "y" }),
        Pair(u16::MAX, None, Inner { id: 0, name: "" }),
    ]);
}

#[cfg(not(miri))]
#[test]
fn generic() {
    agrees_borrowed(&[
        Generic {
            first: 5u16,
            second: Some(600),
            name: "g",
        },
        Generic {
            first: 0u16,
            second: None,
            name: "",
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn newtype_and_unit_structs() {
    agrees(&[
        Wrappers {
            id: Id(70_000),
            ping: Ping,
            maybe: Some(Id(1)),
        },
        Wrappers {
            id: Id(0),
            ping: Ping,
            maybe: None,
        },
    ]);
}

#[cfg(not(miri))]
#[test]
fn defaulted_fields() {
    agrees(&[
        Defaulted {
            a: 1,
            b: 2,
            c: 3,
            d: Some(4),
        },
        Defaulted {
            a: 1,
            b: 0,
            c: 7,
            d: None,
        },
    ]);
}

#[test]
fn skipped_fields() {
    agrees(&[Skipping {
        a: 1,
        skipped: 0,
        b: true,
    }]);
}

#[test]
fn an_element_past_the_fields_is_refused_before_it_is_read() {
    pinned::<Simple>(b"\x83\xf5\xf6\xff", (ErrorKind::TypeMismatch, field(2), 3));
}

#[test]
fn an_element_where_a_skipped_field_sits_is_read_then_refused() {
    pinned::<Skipping>(
        b"\x83\x01\xf5\x19\x01\x00",
        (ErrorKind::TypeMismatch, field(2), 6),
    );
}

#[test]
fn a_missing_field_is_reported_at_its_own_index() {
    pinned::<Generic<'_, u16>>(b"\x81\x05", (ErrorKind::MissingField, field(2), 2));
}

#[test]
fn a_nested_struct_reports_its_own_fields_then_restores_its_containers() {
    pinned::<Nested<'_>>(
        b"\x83\xf5\x82\x01\x41\x00",
        (ErrorKind::TypeMismatch, field(1), 6),
    );
    pinned::<Nested<'_>>(
        b"\x83\xf5\x82\x01\x61a\x00",
        (ErrorKind::TypeMismatch, field(2), 7),
    );
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Narrow<'a> {
    a: u8,
    b: u32,
    c: i32,
    d: bool,
    e: Option<u32>,
    f: &'a str,
    g: &'a [u8],
}

#[rstest]
#[case::small_in_eight_bytes_into_u8(b"\x87\x1b\0\0\0\0\0\0\0\x05\x01\x01\xf5\x01\x60\x40")]
#[case::high_half_into_u8(b"\x87\x1b\0\0\0\x01\0\0\0\0\x01\x01\xf5\x01\x60\x40")]
#[case::u32_max_in_eight_bytes(b"\x87\x01\x1b\0\0\0\0\xff\xff\xff\xff\x01\xf5\x01\x60\x40")]
#[case::high_half_into_u32(b"\x87\x01\x1b\0\0\0\x01\0\0\0\x05\x01\xf5\x01\x60\x40")]
#[case::u64_max_into_u32(b"\x87\x01\x1b\xff\xff\xff\xff\xff\xff\xff\xff\x01\xf5\x01\x60\x40")]
#[case::i32_min_in_eight_bytes(b"\x87\x01\x01\x3b\0\0\0\0\x7f\xff\xff\xff\xf5\x01\x60\x40")]
#[case::past_i32_min(b"\x87\x01\x01\x3b\0\0\0\0\x80\0\0\0\xf5\x01\x60\x40")]
#[case::high_half_into_i32(b"\x87\x01\x01\x3b\0\0\0\x01\0\0\0\0\xf5\x01\x60\x40")]
#[case::high_half_into_bool(b"\x87\x01\x01\x01\x1b\0\0\0\x01\0\0\0\0\x01\x60\x40")]
#[case::double_into_bool(b"\x87\x01\x01\x01\xfb\x3f\xf0\0\0\0\0\0\0\x01\x60\x40")]
#[case::high_half_into_option(b"\x87\x01\x01\x01\xf5\x1b\0\0\0\x01\0\0\0\0\x60\x40")]
#[case::double_into_option(b"\x87\x01\x01\x01\xf5\xfb\x3f\xf0\0\0\0\0\0\0\x60\x40")]
#[case::text_length_past_32_bits(b"\x87\x01\x01\x01\xf5\x01\x7b\0\0\0\x01\0\0\0\0\x40")]
#[case::bytes_length_past_32_bits_into_text(b"\x87\x01\x01\x01\xf5\x01\x5b\0\0\0\x01\0\0\0\0\x40")]
#[case::bytes_length_past_32_bits(b"\x87\x01\x01\x01\xf5\x01\x60\x5b\0\0\0\x01\0\0\0\0")]
#[case::small_count_in_eight_bytes(b"\x9b\0\0\0\0\0\0\0\x07\x01\x01\x01\xf5\x01\x60\x40")]
#[case::count_past_32_bits(b"\x9b\0\0\0\x01\0\0\0\0\x01\x01\x01\xf5\x01\x60\x40")]
#[case::count_u64_max(b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff\x01\x01\x01\xf5\x01\x60\x40")]
#[case::count_u32_max_then_break(b"\x9a\xff\xff\xff\xff\x01\x01\x01\xf5\x01\x60\x40\xff")]
fn wide_heads_into_narrow_fields_decode_alike_on_both_paths(#[case] bytes: &[u8]) {
    const { assert!(<Narrow<'_> as Decode<'_>>::DIRECT_DECODE && Narrow::DIRECT_ENCODE) };
    assert_eq!(differs::<Narrow<'_>>(bytes), None);
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Wide {
    big: u128,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct HoldsWide {
    wide: Wide,
}

#[derive(Cbor, Debug)]
struct Keyed {
    id: u32,
}

#[test]
fn a_type_is_on_the_direct_path_only_when_every_field_type_is() {
    const {
        assert!(!<Wide as Decode<'_>>::DIRECT_DECODE && !<Wide as Encode>::DIRECT_ENCODE);
        assert!(!<HoldsWide as Decode<'_>>::DIRECT_DECODE && !<HoldsWide as Encode>::DIRECT_ENCODE);
        assert!(!<Keyed as Decode<'_>>::DIRECT_DECODE && !<Keyed as Encode>::DIRECT_ENCODE);
        assert!(<Option<Id> as Decode<'_>>::DIRECT_DECODE && <Option<Id> as Encode>::DIRECT_ENCODE);
    }
}

#[test]
fn a_head_cut_short_ends_the_input_or_under_one_shot_stops_where_it_starts() {
    let expected = if cfg!(cbor_static_oneshot) {
        (field(1), 2)
    } else {
        (0, 3)
    };
    pinned::<Simple>(
        b"\x82\xf5\xf8",
        (ErrorKind::UnexpectedEnd, expected.0, expected.1),
    );
}

#[test]
fn an_item_that_does_not_fit_writes_what_fits_or_under_one_shot_nothing() {
    use common::Outcome;

    let expected: (Outcome<usize>, &[u8]) = if cfg!(cbor_static_oneshot) {
        (Err((ErrorKind::BufferTooSmall, 0, 1)), b"\x82\xaa\xaa")
    } else {
        (Err((ErrorKind::BufferTooSmall, 0, 3)), b"\x82\x63a")
    };
    pinned_encode(
        &Texts {
            text: "abc",
            bytes: b"",
        },
        3,
        expected,
    );
}

/// A string of CBOR major type `major`: its head, whose additional information `argument` begins
/// with, then `payload`.
fn string_wire(major: u8, argument: &[u8], payload: &[u8]) -> Vec<u8> {
    [&[major << 5 | argument[0]], &argument[1..], payload].concat()
}

#[rstest]
#[case::empty(0, b"\x00".as_slice())]
#[case::in_the_initial_byte(23, b"\x17".as_slice())]
#[case::one_byte(24, b"\x18\x18".as_slice())]
#[case::one_byte_max(0xff, b"\x18\xff".as_slice())]
#[case::two_bytes(0x100, b"\x19\x01\x00".as_slice())]
#[case::two_bytes_max(0xffff, b"\x19\xff\xff".as_slice())]
#[case::four_bytes(0x1_0000, b"\x1a\x00\x01\x00\x00".as_slice())]
#[cfg_attr(miri, ignore)]
fn a_string_writes_its_head_at_every_argument_width(#[case] len: usize, #[case] argument: &[u8]) {
    let bytes = vec![b'a'; len];
    let wire = string_wire(2, argument, &bytes);
    pinned_encode(&bytes.as_slice(), wire.len(), (Ok(wire.len()), &wire));
    let wire = string_wire(3, argument, &bytes);
    pinned_encode(
        &core::str::from_utf8(&bytes).expect("ASCII"),
        wire.len(),
        (Ok(wire.len()), &wire),
    );
}

#[cfg(not(miri))]
#[test]
fn an_array_of_24_elements() {
    agrees(&[TwentyFour {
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
fn a_null_field_is_taken_as_its_one_byte_before_the_next_field() {
    pinned::<Optional<'_>>(
        b"\x84\xf6\xf6\xf6\x41\x00",
        (ErrorKind::TypeMismatch, field(3), 5),
    );
}

#[test]
fn a_null_option_is_taken_as_its_one_byte() {
    pinned::<Option<u32>>(b"\xf6\x00", (ErrorKind::TrailingInput, 0, 1));
}

#[test]
fn an_indefinite_array_takes_its_break_as_one_byte() {
    pinned::<Simple>(b"\x9f\xf5\xf6\xff\x00", (ErrorKind::TrailingInput, 0, 4));
}

#[rstest]
#[case::array(pinned::<Simple>, b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff")]
#[case::map(pinned::<keys::IntDeny<'_>>, b"\xbb\xff\xff\xff\xff\xff\xff\xff\xff")]
#[case::variant(pinned::<Command<'_>>, b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff")]
fn the_largest_count_is_over_the_limit_not_until_a_break(
    #[case] pinned: fn(&'static [u8], (ErrorKind, u16, u32)),
    #[case] input: &'static [u8],
) {
    pinned(input, (ErrorKind::LimitExceeded, 0, 9));
}

#[test]
fn trailing_input_after_any_item_is_refused_where_it_ends_under_no_field() {
    pinned::<Simple>(b"\x82\xf5\xf6\x00", (ErrorKind::TrailingInput, 0, 3));
    pinned::<Command<'_>>(b"\x82\x01\x05\x00", (ErrorKind::TrailingInput, 0, 3));
    pinned::<Option<Inner<'_>>>(b"\x82\x01\x61a\x00", (ErrorKind::TrailingInput, 0, 4));
    pinned::<Id>(b"\x05\x00", (ErrorKind::TrailingInput, 0, 1));
    pinned::<Ping>(b"\xf6\x00", (ErrorKind::TrailingInput, 0, 1));
}

#[test]
fn the_input_ending_inside_any_item_is_reported_at_its_end_under_no_field() {
    pinned::<Nested<'_>>(b"\x83\xf5\x82\x01", (ErrorKind::UnexpectedEnd, 0, 4));
    pinned::<Optional<'_>>(b"\x84\xf6\x82\x01", (ErrorKind::UnexpectedEnd, 0, 4));
    pinned::<Simple>(b"\x9f\xf5\xf6", (ErrorKind::UnexpectedEnd, 0, 3));
}

#[test]
fn a_string_cut_short_is_reported_where_its_field_stands() {
    pinned::<Texts<'_>>(b"\x82\x60\x43ab", (ErrorKind::UnexpectedEnd, field(1), 3));
}

#[derive(Cbor, Debug)]
#[cbor(index)]
enum Command<'a> {
    Ping,
    Set(u32),
    Move(i32, i32),
    #[cbor(array)]
    Rename {
        name: &'a str,
        note: Option<&'a str>,
    },
    Trailing(u8, Option<u16>),
    Empty(),
    Wrapped(Inner<'a>),
    #[cbor(array)]
    Gapped {
        a: u8,
        #[cbor(skip)]
        b: u32,
        c: bool,
    },
}

/// Gaps, a negative discriminant, and implicit discriminants after explicit ones.
#[derive(Cbor, Debug)]
#[cbor(index)]
enum Access {
    Read = 0,
    Write = 2,
    Erase,
    Reset = -3,
    Halt,
}

#[derive(Cbor, Debug)]
#[repr(u8)]
#[cbor(index)]
enum Coded {
    Ping = 1,
    Data(u32) = 5,
    Pair(u8, bool) = 30,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct Commands<'a> {
    first: Command<'a>,
    second: Option<Command<'a>>,
    access: Access,
    coded: Coded,
}

#[test]
fn index_enums() {
    let commands = |first, second, access, coded| Commands {
        first,
        second,
        access,
        coded,
    };
    agrees_borrowed(&[
        commands(
            Command::Ping,
            Some(Command::Set(70_000)),
            Access::Read,
            Coded::Ping,
        ),
        commands(Command::Move(-1, 1), None, Access::Reset, Coded::Data(1)),
        commands(
            Command::Rename {
                name: "a",
                note: Some("b"),
            },
            Some(Command::Rename {
                name: "c",
                note: None,
            }),
            Access::Halt,
            Coded::Pair(7, true),
        ),
        commands(
            Command::Trailing(1, None),
            Some(Command::Empty()),
            Access::Erase,
            Coded::Ping,
        ),
        commands(
            Command::Wrapped(Inner { id: 9, name: "n" }),
            Some(Command::Gapped {
                a: 1,
                b: 0,
                c: true,
            }),
            Access::Write,
            Coded::Ping,
        ),
    ]);
}

#[rstest]
#[case::within_the_array_head_and_discriminant(1)]
#[case::within_the_discriminant(2)]
fn a_variants_head_and_discriminant_that_do_not_fit_write_what_fits_or_under_one_shot_nothing(
    #[case] len: usize,
) {
    let written = if cfg!(cbor_static_oneshot) { 0 } else { len };
    pinned_encode(
        &Coded::Pair(7, true),
        len,
        (
            Err((
                ErrorKind::BufferTooSmall,
                0,
                u32::try_from(written).expect("a short buffer"),
            )),
            &[&b"\x83\x18"[..written], &[0xaa; 2][written..len]].concat(),
        ),
    );
}

#[test]
fn a_unit_variant_in_array_form_is_refused_after_its_discriminant() {
    pinned::<Command<'_>>(b"\x81\x00", (ErrorKind::TypeMismatch, 0, 2));
}

#[test]
fn a_payload_variant_as_its_discriminant_alone_is_refused() {
    pinned::<Command<'_>>(b"\x01", (ErrorKind::TypeMismatch, 0, 1));
}

#[test]
fn an_unknown_discriminant_is_an_unknown_variant() {
    pinned::<Command<'_>>(b"\x82\x18\x63\x00", (ErrorKind::UnknownVariant, 0, 3));
}

#[test]
fn a_discriminant_matches_in_any_encoding() {
    use core::mem::MaybeUninit;

    let mut slot = MaybeUninit::uninit();
    assert!(matches!(
        cbor_static::decode_into::<Command<'_>>(b"\x82\x19\x00\x01\x05", &mut slot),
        Ok(Command::Set(5))
    ));
    assert!(matches!(
        cbor_static::from_slice::<Command<'_>>(b"\x82\x19\x00\x01\x05"),
        Ok(Command::Set(5))
    ));
}

#[test]
fn an_array_without_a_discriminant_is_a_mismatch() {
    pinned::<Command<'_>>(b"\x80", (ErrorKind::TypeMismatch, 0, 1));
    pinned::<Command<'_>>(b"\x9f\xff", (ErrorKind::TypeMismatch, 0, 2));
}

#[test]
fn a_break_as_a_definite_arrays_discriminant_is_not_well_formed_but_under_lean_errors() {
    use lean::break_where;

    pinned::<Command<'_>>(
        b"\x82\xff\x00",
        (break_where(ErrorKind::TypeMismatch), 0, 2),
    );
}

#[test]
fn an_input_ending_before_the_discriminant_ends_where_it_would_start() {
    pinned::<Command<'_>>(b"\x82", (ErrorKind::UnexpectedEnd, 0, 1));
    pinned::<Command<'_>>(b"\x9f", (ErrorKind::UnexpectedEnd, 0, 1));
}

#[test]
fn a_discriminant_that_is_no_integer_is_a_mismatch() {
    pinned::<Command<'_>>(b"\x82\x60\x00", (ErrorKind::TypeMismatch, 0, 2));
    pinned::<Command<'_>>(b"\x82\xf5\x00", (ErrorKind::TypeMismatch, 0, 2));
}

#[test]
fn a_variants_payload_is_read_under_its_position() {
    pinned::<Command<'_>>(b"\x82\x01\xf5", (ErrorKind::TypeMismatch, field(1), 3));
    pinned::<Command<'_>>(b"\x83\x02\x01\xf5", (ErrorKind::TypeMismatch, field(1), 4));
}

#[test]
fn an_element_past_a_newtype_variants_payload_is_refused_before_it_is_read() {
    pinned::<Command<'_>>(b"\x83\x01\x05\x00", (ErrorKind::TypeMismatch, field(1), 3));
}

#[derive(Cbor, Debug)]
#[cbor(array, streaming)]
struct Streamed {
    id: u16,
    ok: bool,
}

#[derive(Cbor, Debug)]
#[cbor(array)]
struct HoldsStreamed {
    streamed: Streamed,
    count: u8,
}

#[derive(Cbor, Debug)]
#[cbor(index, streaming)]
enum StreamedCommand {
    Ping,
    Set(u32),
}

#[derive(Cbor, Debug)]
#[cbor(streaming)]
struct StreamedPair(u8, bool);

#[derive(Cbor, Debug)]
#[cbor(streaming)]
struct StreamedId(u16);

#[derive(Cbor, Debug)]
#[cbor(streaming)]
struct StreamedPing;

#[test]
fn a_streaming_type_and_every_type_holding_it_use_the_engine() {
    const {
        assert!(
            !<StreamedPair as Decode<'_>>::DIRECT_DECODE
                && !<StreamedPair as Encode>::DIRECT_ENCODE
        );
        assert!(
            !<StreamedId as Decode<'_>>::DIRECT_DECODE && !<StreamedId as Encode>::DIRECT_ENCODE
        );
        assert!(
            !<StreamedPing as Decode<'_>>::DIRECT_DECODE
                && !<StreamedPing as Encode>::DIRECT_ENCODE
        );
        assert!(!<Streamed as Decode<'_>>::DIRECT_DECODE && !<Streamed as Encode>::DIRECT_ENCODE);
        assert!(
            !<HoldsStreamed as Decode<'_>>::DIRECT_DECODE
                && !<HoldsStreamed as Encode>::DIRECT_ENCODE
        );
        assert!(
            !<StreamedCommand as Decode<'_>>::DIRECT_DECODE
                && !<StreamedCommand as Encode>::DIRECT_ENCODE
        );
    }
}

const fn items() -> u32 {
    3
}

const fn fields() -> u16 {
    4
}

const fn reader() -> bool {
    true
}

/// Its defaults have the names of what were once the generated code's own locals, which shadowed
/// them.
#[derive(Cbor, Debug)]
#[cbor(array)]
struct NamedLikeLocals {
    a: u8,
    #[cbor(skip, default = "fields")]
    skipped: u16,
    #[cbor(default = "items")]
    b: u32,
    #[cbor(default = "reader")]
    c: bool,
}

#[derive(Cbor, Debug)]
#[cbor(index)]
enum VariantNamedLikeLocals {
    #[cbor(array)]
    Gapped {
        a: u8,
        #[cbor(skip, default = "fields")]
        skipped: u16,
        #[cbor(default = "items")]
        b: u32,
    },
}

#[test]
fn defaults_named_like_the_generated_locals_are_called() {
    assert!(matches!(
        cbor_static::from_slice::<NamedLikeLocals>(b"\x81\x01"),
        Ok(NamedLikeLocals {
            a: 1,
            skipped: 4,
            b: 3,
            c: true
        })
    ));
    assert!(matches!(
        cbor_static::from_slice::<VariantNamedLikeLocals>(b"\x82\x00\x01"),
        Ok(VariantNamedLikeLocals::Gapped {
            a: 1,
            skipped: 4,
            b: 3
        })
    ));
}
