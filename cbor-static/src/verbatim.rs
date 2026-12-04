#![deny(unsafe_code)]
//! An item decoded as its type, beside its bytes as they came.

use crate::engine::{ENCODE_RAW, RawCbor, VerbatimDecoding};
use crate::error::Error;
use crate::lead::Lead;
use crate::schema::{DecKind, Decode, EncKind, Encode};
use crate::stack::Level;

/// An item decoded as `T`, kept beside its exact bytes, which it encodes as they came: the contents
/// of a COSE protected header's byte string, which a signature covers however its writer wrote
/// them.
///
/// ```
/// use cbor_static::{Verbatim, Wrapped};
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Header {
///     #[cbor(key = 1)]
///     alg: i8,
/// }
///
/// let protected: Wrapped<Verbatim<Header>> = cbor_static::from_slice(b"\x44\xa1\x18\x01\x26")?;
/// assert_eq!(protected.0.value(), &Header { alg: -7 });
/// assert_eq!(protected.0.bytes(), b"\xa1\x18\x01\x26");
///
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&protected, &mut out)?;
/// assert_eq!(&out[..len], b"\x44\xa1\x18\x01\x26");
/// let len = cbor_static::to_slice(protected.0.value(), &mut out)?;
/// assert_eq!(&out[..len], b"\xa1\x01\x26");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// It borrows its bytes from the input, so no reader decodes one:
///
/// ```compile_fail
/// cbor_static::__private::resumable::<cbor_static::Verbatim<'static, u8>>();
/// ```
///
/// Its bytes are any of the item's encodings, so it has no longest one:
///
/// ```compile_fail,E0277
/// let _ = <cbor_static::Verbatim<u8> as cbor_static::MaxEncodedLen>::MAX_ENCODED_LEN;
/// ```
///
/// The indefinite-length encoders re-form a map or array it holds, as they do every other; inside
/// a byte string, as in a [`crate::Wrapped`] value, its bytes stay as they came:
///
/// ```
/// use cbor_static::{Verbatim, Wrapped};
///
/// let array: Verbatim<[u8; 1]> = cbor_static::from_slice(b"\x81\x18\x01")?;
/// let wrapped: Verbatim<Wrapped<[u8; 1]>> = cbor_static::from_slice(b"\x43\x81\x18\x01")?;
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice_indefinite(&(array, wrapped), &mut out)?;
/// assert_eq!(&out[..len], b"\x9f\x9f\x18\x01\xff\x43\x81\x18\x01\xff");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Verbatim<'a, T> {
    pub(crate) raw: RawCbor<'a>,
    pub(crate) value: T,
}

/// Two are equal when their values are, and their bytes too, as they came: one value encoded two
/// ways is two `Verbatim`s, as signed bytes are.
///
/// ```
/// use cbor_static::Verbatim;
///
/// let short: Verbatim<u8> = cbor_static::from_slice(b"\x01")?;
/// let wide: Verbatim<u8> = cbor_static::from_slice(b"\x18\x01")?;
/// assert_eq!(short.value(), wide.value());
/// assert_ne!(short, wide);
/// assert_eq!(short, cbor_static::from_slice::<Verbatim<u8>>(b"\x01")?);
/// # Ok::<(), cbor_static::Error>(())
/// ```
impl<T: PartialEq> PartialEq for Verbatim<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes() == other.bytes() && self.value == other.value
    }
}

impl<T: Eq> Eq for Verbatim<'_, T> {}

impl<'a, T> Verbatim<'a, T> {
    /// The value its bytes decoded to.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// The item's bytes, as they came.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.raw.as_bytes()
    }

    /// The value its bytes decoded to, without them.
    ///
    /// ```
    /// let kept: cbor_static::Verbatim<[u8; 2]> = cbor_static::from_slice(b"\x82\x01\x18\x02")?;
    /// assert_eq!(kept.into_value(), [1, 2]);
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    #[must_use]
    pub fn into_value(self) -> T {
        self.value
    }
}

impl<'a, T: Encode> Verbatim<'a, T> {
    /// `value`, with its encoding written into `buf`, whose start the bytes keep: a new value to
    /// send, with no allocation.
    ///
    /// ```
    /// let mut buf = [0u8; 4];
    /// let sent = cbor_static::Verbatim::encoded([1u8, 2], &mut buf)?;
    /// assert_eq!((sent.value(), sent.bytes()), (&[1, 2], b"\x82\x01\x02".as_slice()));
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    ///
    /// # Errors
    /// As [`crate::to_slice`].
    pub fn encoded(value: T, buf: &'a mut [u8]) -> Result<Self, Error> {
        let len = crate::to_slice(&value, buf)?;
        Ok(Self {
            raw: RawCbor::new(buf.get(..len).unwrap_or_default()),
            value,
        })
    }
}

#[allow(unsafe_code)]
unsafe impl<T> Encode for Verbatim<'_, T> {
    const ENCODE: &'static EncKind = &ENCODE_RAW;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
}

#[allow(unsafe_code)]
unsafe impl<'de: 'a, 'a, T: Decode<'a>> Decode<'de> for Verbatim<'a, T> {
    const DECODE: &'static DecKind = VerbatimDecoding::<'a, T>::DECODE;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = Level<()>;
    const LEAD: Lead = T::LEAD;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 1 + T::NESTED_DECODERS;
}
