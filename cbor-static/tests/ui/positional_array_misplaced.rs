#[derive(cbor_static::Cbor)]
enum OnTuple {
    #[cbor(array)]
    Move(i32, i32),
}

#[derive(cbor_static::Cbor)]
enum OnUnit {
    #[cbor(array)]
    Ping,
}

fn main() {}
