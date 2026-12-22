//! `TooDeep`, which ends a recursive type's nesting: never written, and refused wherever an item
//! reaches it.

mod common;

use cbor_static::{ErrorKind, TooDeep};

#[test]
fn any_item_decoded_into_too_deep_is_limit_exceeded() {
    assert_eq!(
        cbor_static::from_slice::<TooDeep>(b"\x01").map_err(|e| (e.kind, e.field, e.offset)),
        Err((ErrorKind::LimitExceeded, 0, 1))
    );
}

#[test]
fn no_too_deep_is_null() {
    use common::golden;

    golden(&None::<TooDeep>, b"\xf6");
}

#[test]
fn an_item_in_place_of_an_optional_too_deep_is_limit_exceeded() {
    use common::decode;

    assert_eq!(
        decode::<Option<TooDeep>>(b"\x80"),
        Err(ErrorKind::LimitExceeded)
    );
}

#[test]
fn an_optional_too_deep_is_refused_in_every_chunk_size() {
    use common::chunked_decode;

    (1..=3).for_each(|chunk| {
        assert_eq!(
            chunked_decode::<Option<TooDeep>>(b"\x19\x01\x00", chunk),
            Err(ErrorKind::LimitExceeded),
            "in chunks of {chunk}"
        );
    });
}

#[test]
fn a_refusal_fed_byte_by_byte_names_where_the_item_ends() {
    use cbor_static::{Decoder, Fed};

    let mut slot = core::mem::MaybeUninit::uninit();
    let mut decoder = Decoder::<Option<TooDeep>>::new(&mut slot);
    assert!(matches!(decoder.feed(b"\x19"), Ok(Fed::NeedInput)));
    assert!(matches!(decoder.feed(b"\x01"), Ok(Fed::NeedInput)));
    assert_eq!(
        decoder
            .feed(b"\x00")
            .map(|_| ())
            .map_err(|e| (e.kind, e.field, e.offset)),
        Err((ErrorKind::LimitExceeded, 0, 3))
    );
}

#[cfg(feature = "heapless")]
#[test]
fn an_empty_vec_of_too_deep_is_an_empty_array() {
    common::golden_in_place(&heapless::Vec::<TooDeep, 2>::new(), b"\x80");
}

#[cfg(feature = "heapless")]
#[test]
fn the_first_element_of_a_vec_of_too_deep_is_limit_exceeded_at_its_index() {
    assert_eq!(
        cbor_static::from_slice::<heapless::Vec<TooDeep, 2>>(b"\x82\x01\x02")
            .map_err(|e| (e.kind, e.field, e.offset)),
        Err((ErrorKind::LimitExceeded, 0, 2))
    );
}
