//! A type that is only encoded needs no decoder that compiles.

use cbor_static::Cbor;

#[derive(Cbor)]
struct Named {
    x: u8,
}

/// Its decoder does not compile: the two variants start with the same item.
#[derive(Cbor)]
#[serde(untagged)]
enum Ambiguous {
    Named(Named),
    Inline { y: u8 },
}

/// Nor does this one's: `count`'s head cannot say whether it is `total`.
#[derive(Cbor)]
#[cbor(sequence)]
struct Counted {
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<u8>,
    total: u8,
}

fn encoded<T: cbor_static::Encode>(value: &T) -> Vec<u8> {
    let mut out = [0; 16];
    let len = cbor_static::to_slice(value, &mut out).expect("encodes");
    out[..len].to_vec()
}

#[test]
fn an_untagged_enum_encodes_whose_decoder_does_not_compile() {
    assert_eq!(encoded(&Ambiguous::Named(Named { x: 1 })), b"\xa1\x61x\x01");
    assert_eq!(encoded(&Ambiguous::Inline { y: 2 }), b"\xa1\x61y\x02");
}

#[test]
fn a_head_decided_sequence_encodes_whose_decoder_does_not_compile() {
    let mut out = [0; 16];
    let counted = Counted {
        count: Some(1),
        total: 2,
    };
    let len = cbor_static::to_sequence(&counted, &mut out).expect("encodes");
    assert_eq!(&out[..len], b"\x01\x02");
}
