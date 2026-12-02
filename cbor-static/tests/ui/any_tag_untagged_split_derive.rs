use cbor_static::{AnyTag, Tagged};

#[derive(cbor_static::Encode, cbor_static::Decode)]
#[serde(untagged)]
enum Stamp {
    Epoch(Tagged<1, u8>),
    Other(AnyTag<u8>),
}

fn main() {
    let _ = cbor_static::to_slice(&Stamp::Epoch(Tagged(0)), &mut [0u8; 8]);
}
