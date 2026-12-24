#[repr(u64)]
enum Above {
    Id = 1 << 63,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Above)]
struct KeyedAbove {
    id: u8,
}

#[derive(cbor_static::Cbor)]
struct Inner {
    a: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Above)]
struct FlattensAbove {
    id: u8,
    #[serde(flatten)]
    inner: Inner,
}

#[repr(u128)]
enum Wide {
    Id = u128::MAX,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Wide)]
struct KeyedWide {
    id: u8,
}

fn main() {}
