#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Node {
    Value(u32),
    Deeper(cbor_static::TooDeep),
}

fn main() {
    let mut slot = core::mem::MaybeUninit::uninit();
    let _ = cbor_static::decode_into::<Node>(b"\x01", &mut slot);
}
