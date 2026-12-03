#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum State {
    Size(i64),
    Name(bool),
}

#[derive(cbor_static::Cbor)]
struct Slot {
    #[cbor(flatten)]
    state: State,
}

fn main() {}
