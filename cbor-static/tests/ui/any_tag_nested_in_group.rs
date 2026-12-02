use cbor_static::AnyTag;

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Value {
    Count(u16),
    Other(AnyTag<u8>),
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Ead {
    label: u8,
    value: Value,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Message {
    method: u8,
    #[cbor(flatten)]
    ead: heapless::Vec<Ead, 2>,
}

fn main() {
    let message = Message {
        method: 0,
        ead: heapless::Vec::new(),
    };
    let _ = cbor_static::to_sequence(&message, &mut [0u8; 8]);
}
