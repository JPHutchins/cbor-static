#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Pair {
    x: u8,
    y: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Ead {
    label: i64,
    #[serde(flatten)]
    pair: Pair,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Message {
    method: u8,
    #[cbor(flatten)]
    ead: heapless::Vec<Ead, 2>,
}

fn main() {
    let _ = cbor_static::from_sequence::<Message>(b"\x01\x02");
}
