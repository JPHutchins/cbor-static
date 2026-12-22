//! Decoding from whole input, which every engine build passes, the one-shot one included: the
//! `oneshot` task runs this file under `--cfg cbor_static_oneshot`, whose drain moves an item all at
//! once or not at all.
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

/// The one-shot drain cannot split an item across scratch buffers, so a buffer shorter than an
/// item is too small, where the resumable engine writes the item in parts.
#[cfg(feature = "embedded-io")]
#[test]
fn a_scratch_buffer_shorter_than_an_item_is_too_small_only_in_one_shot() {
    let mut out = [0u8; 8];
    let written =
        cbor_static::embedded_io::to_writer(&70_000u32, &mut out.as_mut_slice(), &mut [0u8; 4])
            .map_err(|error| match error {
                cbor_static::IoError::Cbor(error) => Some((error.kind, error.offset)),
                cbor_static::IoError::Io(_) => None,
            });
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
/// one-shot drain fills only with whole items: an item longer than that is too small only in one
/// shot, as a `Wrapped` one is.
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

/// `std::io`'s writers encode through an 8 KiB buffer on the stack, which the one-shot drain fills
/// only with whole items: an item longer than that is too small only in one shot.
#[cfg(feature = "std")]
fn a_std_write_of_a_string_item_of(len: usize) -> Result<usize, Option<(ErrorKind, u32)>> {
    cbor_static::io::to_writer(&"a".repeat(len), &mut Vec::new()).map_err(|error| match error {
        cbor_static::IoError::Cbor(error) => Some((error.kind, error.offset)),
        cbor_static::IoError::Io(_) => None,
    })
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
