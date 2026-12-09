//! Each rule the direct path repeats from the engine, rather than calling it, against the engine.

use core::fmt::Debug;
use core::mem::MaybeUninit;

use super::{Reader, from_slice, to_slice};
use crate::engine::Input;
use crate::error::{Error, ErrorKind};
use crate::schema::{Decode, Encode};
use crate::{Encoder, Progress};

fn decoded<'de, T: Decode<'de> + Debug + PartialEq>(input: &'de [u8], expected: &Result<T, Error>) {
    let mut slot = MaybeUninit::uninit();
    let engine = crate::decode_into::<T>(input, &mut slot).map(|value| &*value);
    assert_eq!(engine, expected.as_ref().map_err(|e| *e));
    assert_eq!(from_slice::<T>(input).as_ref(), expected.as_ref());
}

fn encoded<T: Encode>(value: &T, len: usize, expected: (Result<usize, Error>, &[u8])) {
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

fn error<T>(kind: ErrorKind, field: u8, offset: usize) -> Result<T, Error> {
    Err(Error::new(kind, field, offset))
}

#[test]
fn a_break_where_a_value_goes_is_not_well_formed() {
    decoded::<u32>(b"\xff", &error(ErrorKind::NotWellFormed, 0, 1));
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
    decoded::<Option<&str>>(b"\x41\x00", &error(ErrorKind::TypeMismatch, 1, 2));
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
    assert_eq!((reader.field(), reader.offset()), (1, 2));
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
    assert_eq!(reader.field(), 2);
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
            assert_eq!(reader.field(), 1);
            inner.finish(reader)
        },
        <() as Decode>::direct_absent,
    );
    assert_eq!(inner, Ok(()));
    assert_eq!(reader.field(), 1);
}

#[test]
fn none_is_null() {
    encoded(&None::<u32>, 1, (Ok(1), b"\xf6".as_slice()));
}
