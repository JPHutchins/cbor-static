#[derive(Clone, Copy)]
enum Label {
    Alg = 1,
    KeyOps = 4,
}

#[derive(cbor_static::Cbor)]
struct Rest {
    #[cbor(key = 4)]
    key_ops: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Label)]
struct Key {
    alg: i32,
    #[serde(flatten)]
    rest: Rest,
}

fn main() {}
