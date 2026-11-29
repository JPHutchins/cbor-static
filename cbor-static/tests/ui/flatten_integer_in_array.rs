#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct FlattensAnInteger {
    #[serde(flatten)]
    count: u32,
}

fn main() {}
