#[derive(cbor_static::Cbor)]
#[serde(tag = "type")]
enum Event {
    Start,
    Move(i32, i32),
}

fn main() {}
