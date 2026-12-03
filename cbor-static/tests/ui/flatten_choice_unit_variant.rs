#[derive(cbor_static::Cbor)]
enum State {
    Size(i64),
    Unknown,
}

#[derive(cbor_static::Cbor)]
struct Slot {
    #[cbor(flatten)]
    state: State,
}

fn main() {}
