#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Stamp {
    Other(cbor_static::AnyTag<u64>),
    Epoch(cbor_static::Tagged<1, u64>),
}

fn main() {
    let mut slot = core::mem::MaybeUninit::uninit();
    let _ = cbor_static::decode_into::<Stamp>(b"\xc1\x01", &mut slot);
}
