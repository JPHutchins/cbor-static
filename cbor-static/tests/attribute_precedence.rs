#![forbid(unsafe_code)]
//! `#[cbor]` overrides `#[serde]`, whichever comes first, wherever both spell an attribute.

mod common;

use core::fmt::Debug;

use cbor_static::Decode;

const fn five() -> u8 {
    5
}

#[expect(dead_code, reason = "`#[cbor]` overrides each default that names it")]
const fn six() -> u8 {
    6
}

fn reads<T: for<'de> Decode<'de> + Copy + Debug + PartialEq>(value: &T, bytes: &[u8]) {
    assert_eq!(common::decode::<T>(bytes), Ok(*value));
}

/// A test in each order of the two attributes on `$item`, that `$check`s `$value` against `$bytes`.
macro_rules! on_a_type {
    ($name:ident, #[$cbor:meta], #[$serde:meta], $item:item, $check:path, $value:expr, $bytes:expr) => {
        mod $name {
            on_a_type!(@ cbor_first, #[$cbor] #[$serde], $item, $check, $value, $bytes);
            on_a_type!(@ serde_first, #[$serde] #[$cbor], $item, $check, $value, $bytes);
        }
    };
    (@ $order:ident, #[$first:meta] #[$second:meta], $item:item, $check:path, $value:expr, $bytes:expr) => {
        #[test]
        fn $order() {
            #[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
            #[$first]
            #[$second]
            $item

            $check(&$value, $bytes);
        }
    };
}

/// [`on_a_type`]'s tests, with the attributes on the field `a` of a struct.
macro_rules! on_a_field {
    ($name:ident, #[$cbor:meta], #[$serde:meta], $ty:ty, $check:path, $value:expr, $bytes:expr) => {
        mod $name {
            on_a_field!(@ cbor_first, #[$cbor] #[$serde], $ty, $check, $value, $bytes);
            on_a_field!(@ serde_first, #[$serde] #[$cbor], $ty, $check, $value, $bytes);
        }
    };
    (@ $order:ident, #[$first:meta] #[$second:meta], $ty:ty, $check:path, $value:expr, $bytes:expr) => {
        #[test]
        fn $order() {
            #[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
            struct Held {
                #[$first]
                #[$second]
                a: $ty,
            }

            $check(&Held { a: $value }, $bytes);
        }
    };
}

on_a_type!(
    rename_all,
    #[cbor(rename_all = "camelCase")],
    #[serde(rename_all = "kebab-case")],
    struct Cased {
        key_ops: u8,
    },
    crate::common::golden,
    Cased { key_ops: 1 },
    b"\xa1\x66keyOps\x01"
);
on_a_type!(
    rename_all_of_variants,
    #[cbor(rename_all = "camelCase")],
    #[serde(rename_all = "kebab-case")],
    enum Cased {
        KeyOps(u8),
    },
    crate::common::golden,
    Cased::KeyOps(1),
    b"\xa1\x66keyOps\x01"
);
on_a_type!(
    tag,
    #[cbor(tag = "c")],
    #[serde(tag = "s")],
    enum Tagged {
        A { x: u8 },
    },
    crate::common::golden_contiguous,
    Tagged::A { x: 1 },
    b"\xa2\x61c\x61A\x61x\x01"
);
on_a_type!(
    content,
    #[cbor(tag = "t", content = "c")],
    #[serde(content = "s")],
    enum Contained {
        A(u8),
    },
    crate::common::golden_contiguous,
    Contained::A(1),
    b"\xa2\x61t\x61A\x61c\x01"
);
on_a_type!(
    agreeing,
    #[cbor(deny_unknown_fields)],
    #[serde(deny_unknown_fields)],
    struct Denying {
        a: u8,
    },
    crate::common::golden,
    Denying { a: 1 },
    b"\xa1\x61a\x01"
);
on_a_field!(
    rename,
    #[cbor(rename = "c")],
    #[serde(rename = "s")],
    u8,
    crate::common::golden,
    1,
    b"\xa1\x61c\x01"
);
on_a_field!(
    default_path,
    #[cbor(default = "crate::five")],
    #[serde(default = "crate::six")],
    u8,
    crate::reads,
    5,
    b"\xa0"
);
on_a_field!(
    default_type,
    #[cbor(default)],
    #[serde(default = "crate::six")],
    u8,
    crate::reads,
    0,
    b"\xa0"
);
on_a_field!(
    skip,
    #[cbor(skip)],
    #[serde(skip)],
    u8,
    crate::common::golden,
    0,
    b"\xa0"
);
on_a_field!(
    flatten,
    #[cbor(flatten)],
    #[serde(flatten)],
    crate::Inner,
    crate::common::golden,
    crate::Inner { x: 1 },
    b"\xa1\x61x\x01"
);
on_a_field!(
    with,
    #[cbor(with = crate::as_text)],
    #[serde(with = "serde_bytes")],
    [u8; 1],
    crate::common::golden_contiguous,
    *b"x",
    b"\xa1\x61a\x61x"
);

mod rename_on_a_variant {
    use cbor_static::Cbor;

    use super::common::golden;

    #[test]
    fn cbor_first() {
        #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
        enum Renamed {
            #[cbor(rename = "c")]
            #[serde(rename = "s")]
            A(u8),
        }

        golden(&Renamed::A(1), b"\xa1\x61c\x01");
    }

    #[test]
    fn serde_first() {
        #[derive(Cbor, Clone, Copy, Debug, PartialEq)]
        enum Renamed {
            #[serde(rename = "s")]
            #[cbor(rename = "c")]
            A(u8),
        }

        golden(&Renamed::A(1), b"\xa1\x61c\x01");
    }
}

#[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
struct Inner {
    x: u8,
}

/// One byte as a text string, which `serde_bytes` writes as a byte string.
mod as_text {
    use cbor_static::{Error, ErrorKind, Token, TokenWriter, Tokens};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "a `with` module's `encode` takes the field by reference"
    )]
    pub fn encode(byte: &[u8; 1], writer: &mut TokenWriter<'_>) -> Result<(), Error> {
        core::str::from_utf8(byte)
            .map_err(|_| ErrorKind::InvalidUtf8.into())
            .and_then(|text| writer.write(Token::Text(text)).map(|_| ()))
    }

    pub fn decode(tokens: &mut Tokens<'_>) -> Result<[u8; 1], Error> {
        match tokens.next() {
            Some(Ok(Token::Text(text))) => text
                .as_bytes()
                .try_into()
                .map_err(|_| ErrorKind::OutOfRange.into()),
            Some(Err(error)) => Err(error),
            _ => Err(ErrorKind::TypeMismatch.into()),
        }
    }
}
