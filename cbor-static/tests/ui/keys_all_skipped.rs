enum Label {
    Alg = 1,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Label)]
struct Key {
    #[serde(skip)]
    alg: i32,
}

fn main() {}
