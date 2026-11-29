#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s${i}: Option<u32>,
    pub a${i}: ${f0},
    pub b${i}: ${f1},
    pub c${i}: ${f2},
}
