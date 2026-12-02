#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Stamp {
    Small(cbor_static::AnyTag<u8>),
    Large(cbor_static::AnyTag<u64>),
}

fn main() {
    let mut slot = core::mem::MaybeUninit::uninit();
    let _ = cbor_static::decode_into::<Stamp>(b"\xc1\x01", &mut slot);
}
