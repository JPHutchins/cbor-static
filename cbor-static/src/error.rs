#![forbid(unsafe_code)]

/// Why encoding or decoding stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[repr(u8)]
pub enum ErrorKind {
    UnexpectedEnd,
    NotWellFormed,
    TypeMismatch,
    OutOfRange,
    InvalidUtf8,
    DuplicateKey,
    MissingField,
    UnknownVariant,
    UnexpectedTag,
    IndefiniteString,
    NeedContiguous,
    Unsupported,
    LimitExceeded,
    BufferTooSmall,
    TrailingInput,
    UnknownField,
    /// A head, float, length, bignum or key order that RFC 8949 §4.2.1's deterministic encoding
    /// would not write, which the `Strict` profile rejects (D-12).
    ///
    /// ```
    /// let mut slot = core::mem::MaybeUninit::<u32>::uninit();
    /// assert_eq!(
    ///     cbor_static::decode_strict_into(b"\x18\x01", &mut slot).map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::NotDeterministic)
    /// );
    /// assert_eq!(*cbor_static::decode_into(b"\x18\x01", &mut slot)?, 1);
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    NotDeterministic,
    /// An allocation the allocator refused (feature `alloc`).
    #[cfg_attr(
        feature = "alloc",
        doc = r"
```
use core::alloc::{AllocError, Allocator, Layout};
use core::ptr::NonNull;

struct Refusing;

unsafe impl Allocator for Refusing {
    fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> {
        Err(AllocError)
    }

    unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {}
}

assert_eq!(
    cbor_static::to_vec_in(&[1u8, 2], Refusing).map_err(|e| e.kind),
    Err(cbor_static::ErrorKind::OutOfMemory)
);
```
"
    )]
    OutOfMemory,
    /// What a serde impl raised with `custom`, its message dropped unformatted (feature `serde`).
    ///
    /// ```
    /// use serde::ser::Error as _;
    ///
    /// let error = cbor_static::serde::Error::custom(format_args!("{seven}", seven = 7));
    /// assert_eq!(error.kind, cbor_static::ErrorKind::Custom);
    /// ```
    #[cfg(feature = "serde")]
    Custom,
}

/// An [`ErrorKind`], the index of the field being processed, and the byte offset reached.
///
/// ```
/// assert_eq!(size_of::<cbor_static::Error>(), 8);
/// ```
///
/// The feature `lean-errors` reports less, for firmware that would rather keep the flash:
/// - `field` is always 0;
/// - a break where an item goes is refused by whatever reads that item, at the same offset, not up
///   front as [`ErrorKind::NotWellFormed`].
///
/// What decodes, what is refused and the bytes written are the same with it or without it, and the
/// slice calls and the streaming calls still give the same error. The serde layer's errors are its
/// own, and the feature leaves them as they are.
///
/// ```
/// use cbor_static::{Cbor, Decode, ErrorKind};
///
/// #[derive(Cbor, Debug)]
/// #[cbor(array)]
/// struct Reading {
///     id: u8,
///     ok: bool,
/// }
///
/// #[derive(Cbor, Debug)]
/// #[cbor(deny_unknown_fields)]
/// struct Strict {
///     #[cbor(key = 0)]
///     id: u8,
/// }
///
/// #[derive(Cbor, Debug)]
/// struct Open {
///     #[cbor(key = 0)]
///     id: u8,
/// }
///
/// fn refused<'de, T: Decode<'de>>(input: &'de [u8]) -> (ErrorKind, u16, u32) {
///     let mut slot = core::mem::MaybeUninit::<T>::uninit();
///     let streamed = cbor_static::decode_into(input, &mut slot).map(|_| ()).unwrap_err();
///     let sliced = cbor_static::from_slice::<T>(input).map(|_| ()).unwrap_err();
///     assert_eq!(sliced, streamed);
///     (sliced.kind, sliced.field, sliced.offset)
/// }
///
/// let lean = cfg!(feature = "lean-errors");
/// let field = |index| if lean { 0 } else { index };
/// let a_break_where = |kind| if lean { kind } else { ErrorKind::NotWellFormed };
/// assert_eq!(refused::<Reading>(b"\x82\x01\x01"), (ErrorKind::TypeMismatch, field(1), 3));
/// assert_eq!(refused::<Reading>(b"\x82\x01\xff"), (a_break_where(ErrorKind::TypeMismatch), field(1), 3));
/// assert_eq!(refused::<Strict>(b"\xa1\xff\x00").0, a_break_where(ErrorKind::UnknownField));
/// assert_eq!(refused::<Open>(b"\xa1\xff\x00").0, ErrorKind::NotWellFormed);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    pub kind: ErrorKind,
    pub field: u16,
    pub offset: u32,
}

/// An error of `kind` at the start: what a `#[cbor(with = module)]` field's module returns, whose
/// field and offset the engine reports in its place (#5 Q19).
///
/// ```
/// use cbor_static::{Error, ErrorKind};
///
/// let error = Error::from(ErrorKind::TypeMismatch);
/// assert_eq!((error.kind, error.field, error.offset), (ErrorKind::TypeMismatch, 0, 0));
/// ```
impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Self {
        Self::new(kind, 0, 0)
    }
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, field: u8, offset: usize) -> Self {
        Self {
            kind,
            field: u16::from(field),
            offset: u32::try_from(offset).unwrap_or(u32::MAX),
        }
    }

    /// This error of an item nested `at` bytes into its outer input or output, at its offset there.
    pub(crate) fn after(self, at: usize) -> Self {
        Self {
            offset: self
                .offset
                .saturating_add(u32::try_from(at).unwrap_or(u32::MAX)),
            ..self
        }
    }
}
