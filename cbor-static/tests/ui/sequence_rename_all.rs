#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
#[serde(rename_all = "camelCase")]
struct Renamed {
    a: u8,
}

fn main() {}
