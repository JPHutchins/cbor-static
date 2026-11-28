#[derive(cbor_static::Cbor)]
struct Level {
    #[cbor(range = ..)]
    level: u8,
}

fn main() {}
