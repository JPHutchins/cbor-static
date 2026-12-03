#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Echo {
    r: u8,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Failed {
    rc: i64,
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome {
    Echo(Echo),
    Failed(Failed),
    Other(cbor_static::AnyTag<u8>),
}

fn main() {
    let mut out = [0; 8];
    let _ = cbor_static::to_slice(&Outcome::Failed(Failed { rc: 1 }), &mut out);
}
