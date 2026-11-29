#[derive(cbor_static::Cbor)]
pub struct T${i} {
    #[cbor(min_len = 1)]
    pub a${i}: alloc::vec::Vec<u32>,
    #[cbor(min_len = 1)]
    pub b${i}: alloc::string::String,
    pub c${i}: Option<u32>,
}
