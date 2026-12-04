//! CWT (RFC 8392): the claims set, carried as the payload of a COSE message, optionally under
//! the CWT tag. Keys are COSE keys. No cryptography.
//!
//! ```
//! use cbor_static::Nullable;
//! use cbor_static_conformance::{cose, cwt};
//!
//! let maced = include_bytes!(concat!(env!("RFC_VECTORS"), "/rfc8392/appendix_a_4.cbor"));
//! let cwt::Message::Tagged(cbor_static::Tagged(cose::Message::Mac0(mac0))) = cbor_static::from_slice(maced)? else {
//!     panic!("RFC 8392 A.4 is a COSE_Mac0 under the CWT tag")
//! };
//! let Nullable(Some(payload)) = mac0.payload else { panic!("A.4 has a payload") };
//! assert_eq!(cbor_static::from_slice::<cwt::Claims>(payload)?.sub, Some("erikw"));
//! # Ok::<(), cbor_static::Error>(())
//! ```

use cbor_static::{Cbor, Int, RawEntry, Verbatim, Wrapped};
use heapless::Vec;

use crate::cose;

/// The most claims a [`Claims`] holds beyond those it names.
pub(crate) const OTHER_CLAIMS: usize = 8;

/// The most recipients an [`Audience`] names.
pub(crate) const AUDIENCES: usize = 4;

/// RFC 8392 §6's CWT: a COSE message under the optional CWT tag. Each COSE message type has its
/// own tag, so the head tells the CWT tag from every one of them.
///
/// ```
/// use cbor_static_conformance::{cose, cwt};
///
/// let tagged: cwt::Message = cbor_static::from_slice(b"\xd8\x3d\xd2\x84\x40\xa0\xf6\x40")?;
/// assert!(matches!(tagged, cwt::Message::Tagged(cbor_static::Tagged(cose::Message::Sign1(_)))));
/// let untagged: cwt::Message = cbor_static::from_slice(b"\xd2\x84\x40\xa0\xf6\x40")?;
/// assert!(matches!(untagged, cwt::Message::Untagged(cose::Message::Sign1(_))));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[serde(untagged)]
pub enum Message<'a> {
    Tagged(#[serde(borrow)] cbor_static::Tagged<61, cose::Message<'a>>),
    Untagged(cose::Message<'a>),
}

/// RFC 8392 §3's claims set: the claims §4 registers, and every other claim as written.
///
/// ```
/// use cbor_static::Int;
/// use cbor_static_conformance::cwt::{Claims, NumericDate};
///
/// let claims: Claims = cbor_static::from_slice(b"\xa3\x02\x61\x61\x06\x01\x08\xa0")?;
/// assert_eq!((claims.sub, claims.iat, claims.other.len()), (Some("a"), Some(NumericDate::Int(Int::new(1))), 1));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
pub struct Claims<'a> {
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")]
    #[serde(borrow)]
    pub iss: Option<&'a str>,
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<&'a str>,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")]
    pub aud: Option<Audience<'a>>,
    #[cbor(key = 4, default, skip_serializing_if = "Option::is_none")]
    pub exp: Option<NumericDate>,
    #[cbor(key = 5, default, skip_serializing_if = "Option::is_none")]
    pub nbf: Option<NumericDate>,
    #[cbor(key = 6, default, skip_serializing_if = "Option::is_none")]
    pub iat: Option<NumericDate>,
    #[cbor(key = 7, default, skip_serializing_if = "Option::is_none")]
    pub cti: Option<&'a [u8]>,
    #[cbor(other)]
    pub other: Vec<RawEntry<'a>, OTHER_CLAIMS>,
}

/// RFC 8392 §7.1's payload: the claims set's encoding, `bstr .cbor Claims-Set` without tag 24, or
/// nil when COSE carries it detached. It keeps the claims typed beside their bytes inside the byte
/// string, which a signature covers as the issuer wrote them, in any key order and with any heads.
///
/// ```
/// use cbor_static_conformance::cwt::{Payload, Sign1};
///
/// let input = b"\x84\x40\xa0\x44\xa1\x18\x02\x60\x40";
/// let sign1: Sign1 = cbor_static::from_slice(input)?;
/// let Payload::Claims(claims) = &sign1.payload else { panic!("a claims set") };
/// assert_eq!(claims.0.value().sub, Some(""));
/// assert_eq!(claims.0.bytes(), b"\xa1\x18\x02\x60");
///
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice(&sign1, &mut out)?;
/// assert_eq!(&out[..len], input);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[serde(untagged)]
#[expect(
    clippy::large_enum_variant,
    reason = "the crate is no_std without alloc, so a variant cannot be boxed"
)]
pub enum Payload<'a> {
    Nil(()),
    Claims(#[serde(borrow)] Wrapped<Verbatim<'a, Claims<'a>>>),
}

/// A `COSE_Sign1` whose payload is a claims set.
pub type Sign1<'a> = crate::cose::Sign1<'a, Payload<'a>>;

/// RFC 8392 §3.1.3's audience: one `StringOrURI`, or an array of them.
///
/// ```
/// use cbor_static_conformance::cwt::Audience;
///
/// assert_eq!(cbor_static::from_slice::<Audience>(b"\x61a")?, Audience::One("a"));
/// let Audience::Many(many) = cbor_static::from_slice(b"\x82\x61a\x61b")? else { panic!("an array") };
/// assert_eq!(many, ["a", "b"]);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
#[serde(untagged)]
pub enum Audience<'a> {
    One(&'a str),
    Many(#[serde(borrow)] Vec<&'a str, AUDIENCES>),
}

/// RFC 8392 §2's `NumericDate`: seconds since the epoch, an integer or a float, without tag 1.
///
/// ```
/// use cbor_static::Int;
/// use cbor_static_conformance::cwt::NumericDate;
///
/// assert_eq!(cbor_static::from_slice::<NumericDate>(b"\x1a\x56\x12\xae\xb0")?, NumericDate::Int(Int::new(1_444_064_944)));
/// assert_eq!(cbor_static::from_slice::<NumericDate>(b"\xf9\x3e\x00")?, NumericDate::Float(1.5));
/// assert!(cbor_static::from_slice::<NumericDate>(b"\xc1\x00").is_err());
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Copy, Debug, PartialEq)]
#[serde(untagged)]
pub enum NumericDate {
    Int(Int),
    Float(f64),
}
