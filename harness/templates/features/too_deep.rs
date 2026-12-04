#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct N${i}<Inner> {
    pub a${i}: ${f0},
    pub b${i}: ${f1},
    pub c${i}: ${f2},
    pub children${i}: heapless::Vec<Inner, 2, u8>,
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct T${i} {
    pub n${i}: N${i}<N${i}<cbor_static::TooDeep>>,
}
