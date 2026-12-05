#[derive(cbor_static::Cbor)]$deny
pub struct T0<'a> {
    #[cbor(key = 1)]
    pub kty: u8,
    #[cbor(key = -1)]
    pub crv: u8,
    #[cbor(key = -2)]
    pub x: &'a [u8],
    #[cbor(key = -3)]
    pub y: &'a [u8],
}
