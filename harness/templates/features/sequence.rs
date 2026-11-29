#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
pub struct T${i} {
    pub r${i}: u32,
    pub a${i}: ${f0},
    pub b${i}: ${f1},
    pub c${i}: ${f2},
}
