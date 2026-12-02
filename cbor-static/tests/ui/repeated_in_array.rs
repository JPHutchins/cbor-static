#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Ead {
    label: i64,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Message {
    method: u8,
    #[cbor(flatten)]
    ead: heapless::Vec<Ead, 2>,
}

fn main() {}
