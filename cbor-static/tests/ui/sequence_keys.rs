#[derive(cbor_static::Cbor)]
enum Label {
    A,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence, keys = Label)]
struct Keyed {
    a: u8,
}

fn main() {}
