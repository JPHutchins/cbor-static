//! Each rule the direct path repeats from the engine, rather than calling it, against the engine.

use core::fmt::Debug;

use rstest::rstest;

use super::{Reader, Writer};
use crate::engine::Input;
use crate::error::{Error, ErrorKind};
use crate::lean::field;
use crate::schema::{Decode, Encode};
use crate::wire::Major;

fn decoded<'de, T: Decode<'de> + Debug + PartialEq>(input: &'de [u8], expected: &Result<T, Error>) {
    use super::from_slice;
    use core::mem::MaybeUninit;

    let mut slot = MaybeUninit::uninit();
    let engine = crate::decode_into::<T>(input, &mut slot).map(|value| &*value);
    assert_eq!(engine, expected.as_ref().map_err(|e| *e));
    assert_eq!(from_slice::<T>(input).as_ref(), expected.as_ref());
}

fn encoded<T: Encode>(value: &T, len: usize, expected: (Result<usize, Error>, &[u8])) {
    use super::to_slice;
    use crate::{Encoder, Progress};

    let (mut engine_out, mut direct_out) = ([0xaa; 16], [0xaa; 16]);
    let (engine, direct) = (&mut engine_out[..len], &mut direct_out[..len]);
    let engine_result = match Encoder::new(value).resume(engine) {
        Ok(Progress::Done(written)) => Ok(written),
        Ok(Progress::NeedSpace(written)) => Err(Error::new(ErrorKind::BufferTooSmall, 0, written)),
        Err(error) => Err(error),
    };
    assert_eq!((engine_result, &*engine), expected);
    assert_eq!((to_slice(value, direct), &*direct), expected);
}

fn error<T>(kind: ErrorKind, field: u16, offset: u32) -> Result<T, Error> {
    Err(Error {
        kind,
        field,
        offset,
    })
}

#[rstest]
#[case::uint_in_the_initial_byte(23_u64, b"\x17".as_slice())]
#[case::uint_zero(0_u64, b"\x00".as_slice())]
#[case::uint_one_byte(24_u64, b"\x18\x18".as_slice())]
#[case::uint_one_byte_max(0xff_u64, b"\x18\xff".as_slice())]
#[case::uint_two_bytes(0x100_u64, b"\x19\x01\x00".as_slice())]
#[case::uint_two_bytes_max(0xffff_u64, b"\x19\xff\xff".as_slice())]
#[case::uint_four_bytes(0x1_0000_u64, b"\x1a\x00\x01\x00\x00".as_slice())]
#[case::uint_four_bytes_max(0xffff_ffff_u64, b"\x1a\xff\xff\xff\xff".as_slice())]
#[case::uint_eight_bytes(0x1_0000_0000_u64, b"\x1b\x00\x00\x00\x01\x00\x00\x00\x00".as_slice())]
#[case::uint_eight_bytes_max(u64::MAX, b"\x1b\xff\xff\xff\xff\xff\xff\xff\xff".as_slice())]
#[case::nint_in_the_initial_byte(-1_i64, b"\x20".as_slice())]
#[case::nint_one_byte(-25_i64, b"\x38\x18".as_slice())]
#[case::nint_eight_bytes(i64::MIN, b"\x3b\x7f\xff\xff\xff\xff\xff\xff\xff".as_slice())]
#[case::false_(false, b"\xf4".as_slice())]
#[case::true_(true, b"\xf5".as_slice())]
#[case::null((), b"\xf6".as_slice())]
#[case::double_as_half(1.5_f64, b"\xf9\x3e\x00".as_slice())]
#[case::double_as_single(100_000.0_f64, b"\xfa\x47\xc3\x50\x00".as_slice())]
#[case::double(0.1_f64, b"\xfb\x3f\xb9\x99\x99\x99\x99\x99\x9a".as_slice())]
#[case::infinity_as_half(f64::INFINITY, b"\xf9\x7c\x00".as_slice())]
#[case::single_as_half(1.5_f32, b"\xf9\x3e\x00".as_slice())]
fn a_scalar_writes_the_head_the_engine_writes<T: Encode>(#[case] value: T, #[case] wire: &[u8]) {
    encoded(&value, wire.len(), (Ok(wire.len()), wire));
}

/// A head of `major` with argument `arg`, written as an array's or a map's own call writes it, or
/// else as a scalar's: the engine's preferred head, whose additional information `argument` begins
/// with.
#[rstest]
#[case::zero(0, b"\x00".as_slice())]
#[case::in_the_initial_byte(23, b"\x17".as_slice())]
#[case::one_byte(24, b"\x18\x18".as_slice())]
#[case::one_byte_max(0xff, b"\x18\xff".as_slice())]
#[case::two_bytes(0x100, b"\x19\x01\x00".as_slice())]
#[case::two_bytes_max(0xffff, b"\x19\xff\xff".as_slice())]
#[case::four_bytes(0x1_0000, b"\x1a\x00\x01\x00\x00".as_slice())]
#[case::four_bytes_max(0xffff_ffff, b"\x1a\xff\xff\xff\xff".as_slice())]
#[case::eight_bytes(0x1_0000_0000, b"\x1b\x00\x00\x00\x01\x00\x00\x00\x00".as_slice())]
fn a_head_is_the_engines_for_every_major_at_every_argument_width(
    #[values(
        Major::Uint,
        Major::Nint,
        Major::Bytes,
        Major::Text,
        Major::Array,
        Major::Map
    )]
    major: Major,
    #[case] arg: u64,
    #[case] argument: &[u8],
) {
    use crate::scalar::Heads;
    use crate::wire::Head;

    let mut out = [0xaa; 9];
    let mut writer = Writer::new(&mut out);
    let len = usize::try_from(arg).expect("a 64-bit host");
    let written = match major {
        Major::Array => writer.array(len),
        Major::Map => writer.map(len),
        _ => Heads::head(&mut writer, major, arg),
    };
    let end = writer.written();
    assert_eq!(written, Ok(()));
    assert_eq!(&out[..end], Head::new(major, arg).as_bytes());
    assert_eq!(
        (out[0], &out[1..end]),
        ((major as u8) << 5 | argument[0], &argument[1..])
    );
}

#[test]
fn a_head_that_does_not_fit_writes_what_fits_or_under_one_shot_nothing() {
    let mut out = [0xaa; 2];
    let mut writer = Writer::new(&mut out);
    assert_eq!(writer.array(0x100), Err(ErrorKind::BufferTooSmall));
    let end = writer.written();
    let expected: (usize, [u8; 2]) = if cfg!(cbor_static_oneshot) {
        (0, [0xaa, 0xaa])
    } else {
        (2, [0x99, 0x01])
    };
    assert_eq!((end, out), expected);
}

#[test]
fn a_break_where_a_value_goes_is_not_well_formed_but_under_lean_errors() {
    use crate::lean::break_where;

    decoded::<u32>(b"\xff", &error(break_where(ErrorKind::TypeMismatch), 0, 1));
}

#[test]
fn no_head_at_all_ends_the_input_at_its_length() {
    decoded::<u32>(b"", &error(ErrorKind::UnexpectedEnd, 0, 0));
}

#[test]
fn a_string_cut_short_ends_the_input_after_its_head() {
    decoded::<&str>(b"\x63a", &error(ErrorKind::UnexpectedEnd, 0, 1));
}

#[test]
fn a_string_leaf_takes_the_other_strings_payload_before_refusing_it() {
    decoded::<&str>(b"\x42\x00\x00", &error(ErrorKind::TypeMismatch, 0, 3));
    decoded::<&[u8]>(b"\x62ab", &error(ErrorKind::TypeMismatch, 0, 3));
}

#[test]
fn a_scalar_leaf_refuses_a_string_at_its_head() {
    decoded::<u32>(b"\x42\x00\x00", &error(ErrorKind::TypeMismatch, 0, 1));
}

#[test]
fn an_indefinite_string_into_a_borrowed_one_is_refused_at_its_head() {
    decoded::<&str>(b"\x7f\x61a\xff", &error(ErrorKind::IndefiniteString, 0, 1));
}

#[test]
fn text_is_checked_as_utf8() {
    decoded::<&str>(b"\x62\xc3\x28", &error(ErrorKind::InvalidUtf8, 0, 3));
}

#[test]
fn trailing_input_is_refused_where_the_item_ends() {
    decoded::<u8>(b"\x01\x02", &error(ErrorKind::TrailingInput, 0, 1));
}

#[test]
fn an_option_of_a_framed_kind_names_field_one_while_its_value_is_read() {
    decoded::<Option<&str>>(b"\x41\x00", &error(ErrorKind::TypeMismatch, field(1), 2));
}

#[test]
fn an_option_of_a_scalar_has_no_frame_of_its_own() {
    decoded::<Option<u32>>(b"\x41\x00", &error(ErrorKind::TypeMismatch, 0, 1));
}

#[test]
fn null_is_none() {
    decoded::<Option<&str>>(b"\xf6", &Ok(None));
}

#[test]
fn an_indefinite_array_cut_before_its_break_ends_the_input() {
    let mut reader = Reader::new(Input::new(b"\x9f\x01"));
    let mut items = reader.array().unwrap();
    assert_eq!(
        items.field(
            &mut reader,
            Reader::scalar::<u8>,
            <u8 as Decode>::direct_absent
        ),
        Ok(1)
    );
    assert_eq!(items.finish(&mut reader), Err(ErrorKind::UnexpectedEnd));
    assert_eq!((reader.field(), reader.offset()), (0, 2));
}

#[test]
fn the_input_ending_moves_the_reader_to_its_end_under_no_field() {
    let mut reader = Reader::new(Input::new(b"\x82\x01"));
    let mut items = reader.array().unwrap();
    let mut field = || {
        items.field(
            &mut reader,
            Reader::scalar::<u8>,
            <u8 as Decode>::direct_absent,
        )
    };
    assert_eq!(field(), Ok(1));
    assert_eq!(field(), Err(ErrorKind::UnexpectedEnd));
    assert_eq!((reader.field(), reader.offset()), (0, 2));
}

#[test]
fn an_array_takes_the_break_that_ends_it() {
    let mut reader = Reader::new(Input::new(b"\x9f\x01\xff"));
    let mut items = reader.array().unwrap();
    assert_eq!(
        items.field(
            &mut reader,
            Reader::scalar::<u8>,
            <u8 as Decode>::direct_absent
        ),
        Ok(1)
    );
    assert_eq!(items.finish(&mut reader), Ok(()));
    assert_eq!(reader.rest(), b"");
}

#[test]
fn an_element_beyond_the_fields_is_refused_before_it_is_read() {
    let mut reader = Reader::new(Input::new(b"\x82\x01\x02"));
    let mut items = reader.array().unwrap();
    assert_eq!(
        items.field(
            &mut reader,
            Reader::scalar::<u8>,
            <u8 as Decode>::direct_absent
        ),
        Ok(1)
    );
    assert_eq!(items.finish(&mut reader), Err(ErrorKind::TypeMismatch));
    assert_eq!((u16::from(reader.field()), reader.offset()), (field(1), 2));
}

#[test]
fn past_the_last_element_a_field_is_absent() {
    let mut reader = Reader::new(Input::new(b"\x80"));
    let mut items = reader.array().unwrap();
    assert_eq!(
        items.field(&mut reader, Reader::scalar::<u8>, || Err(
            ErrorKind::MissingField
        )),
        Err(ErrorKind::MissingField)
    );
    assert_eq!(reader.field(), 0);
}

#[test]
fn a_missing_field_is_reported_at_its_own_index() {
    let mut reader = Reader::new(Input::new(b"\x81\x01"));
    let mut items = reader.array().unwrap();
    assert_eq!(
        items.field(
            &mut reader,
            Reader::scalar::<u8>,
            <u8 as Decode>::direct_absent
        ),
        Ok(1)
    );
    assert_eq!(
        items.field(&mut reader, Reader::scalar::<u8>, || Ok(7)),
        Ok(7)
    );
    assert_eq!(
        items.field(
            &mut reader,
            Reader::scalar::<u8>,
            <u8 as Decode>::direct_absent
        ),
        Err(ErrorKind::MissingField)
    );
    assert_eq!(u16::from(reader.field()), field(2));
}

#[test]
fn a_field_counts_once_read_and_the_array_restores_its_containers() {
    let mut reader = Reader::new(Input::new(b"\x81\x81\x01"));
    let mut outer = reader.array().unwrap();
    let inner = outer.field(
        &mut reader,
        |reader| {
            let mut inner = reader.array()?;
            inner.field(reader, Reader::scalar::<u8>, <u8 as Decode>::direct_absent)?;
            assert_eq!(u16::from(reader.field()), field(1));
            inner.finish(reader)
        },
        <() as Decode>::direct_absent,
    );
    assert_eq!(inner, Ok(()));
    assert_eq!(u16::from(reader.field()), field(1));
}

#[test]
fn none_is_null() {
    encoded(&None::<u32>, 1, (Ok(1), b"\xf6".as_slice()));
}

mod entries {
    use super::super::Reader;
    use crate::engine::Input;
    use crate::error::ErrorKind;
    use crate::keys::{Key, field, names, names_len};
    use crate::schema::Layout;

    const KEYS: &[Key] = &[Key::Int(5), Key::Skipped, Key::Int(-1)];
    const NAMES: [u8; names_len(KEYS)] = names(KEYS);
    const LAYOUT: Layout = Layout {
        names: &NAMES,
        fields: &[
            field(KEYS, 0, 0, false),
            field(KEYS, 1, 0, false),
            field(KEYS, 2, 0, false),
        ],
    };

    /// `input`'s map names each field of `expected`, with its value, in order, and then ends or
    /// refuses an entry as `outcome`.
    fn named<const DENY: bool>(
        input: &[u8],
        expected: &[(u8, u8)],
        outcome: Result<(), ErrorKind>,
    ) {
        let mut reader = Reader::new(Input::new(input));
        let (mut named, mut count) = ([(0, 0); 3], 0);
        let ended = reader.map().and_then(|mut entries| {
            while let Some(field) = entries.field::<DENY>(&mut reader, Some(&LAYOUT))? {
                assert_eq!(u16::from(reader.field()), crate::lean::field(field.into()));
                named[count] = (field, reader.value::<u8>()?);
                count += 1;
            }
            entries.finish(&mut reader);
            Ok(())
        });
        assert_eq!((&named[..count], ended), (expected, outcome));
    }

    #[test]
    fn an_entry_names_the_field_whose_key_it_has_in_any_order_and_encoding() {
        named::<false>(b"\xa2\x20\x01\x18\x05\x02", &[(2, 1), (0, 2)], Ok(()));
    }

    #[test]
    fn a_skipped_field_has_no_key() {
        named::<false>(b"\xa1\x01\x07", &[], Ok(()));
    }

    #[test]
    fn a_field_named_twice_is_a_duplicate_key() {
        named::<false>(
            b"\xa2\x05\x01\x05\x02",
            &[(0, 1)],
            Err(ErrorKind::DuplicateKey),
        );
    }

    #[test]
    fn an_unknown_entry_is_skipped_whole_with_its_key_or_refused_under_deny() {
        named::<false>(
            b"\xa3\x18\x64\x82\x01\x02\x61a\x00\x05\x03",
            &[(0, 3)],
            Ok(()),
        );
        named::<true>(
            b"\xa2\x05\x03\x18\x64\x00",
            &[(0, 3)],
            Err(ErrorKind::UnknownField),
        );
    }

    #[test]
    fn the_skip_checks_text_as_utf8() {
        named::<false>(b"\xa1\x00\x62\xc3\x28", &[], Err(ErrorKind::InvalidUtf8));
    }

    #[test]
    fn the_map_restores_the_field_of_its_container() {
        let mut reader = Reader::new(Input::new(b"\xa1\x20\x00"));
        let mut entries = reader.map().expect("a map");
        assert_eq!(
            entries.field::<false>(&mut reader, Some(&LAYOUT)),
            Ok(Some(2))
        );
        assert_eq!(reader.value::<u8>(), Ok(0));
        assert_eq!(entries.field::<false>(&mut reader, Some(&LAYOUT)), Ok(None));
        entries.finish(&mut reader);
        assert_eq!(reader.field(), 0);
    }
}
