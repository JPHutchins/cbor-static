#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
pub struct S${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")]
    pub b${i}: Option<u32>,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")]
    pub c${i}: Option<u32>,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    pub k${i}: S${i},
}
