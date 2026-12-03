#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome {
    Done,
    Raw(#[cbor(bytes)] [u8; 4]),
}

fn main() {
    let _ = cbor_static::from_slice::<Outcome>(b"\xf6");
}
