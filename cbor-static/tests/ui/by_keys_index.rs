#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys, index)]
enum Outcome {
    Code(u32),
    Name(u8),
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys, tag = "t")]
enum Tagged {
    Code(u32),
    Name(u8),
}

#[derive(cbor_static::Cbor)]
#[cbor(by_keys, tag = "t")]
enum NotUntagged {
    Code(u32),
    Name(u8),
}

fn main() {}
