#[derive(cbor_static::Cbor)]
struct Size {
    bytes: i64,
}

#[derive(cbor_static::Cbor)]
#[serde(tag = "kind")]
enum State {
    Size(Size),
}

#[derive(cbor_static::Cbor)]
struct Slot {
    #[cbor(flatten)]
    state: State,
}

fn main() {}
