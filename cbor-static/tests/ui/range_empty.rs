const LAST: u8 = 4;
static TOP: u8 = 4;

#[derive(cbor_static::Decode)]
struct Backwards {
    #[cbor(range = 9..=3)]
    level: u8,
}

#[derive(cbor_static::Decode)]
struct HalfOpen {
    #[cbor(range = 5..5)]
    level: u8,
}

#[derive(cbor_static::Decode)]
struct Negated {
    #[cbor(range = 3..=-3)]
    level: i8,
}

#[derive(cbor_static::Decode)]
struct BelowTheLeast {
    #[cbor(range = ..0)]
    level: u8,
}

#[derive(cbor_static::Decode)]
struct Named {
    #[cbor(range = 9..=LAST)]
    level: Option<u8>,
}

#[derive(cbor_static::Decode)]
struct Static {
    #[cbor(range = 9..=TOP)]
    level: u8,
}

#[derive(cbor_static::Decode)]
struct Bytes {
    #[cbor(range = 200..=b'a')]
    level: u8,
}

#[derive(cbor_static::Encode)]
struct Encoded {
    #[cbor(range = ((9)..=(3)))]
    level: u8,
}

fn main() {}
