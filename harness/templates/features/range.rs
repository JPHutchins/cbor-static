#[derive(cbor_static::Cbor)]
pub struct T${i} {
    #[cbor(range = 0..=100)]
    pub a${i}: u32,
    pub b${i}: u32,
    pub c${i}: Option<u32>,
}
