#[derive(cbor_static::Cbor)]
enum Never {}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Untagged {}

fn main() {}
