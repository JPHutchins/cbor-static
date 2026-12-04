use cbor_static::{Cbor, Nullable, TooDeep};
use heapless::Vec;

use super::header::{HeaderMap, Protected};

/// The most signatures or recipients one layer holds.
pub(crate) const LAYER: usize = 4;

/// RFC 9052 §2's `COSE_Tagged_Message`.
///
/// ```
/// use cbor_static_conformance::cose::Message;
///
/// let input = include_bytes!(concat!(env!("COSE_WG_VECTORS"), "/RFC8152/Appendix_C_4_1/output.cbor"));
/// assert!(matches!(cbor_static::from_slice::<Message>(input)?, Message::Encrypt0(_)));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
pub enum Message<'a> {
    #[cbor(cbor_tag = 98)]
    Sign(#[serde(borrow)] Sign<'a>),
    #[cbor(cbor_tag = 18)]
    Sign1(Sign1<'a>),
    #[cbor(cbor_tag = 96)]
    Encrypt(Encrypt<'a>),
    #[cbor(cbor_tag = 16)]
    Encrypt0(Encrypt0<'a>),
    #[cbor(cbor_tag = 97)]
    Mac(Mac<'a>),
    #[cbor(cbor_tag = 17)]
    Mac0(Mac0<'a>),
}

/// RFC 9052 §4.1's `COSE_Sign`.
///
/// ```
/// use cbor_static_conformance::cose::Sign;
///
/// let input = include_bytes!(concat!(env!("COSE_WG_VECTORS"), "/RFC8152/Appendix_C_1_1/output.cbor"));
/// assert_eq!(cbor_static::from_slice::<Sign>(&input[2..])?.signatures.len(), 1);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Sign<'a> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub payload: Nullable<&'a [u8]>,
    #[cbor(min_len = 1)]
    pub signatures: Vec<Signature<'a>, LAYER>,
}

/// RFC 9052 §4.1's `COSE_Signature`.
///
/// ```
/// use cbor_static_conformance::cose::Signature;
///
/// let signature: Signature = cbor_static::from_slice(b"\x83\x40\xa0\x41\x00")?;
/// assert_eq!(signature.signature, b"\x00");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Signature<'a> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub signature: &'a [u8],
}

/// RFC 9052 §4.2's `COSE_Sign1`, its payload's bytes typed by an application that knows them,
/// as CWT's claims set is.
///
/// ```
/// use cbor_static::Nullable;
/// use cbor_static_conformance::cose::Sign1;
///
/// let sign1: Sign1 = cbor_static::from_slice(b"\x84\x40\xa0\xf6\x41\x00")?;
/// assert_eq!(sign1.payload, Nullable(None));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Sign1<'a, Payload = Nullable<&'a [u8]>> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub payload: Payload,
    pub signature: &'a [u8],
}

/// RFC 9052 §5.1's `COSE_Encrypt`.
///
/// ```
/// use cbor_static_conformance::cose::Encrypt;
///
/// let input = include_bytes!(concat!(env!("COSE_WG_VECTORS"), "/RFC8152/Appendix_C_3_1/output.cbor"));
/// assert_eq!(cbor_static::from_slice::<Encrypt>(&input[2..])?.recipients.len(), 1);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Encrypt<'a> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub ciphertext: Nullable<&'a [u8]>,
    #[cbor(min_len = 1)]
    pub recipients: Vec<Recipients<'a>, LAYER>,
}

/// A recipient and its own recipients, typed throughout: cose-wg's deepest nesting.
pub type Recipients<'a> = Recipient<'a, Recipient<'a, TooDeep>>;

/// RFC 9052 §5.1's `COSE_recipient`, whose own recipients are `Inner`: the rule is recursive, so
/// a recipient nests to the depth its type does.
///
/// ```
/// use cbor_static::Nullable;
/// use cbor_static_conformance::cose::Recipients;
///
/// let recipient: Recipients = cbor_static::from_slice(b"\x84\x40\xa0\xf6\x81\x83\x40\xa0\x41\x00")?;
/// assert_eq!(recipient.ciphertext, Nullable(None));
/// assert_eq!(recipient.recipients.map(|inner| inner[0].ciphertext), Some(Nullable(Some(b"\x00".as_slice()))));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Recipient<'a, Inner> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub ciphertext: Nullable<&'a [u8]>,
    #[cbor(min_len = 1)]
    pub recipients: Option<Vec<Inner, LAYER>>,
}

/// RFC 9052 §5.2's `COSE_Encrypt0`.
///
/// ```
/// use cbor_static::Nullable;
/// use cbor_static_conformance::cose::Encrypt0;
///
/// let encrypt0: Encrypt0 = cbor_static::from_slice(b"\x83\x40\xa0\xf6")?;
/// assert_eq!(encrypt0.ciphertext, Nullable(None));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Encrypt0<'a> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub ciphertext: Nullable<&'a [u8]>,
}

/// RFC 9052 §6.1's `COSE_Mac`.
///
/// ```
/// use cbor_static_conformance::cose::Mac;
///
/// let input = include_bytes!(concat!(env!("COSE_WG_VECTORS"), "/RFC8152/Appendix_C_5_1/output.cbor"));
/// assert_eq!(cbor_static::from_slice::<Mac>(&input[2..])?.recipients.len(), 1);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Mac<'a> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub payload: Nullable<&'a [u8]>,
    pub tag: &'a [u8],
    #[cbor(min_len = 1)]
    pub recipients: Vec<Recipients<'a>, LAYER>,
}

/// RFC 9052 §6.2's `COSE_Mac0`.
///
/// ```
/// use cbor_static_conformance::cose::Mac0;
///
/// let mac0: Mac0 = cbor_static::from_slice(b"\x84\x40\xa0\x40\x41\x00")?;
/// assert_eq!(mac0.tag, b"\x00");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
pub struct Mac0<'a> {
    #[serde(flatten)]
    pub headers: Headers<'a>,
    pub payload: Nullable<&'a [u8]>,
    pub tag: &'a [u8],
}

/// RFC 9052 §3's `Headers`: the protected and unprotected buckets that begin every message's
/// array, which each message flattens.
///
/// ```
/// use cbor_static_conformance::cose::Sign1;
///
/// let sign1: Sign1 = cbor_static::from_slice(b"\x84\x41\xa0\xa1\x04\x41\x31\xf6\x40")?;
/// let protected = sign1.headers.protected.0.expect("a map");
/// assert_eq!((protected.bytes(), sign1.headers.unprotected.len()), (b"\xa0".as_slice(), 1));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Debug, PartialEq)]
#[cbor(array)]
pub struct Headers<'a> {
    #[serde(borrow)]
    pub protected: Protected<'a>,
    pub unprotected: HeaderMap<'a>,
}
