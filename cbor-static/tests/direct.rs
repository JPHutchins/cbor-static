//! `from_slice`/`to_slice` on the direct path, against the engine's streaming `Decoder` and
//! `Encoder` on the same type: the same accept or refuse, value, bytes and `Error`, for every input
//! of a corpus around each type's encodings and every output length.

#![forbid(unsafe_code)]

#[path = "direct/corpus.rs"]
mod corpus;

use core::fmt::Debug;
use core::mem::MaybeUninit;

use cbor_static::{Cbor, Decode, Encode, Encoder, Error, ErrorKind, F16, Progress};

type Outcome<T> = Result<T, (ErrorKind, u16, u32)>;

fn parts(error: Error) -> (ErrorKind, u16, u32) {
    (error.kind, error.field, error.offset)
}

fn engine_encode<T: Encode>(value: &T, out: &mut [u8]) -> Outcome<usize> {
    match Encoder::new(value).resume(out).map_err(parts)? {
        Progress::Done(written) => Ok(written),
        Progress::NeedSpace(written) => Err((
            ErrorKind::BufferTooSmall,
            0,
            u32::try_from(written).unwrap_or(u32::MAX),
        )),
    }
}

fn engine_encoded<T: Encode>(value: &T) -> Vec<u8> {
    let mut out = [0; 512];
    let len = engine_encode(value, &mut out).unwrap_or(0);
    out[..len].to_vec()
}

/// How `bytes` decodes, and then encodes into every output length, on each path; `None` when they
/// agree.
fn differs<'de, T: Decode<'de> + Encode + Debug>(bytes: &'de [u8]) -> Option<String> {
    let mut slot = MaybeUninit::<T>::uninit();
    let engine = cbor_static::decode_into(bytes, &mut slot)
        .map(|value| format!("{value:?}"))
        .map_err(parts);
    let direct = cbor_static::from_slice::<T>(bytes);
    let direct_text = direct
        .as_ref()
        .map(|value| format!("{value:?}"))
        .map_err(|e| parts(*e));
    if engine != direct_text {
        return Some(format!(
            "{bytes:02x?}: engine {engine:?}, direct {direct_text:?}"
        ));
    }
    let value = direct.ok()?;
    (0..=engine_encoded(&value).len() + 1).find_map(|len| {
        let (mut engine_out, mut direct_out) = (vec![0xaa; len], vec![0xaa; len]);
        let engine = engine_encode(&value, &mut engine_out);
        let direct = cbor_static::to_slice(&value, &mut direct_out).map_err(parts);
        (engine != direct || engine_out != direct_out).then(|| {
            format!("{value:?} into {len}: engine {engine:?} {engine_out:02x?}, direct {direct:?} {direct_out:02x?}")
        })
    })
}

/// The corpus around `values`' encodings agrees on both paths, and the type is on the direct path.
fn agrees<T>(values: &[T])
where
    T: for<'de> Decode<'de> + Encode + Debug,
{
    const { assert!(<T as Decode<'_>>::DIRECT_DECODE && <T as Encode>::DIRECT_ENCODE) };
    let inputs = corpus::inputs(&values.iter().map(engine_encoded).collect::<Vec<_>>());
    let differing: Vec<String> = inputs
        .iter()
        .filter_map(|input| differs::<T>(input))
        .collect();
    assert!(
        differing.is_empty(),
        "{} of {} inputs differ:\n{}",
        differing.len(),
        inputs.len(),
        differing[..differing.len().min(8)].join("\n")
    );
}

/// `agrees` for a type that borrows from its input.
fn agrees_borrowed<T>(values: &[T])
where
    T: Encode + Debug + for<'de> Borrowed<'de>,
{
    const { assert!(<T as Encode>::DIRECT_ENCODE) };
    let inputs = corpus::inputs(&values.iter().map(engine_encoded).collect::<Vec<_>>());
    let differing: Vec<String> = inputs
        .iter()
        .filter_map(|input| T::differs(input))
        .collect();
    assert!(
        differing.is_empty(),
        "{} of {} inputs differ:\n{}",
        differing.len(),
        inputs.len(),
        differing[..differing.len().min(8)].join("\n")
    );
}

/// A type with a lifetime, decoded as the same type borrowing from each input.
trait Borrowed<'de> {
    fn differs(bytes: &'de [u8]) -> Option<String>;
}

macro_rules! borrowed {
    ($($ty:ident),+) => {$(
        impl<'de> Borrowed<'de> for $ty<'_> {
            fn differs(bytes: &'de [u8]) -> Option<String> {
                const { assert!(<$ty<'de> as Decode<'de>>::DIRECT_DECODE) };
                differs::<$ty<'de>>(bytes)
            }
        }
    )+};
}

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

/// `bytes` decodes to `expected` on both paths.
fn pinned<'de, T: Decode<'de> + Debug>(bytes: &'de [u8], expected: (ErrorKind, u16, u32)) {
    let mut slot = MaybeUninit::<T>::uninit();
    assert_eq!(
        cbor_static::decode_into(bytes, &mut slot)
            .map(|_| ())
            .map_err(parts),
        Err(expected)
    );
    assert_eq!(
        cbor_static::from_slice::<T>(bytes)
            .map(|_| ())
            .map_err(parts),
        Err(expected)
    );
}

#[test]
fn an_element_past_the_fields_is_refused_before_it_is_read() {
    pinned::<Simple>(b"\x83\xf5\xf6\xff", (ErrorKind::TypeMismatch, 2, 3));
}

#[test]
fn an_element_where_a_skipped_field_sits_is_read_then_refused() {
    pinned::<Skipping>(b"\x83\x01\xf5\x19\x01\x00", (ErrorKind::TypeMismatch, 2, 6));
}

#[test]
fn a_missing_field_is_reported_at_its_own_index() {
    pinned::<Generic<'_, u16>>(b"\x81\x05", (ErrorKind::MissingField, 2, 2));
}

#[test]
fn a_nested_struct_reports_its_own_fields_then_restores_its_containers() {
    pinned::<Nested<'_>>(b"\x83\xf5\x82\x01\x41\x00", (ErrorKind::TypeMismatch, 1, 6));
    pinned::<Nested<'_>>(
        b"\x83\xf5\x82\x01\x61a\x00",
        (ErrorKind::TypeMismatch, 2, 7),
    );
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

/// `value` encodes into `len` bytes as `expected` on both paths, with the same bytes written.
fn pinned_encode<T: Encode>(value: &T, len: usize, expected: (Outcome<usize>, &[u8])) {
    let (mut engine, mut direct) = (vec![0xaa; len], vec![0xaa; len]);
    assert_eq!(
        (engine_encode(value, &mut engine), engine.as_slice()),
        expected
    );
    assert_eq!(
        (
            cbor_static::to_slice(value, &mut direct).map_err(parts),
            direct.as_slice()
        ),
        expected
    );
}

#[test]
fn a_head_cut_short_ends_the_input_or_under_one_shot_stops_where_it_starts() {
    let expected = if cfg!(cbor_static_oneshot) {
        (1, 2)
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
    let value = Texts {
        text: "abc",
        bytes: b"",
    };
    let expected: (Outcome<usize>, &[u8]) = if cfg!(cbor_static_oneshot) {
        (Err((ErrorKind::BufferTooSmall, 0, 1)), b"\x82\xaa\xaa")
    } else {
        (Err((ErrorKind::BufferTooSmall, 0, 3)), b"\x82\x63a")
    };
    pinned_encode(&value, 3, expected);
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
    let inner = || Inner { id: 9, name: "n" };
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
            Command::Wrapped(inner()),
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
fn a_variants_payload_is_read_under_its_position() {
    pinned::<Command<'_>>(b"\x82\x01\xf5", (ErrorKind::TypeMismatch, 1, 3));
    pinned::<Command<'_>>(b"\x83\x02\x01\xf5", (ErrorKind::TypeMismatch, 1, 4));
}

#[test]
fn an_element_past_a_newtype_variants_payload_is_refused_before_it_is_read() {
    pinned::<Command<'_>>(b"\x83\x01\x05\x00", (ErrorKind::TypeMismatch, 1, 3));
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

/// Defaults named as the generated code's own locals are once were, which shadowed them.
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

#[derive(Cbor, Debug)]
#[cbor(deny_unknown_fields)]
struct IntDeny<'a> {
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

#[test]
fn int_keyed() {
    agrees_borrowed(&[
        IntKeyed { a: 1, b: "x", c: Some(3), d: true, e: Inner { id: 9, name: "n" }, f: Some(Inner { id: 2, name: "" }) },
        IntKeyed { a: 70000, b: "", c: None, d: false, e: Inner { id: 0, name: "abc" }, f: None },
    ]);
}

#[test]
fn int_deny() {
    agrees_borrowed(&[
        IntDeny { a: 1, b: b"xy", c: Some(-3) },
        IntDeny { a: 0, b: b"", c: None },
    ]);
}

#[test]
fn int_defaults() {
    agrees(&[
        IntDefaults { a: 1, skipped: 0, b: 2, c: 3, d: Some(4) },
        IntDefaults { a: 1, skipped: 0, b: 0, c: 7, d: None },
    ]);
}

#[test]
fn holds_keyed() {
    agrees_borrowed(&[HoldsKeyed {
        flag: true,
        keyed: IntDeny { a: 5, b: b"q", c: None },
        maybe: Some(IntDefaults { a: 1, skipped: 0, b: 2, c: 3, d: None }),
    }]);
}

#[test]
fn keyed_variant() {
    agrees_borrowed(&[
        KeyedVariant::A,
        KeyedVariant::B(4),
        KeyedVariant::C { x: 3, y: true },
        KeyedVariant::D { name: Some("z"), inner: Inner { id: 1, name: "i" } },
        KeyedVariant::D { name: None, inner: Inner { id: 1, name: "" } },
    ]);
    agrees_borrowed(&[HoldsVariant {
        v: KeyedVariant::C { x: 1, y: false },
        list: HoldsKeyed { flag: false, keyed: IntDeny { a: 5, b: b"q", c: None }, maybe: None },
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

#[test]
fn int_labels_and_generics() {
    agrees(&[
        Labelled { alg: -7, crv: Some(1), big: true },
        Labelled { alg: 0, crv: None, big: false },
    ]);
    agrees_borrowed(&[
        GenericKeyed { first: 1u16, second: Some(2), name: "g" },
        GenericKeyed { first: 0u16, second: None, name: "" },
    ]);
}

#[derive(Cbor, Debug)]
struct NoKeys {
    #[cbor(skip)]
    skipped: u8,
}

#[derive(Cbor, Debug)]
struct EmptyMap {}

#[test]
fn a_map_without_an_integer_key_stays_on_the_engine() {
    const {
        assert!(!<NoKeys as Decode<'_>>::DIRECT_DECODE && !<NoKeys as Encode>::DIRECT_ENCODE);
        assert!(!<EmptyMap as Decode<'_>>::DIRECT_DECODE && !<EmptyMap as Encode>::DIRECT_ENCODE);
    }
}
