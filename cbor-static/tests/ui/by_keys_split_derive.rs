#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Failed {
    rc: i64,
}

#[derive(cbor_static::Cbor)]
struct Echo {
    r: u8,
}

#[derive(cbor_static::Encode)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome {
    Echo(Echo),
    Failed(Failed),
}

fn main() {}
