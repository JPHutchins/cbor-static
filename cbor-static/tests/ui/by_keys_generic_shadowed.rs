#[derive(cbor_static::Cbor)]
struct Loose {
    r: Option<u8>,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
struct Failed {
    rc: i64,
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
enum Outcome<R> {
    Done(R),
    Failed(Failed),
}

fn main() {
    let _ = cbor_static::from_slice::<Outcome<Loose>>(b"\xa0");
}
