#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum T${i} {
    A${i},
    B${i}(u32),
    C${i}(u32, u32),
    #[cbor(array)]
    D${i} {
        x${i}: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        y${i}: Option<u32>,
        z${i}: u32,
    },
}
