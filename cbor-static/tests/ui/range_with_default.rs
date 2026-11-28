#[derive(cbor_static::Cbor)]
struct Level {
    #[cbor(default, range = 1..=5)]
    level: u8,
}

fn main() {}
