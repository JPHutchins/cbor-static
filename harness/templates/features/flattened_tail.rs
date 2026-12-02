#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct E${i} {
    pub l${i}: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v${i}: Option<bool>,
}

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
pub struct T${i} {
    pub r${i}: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s${i}: Option<bool>,
    pub a${i}: ${f0},
    pub b${i}: ${f1},
    pub c${i}: ${f2},
    #[cbor(flatten)]
    pub e${i}: heapless::Vec<E${i}, 4>,
}
