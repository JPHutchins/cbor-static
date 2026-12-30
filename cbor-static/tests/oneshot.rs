//! What a one-shot build does as every other does, and what it does otherwise: the `oneshot` task
//! runs this file under `--cfg cbor_static_oneshot`, whose drain moves some parts whole or not at
//! all, such as a string with its head, and whose decoder takes a head or a string from one chunk.
#![cfg(feature = "heapless")]

use cbor_static::{Cbor, ErrorKind};
use heapless::String;
use rstest::rstest;

/// Strict compares `LinearMap` keys by their encodings a byte at a time, even when a key's head and
/// payload are pending together.
#[test]
fn strict_compares_multi_byte_keys_of_a_linear_map() {
    use core::mem::MaybeUninit;
    use heapless::LinearMap;

    type Texts = LinearMap<String<4>, u8, 4>;
    for (bytes, expected) in [
        (b"\xa2\x61b\x01\x62aa\x02".as_slice(), Ok(())),
        (b"\xa2\x62aa\x02\x61b\x01", Err(ErrorKind::NotDeterministic)),
    ] {
        let mut slot = MaybeUninit::<Texts>::uninit();
        assert_eq!(
            cbor_static::decode_strict_into(bytes, &mut slot)
                .map(|_| ())
                .map_err(|e| e.kind),
            expected,
            "{bytes:x?}"
        );
    }
}

/// The one-shot drain cannot split an integer, or a string and its head, across scratch buffers,
/// where the resumable engine writes either in parts.
#[cfg(feature = "embedded-io")]
#[rstest]
#[case::an_integer(70_000u32)]
#[case::a_string("abcd")]
fn a_scratch_buffer_shorter_than_an_item_is_too_small_only_in_one_shot<T: cbor_static::Encode>(
    #[case] five_bytes: T,
) {
    let mut out = [0u8; 8];
    let written =
        cbor_static::embedded_io::to_writer(&five_bytes, &mut out.as_mut_slice(), &mut [0u8; 4])
            .map_err(|error| refusal(&error));
    assert_eq!(
        written,
        if cfg!(cbor_static_oneshot) {
            Err(Some((ErrorKind::BufferTooSmall, 0)))
        } else {
            Ok(5)
        }
    );
}

/// The indefinite-length encoder re-forms the definite encoding 64 bytes at a time, which the
/// one-shot drain never fills with part of a string: one longer than that, with its head, is too
/// small only in one shot, as a `Wrapped` one is.
fn a_string_item_of(len: usize) -> Result<usize, (ErrorKind, u32)> {
    let text = "a".repeat(len);
    cbor_static::to_slice_indefinite(&[text.as_str()], &mut [0u8; 128])
        .map_err(|e| (e.kind, e.offset))
}

#[test]
fn an_item_as_long_as_the_indefinite_scratch_is_re_formed() {
    assert_eq!(a_string_item_of(62), Ok(66));
}

#[test]
fn an_item_longer_than_the_indefinite_scratch_is_too_small_only_in_one_shot() {
    assert_eq!(
        a_string_item_of(63),
        if cfg!(cbor_static_oneshot) {
            Err((ErrorKind::BufferTooSmall, 1))
        } else {
            Ok(67)
        }
    );
}

/// `std::io`'s writers encode through an 8 KiB buffer on the stack, which the one-shot drain never
/// fills with part of a string: one longer than that, with its head, is too small only in one shot.
#[cfg(feature = "std")]
fn a_std_write_of_a_string_item_of(len: usize) -> Result<usize, Refusal> {
    cbor_static::io::to_writer(&"a".repeat(len), &mut Vec::new()).map_err(|error| refusal(&error))
}

#[cfg(feature = "std")]
#[test]
fn an_item_as_long_as_the_std_scratch_is_written() {
    assert_eq!(a_std_write_of_a_string_item_of(8 * 1024 - 3), Ok(8 * 1024));
}

#[cfg(feature = "std")]
#[test]
fn an_item_longer_than_the_std_scratch_is_too_small_only_in_one_shot() {
    assert_eq!(
        a_std_write_of_a_string_item_of(8 * 1024 - 2),
        if cfg!(cbor_static_oneshot) {
            Err(Some((ErrorKind::BufferTooSmall, 0)))
        } else {
            Ok(8 * 1024 + 1)
        }
    );
}

/// The definite encoding is re-formed through a scratch buffer, not through the writer's own.
#[cfg(all(feature = "embedded-io", feature = "std"))]
#[rstest]
#[case::as_long_as_the_scratch(62, None)]
#[case::longer_than_the_scratch(63, Some((ErrorKind::BufferTooSmall, 1)))]
fn an_indefinite_writer_has_the_indefinite_scratchs_limit(
    #[values(indefinite_by_std, indefinite_by_embedded_io)] write: fn(&str) -> Written,
    #[case] len: usize,
    #[case] one_shot_refusal: Refusal,
) {
    assert_eq!(
        write(&"a".repeat(len)),
        match one_shot_refusal {
            Some(_) if cfg!(cbor_static_oneshot) => Err(one_shot_refusal),
            _ => Ok(len + 4),
        }
    );
}

#[cfg(all(feature = "embedded-io", feature = "std"))]
type Written = Result<usize, Refusal>;

#[cfg(all(feature = "embedded-io", feature = "std"))]
fn indefinite_by_std(text: &str) -> Written {
    cbor_static::io::to_writer_indefinite(&[text], &mut Vec::new()).map_err(|error| refusal(&error))
}

#[cfg(all(feature = "embedded-io", feature = "std"))]
fn indefinite_by_embedded_io(text: &str) -> Written {
    cbor_static::embedded_io::to_writer_indefinite(
        &[text],
        &mut [0u8; 128].as_mut_slice(),
        &mut [0u8; 4],
    )
    .map_err(|error| refusal(&error))
}

/// A vector is sized by an encoding of the value through a scratch buffer.
#[cfg(feature = "alloc")]
#[rstest]
#[case::as_long_as_the_scratch(62, true)]
#[case::longer_than_the_scratch(63, false)]
fn a_vector_of_a_string_longer_than_the_scratch_is_too_small_only_in_one_shot(
    #[values(cbor_static::to_vec, cbor_static::to_vec_indefinite)] to_vec: fn(
        &std::string::String,
    ) -> Result<
        Vec<u8>,
        cbor_static::Error,
    >,
    #[case] len: usize,
    #[case] fits: bool,
) {
    assert_eq!(
        to_vec(&"a".repeat(len))
            .map(|encoded| encoded.len())
            .map_err(|e| e.kind),
        if cfg!(cbor_static_oneshot) && !fits {
            Err(ErrorKind::BufferTooSmall)
        } else {
            Ok(len + 2)
        }
    );
}

#[cfg(any(feature = "embedded-io", feature = "std"))]
type Refusal = Option<(ErrorKind, u32)>;

#[cfg(any(feature = "embedded-io", feature = "std"))]
fn refusal<E>(error: &cbor_static::IoError<E>) -> Refusal {
    match error {
        cbor_static::IoError::Cbor(error) => Some((error.kind, error.offset)),
        cbor_static::IoError::Io(_) => None,
    }
}

#[cfg(all(feature = "embedded-io", feature = "std"))]
type Read = Result<(u16, String<4>), Refusal>;

#[cfg(all(feature = "embedded-io", feature = "std"))]
fn read_by_std(input: &[u8], len: usize) -> Read {
    cbor_static::io::from_reader(&mut std::io::BufReader::with_capacity(len, input))
        .map_err(|error| refusal(&error))
}

#[cfg(all(feature = "embedded-io", feature = "std"))]
fn read_by_embedded_io(mut input: &[u8], len: usize) -> Read {
    cbor_static::embedded_io::from_reader(&mut input, &mut vec![0; len])
        .map(|(pair, _)| pair)
        .map_err(|error| refusal(&error))
}

#[cfg(all(feature = "embedded-io", feature = "std"))]
#[rstest]
#[case::a_head(2, Some(1))]
#[case::a_strings_payload(6, Some(6))]
#[case::no_item(4, None)]
fn what_two_reads_split_ends_the_input_only_in_one_shot(
    #[values(read_by_std, read_by_embedded_io)] read: fn(&[u8], usize) -> Read,
    #[case] read_len: usize,
    #[case] one_shot_offset: Option<u32>,
) {
    assert_eq!(
        read(b"\x82\x19\x01\xf4\x62ab", read_len),
        match one_shot_offset {
            Some(offset) if cfg!(cbor_static_oneshot) => {
                Err(Some((ErrorKind::UnexpectedEnd, offset)))
            }
            _ => Ok((500, String::try_from("ab").expect("fits"))),
        }
    );
}

#[derive(Cbor, Debug)]
struct Named {
    a: String<4>,
    b: String<4>,
}

/// The resumable engine asks for the rest of a payload, so the input ends under no field.
#[rstest]
#[case::text_key(b"\xa2\x61b\x60\x62a")]
#[case::owned_string(b"\xa2\x61a\x60\x61b\x62x")]
fn a_payload_cut_short_ends_the_input_and_in_one_shot_names_the_last_field(#[case] input: &[u8]) {
    assert_eq!(
        cbor_static::from_slice::<Named>(input)
            .map(drop)
            .map_err(|e| (e.kind, e.field, usize::try_from(e.offset))),
        Err((
            ErrorKind::UnexpectedEnd,
            u16::from(cfg!(all(cbor_static_oneshot, not(feature = "lean-errors")))),
            Ok(input.len())
        ))
    );
}
