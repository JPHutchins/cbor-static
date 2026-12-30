#![forbid(unsafe_code)]
//! A type parameter inside a view that borrows for the item's lifetime: the view takes any type that
//! decodes from the input, so the derive bounds the parameter as it bounds every other.

mod common;

use cbor_static::{ArrayRef, Cbor, Decode, ErrorKind, MapRef, TooDeep, Verbatim, from_slice};
use common::encode;

#[derive(Cbor)]
#[cbor(array)]
struct Node<'a, Inner> {
    value: u32,
    children: ArrayRef<'a, Inner>,
}

type Two<'a> = Node<'a, Node<'a, TooDeep>>;

#[test]
fn a_parameter_only_in_an_array_view() {
    let node: Node<u8> = from_slice(b"\x82\x01\x82\x02\x03").expect("decodes");
    assert!(node.children.iter().eq([2, 3]));
    assert_eq!(encode(&node), b"\x82\x01\x82\x02\x03");
}

#[test]
fn a_parameter_that_borrows_the_input() {
    let input = b"\x82\x01\x81\x61a".to_vec();
    let node: Node<&str> = from_slice(&input).expect("decodes");
    assert!(node.children.iter().eq(["a"]));
}

#[test]
fn an_element_unlike_the_parameter_is_refused() {
    assert_eq!(
        from_slice::<Node<u8>>(b"\x82\x01\x81\x61a")
            .map(|_| ())
            .map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_type_nests_through_a_view_to_the_depth_it_allows() {
    let input = b"\x82\x01\x82\x82\x02\x80\x82\x03\x80".to_vec();
    let node: Two = from_slice(&input).expect("decodes");
    assert!(node.children.iter().map(|child| child.value).eq([2, 3]));
    assert_eq!(encode(&node), input);
}

#[test]
fn a_type_nested_deeper_through_a_view_is_limit_exceeded() {
    assert_eq!(
        from_slice::<Two>(b"\x82\x01\x81\x82\x02\x81\x82\x03\x80")
            .map(|_| ())
            .map_err(|e| e.kind),
        Err(ErrorKind::LimitExceeded)
    );
}

#[test]
fn a_parameter_also_a_field_of_its_own() {
    #[derive(Cbor)]
    #[cbor(array)]
    struct Headed<'a, T> {
        first: T,
        rest: ArrayRef<'a, T>,
    }

    let headed: Headed<u8> = from_slice(b"\x82\x01\x82\x02\x03").expect("decodes");
    assert_eq!(headed.first, 1);
    assert!(headed.rest.iter().eq([2, 3]));
}

#[test]
fn parameters_as_the_key_and_the_value_of_a_map_view() {
    #[derive(Cbor)]
    struct Index<'a, K, V>(MapRef<'a, K, V>);

    let index: Index<u8, &str> = from_slice(b"\xa1\x01\x61a").expect("decodes");
    assert!(index.0.iter().eq([(1, "a")]));
}

#[test]
fn a_parameter_of_a_verbatim() {
    #[derive(Cbor)]
    struct Kept<'a, T>(Verbatim<'a, T>);

    let kept: Kept<u8> = from_slice(b"\x18\x01").expect("decodes");
    assert_eq!(
        (kept.0.value(), kept.0.bytes()),
        (&1, b"\x18\x01".as_slice())
    );
}

#[test]
fn a_parameter_of_a_view_behind_an_alias() {
    type Children<'a, T> = ArrayRef<'a, T>;

    #[derive(Cbor)]
    struct Aliased<'a, T>(Children<'a, T>);

    let aliased: Aliased<u8> = from_slice(b"\x81\x01").expect("decodes");
    assert!(aliased.0.iter().eq([1]));
}

#[test]
fn a_parameter_of_another_struct_that_holds_the_view() {
    #[derive(Cbor)]
    struct Outer<'a, T>(Node<'a, T>);

    let outer: Outer<u8> = from_slice(b"\x82\x01\x81\x02").expect("decodes");
    assert!(outer.0.children.iter().eq([2]));
}

#[test]
fn a_generic_function_bounds_the_parameter_once() {
    fn count<'de, T: Decode<'de>>(input: &'de [u8]) -> usize {
        from_slice::<Node<'de, T>>(input).map_or(0, |node| node.children.iter().count())
    }

    assert_eq!(count::<u8>(b"\x82\x01\x82\x02\x03"), 2);
}

#[test]
fn a_view_of_a_shorter_lifetime_than_the_input() {
    fn shortened<'de: 'a, 'a, T: Decode<'de>>(input: &'de [u8]) -> Node<'a, T> {
        from_slice::<Node<'a, T>>(input).expect("decodes")
    }

    let input = b"\x82\x01\x81\x61a".to_vec();
    assert!(shortened::<&str>(&input).children.iter().eq(["a"]));
}
