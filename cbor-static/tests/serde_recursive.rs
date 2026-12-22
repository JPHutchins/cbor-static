#![cfg(all(feature = "serde", feature = "alloc"))]
//! A type that holds itself through a `Box` codes through the serde layer, which bounds how deep a
//! decoding nests rather than how deep a type does.

use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Node {
    value: u8,
    next: Option<Box<Self>>,
}

/// A chain of `levels` nodes, each one map deeper than the one holding it.
fn chain(levels: u8) -> Node {
    (1..levels).fold(
        Node {
            value: 0,
            next: None,
        },
        |next, value| Node {
            value,
            next: Some(Box::new(next)),
        },
    )
}

/// The levels the serde decoder enters by default.
const DEPTH_LIMIT: u8 = 32;

#[test]
fn a_tree_as_deep_as_the_limit_round_trips() {
    let tree = chain(DEPTH_LIMIT);
    let encoded = cbor_static::serde::to_vec(&tree).expect("encodes");
    assert_eq!(cbor_static::serde::from_slice::<Node>(&encoded), Ok(tree));
}

#[test]
fn a_tree_one_level_past_the_limit_is_limit_exceeded() {
    use cbor_static::ErrorKind;

    let encoded = cbor_static::serde::to_vec(&chain(DEPTH_LIMIT + 1)).expect("encodes");
    assert_eq!(
        cbor_static::serde::from_slice::<Node>(&encoded).map_err(|e| e.kind),
        Err(ErrorKind::LimitExceeded)
    );
}
