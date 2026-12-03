use cbor_static::{Cbor, Error, Int, RawCbor, RawEntry};
use heapless::{LinearMap, Vec};

/// The capacity of the COSE types' maps and lists.
pub(crate) const ENTRIES: usize = 8;

/// RFC 9052 `label = int / tstr`, also every other `int / tstr` the RFC names.
///
/// ```
/// use cbor_static_conformance::cose::Label;
///
/// assert_eq!(cbor_static::from_slice::<Label>(b"\x26")?, Label::int(-7));
/// assert_eq!(cbor_static::from_slice::<Label>(b"\x61a")?, Label::Text("a"));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum Label<'a> {
    Int(Int),
    Text(&'a str),
}

impl Label<'_> {
    /// An integer label, as the RFCs' registries write them.
    ///
    /// ```
    /// use cbor_static::Int;
    /// use cbor_static_conformance::cose::Label;
    ///
    /// assert_eq!(Label::int(-7), Label::Int(Int::Negative(6)));
    /// ```
    #[must_use]
    pub const fn int(value: i64) -> Self {
        Self::Int(Int::new(value))
    }
}

/// A header map as written: each label with its value's bytes, in input order, so that it
/// re-encodes byte for byte whatever order its writer chose.
///
/// ```
/// use cbor_static_conformance::cose::{HeaderMap, Label};
///
/// let written = b"\xa2\x20\x01\x04\x41\x31";
/// let map: HeaderMap = cbor_static::from_slice(written)?;
/// assert_eq!(map.keys().copied().collect::<Vec<_>>(), [Label::int(-1), Label::int(4)]);
///
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&map, &mut out)?;
/// assert_eq!(&out[..len], written);
/// # Ok::<(), cbor_static::Error>(())
/// ```
pub type HeaderMap<'a> = LinearMap<Label<'a>, RawCbor<'a>, ENTRIES>;

/// RFC 9052 `empty_or_serialized_map`: the byte string as written, whose content is decoded on
/// demand, because the signed bytes are the written ones.
///
/// ```
/// use cbor_static_conformance::cose::{Label, Protected};
///
/// let protected: Protected = cbor_static::from_slice(b"\x43\xa1\x01\x26")?;
/// assert_eq!(protected.0, b"\xa1\x01\x26");
/// assert_eq!(protected.headers()?.keys().copied().collect::<Vec<_>>(), [Label::int(1)]);
/// assert!(Protected(b"").headers()?.is_empty());
/// assert!(Protected(b"\xa0").headers()?.is_empty());
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Protected<'a>(pub &'a [u8]);

impl<'a> Protected<'a> {
    /// The headers inside, none when the byte string is empty.
    ///
    /// ```
    /// use cbor_static_conformance::cose::Protected;
    ///
    /// assert_eq!(Protected(b"\xa1\x04\x41\x31").headers()?.len(), 1);
    /// assert!(Protected(b"\x80").headers().is_err());
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// When the content is not one header map.
    pub fn headers(&self) -> Result<HeaderMap<'a>, Error> {
        if self.0.is_empty() {
            Ok(HeaderMap::new())
        } else {
            cbor_static::from_slice(self.0)
        }
    }

    /// The headers inside, typed.
    ///
    /// ```
    /// use cbor_static_conformance::cose::{Label, Protected};
    ///
    /// assert_eq!(Protected(b"\xa1\x01\x26").typed()?.alg, Some(Label::int(-7)));
    /// assert_eq!(Protected(b"").typed()?.alg, None);
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// When the content is not one header map, or a known header has the wrong type.
    pub fn typed(&self) -> Result<GenericHeaders<'a>, Error> {
        cbor_static::from_slice(if self.0.is_empty() { b"\xa0" } else { self.0 })
    }
}

/// RFC 9052 §3.1's `Generic_Headers`, and every other header as written.
///
/// ```
/// use cbor_static_conformance::cose::{GenericHeaders, Label};
///
/// let headers: GenericHeaders = cbor_static::from_slice(b"\xa2\x01\x26\x18\x21\x80")?;
/// assert_eq!(headers.alg, Some(Label::int(-7)));
/// assert_eq!(headers.other.len(), 1);
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Debug, PartialEq)]
pub struct GenericHeaders<'a> {
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")]
    #[serde(borrow)]
    pub alg: Option<Label<'a>>,
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none", min_len = 1)]
    pub crit: Option<Vec<Label<'a>, ENTRIES>>,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<ContentType<'a>>,
    #[cbor(key = 4, default, skip_serializing_if = "Option::is_none")]
    pub kid: Option<&'a [u8]>,
    #[cbor(flatten)]
    pub iv: Option<Iv<'a>>,
    #[cbor(other)]
    pub other: Vec<RawEntry<'a>, ENTRIES>,
}

/// RFC 9052 §3.1's `IV` and `Partial IV`, of which a header map holds one at most.
///
/// ```
/// use cbor_static_conformance::cose::{GenericHeaders, Iv};
///
/// let headers: GenericHeaders = cbor_static::from_slice(b"\xa1\x06\x41\x01")?;
/// assert_eq!(headers.iv, Some(Iv::Partial(b"\x01")));
/// assert_eq!(
///     cbor_static::from_slice::<GenericHeaders>(b"\xa2\x05\x40\x06\x40").map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::DuplicateKey)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cbor(index)]
pub enum Iv<'a> {
    Full(&'a [u8]) = 5,
    Partial(&'a [u8]) = 6,
}

/// RFC 9052 §3.1's content type, `uint / tstr`.
///
/// ```
/// use cbor_static_conformance::cose::ContentType;
///
/// assert_eq!(cbor_static::from_slice::<ContentType>(b"\x00")?, ContentType::Format(0));
/// assert!(cbor_static::from_slice::<ContentType>(b"\x20").is_err());
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Cbor, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum ContentType<'a> {
    Format(u64),
    Media(&'a str),
}
