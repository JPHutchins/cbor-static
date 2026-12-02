#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Ead {
    label: i64,
}

type Eads = heapless::Vec<Ead, 2>;

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Message {
    method: u8,
    #[cbor(flatten)]
    ead: Eads,
}

fn main() {
    let _ = cbor_static::from_sequence::<Message>(b"\x01\x02");
}
