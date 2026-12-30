#[derive(cbor_static::Cbor)]
struct Defaulted {
    #[serde(default = "Self::make")]
    a: u8,
}

#[derive(cbor_static::Cbor)]
struct With {
    #[cbor(with = Self)]
    a: u8,
}

fn main() {}
