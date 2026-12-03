#[derive(cbor_static::Cbor)]
pub enum I${i} {
    #[cbor(cbor_tag = 1${i}0)]
    B${i}(u32),
    #[cbor(cbor_tag = 1${i}1)]
    C${i}(u32),
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
pub struct F${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(key = 2)]
    pub b${i}: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
pub struct Z${i} {
    #[cbor(key = 1)]
    pub a${i}: u32,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")]
    pub c${i}: Option<u32>,
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
#[cbor(by_keys)]
pub enum K${i} {
    F${i}(F${i}),
    Z${i}(Z${i}),
    D${i}(cbor_static::Tagged<${i}, u32>),
    E${i}(I${i}),
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    pub k${i}: K${i},
}
