#[derive(cbor_static::Cbor)]
struct Key {
    #[cbor(bytes, literal = [1, 2])]
    key: [u8; 2],
}

fn main() {}
