//! `AnyTag`: a tag whose number the value records, alone and as the catch-all of an untagged enum.

mod common;

use cbor_static::__private::holds_any_tag;
use cbor_static::{AnyTag, Cbor, Encode, Tagged};
use common::golden;

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
enum Message {
    #[cbor(cbor_tag = 16)]
    Encrypt0(u8),
    #[cbor(cbor_tag = 17)]
    Mac0(u8),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
enum Token {
    Bare(Message),
    Cwt(Tagged<61, Message>),
    Other(AnyTag<u8>),
    Count(u32),
}

#[test]
fn the_largest_tag_number_is_recorded() {
    golden(
        &AnyTag::new(u64::MAX, 7u8),
        b"\xdb\xff\xff\xff\xff\xff\xff\xff\xff\x07",
    );
}

#[test]
fn a_bare_value_is_a_type_mismatch() {
    use cbor_static::ErrorKind;
    use common::decode;

    assert_eq!(decode::<AnyTag<u8>>(b"\x07"), Err(ErrorKind::TypeMismatch));
}

#[test]
fn an_absent_tag_is_null() {
    golden(&None::<AnyTag<u8>>, b"\xf6");
}

#[test]
fn a_present_tag_is_its_head_and_value() {
    golden(&Some(AnyTag::new(2, 7u8)), b"\xc2\x07");
}

#[test]
fn a_tag_of_a_set_before_the_catch_all_is_its_variant() {
    golden(&Token::Bare(Message::Mac0(7)), b"\xd1\x07");
}

#[test]
fn a_single_tag_before_the_catch_all_is_its_variant() {
    golden(&Token::Cwt(Tagged(Message::Mac0(7))), b"\xd8\x3d\xd1\x07");
}

#[test]
fn a_tag_no_earlier_variant_takes_is_the_catch_all() {
    golden(&Token::Other(AnyTag::new(98, 7)), b"\xd8\x62\x07");
}

#[test]
fn a_class_beside_the_catch_all_is_its_variant() {
    golden(&Token::Count(7), b"\x07");
}

#[test]
fn an_optional_any_tag_holds_an_any_tag() {
    assert!(holds_any_tag(<Option<AnyTag<u8>> as Encode>::ENCODE));
}

#[test]
fn an_enum_with_an_any_tag_variant_holds_an_any_tag() {
    assert!(holds_any_tag(<Token as Encode>::ENCODE));
}

#[test]
fn a_fixed_tag_holds_no_any_tag() {
    assert!(!holds_any_tag(<Tagged<1, u8> as Encode>::ENCODE));
}

#[test]
fn an_enum_of_fixed_tags_holds_no_any_tag() {
    assert!(!holds_any_tag(<Message as Encode>::ENCODE));
}
