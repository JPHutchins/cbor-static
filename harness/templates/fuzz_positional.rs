#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Point {
    x: u32,
    y: bool,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum Index<'a> {
    Unit,
    Newtype(u32),
    Pair(u32, Option<u32>),
    Nested(Point),
    Struct { x: u32 },
    Empty(),
    #[cbor(array)]
    Span { lo: u32, hi: Option<u32> },
    Text(u8, &'a str),
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum Counted {
    Unit,
    #[cbor(array)]
    Signed {
        alg: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        kid: Option<u8>,
        sig: u8,
    },
}

#[derive(cbor_static::Cbor)]
#[repr(C, u8)]
#[cbor(index)]
pub enum Tabled {
    Unit,
    Pair(u16, u64),
    #[cbor(array)]
    Span { lo: u8, hi: Option<u32> },
}

#[derive(cbor_static::Cbor)]
pub enum External {
    Unit,
    Pair(u32, bool),
    #[cbor(array)]
    Span { lo: u32, hi: Option<u32> },
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
pub enum Untagged {
    Int(u32),
    Pair(u32, bool),
}
