#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys, index)]
enum Outcome {
    Code(u32),
    Name(u8),
}

fn main() {}
