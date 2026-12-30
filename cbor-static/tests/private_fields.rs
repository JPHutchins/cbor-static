#![forbid(unsafe_code)]
#![deny(warnings)]
#![cfg_attr(feature = "nightly", feature(offset_of_enum))]
//! A public type whose fields are of private types codes as one whose fields' types are public.

mod common;

use cbor_static::Cbor;
use common::{decode, encode, golden, golden_contiguous};

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct Private {
    x: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct PrivateOf<T> {
    x: T,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[cbor(array)]
struct PrivateItem {
    x: u8,
    y: u8,
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
struct PrivateBytes<const N: usize> {
    x: [u8; N],
}

fn golden_sequence<T>(value: &T, bytes: &[u8])
where
    T: cbor_static::SequenceEncode
        + for<'de> cbor_static::SequenceDecode<'de>
        + PartialEq
        + core::fmt::Debug,
{
    let mut out = [0; 8];
    let len = cbor_static::to_sequence(value, &mut out).expect("encodes");
    assert_eq!(&out[..len], bytes);
    assert_eq!(cbor_static::from_sequence::<T>(bytes).as_ref(), Ok(value));
}

#[test]
fn a_struct_that_derives_encode_alone() {
    use cbor_static::Encode;

    #[derive(Encode)]
    pub struct Public {
        inner: Private,
    }

    assert_eq!(
        encode(&Public {
            inner: Private { x: 7 }
        }),
        b"\xa1\x65inner\xa1\x61x\x07"
    );
}

#[test]
fn a_struct_that_derives_decode_alone() {
    use cbor_static::Decode;

    #[derive(Decode, Debug, PartialEq, Clone, Copy)]
    pub struct Public {
        inner: Private,
    }

    assert_eq!(
        decode(b"\xa1\x65inner\xa1\x61x\x07"),
        Ok(Public {
            inner: Private { x: 7 }
        })
    );
}

#[test]
fn a_struct() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public {
        inner: Private,
    }

    golden(
        &Public {
            inner: Private { x: 7 },
        },
        b"\xa1\x65inner\xa1\x61x\x07",
    );
}

#[test]
fn a_struct_with_an_option() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public {
        inner: Option<Private>,
    }

    golden(
        &Public {
            inner: Some(Private { x: 7 }),
        },
        b"\xa1\x65inner\xa1\x61x\x07",
    );
}

#[test]
fn a_generic_struct_with_a_private_type_beside_its_parameter() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<T> {
        inner: Private,
        t: T,
    }

    golden(
        &Public {
            inner: Private { x: 7 },
            t: 1u8,
        },
        b"\xa2\x65inner\xa1\x61x\x07\x61t\x01",
    );
}

#[test]
fn a_generic_struct_with_its_parameter_in_a_private_type() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<T> {
        inner: PrivateOf<T>,
    }

    golden(
        &Public {
            inner: PrivateOf { x: 7u8 },
        },
        b"\xa1\x65inner\xa1\x61x\x07",
    );
}

#[test]
fn a_generic_struct_with_bounds() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<T: Copy>
    where
        T: PartialEq,
    {
        inner: PrivateOf<T>,
    }

    golden(
        &Public {
            inner: PrivateOf { x: 7u8 },
        },
        b"\xa1\x65inner\xa1\x61x\x07",
    );
}

#[test]
fn a_generic_struct_with_a_default() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<T = u8> {
        inner: PrivateOf<T>,
    }

    golden::<Public>(
        &Public {
            inner: PrivateOf { x: 7 },
        },
        b"\xa1\x65inner\xa1\x61x\x07",
    );
}

#[test]
fn a_struct_with_a_const_parameter() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<const N: usize> {
        inner: PrivateBytes<N>,
    }

    golden(
        &Public {
            inner: PrivateBytes { x: [1, 2] },
        },
        b"\xa1\x65inner\xa1\x61x\x82\x01\x02",
    );
}

#[test]
fn a_generic_struct_with_a_lifetime() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<'a, T> {
        inner: PrivateOf<&'a str>,
        t: PrivateOf<T>,
    }

    let bytes = b"\xa2\x65inner\xa1\x61x\x61a\x61t\xa1\x61x\x07";
    let made = Public {
        inner: PrivateOf { x: "a" },
        t: PrivateOf { x: 7u8 },
    };
    assert_eq!(encode(&made), bytes);
    assert_eq!(decode(bytes), Ok(made));
}

#[test]
fn an_array_struct() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[cbor(array)]
    pub struct Public {
        inner: Private,
        y: u8,
    }

    golden(
        &Public {
            inner: Private { x: 7 },
            y: 1,
        },
        b"\x82\xa1\x61x\x07\x01",
    );
}

#[test]
fn a_sequence_struct() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[cbor(sequence)]
    pub struct Public {
        inner: Private,
        y: u8,
    }

    golden_contiguous(
        &cbor_static::Wrapped(Public {
            inner: Private { x: 7 },
            y: 1,
        }),
        b"\x45\xa1\x61x\x07\x01",
    );
}

#[test]
fn a_sequence_struct_that_flattens_a_struct() {
    #[derive(Cbor, Debug, PartialEq)]
    #[cbor(sequence)]
    pub struct Public {
        #[cbor(flatten)]
        item: PrivateItem,
        z: u8,
    }

    golden_sequence(
        &Public {
            item: PrivateItem { x: 1, y: 2 },
            z: 3,
        },
        b"\x01\x02\x03",
    );
}

#[cfg(feature = "alloc")]
#[test]
fn a_sequence_struct_that_flattens_a_vec() {
    #[derive(Cbor, Debug, PartialEq)]
    #[cbor(sequence)]
    pub struct Public {
        id: u8,
        #[cbor(flatten)]
        items: Vec<PrivateItem>,
    }

    golden_sequence(
        &Public {
            id: 1,
            items: vec![PrivateItem { x: 2, y: 3 }, PrivateItem { x: 4, y: 5 }],
        },
        b"\x01\x02\x03\x04\x05",
    );
}

#[cfg(feature = "heapless")]
#[test]
fn a_sequence_struct_that_flattens_a_heapless_vec() {
    #[derive(Cbor, Debug, PartialEq)]
    #[cbor(sequence)]
    pub struct Public {
        id: u8,
        #[cbor(flatten)]
        items: heapless::Vec<PrivateItem, 2>,
    }

    golden_sequence(
        &Public {
            id: 1,
            items: heapless::Vec::from_array([
                PrivateItem { x: 2, y: 3 },
                PrivateItem { x: 4, y: 5 },
            ]),
        },
        b"\x01\x02\x03\x04\x05",
    );
}

#[test]
fn a_newtype() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public(Private);

    golden(&Public(Private { x: 7 }), b"\xa1\x61x\x07");
}

#[test]
fn a_generic_newtype() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    pub struct Public<T>(PrivateOf<T>);

    golden(&Public(PrivateOf { x: 7u8 }), b"\xa1\x61x\x07");
}

#[test]
fn an_enum_with_a_struct_variant() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[allow(private_interfaces)]
    pub enum Public {
        A { inner: Private },
    }

    golden(
        &Public::A {
            inner: Private { x: 7 },
        },
        b"\xa1\x61A\xa1\x65inner\xa1\x61x\x07",
    );
}

#[test]
fn an_enum_with_a_tuple_variant() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private, u8),
    }

    golden(
        &Public::A(Private { x: 7 }, 1),
        b"\xa1\x61A\x82\xa1\x61x\x07\x01",
    );
}

#[test]
fn a_repr_u8_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[repr(u8)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden(&Public::A(Private { x: 7 }), b"\xa1\x61A\xa1\x61x\x07");
}

#[test]
fn a_repr_c_u8_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[repr(C, u8)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden(&Public::A(Private { x: 7 }), b"\xa1\x61A\xa1\x61x\x07");
}

#[test]
fn a_generic_repr_u8_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[repr(u8)]
    #[allow(private_interfaces)]
    pub enum Public<T> {
        A(PrivateOf<T>),
    }

    golden(&Public::A(PrivateOf { x: 7u8 }), b"\xa1\x61A\xa1\x61x\x07");
}

#[cfg(feature = "nightly")]
#[test]
fn an_enum_that_gives_its_own_offsets() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[repr(u8)]
    #[cbor(offset_of_enum)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden(&Public::A(Private { x: 7 }), b"\xa1\x61A\xa1\x61x\x07");
}

#[test]
fn an_externally_tagged_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden(&Public::A(Private { x: 7 }), b"\xa1\x61A\xa1\x61x\x07");
}

#[test]
fn an_index_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[cbor(index)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden(&Public::A(Private { x: 7 }), b"\x82\x00\xa1\x61x\x07");
}

#[test]
fn an_internally_tagged_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[serde(tag = "t")]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden_contiguous(&Public::A(Private { x: 7 }), b"\xa2\x61t\x61A\x61x\x07");
}

#[test]
fn an_adjacently_tagged_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[serde(tag = "t", content = "c")]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
    }

    golden_contiguous(
        &Public::A(Private { x: 7 }),
        b"\xa2\x61t\x61A\x61c\xa1\x61x\x07",
    );
}

#[test]
fn an_untagged_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[serde(untagged)]
    #[allow(private_interfaces)]
    pub enum Public {
        A(Private),
        B(u8),
    }

    golden(&Public::A(Private { x: 7 }), b"\xa1\x61x\x07");
}

#[test]
fn an_enum_chosen_by_its_keys() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct OfX {
        x: u8,
    }

    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct OfY {
        y: u8,
    }

    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[serde(untagged)]
    #[cbor(by_keys)]
    #[allow(private_interfaces)]
    pub enum Public {
        X(OfX),
        Y(OfY),
    }

    golden_contiguous(&Public::Y(OfY { y: 7 }), b"\xa1\x61y\x07");
}

#[test]
fn an_enum_of_cbor_tags() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[allow(private_interfaces)]
    pub enum Public {
        #[cbor(cbor_tag = 100)]
        A(Private),
    }

    golden(&Public::A(Private { x: 7 }), b"\xd8\x64\xa1\x61x\x07");
}

#[test]
fn a_generic_enum() {
    #[derive(Cbor, Debug, PartialEq, Clone, Copy)]
    #[allow(private_interfaces)]
    pub enum Public<T> {
        A(PrivateOf<T>),
    }

    golden(&Public::A(PrivateOf { x: 7u8 }), b"\xa1\x61A\xa1\x61x\x07");
}
