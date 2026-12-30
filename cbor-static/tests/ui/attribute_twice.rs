#[derive(cbor_static::Cbor)]
struct InTwoLists {
    #[cbor(key = 1)]
    #[cbor(key = 2)]
    a: u8,
}

#[derive(cbor_static::Cbor)]
struct InOneList {
    #[serde(rename = "a", rename = "b")]
    a: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(deny_unknown_fields, deny_unknown_fields)]
struct Alike {
    a: u8,
}

#[derive(cbor_static::Cbor)]
enum OnAVariant {
    #[cbor(cbor_tag = 1)]
    #[cbor(cbor_tag = 2)]
    A(u8),
}

fn main() {}
