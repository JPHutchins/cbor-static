//! A flattened `Vec` of `array` structs as a `sequence` struct's last field: each element's fields
//! are consecutive items, repeated until the input ends or an item's head starts no element.
#![cfg(feature = "heapless")]

use core::cell::Cell;

use cbor_static::{Cbor, ErrorKind, Wrapped, from_sequence, to_sequence};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Ead<'a> {
    label: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<&'a [u8]>,
}

#[derive(Cbor, Debug, PartialEq, Clone)]
#[cbor(sequence)]
struct Message<'a> {
    method: u8,
    #[cbor(flatten)]
    ead: heapless::Vec<Ead<'a>, 2>,
}

fn message<'a>(eads: &[Ead<'a>]) -> Message<'a> {
    Message {
        method: 1,
        ead: heapless::Vec::from_slice(eads).expect("fits"),
    }
}

fn written(value: &Message) -> Vec<u8> {
    let mut out = [0u8; 64];
    let len = to_sequence(value, &mut out).expect("encodes");
    out[..len].to_vec()
}

const LABEL_ONLY: Ead = Ead {
    label: 5,
    value: None,
};

const LABEL_AND_VALUE: Ead = Ead {
    label: -1,
    value: Some(b"\xaa"),
};

#[test]
fn no_elements_is_no_items() {
    assert_eq!(from_sequence::<Message>(b"\x01"), Ok(message(&[])));
}

#[test]
fn no_elements_writes_no_items() {
    assert_eq!(written(&message(&[])), b"\x01");
}

#[test]
fn an_element_without_its_omissible_field_is_one_item() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x05"),
        Ok(message(&[LABEL_ONLY]))
    );
}

#[test]
fn an_element_with_its_omissible_field_is_two_items() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x20\x41\xaa"),
        Ok(message(&[LABEL_AND_VALUE]))
    );
}

#[test]
fn elements_follow_one_another() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x20\x41\xaa\x05"),
        Ok(message(&[LABEL_AND_VALUE, LABEL_ONLY]))
    );
}

#[test]
fn elements_are_written_one_after_another() {
    assert_eq!(
        written(&message(&[LABEL_ONLY, LABEL_AND_VALUE])),
        b"\x01\x05\x20\x41\xaa"
    );
}

#[test]
fn an_element_past_the_capacity_is_out_of_range() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x05\x05\x05").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn an_item_that_starts_no_element_is_trailing_input() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x05\x60").map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::TrailingInput, 2))
    );
}

#[test]
fn a_partial_sequence_leaves_an_item_that_starts_no_element() {
    use cbor_static::from_sequence_partial;

    assert_eq!(
        from_sequence_partial::<Message>(b"\x01\x05\x60"),
        Ok((message(&[LABEL_ONLY]), &b"\x60"[..]))
    );
}

#[test]
fn an_element_cut_short_is_an_unexpected_end() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x05\x41").map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::UnexpectedEnd, 3))
    );
}

#[test]
fn an_item_after_a_full_collection_that_starts_no_element_is_trailing_input() {
    assert_eq!(
        from_sequence::<Message>(b"\x01\x05\x05\x60").map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::TrailingInput, 3))
    );
}

#[test]
fn an_empty_input_is_an_unexpected_end() {
    assert_eq!(
        from_sequence::<Message>(b"").map_err(|e| e.kind),
        Err(ErrorKind::UnexpectedEnd)
    );
}

#[derive(Cbor, Debug, PartialEq, Clone)]
#[cbor(sequence)]
struct Tail<'a> {
    #[cbor(flatten)]
    ead: heapless::Vec<Ead<'a>, 2>,
}

#[test]
fn a_sequence_of_only_a_flattened_collection_may_be_empty() {
    assert_eq!(
        from_sequence::<Tail>(b""),
        Ok(Tail {
            ead: heapless::Vec::new()
        })
    );
}

#[test]
fn a_sequence_of_only_a_flattened_collection_takes_its_elements() {
    assert_eq!(
        from_sequence::<Tail>(b"\x05\x20\x41\xaa"),
        Ok(Tail {
            ead: heapless::Vec::from_slice(&[LABEL_ONLY, LABEL_AND_VALUE]).expect("fits")
        })
    );
}

#[test]
fn an_empty_byte_string_wraps_a_sequence_of_no_elements() {
    use cbor_static::from_slice;

    assert_eq!(
        from_slice::<Wrapped<Tail>>(b"\x40"),
        Ok(Wrapped(Tail {
            ead: heapless::Vec::new()
        }))
    );
}

#[test]
fn a_wrapped_sequence_of_no_elements_is_an_empty_byte_string() {
    use cbor_static::to_slice;

    let mut out = [0u8; 4];
    let len = to_slice(
        &Wrapped(Tail {
            ead: heapless::Vec::new(),
        }),
        &mut out,
    )
    .expect("encodes");
    assert_eq!(&out[..len], b"\x40");
}

std::thread_local! {
    static DROPPED: Cell<usize> = const { Cell::new(0) };
}

#[derive(Cbor, Debug, PartialEq, Eq)]
struct Counted(u32);

impl Drop for Counted {
    fn drop(&mut self) {
        DROPPED.set(DROPPED.get() + 1);
    }
}

#[derive(Cbor, Debug, PartialEq, Eq)]
#[cbor(array)]
struct Owned {
    counted: Counted,
    flag: bool,
}

#[derive(Cbor, Debug, PartialEq, Eq)]
#[cbor(sequence)]
struct Owners {
    #[cbor(flatten)]
    owned: heapless::Vec<Owned, 4>,
}

#[test]
fn a_failed_element_drops_exactly_what_was_decoded() {
    DROPPED.set(0);
    assert_eq!(
        from_sequence::<Owners>(b"\x01\xf5\x02").map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
    assert_eq!(DROPPED.get(), 2);
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct Cached {
    #[serde(skip)]
    cache: u32,
    label: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    flag: Option<bool>,
}

#[derive(Cbor, Debug, PartialEq, Clone)]
#[cbor(sequence)]
struct Caches {
    #[cbor(flatten)]
    cached: heapless::Vec<Cached, 2>,
}

#[test]
fn an_element_takes_no_item_for_a_skipped_field() {
    assert_eq!(
        from_sequence::<Caches>(b"\x05\x06\xf5"),
        Ok(Caches {
            cached: heapless::Vec::from_slice(&[
                Cached {
                    cache: 0,
                    label: 5,
                    flag: None
                },
                Cached {
                    cache: 0,
                    label: 6,
                    flag: Some(true)
                },
            ])
            .expect("fits")
        })
    );
}

#[cfg(feature = "alloc")]
mod allocated {
    use cbor_static::Cbor;

    use super::{Ead, LABEL_AND_VALUE, LABEL_ONLY};

    #[derive(Cbor, Debug, PartialEq, Clone)]
    #[cbor(sequence)]
    struct Message<'a> {
        method: u8,
        #[cbor(flatten)]
        ead: Vec<Ead<'a>>,
    }

    #[test]
    fn elements_decode_into_an_allocated_vec() {
        use cbor_static::from_sequence;

        assert_eq!(
            from_sequence::<Message>(b"\x01\x05\x20\x41\xaa\x05"),
            Ok(Message {
                method: 1,
                ead: vec![LABEL_ONLY, LABEL_AND_VALUE, LABEL_ONLY],
            })
        );
    }

    #[test]
    fn elements_are_written_from_an_allocated_vec() {
        use cbor_static::to_sequence;

        let mut out = [0u8; 16];
        let len = to_sequence(
            &Message {
                method: 1,
                ead: vec![LABEL_AND_VALUE, LABEL_ONLY],
            },
            &mut out,
        )
        .expect("encodes");
        assert_eq!(&out[..len], b"\x01\x20\x41\xaa\x05");
    }
}
