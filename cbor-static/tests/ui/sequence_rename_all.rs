#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
#[cbor(rename_all = "camelCase")]
struct Renamed {
    a: u8,
}

fn main() {}
