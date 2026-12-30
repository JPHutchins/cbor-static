#![forbid(unsafe_code)]
//! `#[serde]` names and tags that `#[cbor]` leaves nothing to name: a type is coded as its twin
//! without them, and serde's own derives still use them.

mod common;

use common::{golden, golden_contiguous};

/// `$value` is `$bytes` in each of two types: the one that `#[serde]` renames, and its twin.
macro_rules! twins {
    ($name:ident, $check:path, $value:expr, $bytes:expr, $renamed:item, $twin:item) => {
        mod $name {
            twins!(@ renamed, $check, $value, $bytes, $renamed);
            twins!(@ twin, $check, $value, $bytes, $twin);
        }
    };
    (@ $test:ident, $check:path, $value:expr, $bytes:expr, $item:item) => {
        #[test]
        fn $test() {
            #[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
            $item

            $check(&$value, $bytes);
        }
    };
}

/// A label for `keys`.
enum Label {
    KeyOps = 4,
}

/// `value` is `bytes` as consecutive items.
fn golden_sequence<T>(value: &T, bytes: &[u8])
where
    T: cbor_static::SequenceEncode
        + for<'de> cbor_static::SequenceDecode<'de>
        + PartialEq
        + core::fmt::Debug,
{
    use cbor_static::{from_sequence, to_sequence};

    let mut out = [0; 8];
    assert_eq!(
        to_sequence(value, &mut out).map(|len| &out[..len]),
        Ok(bytes)
    );
    assert_eq!(from_sequence::<T>(bytes).as_ref(), Ok(value));
}

twins!(
    key,
    crate::golden,
    T { key_ops: 1 },
    b"\xa1\x01\x01",
    struct T {
        #[cbor(key = 1)]
        #[serde(rename = "keyOps")]
        key_ops: u8,
    },
    struct T {
        #[cbor(key = 1)]
        key_ops: u8,
    }
);

twins!(
    keys_field,
    crate::golden,
    T { key_ops: 1 },
    b"\xa1\x04\x01",
    #[cbor(keys = crate::Label)]
    struct T {
        #[serde(rename = "ops")]
        key_ops: u8,
    },
    #[cbor(keys = crate::Label)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    keys_case,
    crate::golden,
    T { key_ops: 1 },
    b"\xa1\x04\x01",
    #[cbor(keys = crate::Label)]
    #[serde(rename_all = "camelCase")]
    struct T {
        key_ops: u8,
    },
    #[cbor(keys = crate::Label)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    array_field,
    crate::golden,
    T { key_ops: 1 },
    b"\x81\x01",
    #[cbor(array)]
    struct T {
        #[serde(rename = "ops")]
        key_ops: u8,
    },
    #[cbor(array)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    array_case,
    crate::golden,
    T { key_ops: 1 },
    b"\x81\x01",
    #[cbor(array)]
    #[serde(rename_all = "camelCase")]
    struct T {
        key_ops: u8,
    },
    #[cbor(array)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    sequence_field,
    crate::golden_sequence,
    T { key_ops: 1 },
    b"\x01",
    #[cbor(sequence)]
    struct T {
        #[serde(rename = "ops")]
        key_ops: u8,
    },
    #[cbor(sequence)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    sequence_case,
    crate::golden_sequence,
    T { key_ops: 1 },
    b"\x01",
    #[cbor(sequence)]
    #[serde(rename_all = "camelCase")]
    struct T {
        key_ops: u8,
    },
    #[cbor(sequence)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    array_skipped_field,
    crate::golden,
    T { a: 1, b: 0 },
    b"\x81\x01",
    #[cbor(array)]
    struct T {
        a: u8,
        #[cbor(skip)]
        #[serde(rename = "c")]
        b: u8,
    },
    #[cbor(array)]
    struct T {
        a: u8,
        #[cbor(skip)]
        b: u8,
    }
);

twins!(
    index_tag,
    crate::golden,
    T::Two { x: 1 },
    b"\x82\x01\xa1\x61x\x01",
    #[cbor(index)]
    #[serde(tag = "t")]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(index)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    cbor_tag_tag,
    crate::golden,
    T::Two { x: 1 },
    b"\xc2\xa1\x61x\x01",
    #[serde(tag = "t")]
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    },
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    }
);

twins!(
    untagged_tag,
    crate::golden,
    T::Two { x: 1 },
    b"\xa1\x61x\x01",
    #[cbor(untagged)]
    #[serde(tag = "t")]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(untagged)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    index_content,
    crate::golden,
    T::Two { x: 1 },
    b"\x82\x01\xa1\x61x\x01",
    #[cbor(index)]
    #[serde(tag = "t", content = "c")]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(index)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    cbor_tag_content,
    crate::golden,
    T::Two { x: 1 },
    b"\xc2\xa1\x61x\x01",
    #[serde(tag = "t", content = "c")]
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    },
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    }
);

twins!(
    untagged_content,
    crate::golden,
    T::Two { x: 1 },
    b"\xa1\x61x\x01",
    #[cbor(untagged)]
    #[serde(tag = "t", content = "c")]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(untagged)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    index_untagged,
    crate::golden,
    T::Two { x: 1 },
    b"\x82\x01\xa1\x61x\x01",
    #[cbor(index)]
    #[serde(untagged)]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(index)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    cbor_tag_untagged,
    crate::golden,
    T::Two { x: 1 },
    b"\xc2\xa1\x61x\x01",
    #[serde(untagged)]
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    },
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    }
);

twins!(
    index_case,
    crate::golden,
    T::Two { x: 1 },
    b"\x82\x01\xa1\x61x\x01",
    #[cbor(index)]
    #[serde(rename_all = "camelCase")]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(index)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    cbor_tag_case,
    crate::golden,
    T::Two { x: 1 },
    b"\xc2\xa1\x61x\x01",
    #[serde(rename_all = "camelCase")]
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    },
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    }
);

twins!(
    untagged_case,
    crate::golden,
    T::Two { x: 1 },
    b"\xa1\x61x\x01",
    #[cbor(untagged)]
    #[serde(rename_all = "camelCase")]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(untagged)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    index_variant,
    crate::golden,
    T::Two { x: 1 },
    b"\x82\x01\xa1\x61x\x01",
    #[cbor(index)]
    enum T {
        One(u8),
        #[serde(rename = "2")]
        Two {
            x: u8,
        },
    },
    #[cbor(index)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    untagged_variant,
    crate::golden,
    T::Two { x: 1 },
    b"\xa1\x61x\x01",
    #[cbor(untagged)]
    enum T {
        One(u8),
        #[serde(rename = "2")]
        Two {
            x: u8,
        },
    },
    #[cbor(untagged)]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    cbor_tag_variant,
    crate::golden,
    T::Two { x: 1 },
    b"\xc2\xa1\x61x\x01",
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        #[serde(rename = "2")]
        Two { x: u8 },
    },
    enum T {
        #[cbor(cbor_tag = 1)]
        One(u8),
        #[cbor(cbor_tag = 2)]
        Two { x: u8 },
    }
);

twins!(
    tag_untagged,
    crate::golden_contiguous,
    T::Two { x: 1 },
    b"\xa2\x61t\x63Two\x61x\x01",
    #[cbor(tag = "t")]
    #[serde(untagged)]
    enum T {
        Two { x: u8 },
    },
    #[cbor(tag = "t")]
    enum T {
        Two { x: u8 },
    }
);

twins!(
    content_untagged,
    crate::golden_contiguous,
    T::One(1),
    b"\xa2\x61t\x63One\x61c\x01",
    #[cbor(tag = "t", content = "c")]
    #[serde(untagged)]
    enum T {
        One(u8),
        Two { x: u8 },
    },
    #[cbor(tag = "t", content = "c")]
    enum T {
        One(u8),
        Two { x: u8 },
    }
);

twins!(
    skip,
    crate::golden,
    T { a: 1, b: 0 },
    b"\xa1\x61a\x01",
    struct T {
        a: u8,
        #[cbor(skip)]
        #[serde(rename = "c")]
        b: u8,
    },
    struct T {
        a: u8,
        #[cbor(skip)]
        b: u8,
    }
);

twins!(
    flatten,
    crate::golden,
    T {
        a: 1,
        b: crate::Inner { x: 2 }
    },
    b"\xa2\x61a\x01\x61x\x02",
    struct T {
        a: u8,
        #[cbor(flatten)]
        #[serde(rename = "c")]
        b: crate::Inner,
    },
    struct T {
        a: u8,
        #[cbor(flatten)]
        b: crate::Inner,
    }
);

twins!(
    other,
    crate::golden,
    T {
        a: 1,
        b: cbor_static::Skipped::default()
    },
    b"\xa1\x61a\x01",
    struct T {
        a: u8,
        #[cbor(other)]
        #[serde(rename = "c")]
        b: cbor_static::Skipped,
    },
    struct T {
        a: u8,
        #[cbor(other)]
        b: cbor_static::Skipped,
    }
);

twins!(
    array_variant_field,
    crate::golden,
    T::Row { key_ops: 1 },
    b"\xa1\x63Row\x81\x01",
    enum T {
        #[cbor(array)]
        Row {
            #[serde(rename = "ops")]
            key_ops: u8,
        },
    },
    enum T {
        #[cbor(array)]
        Row { key_ops: u8 },
    }
);

twins!(
    array_variant_case,
    crate::golden,
    T::Row { key_ops: 1 },
    b"\xa1\x63Row\x81\x01",
    enum T {
        #[cbor(array)]
        #[serde(rename_all = "camelCase")]
        Row { key_ops: u8 },
    },
    enum T {
        #[cbor(array)]
        Row { key_ops: u8 },
    }
);

twins!(
    transparent_case,
    crate::golden,
    T { key_ops: 1 },
    b"\x01",
    #[cbor(transparent)]
    #[serde(rename_all = "camelCase")]
    struct T {
        key_ops: u8,
    },
    #[cbor(transparent)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    transparent_tuple_case,
    crate::golden,
    T(1),
    b"\x01",
    #[cbor(transparent)]
    #[serde(rename_all = "camelCase")]
    struct T(u8);,
    #[cbor(transparent)]
    struct T(u8);
);

twins!(
    transparent_field,
    crate::golden,
    T { key_ops: 1 },
    b"\x01",
    #[cbor(transparent)]
    struct T {
        #[serde(rename = "keyOps")]
        key_ops: u8,
    },
    #[cbor(transparent)]
    struct T {
        key_ops: u8,
    }
);

twins!(
    transparent_tuple_field,
    crate::golden,
    T(1),
    b"\x01",
    #[cbor(transparent)]
    struct T(#[serde(rename = "k")] u8);,
    #[cbor(transparent)]
    struct T(u8);
);

#[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
struct Inner {
    x: u8,
}

mod denying {
    use cbor_static::Cbor;

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(array)]
    struct Row {
        a: u8,
    }

    macro_rules! denying {
        ($name:ident, $refused:ident, $(#[$form:meta])* { $($field:tt)* }) => {
            mod $name {
                use cbor_static::Cbor;

                #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
                $(#[$form])*
                #[serde(deny_unknown_fields)]
                struct Denying { $($field)* }

                super::$refused!(Denying);
            }
        };
    }

    macro_rules! array {
        ($ty:ty) => {
            #[test]
            fn takes_its_own_elements() {
                assert!(cbor_static::from_slice::<$ty>(b"\x81\x01").is_ok());
            }

            #[rstest::rstest]
            #[case::definite(b"\x82\x01\x02")]
            #[case::indefinite(b"\x9f\x01\x02\xff")]
            fn refuses_an_element_too_many(#[case] bytes: &[u8]) {
                use crate::common::{chunked_decode, decode};

                assert!(cbor_static::from_slice::<$ty>(bytes).is_err());
                assert!(decode::<$ty>(bytes).is_err());
                assert!(chunked_decode::<$ty>(bytes, 1).is_err());
            }
        };
    }

    macro_rules! sequence {
        ($ty:ty) => {
            #[test]
            fn takes_its_own_items() {
                assert!(cbor_static::from_sequence::<$ty>(b"\x01").is_ok());
            }

            #[test]
            fn refuses_an_item_too_many() {
                use core::mem::MaybeUninit;

                use cbor_static::{
                    ErrorKind, Wrapped, decode_sequence_strict_into, from_sequence, from_slice,
                };

                assert_eq!(
                    from_sequence::<$ty>(b"\x01\x02").map_err(|error| error.kind),
                    Err(ErrorKind::TrailingInput)
                );
                assert_eq!(
                    decode_sequence_strict_into::<$ty>(b"\x01\x02", &mut MaybeUninit::uninit())
                        .map_err(|error| error.kind),
                    Err(ErrorKind::TrailingInput)
                );
                assert!(from_slice::<Wrapped<$ty>>(b"\x42\x01\x02").is_err());
            }
        };
    }

    use {array, sequence};

    denying!(plain, array, #[cbor(array)] { a: u8 });
    denying!(skipping, array, #[cbor(array)] { a: u8, #[serde(skip)] b: u8 });
    denying!(defaulting, array, #[cbor(array)] { #[serde(default)] a: u8 });
    denying!(nullable, array, #[cbor(array)] { a: Option<u8> });
    denying!(
        counted, array,
        #[cbor(array)] { #[serde(skip_serializing_if = "Option::is_none")] a: Option<u8> }
    );
    denying!(checked, array, #[cbor(array)] { #[cbor(range = 0..=9)] a: u8 });
    denying!(splicing, array, #[cbor(array)] { #[serde(flatten)] a: super::Row });
    denying!(streaming, array, #[cbor(array, streaming)] { a: u8 });
    denying!(items, sequence, #[cbor(sequence)] { a: u8 });
    denying!(
        headed, sequence,
        #[cbor(sequence)] { #[serde(skip_serializing_if = "Option::is_none")] a: Option<u8> }
    );
}

/// `#[serde]`'s names and tags that `#[cbor]` leaves room for are used.
mod beside_cbor {
    use cbor_static::Cbor;

    use crate::common::{golden, golden_contiguous};

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    enum Shape {
        #[cbor(array)]
        #[serde(rename = "row")]
        Row { x: u8 },
    }

    #[test]
    fn an_array_variants_name() {
        golden(&Shape::Row { x: 1 }, b"\xa1\x63row\x81\x01");
    }

    #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
    #[cbor(tag = "t")]
    #[serde(content = "c", rename_all = "camelCase")]
    enum Event {
        Moved(u8),
    }

    #[test]
    fn a_tags_content_and_case() {
        golden_contiguous(&Event::Moved(1), b"\xa2\x61t\x65moved\x61c\x01");
    }
}

/// `#[serde]`'s names are serde's still, in a type that derives both.
#[cfg(all(feature = "serde", feature = "alloc"))]
mod beside_serdes_derive {
    use core::fmt::Debug;

    use cbor_static::{Cbor, Decode, Encode, serde};
    use rstest::rstest;

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    struct Reading {
        #[serde(rename = "sensorId")]
        #[cbor(key = 1)]
        sensor_id: u8,
    }

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    #[serde(rename_all = "camelCase")]
    #[cbor(array)]
    struct Row {
        sensor_id: u8,
    }

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    #[serde(tag = "t", rename_all = "camelCase")]
    #[cbor(index)]
    enum Command {
        Set {
            x: u8,
        },
        #[serde(rename = "off")]
        Stop,
    }

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
    #[cbor(index)]
    enum Mode {
        VeryFast,
    }

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    struct Renamed {
        #[serde(rename(serialize = "sensorId", deserialize = "sensorId"))]
        #[cbor(key = 1)]
        sensor_id: u8,
    }

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    struct Aliased {
        #[serde(alias = "old", alias = "older")]
        #[cbor(key = 1)]
        id: u8,
    }

    #[derive(::serde::Serialize, ::serde::Deserialize, Cbor, Debug, PartialEq)]
    struct Coded {
        #[serde(with = "negated")]
        #[cbor(with = plus_one)]
        a: bool,
    }

    /// serde's module for a field, which writes a `bool` as its opposite.
    mod negated {
        use serde::{Deserializer, Serializer};

        #[expect(
            clippy::trivially_copy_pass_by_ref,
            reason = "a `with` module's `serialize` takes the field by reference"
        )]
        pub fn serialize<S: Serializer>(value: &bool, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_bool(!value)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
            use serde::Deserialize as _;

            bool::deserialize(deserializer).map(|value| !value)
        }
    }

    /// This crate's module for a field, which writes a `bool` as one more than its number.
    mod plus_one {
        use cbor_static::{Error, Token, TokenWriter, Tokens};

        #[expect(
            clippy::trivially_copy_pass_by_ref,
            reason = "a `with` module's `encode` takes the field by reference"
        )]
        pub fn encode(value: &bool, writer: &mut TokenWriter<'_>) -> Result<(), Error> {
            writer
                .write(Token::Unsigned(u64::from(*value) + 1))
                .map(|_| ())
        }

        pub fn decode(tokens: &mut Tokens<'_>) -> Result<bool, Error> {
            use cbor_static::ErrorKind;

            match tokens.next() {
                Some(Ok(Token::Unsigned(1))) => Ok(false),
                Some(Ok(Token::Unsigned(2))) => Ok(true),
                Some(Err(error)) => Err(error),
                _ => Err(ErrorKind::TypeMismatch.into()),
            }
        }
    }

    #[rstest]
    #[case::rule(Mode::VeryFast, b"\x00", b"\x69VERY_FAST")]
    #[case::by_direction(
        Renamed { sensor_id: 7 }, b"\xa1\x01\x07", b"\xa1\x68sensorId\x07"
    )]
    #[case::alias(Aliased { id: 7 }, b"\xa1\x01\x07", b"\xa1\x62id\x07")]
    #[case::coding(Coded { a: true }, b"\xa1\x61a\x02", b"\xa1\x61a\xf4")]
    #[case::key(Reading { sensor_id: 7 }, b"\xa1\x01\x07", b"\xa1\x68sensorId\x07")]
    #[case::array(Row { sensor_id: 7 }, b"\x81\x07", b"\xa1\x68sensorId\x07")]
    #[case::index(Command::Set { x: 7 }, b"\x82\x00\xa1\x61x\x07", b"\xa2\x61t\x63set\x61x\x07")]
    #[case::variant(Command::Stop, b"\x01", b"\xa1\x61t\x63off")]
    fn each_layer_keeps_its_own<T>(#[case] value: T, #[case] native: &[u8], #[case] serdes: &[u8])
    where
        T: Encode
            + for<'de> Decode<'de>
            + ::serde::Serialize
            + ::serde::de::DeserializeOwned
            + Debug
            + PartialEq,
    {
        assert_eq!(cbor_static::to_vec(&value).as_deref(), Ok(native));
        assert_eq!(cbor_static::from_slice::<T>(native).as_ref(), Ok(&value));
        assert_eq!(serde::to_vec(&value).as_deref(), Ok(serdes));
        assert_eq!(serde::from_slice::<T>(serdes).as_ref(), Ok(&value));
    }

    #[rstest]
    #[case::one(b"\xa1\x63old\x07")]
    #[case::another(b"\xa1\x65older\x07")]
    fn an_alias_is_serdes_alone(#[case] bytes: &[u8]) {
        assert_eq!(serde::from_slice(bytes), Ok(Aliased { id: 7 }));
        assert!(cbor_static::from_slice::<Aliased>(bytes).is_err());
    }
}
