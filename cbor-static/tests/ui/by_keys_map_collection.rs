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
    Table(std::collections::BTreeMap<u8, u8>),
}

fn main() {
    let _ = cbor_static::from_slice::<Outcome>(b"\xa0");
}
