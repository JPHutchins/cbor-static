#[derive(cbor_static::Cbor)]
enum Only {
    Only(()),
}

#[derive(cbor_static::Cbor)]
struct Parent {
    #[cbor(flatten)]
    only: Only,
}

fn main() {
    let _ = cbor_static::from_slice::<Parent>(b"\xa0");
}
