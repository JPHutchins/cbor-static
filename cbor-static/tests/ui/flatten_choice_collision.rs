#[derive(cbor_static::Cbor)]
enum State {
    #[serde(rename = "size")]
    Size(i64),
    #[serde(rename = "rc")]
    Rc(i64),
}

#[derive(cbor_static::Cbor)]
struct Slot {
    rc: i64,
    #[cbor(flatten)]
    state: State,
}

fn main() {
    let _ = cbor_static::from_slice::<Slot>(b"\xa0");
}
