#[derive(cbor_static::Cbor)]
struct Above {
    #[cbor(key = 9223372036854775808)]
    a: u8,
}

#[derive(cbor_static::Cbor)]
struct Below {
    #[cbor(key = -9223372036854775809)]
    a: u8,
}

#[derive(cbor_static::Cbor)]
struct FarAbove {
    #[cbor(key = 170141183460469231731687303715884105728)]
    a: u8,
}

fn main() {}
