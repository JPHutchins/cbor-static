#[derive(cbor_static::Cbor)]
pub struct T${i} {
    #[cbor(min_len = 1, max_len = 4)]
    pub a${i}: heapless::Vec<u32, 4, u8>,
    #[cbor(min_len = 1, max_len = 4)]
    pub b${i}: heapless::LinearMap<u8, u32, 4>,
    pub c${i}: Option<u32>,
}
