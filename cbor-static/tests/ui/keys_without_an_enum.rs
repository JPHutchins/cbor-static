#[derive(cbor_static::Cbor)]
#[cbor(keys = Missing)]
struct Empty {}

#[derive(cbor_static::Cbor)]
struct Rest {
    #[cbor(key = 4)]
    key_ops: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Missing)]
struct Flattened {
    #[serde(flatten)]
    rest: Rest,
}

fn main() {}
