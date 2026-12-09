#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum T${i} {
    A${i},
    B${i}(u32),
    C${i}(C${i}Fields),
    D${i}(D${i}Fields),
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct C${i}Fields {
    x${i}: u32,
    y${i}: u32,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct D${i}Fields {
    x${i}: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    y${i}: Option<u32>,
    z${i}: u32,
}
