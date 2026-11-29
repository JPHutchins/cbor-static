#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
#[serde(deny_unknown_fields)]
struct Denying {
    a: u8,
}

fn main() {}
