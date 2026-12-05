#[derive(cbor_static::Cbor)]$deny
pub struct T0<'a> {
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")]
    pub iss: Option<&'a str>,
    #[cbor(key = 4, default, skip_serializing_if = "Option::is_none")]
    pub exp: Option<u64>,
    #[cbor(key = 6, default, skip_serializing_if = "Option::is_none")]
    pub iat: Option<u64>,
    #[cbor(key = -70000, default, skip_serializing_if = "Option::is_none")]
    pub device: Option<u32>,
    #[cbor(key = -70001, default, skip_serializing_if = "Option::is_none")]
    pub firmware: Option<&'a [u8]>,
}
