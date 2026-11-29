#[derive(cbor_static::Cbor)]
struct Level {
    #[cbor(min_len = 1, range = 1..=5)]
    level: u8,
}

fn main() {}
