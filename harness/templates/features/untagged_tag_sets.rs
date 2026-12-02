#[derive(cbor_static::Cbor)]
pub enum I${i} {
    #[cbor(cbor_tag = 1${i}0)]
    B${i}(u32),
    #[cbor(cbor_tag = 1${i}1)]
    C${i}(u32),
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
pub enum T${i} {
    A${i},
    B${i}(u32),
    C${i} { x${i}: u32, y${i}: u32 },
    D${i}(cbor_static::Tagged<${i}, u32>),
    E${i}(I${i}),
}
