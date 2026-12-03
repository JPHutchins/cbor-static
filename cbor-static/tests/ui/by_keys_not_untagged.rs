#[derive(cbor_static::Cbor)]
#[cbor(by_keys)]
enum Outcome {
    Echo(u8),
    Failed(i64),
}

fn main() {}
