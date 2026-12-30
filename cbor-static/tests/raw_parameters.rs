#![forbid(unsafe_code)]
//! A type parameter inside a view that borrows for the item's lifetime: the view takes any type that
//! decodes from the input, so the derive bounds the parameter as it bounds every other.

mod common;

use cbor_static::{ArrayRef, Cbor, Decode, ErrorKind, TooDeep, from_slice};
use common::encode;
use rstest::rstest;

#[derive(Cbor)]
#[cbor(array)]
struct Node<'a, Inner> {
    value: u32,
    children: ArrayRef<'a, Inner>,
}

type Two<'a> = Node<'a, Node<'a, TooDeep>>;

fn not_static(input: &[u8]) -> Vec<u8> {
    input.to_vec()
}

#[test]
fn a_parameter_only_in_an_array_view() {
    let node: Node<u8> = from_slice(b"\x82\x01\x82\x02\x03").expect("decodes");
    assert!(node.children.iter().eq([2, 3]));
    assert_eq!(encode(&node), b"\x82\x01\x82\x02\x03");
}

#[test]
fn a_parameter_that_borrows_the_input() {
    assert!(
        from_slice::<Node<&str>>(&not_static(b"\x82\x01\x81\x61a"))
            .expect("decodes")
            .children
            .iter()
            .eq(["a"])
    );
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
fn the_place_of_an_item_too_deep_is_the_outermost_views() {
    use common::lean::field;

    #[derive(Cbor)]
    #[cbor(array)]
    struct Forest<'a, Tree> {
        name: u8,
        age: u8,
        trees: ArrayRef<'a, Tree>,
    }

    assert_eq!(
        from_slice::<Forest<Two>>(b"\x83\x01\x02\x81\x82\x01\x81\x82\x02\x81\x82\x03\x80")
            .map(|_| ())
            .map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::LimitExceeded, field(2)))
    );
}

/// Each view but the innermost is an indefinite-length array, and its struct still owes `value`.
#[rstest]
#[case::as_the_input_walk_allows(10, Ok(()))]
#[case::deeper_than_the_input_walk_allows(11, Err(ErrorKind::LimitExceeded))]
fn a_type_sixteen_deep_through_views(
    #[case] depth: usize,
    #[case] expected: Result<(), ErrorKind>,
) {
    #[derive(Cbor)]
    #[cbor(array)]
    struct Headed<'a, Inner> {
        children: ArrayRef<'a, Inner>,
        value: u8,
    }

    type By2<'a, T> = Headed<'a, Headed<'a, T>>;
    type By4<'a, T> = By2<'a, By2<'a, T>>;
    type By8<'a, T> = By4<'a, By4<'a, T>>;

    assert_eq!(
        from_slice::<By8<By8<TooDeep>>>(
            &[
                b"\x82\x9f".repeat(depth - 1),
                b"\x82\x80\x01".to_vec(),
                b"\xff\x01".repeat(depth - 1),
            ]
            .concat()
        )
        .map(|_| ())
        .map_err(|e| e.kind),
        expected
    );
}

#[test]
fn a_parameter_that_decodes_only_from_static_input() {
    assert!(
        from_slice::<Node<&'static str>>(b"\x82\x01\x81\x61a")
            .expect("decodes")
            .children
            .iter()
            .eq(["a"])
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
    use cbor_static::MapRef;

    #[derive(Cbor)]
    struct Index<'a, K, V>(MapRef<'a, K, V>);

    assert!(
        from_slice::<Index<u8, &str>>(b"\xa1\x01\x61a")
            .expect("decodes")
            .0
            .iter()
            .eq([(1, "a")])
    );
}

#[test]
fn a_parameter_of_a_verbatim() {
    use cbor_static::Verbatim;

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

    assert!(
        from_slice::<Aliased<u8>>(b"\x81\x01")
            .expect("decodes")
            .0
            .iter()
            .eq([1])
    );
}

#[test]
fn a_parameter_of_another_struct_that_holds_the_view() {
    #[derive(Cbor)]
    struct Outer<'a, T>(Node<'a, T>);

    assert!(
        from_slice::<Outer<u8>>(b"\x82\x01\x81\x02")
            .expect("decodes")
            .0
            .children
            .iter()
            .eq([2])
    );
}

#[test]
fn a_parameter_of_a_view_in_an_enum_told_apart_by_keys() {
    #[derive(Cbor)]
    struct Listed<'a, T> {
        items: ArrayRef<'a, T>,
    }

    #[derive(Cbor)]
    struct Single {
        item: u8,
    }

    #[derive(Cbor)]
    #[serde(untagged)]
    #[cbor(by_keys)]
    enum Either<'a, T> {
        Listed(Listed<'a, T>),
        Single(Single),
    }

    let either: Either<u8> = from_slice(b"\xa1\x65items\x82\x02\x03").expect("decodes");
    assert!(matches!(&either, Either::Listed(listed) if listed.items.iter().eq([2, 3])));
    assert_eq!(encode(&either), b"\xa1\x65items\x82\x02\x03");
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

    assert!(
        shortened::<&str>(&not_static(b"\x82\x01\x81\x61a"))
            .children
            .iter()
            .eq(["a"])
    );
}
