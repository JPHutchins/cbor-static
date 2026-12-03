#[derive(cbor_static::Cbor)]
enum State {
    #[serde(rename = "size")]
    Size(i64),
    #[serde(rename = "rc")]
    Rc(i64),
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Slot {
    slot: u8,
    #[cbor(flatten)]
    state: State,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Failed {
    err: i64,
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome {
    Slot(Slot),
    Failed(Failed),
}

fn main() {
    let _ = cbor_static::from_slice::<Outcome>(b"\xa0");
}
