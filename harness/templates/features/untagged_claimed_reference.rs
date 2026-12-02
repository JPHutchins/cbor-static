#[derive(cbor_static::Cbor)]
pub enum I${i} {
    #[cbor(cbor_tag = 1${i}0)]
    B${i}(u32),
    #[cbor(cbor_tag = 1${i}1)]
    C${i}(u32),
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
pub enum N${i} {
    D${i}(cbor_static::Tagged<${i}, u32>),
    O${i}(cbor_static::Tagged<99, u32>),
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
pub enum W${i} {
    E${i}(I${i}),
    O${i}(cbor_static::Tagged<99, u32>),
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    pub n${i}: N${i},
    pub w${i}: W${i},
}
