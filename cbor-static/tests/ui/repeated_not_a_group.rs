#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Message {
    method: u8,
    #[cbor(flatten)]
    labels: heapless::Vec<u8, 2>,
}

fn main() {
    let _ = cbor_static::from_sequence::<Message>(b"\x01\x02");
}
