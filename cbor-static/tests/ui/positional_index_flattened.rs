#[derive(cbor_static::Cbor)]
#[cbor(index)]
enum Command {
    Set(u32),
    Move(i32, i32),
}

#[derive(cbor_static::Cbor)]
struct Envelope {
    id: u8,
    #[serde(flatten)]
    command: Command,
}

fn main() {}
