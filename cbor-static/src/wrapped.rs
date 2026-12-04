#![deny(unsafe_code)]
//! A value carried as the contents of a byte string, with no tag: CDDL's `bstr .cbor T`, or
//! `<< T >>` (RFC 8610 §3.8.4, Appendix G.3).

use crate::engine::{DecodeContents, DeterministicOps, EncodeContents};
use crate::lead::Lead;
use crate::schema::{DecKind, Decode, EncKind, Encode, Order};
use crate::stack::Level;

/// A value encoded on its own and carried as the contents of a byte string, as [`crate::Embedded`]
/// is but without tag 24: a COSE or CWT payload, for one. Decoding it needs contiguous input, and
/// checks the contents under the decoder's own profile.
///
/// ```
/// use cbor_static::Wrapped;
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Claims {
///     sub: u8,
/// }
///
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice(&Wrapped(Claims { sub: 7 }), &mut out)?;
/// assert_eq!(&out[..len], b"\x46\xa1\x63sub\x07");
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// assert_eq!(
///     cbor_static::decode_into::<Wrapped<Claims>>(&out[..len], &mut slot)?.0,
///     Claims { sub: 7 }
/// );
/// assert_eq!(
///     cbor_static::decode_into::<Wrapped<Claims>>(b"\x47\xa1\x63sub\x07\x00", &mut slot)
///         .map(|_| ())
///         .map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::TrailingInput)
/// );
/// assert_eq!(
///     cbor_static::decode_into::<Wrapped<Claims>>(b"\xd8\x18\x46\xa1\x63sub\x07", &mut slot)
///         .map(|_| ())
///         .map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::TypeMismatch)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// The contents are a CBOR sequence, so an `Option` there is an item that may be absent: `None`
/// is an empty byte string, and a null inside one is no `None`. `Nullable` keeps its null:
///
/// ```
/// use cbor_static::{Nullable, Wrapped};
///
/// let mut out = [0u8; 4];
/// let len = cbor_static::to_slice(&Wrapped(None::<u8>), &mut out)?;
/// assert_eq!(&out[..len], b"\x40");
/// assert_eq!(cbor_static::from_slice::<Wrapped<Option<u8>>>(b"\x41\x07")?, Wrapped(Some(7)));
/// assert_eq!(
///     cbor_static::from_slice::<Wrapped<Option<u8>>>(b"\x41\xf6").map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::TypeMismatch)
/// );
/// let len = cbor_static::to_slice(&Wrapped(Nullable(None::<u8>)), &mut out)?;
/// assert_eq!(&out[..len], b"\x41\xf6");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// A sequence is no item, so it is never optional inside the byte string:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Decode)]
/// #[cbor(sequence)]
/// struct Group {
///     a: u8,
/// }
///
/// let _ = cbor_static::from_slice::<cbor_static::Wrapped<Option<Group>>>(b"\x41\x01");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Wrapped<T>(pub T);

#[allow(unsafe_code)]
unsafe impl<T: EncodeContents> Encode for Wrapped<T> {
    const ENCODE: &'static EncKind = <T::Root as Encode>::WRAPPED_ENCODE;
    type Stack = Level<<T::Root as Encode>::Stack>;
    const MAX_DEPTH: usize = 1 + <T::Root as Encode>::MAX_DEPTH;
    const DETERMINISTIC: Option<&'static DeterministicOps> = <T::Root as Encode>::DETERMINISTIC;
    const ORDER: Order = <T::Root as Encode>::ORDER;
}

#[allow(unsafe_code)]
unsafe impl<'de, T: DecodeContents<'de>> Decode<'de> for Wrapped<T> {
    const DECODE: &'static DecKind = <T::Root as Decode<'de>>::WRAPPED_DECODE;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = Level<()>;
    const LEAD: Lead = Lead::BYTES;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 1 + <T::Root as Decode<'de>>::NESTED_DECODERS;
}
