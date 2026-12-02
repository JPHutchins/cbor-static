#[derive(cbor_static::Cbor)]
#[repr(u8)]
#[cbor(index)]
pub enum V${i} {
    F${i}(u32) = 5,
    P${i}(u32) = 6,
}

#[derive(cbor_static::Cbor)]
pub struct T${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(flatten)]
    pub v${i}: Option<V${i}>,
}
