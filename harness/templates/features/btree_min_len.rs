#[derive(cbor_static::Cbor)]
pub struct T${i} {
    #[cbor(min_len = 1)]
    pub a${i}: alloc::collections::BTreeMap<u8, u32>,
    #[cbor(min_len = 1)]
    pub b${i}: alloc::collections::BTreeMap<u8, u32>,
    pub c${i}: Option<u32>,
}
