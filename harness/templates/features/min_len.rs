#[derive(cbor_static::Cbor)]
pub struct T${i}<'a> {
    #[cbor(min_len = 2)]
    pub a${i}: &'a str,
    #[cbor(min_len = 1)]
    pub b${i}: &'a [u8],
}
