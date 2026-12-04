//! `Verbatim<T>`: decoded as `T`, encoded as the bytes it came as.

use cbor_static::{ErrorKind, Verbatim, Wrapped};

#[derive(cbor_static::Cbor, Debug, PartialEq)]
struct Header {
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")]
    alg: Option<i8>,
}

#[derive(cbor_static::Cbor, Debug, PartialEq)]
#[cbor(array)]
struct Signed<'a> {
    #[serde(borrow)]
    protected: Verbatim<'a, Wrapped<Option<Header>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    countersigned: Option<Verbatim<'a, Wrapped<Option<Header>>>>,
    payload: &'a [u8],
}

fn reencoded(input: &[u8]) -> Vec<u8> {
    let signed: Signed = cbor_static::from_slice(input).expect("decodes");
    let mut out = [0u8; 32];
    let len = cbor_static::to_slice(&signed, &mut out).expect("encodes");
    out[..len].to_vec()
}

#[test]
fn an_empty_byte_string_is_none_and_written_back() {
    assert_eq!(reencoded(b"\x82\x40\x40"), b"\x82\x40\x40");
}

#[test]
fn an_empty_map_is_written_back() {
    assert_eq!(reencoded(b"\x82\x41\xa0\x40"), b"\x82\x41\xa0\x40");
}

#[test]
fn a_non_minimal_label_is_written_back() {
    assert_eq!(
        reencoded(b"\x83\x44\xa1\x18\x01\x26\x44\xa1\x18\x01\x26\x40"),
        b"\x83\x44\xa1\x18\x01\x26\x44\xa1\x18\x01\x26\x40"
    );
}

#[test]
fn the_value_is_typed() {
    let signed: Signed = cbor_static::from_slice(b"\x82\x44\xa1\x18\x01\x26\x40").expect("decodes");
    assert_eq!(
        signed.protected.value(),
        &Wrapped(Some(Header { alg: Some(-7) }))
    );
    assert_eq!(signed.countersigned, None);
}

#[test]
fn a_value_that_fails_to_decode_fails_the_item() {
    assert_eq!(
        cbor_static::from_slice::<Signed>(b"\x82\x42\xa1\x01\x40").map_err(|e| e.kind),
        Err(ErrorKind::UnexpectedEnd)
    );
}

/// An unknown field is well formed and deterministic, so only the value's own decoder, under the
/// outer decoder's strict profile, refuses it.
#[test]
fn the_strict_profile_reaches_the_value() {
    let mut slot = core::mem::MaybeUninit::<Verbatim<Header>>::uninit();
    assert_eq!(
        cbor_static::decode_strict_into(b"\xa1\x02\x00", &mut slot)
            .map(|_| ())
            .map_err(|e| e.kind),
        Err(ErrorKind::UnknownField)
    );
    assert!(cbor_static::from_slice::<Verbatim<Header>>(b"\xa1\x02\x00").is_ok());
}

#[test]
fn an_untagged_choice_tells_it_apart_by_its_values_first_byte() {
    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    #[serde(untagged)]
    enum Payload<'a> {
        Nil(()),
        Claims(#[serde(borrow)] Verbatim<'a, Wrapped<Header>>),
    }

    let Payload::Claims(claims) =
        cbor_static::from_slice::<Payload>(b"\x44\xa1\x18\x01\x26").expect("decodes")
    else {
        panic!("a byte string is the claims")
    };
    assert_eq!(claims.bytes(), b"\x44\xa1\x18\x01\x26");
    assert_eq!(
        cbor_static::from_slice::<Payload>(b"\xf6"),
        Ok(Payload::Nil(()))
    );
}

#[test]
fn a_chunk_shorter_than_the_item_needs_contiguous_input() {
    let mut slot = core::mem::MaybeUninit::<Verbatim<[u8; 2]>>::uninit();
    let mut decoder = cbor_static::Decoder::new(&mut slot);
    assert_eq!(
        decoder.feed(b"\x82\x01").map_err(|e| e.kind),
        Err(ErrorKind::NeedContiguous)
    );
}

#[test]
fn a_buffer_too_small_for_a_new_value_is_too_small() {
    assert_eq!(
        Verbatim::encoded([1u8, 2], &mut [0u8; 2]).map_err(|e| e.kind),
        Err(ErrorKind::BufferTooSmall)
    );
}

#[test]
fn a_new_value_keeps_the_bytes_it_was_encoded_as() {
    let mut buf = [0u8; 8];
    let header =
        Verbatim::encoded(Wrapped(Some(Header { alg: Some(-7) })), &mut buf).expect("fits");
    let mut out = [0u8; 8];
    let len = cbor_static::to_slice(&header, &mut out).expect("encodes");
    assert_eq!(
        (&out[..len], header.bytes()),
        (
            b"\x43\xa1\x01\x26".as_slice(),
            b"\x43\xa1\x01\x26".as_slice()
        )
    );
}

#[cfg(feature = "alloc")]
#[test]
fn an_owned_value_is_dropped_when_a_later_field_fails() {
    #[derive(cbor_static::Cbor, Debug)]
    #[cbor(array)]
    struct Owned<'a> {
        #[serde(borrow)]
        names: Verbatim<'a, Vec<String>>,
        id: u8,
    }

    assert_eq!(
        cbor_static::from_slice::<Owned>(b"\x82\x82\x61a\x61b\x61c")
            .map(|_| ())
            .map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

#[cfg(feature = "alloc")]
#[test]
fn an_owned_value_that_fails_part_way_frees_what_it_took() {
    assert_eq!(
        cbor_static::from_slice::<Verbatim<Vec<String>>>(b"\x82\x61a\x01")
            .map(|_| ())
            .map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

#[cfg(feature = "alloc")]
#[test]
fn an_owned_value_decodes_and_drops() {
    let names: Verbatim<Vec<String>> = cbor_static::from_slice(b"\x82\x61a\x61b").expect("decodes");
    assert_eq!(names.value(), &["a", "b"]);
    assert_eq!(names.into_value(), ["a", "b"]);
}

/// The indefinite-length encoders re-form every map and array in the output, a kept one's too.
#[test]
fn a_kept_map_is_re_formed_by_the_indefinite_length_encoder() {
    let kept: Verbatim<Header> = cbor_static::from_slice(b"\xa1\x18\x01\x26").expect("decodes");
    let mut out = [0u8; 8];
    assert_eq!(
        cbor_static::to_slice_indefinite(&kept, &mut out).map(|len| out[..len].to_vec()),
        Ok(b"\xbf\x18\x01\x26\xff".to_vec())
    );
}
