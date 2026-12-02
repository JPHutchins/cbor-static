#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Ead {
    label: i64,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Message {
    #[cbor(flatten)]
    ead: heapless::Vec<Ead, 2>,
    method: u8,
}

fn main() {}
