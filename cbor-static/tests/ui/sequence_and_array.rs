#[derive(cbor_static::Cbor)]
#[cbor(array, sequence)]
struct Both {
    a: u8,
}

fn main() {}
