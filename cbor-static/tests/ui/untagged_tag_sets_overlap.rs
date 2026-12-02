#[derive(cbor_static::Cbor)]
enum Message {
    #[cbor(cbor_tag = 16)]
    Encrypt0(u8),
    #[cbor(cbor_tag = 17)]
    Mac0(u8),
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
enum Token {
    Bare(Message),
    Mac(cbor_static::Tagged<17, u8>),
}

fn main() {
    let mut slot = core::mem::MaybeUninit::uninit();
    let _ = cbor_static::decode_into::<Token>(b"\xd1\x01", &mut slot);
}
