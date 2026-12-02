//! Untagged enums whose variants take sets of tag numbers: the head picks the one variant whose set
//! holds its tag, whichever variant comes first.

mod common;

use cbor_static::{Cbor, ErrorKind, Tagged};
use common::{decode, golden};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
enum Message {
    #[cbor(cbor_tag = 16)]
    Encrypt0(u8),
    #[cbor(cbor_tag = 17)]
    Mac0(u8),
    #[cbor(cbor_tag = 18)]
    Sign1(u8),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
enum Token {
    Bare(Message),
    Cwt(Tagged<61, Message>),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
enum Reversed {
    Cwt(Tagged<61, Message>),
    Bare(Message),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
enum Alone {
    Message(Message),
    Count(u32),
}

#[test]
fn a_tag_of_the_set_is_its_variant() {
    golden(&Token::Bare(Message::Mac0(7)), b"\xd1\x07");
}

#[test]
fn the_single_tag_after_a_set_is_its_variant() {
    golden(&Token::Cwt(Tagged(Message::Sign1(7))), b"\xd8\x3d\xd2\x07");
}

#[test]
fn a_set_after_the_single_tag_is_its_variant() {
    golden(&Reversed::Bare(Message::Encrypt0(7)), b"\xd0\x07");
}

#[test]
fn a_tag_in_no_set_is_a_type_mismatch() {
    assert_eq!(
        decode::<Token>(b"\xd8\x62\x07"),
        Err(ErrorKind::TypeMismatch)
    );
}

#[test]
fn a_set_beside_no_other_tag_is_its_variant() {
    golden(&Alone::Message(Message::Sign1(7)), b"\xd2\x07");
}

#[test]
fn a_set_beside_no_other_tag_leaves_other_tags_to_its_payload() {
    assert_eq!(
        decode::<Alone>(b"\xd8\x62\x07"),
        Err(ErrorKind::UnexpectedTag)
    );
}

#[test]
fn a_class_beside_a_set_is_its_variant() {
    golden(&Alone::Count(7), b"\x07");
}
