#[derive(cbor_static::Cbor)]
#[cbor(index)]
#[cbor(rename_all = "snake_case")]
enum Command {
    Ping,
    Set(u32),
}

fn main() {}
