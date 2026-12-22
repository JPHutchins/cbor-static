#![deny(unsafe_code)]
//! `flatten` on a keyed enum, or an `Option` of one: each variant's key is an entry of the parent's
//! map, of which one at most is present.

mod common;

use cbor_static::{Cbor, ErrorKind, Skipped, from_slice};
use common::lean::field;
use common::{decode, decode_strict, encode, golden};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[repr(u8)]
#[cbor(index)]
enum Iv {
    Full(u32) = 5,
    Partial(u32) = 6,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Headers {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cbor(key = 1)]
    alg: Option<i8>,
    #[cbor(flatten)]
    iv: Option<Iv>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cbor(key = 4)]
    kid: Option<u8>,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
enum State {
    #[serde(rename = "size")]
    Size(i64),
    #[serde(rename = "rc")]
    Rc(i64),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Slot {
    slot: u8,
    #[cbor(flatten)]
    state: State,
}

#[test]
fn an_optional_choice_writes_its_variants_entry_among_its_parents() {
    golden(
        &Headers {
            alg: Some(10),
            iv: Some(Iv::Partial(1)),
            kid: None,
        },
        b"\xa2\x01\x0a\x06\x01",
    );
}

#[test]
fn an_optional_choice_none_writes_no_entry() {
    golden(
        &Headers {
            alg: None,
            iv: None,
            kid: Some(7),
        },
        b"\xa1\x04\x07",
    );
}

#[test]
fn a_required_choice_writes_its_variants_entry() {
    golden(
        &Slot {
            slot: 1,
            state: State::Rc(3),
        },
        b"\xa2\x64slot\x01\x62rc\x03",
    );
}

#[test]
fn a_second_variant_of_one_choice_is_a_duplicate_key_at_its_entry() {
    assert_eq!(
        from_slice::<Headers>(b"\xa2\x05\x00\x06\x00").map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::DuplicateKey, field(2)))
    );
}

#[test]
fn a_missing_required_choice_is_missing_at_its_first_variant() {
    assert_eq!(
        from_slice::<Slot>(b"\xa1\x64slot\x01").map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::MissingField, field(1)))
    );
}

#[test]
fn a_missing_optional_choice_is_none() {
    assert_eq!(
        decode::<Headers>(b"\xa0"),
        Ok(Headers {
            alg: None,
            iv: None,
            kid: None,
        })
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(length_first)]
struct SortedSlot {
    slot: u8,
    #[cbor(flatten)]
    state: State,
}

#[test]
fn a_length_first_parent_sorts_each_variants_key_among_its_own() {
    let sorted = SortedSlot {
        slot: 1,
        state: State::Rc(3),
    };
    golden(&sorted, b"\xa2\x62rc\x03\x64slot\x01");
    assert_eq!(decode_strict::<SortedSlot>(&encode(&sorted)), Ok(sorted));
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(deterministic)]
struct BytewiseSlot {
    slot: u8,
    #[cbor(flatten)]
    state: State,
}

#[test]
fn a_bytewise_parent_sorts_each_variants_key_among_its_own() {
    let sorted = BytewiseSlot {
        slot: 1,
        state: State::Size(3),
    };
    golden(&sorted, b"\xa2\x64size\x03\x64slot\x01");
    assert_eq!(decode_strict::<BytewiseSlot>(&encode(&sorted)), Ok(sorted));
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Open {
    slot: u8,
    #[cbor(flatten)]
    state: State,
    #[cbor(other)]
    unknown: Skipped,
}

#[test]
fn an_unknown_entry_beside_a_choice_goes_to_other() {
    assert_eq!(
        decode::<Open>(b"\xa3\x64slot\x01\x61x\x00\x62rc\x03")
            .map(|open| (open.state, open.unknown.count())),
        Ok((State::Rc(3), 1))
    );
}

#[test]
fn an_unknown_container_beside_a_choice_is_skipped() {
    assert_eq!(
        decode::<Slot>(b"\xa3\x64slot\x01\x61x\xa1\x61y\x82\x01\x02\x62rc\x03"),
        Ok(Slot {
            slot: 1,
            state: State::Rc(3),
        })
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
enum Lone {
    Only(u8),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct BesideUntagged {
    lone: Lone,
    #[cbor(flatten)]
    state: State,
}

#[test]
fn a_single_variant_untagged_field_beside_a_choice_is_no_choice() {
    golden(
        &BesideUntagged {
            lone: Lone::Only(4),
            state: State::Size(5),
        },
        b"\xa2\x64lone\x04\x64size\x05",
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(max_encoded_len)]
enum Bounded {
    #[serde(rename = "size")]
    Size(i64),
    #[serde(rename = "rc")]
    Rc(i64),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(max_encoded_len)]
struct BoundedSlot {
    slot: u8,
    #[cbor(flatten)]
    state: Bounded,
}

#[test]
fn a_parent_bounds_its_choice_by_its_largest_variant_not_their_sum() {
    use cbor_static::MaxEncodedLen;

    let head = 1;
    let slot = 5 + 2;
    let size = 5 + 9;
    assert_eq!(BoundedSlot::MAX_ENCODED_LEN, head + slot + size);
}

#[test]
fn a_choice_decodes_in_chunks_and_streams_as_its_payload_does() {
    golden(
        &Slot {
            slot: 2,
            state: State::Size(70_000),
        },
        b"\xa2\x64slot\x02\x64size\x1a\x00\x01\x11\x70",
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Strict {
    slot: u8,
    #[cbor(flatten)]
    state: Option<State>,
}

#[test]
fn a_denying_parent_takes_its_choices_keys_as_known() {
    assert_eq!(
        decode::<Strict>(b"\xa2\x64slot\x01\x62rc\x00"),
        Ok(Strict {
            slot: 1,
            state: Some(State::Rc(0)),
        })
    );
}

#[test]
fn a_denying_parent_refuses_a_key_no_variant_has() {
    assert_eq!(
        decode::<Strict>(b"\xa2\x64slot\x01\x62rx\x00"),
        Err(ErrorKind::UnknownField)
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
enum Shape {
    #[serde(rename = "point")]
    Point { x: i8, y: i8 },
    #[serde(rename = "radius")]
    Radius(u8),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Drawn {
    #[cbor(flatten)]
    shape: Shape,
}

#[test]
fn a_struct_variants_payload_is_its_entrys_value() {
    golden(
        &Drawn {
            shape: Shape::Point { x: 1, y: -1 },
        },
        b"\xa1\x65point\xa2\x61x\x01\x61y\x20",
    );
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Outer {
    #[cbor(key = 9)]
    tag: u8,
    #[cbor(flatten)]
    slot: Slot,
}

#[test]
fn a_choice_flattened_twice_round_trips() {
    golden(
        &Outer {
            tag: 0,
            slot: Slot {
                slot: 1,
                state: State::Size(2),
            },
        },
        b"\xa3\x09\x00\x64slot\x01\x64size\x02",
    );
}

#[test]
fn a_choice_flattened_twice_refuses_both_of_its_keys() {
    assert_eq!(
        decode::<Outer>(b"\xa4\x09\x00\x64slot\x01\x64size\x00\x62rc\x00"),
        Err(ErrorKind::DuplicateKey)
    );
}

#[test]
fn a_choice_flattened_twice_is_missing_without_its_keys() {
    assert_eq!(
        decode::<Outer>(b"\xa2\x09\x00\x64slot\x01"),
        Err(ErrorKind::MissingField)
    );
}

#[cfg(feature = "alloc")]
mod heap {
    use core::mem::MaybeUninit;

    use cbor_static::Cbor;

    #[derive(Cbor, Debug, PartialEq)]
    enum Owner {
        #[serde(rename = "name")]
        Name(String),
        #[serde(rename = "tags")]
        Tags(Vec<String>),
    }

    #[derive(Cbor, Debug, PartialEq)]
    struct Holder {
        id: u8,
        #[cbor(flatten)]
        owner: Option<Owner>,
    }

    #[allow(unsafe_code)]
    #[test]
    fn a_heap_variant_round_trips_and_drops_once() {
        use super::common::golden_released;

        golden_released(
            &Holder {
                id: 1,
                owner: Some(Owner::Tags(vec!["a".into()])),
            },
            b"\xa2\x62id\x01\x64tags\x81\x61a",
            |slot: &mut MaybeUninit<Holder>| unsafe { slot.assume_init_drop() },
        );
    }

    #[test]
    fn a_heap_variant_cut_mid_payload_drops_what_it_decoded() {
        use cbor_static::{Decoder, Fed};

        let mut slot = MaybeUninit::<Holder>::uninit();
        assert_eq!(
            Decoder::new(&mut slot)
                .feed(b"\xa2\x62id\x01\x64tags\x82\x61a\x61")
                .map_err(|e| e.kind),
            Ok(Fed::NeedInput)
        );
    }

    #[test]
    fn a_second_variant_after_a_heap_one_drops_the_first_once() {
        use cbor_static::{ErrorKind, from_slice};

        assert_eq!(
            from_slice::<Holder>(b"\xa3\x62id\x01\x64name\x61n\x64tags\x80").map_err(|e| e.kind),
            Err(ErrorKind::DuplicateKey)
        );
    }
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[repr(C)]
struct Marked {
    marker: (),
    #[cbor(flatten)]
    state: State,
}

#[test]
fn a_zero_sized_field_beside_a_choice_is_still_required() {
    assert_eq!(
        (
            core::mem::offset_of!(Marked, marker),
            core::mem::offset_of!(Marked, state)
        ),
        (0, 0)
    );
    assert_eq!(
        decode::<Marked>(b"\xa1\x64size\x05"),
        Err(ErrorKind::MissingField)
    );
}
