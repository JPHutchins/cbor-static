#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Chain<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    a: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    b: Option<&'a str>,
    c: u8,
}

fn main() {
    let _ = cbor_static::from_sequence::<Chain>(b"\x01");
}
