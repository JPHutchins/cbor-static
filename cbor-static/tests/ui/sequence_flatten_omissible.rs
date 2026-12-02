#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Group {
    label: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<bool>,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Message {
    method: u8,
    #[serde(flatten)]
    group: Group,
}

fn main() {
    let _ = cbor_static::from_sequence::<Message>(b"\x01\x02");
}
