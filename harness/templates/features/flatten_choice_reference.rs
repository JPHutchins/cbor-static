#[derive(cbor_static::Cbor)]
pub struct T${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(key = 5, default, skip_serializing_if = "Option::is_none")]
    pub f${i}: Option<u32>,
    #[cbor(key = 6, default, skip_serializing_if = "Option::is_none")]
    pub p${i}: Option<u32>,
}
