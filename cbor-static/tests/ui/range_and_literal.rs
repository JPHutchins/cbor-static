#[derive(cbor_static::Cbor)]
struct Version {
    #[cbor(range = 1..=2, literal = 1)]
    version: u8,
}

fn main() {}
