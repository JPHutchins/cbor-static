#[derive(cbor_static::Cbor)]
pub struct T${i}<'a> {
    #[cbor(literal = "mode")]
    pub a${i}: &'a str,
    pub b${i}: &'a [u8],
}
