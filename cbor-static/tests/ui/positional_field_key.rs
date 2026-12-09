#[derive(cbor_static::Cbor)]
#[cbor(index)]
enum Keyed {
    #[cbor(array)]
    Span {
        #[cbor(key = 1)]
        lo: u8,
        hi: u8,
    },
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
enum Renamed {
    Move(#[serde(rename = "x")] i32, i32),
}

fn main() {}
