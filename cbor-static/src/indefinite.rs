#![deny(unsafe_code)]
//! Indefinite-length encoding (RFC 8949 §3.2.2), as Zephyr's zcbor writes it: the engine's definite
//! encoding, re-formed on its way out, by a code path no other encoding links.

use crate::error::{Error, ErrorKind};
use crate::schema::Encode;
use crate::sizes::MaxEncodedLen;

/// Encodes `value` into `out` in one call with every map and array indefinite-length, nested ones
/// included, returning the bytes written. Each map keeps its type's key order, so the output is no
/// deterministic encoding (RFC 8949 §4.2); strings stay definite. An `array` struct whose element
/// count says which optional elements are present cannot decode its own output (#123).
///
/// ```
/// #[derive(cbor_static::Cbor)]
/// struct Err {
///     group: u8,
///     rc: u8,
/// }
///
/// let mut out = [0u8; 24];
/// let len = cbor_static::to_slice_indefinite(&(Err { group: 0, rc: 2 }, "ok"), &mut out)?;
/// assert_eq!(&out[..len], b"\x9f\xbf\x65group\x00\x62rc\x02\xff\x62ok\xff");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Every map and array in the output is re-formed, a raw view's or a [`crate::Verbatim`]'s
/// included, while the contents of a byte string, such as a [`crate::Wrapped`] value, stay as they
/// are:
///
/// ```
/// use cbor_static::{RawCbor, Wrapped};
///
/// let raw: RawCbor = cbor_static::from_slice(b"\x81\x01")?;
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice_indefinite(&(raw, Wrapped([1u8])), &mut out)?;
/// assert_eq!(&out[..len], b"\x9f\x9f\x01\xff\x42\x81\x01\xff");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// No more levels are written than the decoder's walk of raw contents reads back once they are
/// indefinite-length: 64 open, of which 8 opened as a map's key, typed levels counted too:
///
/// ```
/// # #![recursion_limit = "256"]
/// use cbor_static::{ErrorKind, RawCbor};
///
/// type Two<T> = [[T; 1]; 1];
/// type Four<T> = Two<Two<T>>;
/// type Sixteen<T> = Four<Four<Four<Four<T>>>>;
/// type SixtyFour = Sixteen<Sixteen<Sixteen<Sixteen<bool>>>>;
/// let mut out = [0u8; 160];
/// assert!(cbor_static::to_slice_indefinite(&SixtyFour::default(), &mut out).is_ok());
/// assert_eq!(
///     cbor_static::to_slice_indefinite(&[SixtyFour::default()], &mut out).map_err(|e| e.kind),
///     Err(ErrorKind::LimitExceeded)
/// );
///
/// let ten_deep = Sixteen::<bool>::default()[0][0][0][0][0][0];
/// let eight_keys: RawCbor = cbor_static::from_slice(b"\xa1\xa1\xa1\xa1\xa1\xa1\xa1\xa1\xa1\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00")?;
/// let nine_keys: RawCbor = cbor_static::from_slice(b"\xa1\xa1\xa1\xa1\xa1\xa1\xa1\xa1\xa1\xa1\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00")?;
/// assert!(cbor_static::to_slice_indefinite(&(ten_deep, eight_keys), &mut out).is_ok());
/// assert_eq!(
///     cbor_static::to_slice_indefinite(&(ten_deep, nine_keys), &mut out).map_err(|e| e.kind),
///     Err(ErrorKind::LimitExceeded)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`crate::to_slice`], and [`ErrorKind::LimitExceeded`] for a raw view's or a
/// [`crate::Verbatim`]'s contents nested deeper than the room the type leaves them, which counts
/// none of the levels they declare, and for more levels, or map-key levels, than the above. In
/// one-shot builds (`--cfg cbor_static_oneshot`), whose encoder moves some parts whole, such as a
/// string with its head, [`ErrorKind::BufferTooSmall`] also for one longer than the 64 bytes the
/// definite encoding is re-formed through at a time, as for a `Wrapped` value's (#122).
pub fn to_slice_indefinite<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    use crate::engine::{IndefiniteEncoder, Progress};

    match IndefiniteEncoder::new(value).resume(out)? {
        Progress::Done(written) => Ok(written),
        Progress::NeedSpace(written) => Err(Error::new(ErrorKind::BufferTooSmall, 0, written)),
    }
}

/// Encodes `value` as [`to_slice_indefinite`] does into `out`, which the compiler checks holds
/// twice `T::MAX_ENCODED_LEN` bytes: each container's head, at least one byte, becomes one byte and
/// a break.
///
/// ```
/// let mut out = [0u8; 8];
/// let len = cbor_static::encode_into_indefinite(&[[0u8; 0]; 3], &mut out)?;
/// assert_eq!(&out[..len], b"\x9f\x9f\xff\x9f\xff\x9f\xff\xff");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// A smaller buffer does not compile:
///
/// ```compile_fail,E0080
/// let mut out = [0u8; 7];
/// let _ = cbor_static::encode_into_indefinite(&[[0u8; 0]; 3], &mut out);
/// ```
///
/// # Errors
/// As [`to_slice_indefinite`]: `MaxEncodedLen` rules out a buffer too small, but in one-shot builds
/// not an item too long to re-form.
pub fn encode_into_indefinite<T: Encode + MaxEncodedLen, const N: usize>(
    value: &T,
    out: &mut [u8; N],
) -> Result<usize, Error> {
    const {
        assert!(
            N >= 2 * T::MAX_ENCODED_LEN,
            "cbor-static: the buffer is shorter than twice the type's MAX_ENCODED_LEN"
        );
    };
    to_slice_indefinite(value, out)
}
