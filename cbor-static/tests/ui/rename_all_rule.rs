#[derive(cbor_static::Cbor)]
#[serde(rename_all = "Shouty")]
struct Header {
    key_ops: u32,
}

fn main() {}
