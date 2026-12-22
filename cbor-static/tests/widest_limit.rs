//! `max_len = usize::MAX` refuses a head that declares more than the target can address, where the
//! same type without a `max_len` reads on. Only a target narrower than 64 bits has such heads.
#![cfg(all(feature = "alloc", not(target_pointer_width = "64")))]

use std::collections::BTreeMap;

use cbor_static::{Cbor, Error, ErrorKind, from_slice};
use rstest::rstest;

#[derive(Debug, Cbor)]
struct Sequence(#[cbor(max_len = usize::MAX)] Vec<u32>);

#[derive(Debug, Cbor)]
struct Map(#[cbor(max_len = usize::MAX)] BTreeMap<u8, u8>);

const ARRAY_PAST_32_BITS: &[u8] = b"\x9b\x00\x00\x00\x01\x00\x00\x00\x00";
const MAP_PAST_32_BITS: &[u8] = b"\xbb\x00\x00\x00\x01\x00\x00\x00\x00";

fn refusal<T: core::fmt::Debug>(decoded: Result<T, Error>) -> ErrorKind {
    decoded.unwrap_err().kind
}

#[rstest]
#[case::sequence(refusal(from_slice::<Sequence>(ARRAY_PAST_32_BITS)), ErrorKind::LimitExceeded)]
#[case::map(refusal(from_slice::<Map>(MAP_PAST_32_BITS)), ErrorKind::LimitExceeded)]
#[case::unbounded_sequence(refusal(from_slice::<Vec<u32>>(ARRAY_PAST_32_BITS)), ErrorKind::UnexpectedEnd)]
#[case::unbounded_map(refusal(from_slice::<BTreeMap<u8, u8>>(MAP_PAST_32_BITS)), ErrorKind::UnexpectedEnd)]
fn a_head_past_the_target(#[case] refused: ErrorKind, #[case] expected: ErrorKind) {
    assert_eq!(refused, expected);
}
