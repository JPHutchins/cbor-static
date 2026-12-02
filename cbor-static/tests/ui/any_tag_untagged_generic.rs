use cbor_static::{AnyTag, Tagged};

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Stamp<T> {
    Epoch(Tagged<1, T>),
    Other(AnyTag<T>),
}

fn main() {
    let _ = cbor_static::to_slice(&Stamp::Epoch(Tagged(0u8)), &mut [0u8; 8]);
}
