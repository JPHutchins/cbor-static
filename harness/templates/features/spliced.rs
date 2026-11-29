#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct H${i} {
    pub x${i}: u32,
    pub y${i}: u32,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    #[serde(flatten)]
    pub h${i}: H${i},
    pub a${i}: ${f0},
    pub b${i}: ${f1},
    pub c${i}: ${f2},
}
