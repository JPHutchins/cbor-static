#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Point {
    #[cbor(rename = "x")]
    x: u32,
}

fn main() {}
