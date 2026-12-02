#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Ead {
    label: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<i64>,
    #[serde(skip)]
    cache: u32,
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
