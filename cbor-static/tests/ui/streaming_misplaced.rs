#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct OnField {
    #[cbor(streaming)]
    id: u16,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
enum OnVariant {
    #[cbor(streaming)]
    Ping,
}

fn main() {}
