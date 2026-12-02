#[derive(cbor_static::Cbor)]
pub enum I${i} {
    #[cbor(cbor_tag = 1${i}0)]
    B${i}(u32),
    #[cbor(cbor_tag = 1${i}1)]
    C${i}(u32),
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
pub struct W${i} {
    pub r${i}: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s${i}: Option<I${i}>,
    pub o${i}: cbor_static::Tagged<99, u32>,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
pub struct T${i} {
    pub r${i}: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s${i}: Option<cbor_static::Tagged<${i}, u32>>,
    pub o${i}: cbor_static::Tagged<99, u32>,
    pub w${i}: cbor_static::Wrapped<W${i}>,
}
