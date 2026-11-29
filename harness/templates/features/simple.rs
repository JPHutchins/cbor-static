#[derive(cbor_static::Cbor)]
pub struct T${i} {
    pub a${i}: cbor_static::Simple,
    pub b${i}: cbor_static::Undefined,
    pub c${i}: Option<u32>,
}
