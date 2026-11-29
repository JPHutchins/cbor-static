#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Skipping {
    a: u8,
    #[serde(skip)]
    cached: u8,
}

fn main() {}
