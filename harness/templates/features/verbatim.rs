#[derive(cbor_static::Cbor)]
pub struct T${i}<'a> {
    pub a${i}: cbor_static::Verbatim<'a, u32>,
    pub b${i}: u32,
    pub c${i}: Option<u32>,
}
