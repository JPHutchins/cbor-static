#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Counted {
    first: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    middle: Option<u8>,
    last: u8,
}

fn main() {
    let _ = cbor_static::from_sequence::<Counted>(b"\x01\x02");
}
