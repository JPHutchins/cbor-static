#[derive(cbor_static::Cbor)]
struct Echo {
    r: u8,
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome {
    Code(u32),
    Echo(Echo),
}

fn main() {
    let _ = cbor_static::from_slice::<Outcome>(b"\xa0");
}
