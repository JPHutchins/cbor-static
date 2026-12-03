#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Full {
    a: u8,
    b: u8,
    c: u8,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Zephyr {
    a: u8,
    b: Option<u8>,
    c: Option<u8>,
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Task {
    Zephyr(Zephyr),
    Full(Full),
}

fn main() {
    let _ = cbor_static::from_slice::<Task>(b"\xa0");
}
