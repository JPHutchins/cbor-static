#[derive(cbor_static::Cbor)]
struct Map {
    x: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct FlattensAMap {
    #[serde(flatten)]
    map: Map,
}

fn main() {}
