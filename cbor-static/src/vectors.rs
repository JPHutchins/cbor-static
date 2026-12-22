#![deny(unsafe_code)]
//! Encoding into a vector the encoding itself sizes, behind feature `alloc`.

use alloc::alloc::{Allocator, Global};
use alloc::vec::Vec;

use crate::engine::SequenceEncode;
use crate::error::Error;
use crate::schema::Encode;

/// `value`'s encoding, in a vector of exactly its length.
///
/// ```
/// #[derive(cbor_static::Encode)]
/// struct Reading<'a> {
///     id: u32,
///     name: &'a str,
/// }
///
/// let encoded = cbor_static::to_vec(&Reading { id: 7, name: "a" })?;
/// assert_eq!(encoded, b"\xa2\x62id\x07\x64name\x61a");
/// assert_eq!(encoded.capacity(), encoded.len());
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`to_vec_in`].
pub fn to_vec<T: Encode>(value: &T) -> Result<Vec<u8>, Error> {
    to_vec_in(value, Global)
}

/// [`to_vec`], in a vector from `alloc`.
///
/// ```
/// use core::alloc::{AllocError, Allocator, Layout};
/// use core::ptr::NonNull;
///
/// struct Refusing;
///
/// unsafe impl Allocator for Refusing {
///     fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> {
///         Err(AllocError)
///     }
///
///     unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {}
/// }
///
/// assert_eq!(cbor_static::to_vec_in(&"hi", std::alloc::Global)?, b"\x62hi");
/// assert_eq!(
///     cbor_static::to_vec_in(&"hi", Refusing).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::OutOfMemory)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// [`crate::ErrorKind::OutOfMemory`] when `alloc` refuses the vector, and otherwise as
/// [`crate::to_slice`], but for a buffer too small.
pub fn to_vec_in<T: Encode, A: Allocator>(value: &T, alloc: A) -> Result<Vec<u8, A>, Error> {
    use crate::sizes::encoded_len;

    sized_in(encoded_len(value)?, alloc, |out| {
        crate::to_slice(value, out)
    })
}

/// `value`'s indefinite-length encoding, as [`crate::to_slice_indefinite`] writes it, in a vector
/// of exactly its length.
///
/// ```
/// let encoded = cbor_static::to_vec_indefinite(&[[1u8], [2]])?;
/// assert_eq!(encoded, b"\x9f\x9f\x01\xff\x9f\x02\xff\xff");
/// assert_eq!(encoded.capacity(), encoded.len());
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`to_vec_indefinite_in`].
pub fn to_vec_indefinite<T: Encode>(value: &T) -> Result<Vec<u8>, Error> {
    to_vec_indefinite_in(value, Global)
}

/// [`to_vec_indefinite`], in a vector from `alloc`.
///
/// ```
/// use core::alloc::{AllocError, Allocator, Layout};
/// use core::ptr::NonNull;
///
/// struct Refusing;
///
/// unsafe impl Allocator for Refusing {
///     fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> {
///         Err(AllocError)
///     }
///
///     unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {}
/// }
///
/// assert_eq!(
///     cbor_static::to_vec_indefinite_in(&[1u8], std::alloc::Global)?,
///     b"\x9f\x01\xff"
/// );
/// assert_eq!(
///     cbor_static::to_vec_indefinite_in(&[1u8], Refusing).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::OutOfMemory)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// [`crate::ErrorKind::OutOfMemory`] when `alloc` refuses the vector, and otherwise as
/// [`crate::to_slice_indefinite`], but for a buffer too small.
pub fn to_vec_indefinite_in<T: Encode, A: Allocator>(
    value: &T,
    alloc: A,
) -> Result<Vec<u8, A>, Error> {
    sized_in(indefinite_len(value)?, alloc, |out| {
        crate::to_slice_indefinite(value, out)
    })
}

/// The fields of a `#[cbor(sequence)]` struct as consecutive items, as [`crate::to_sequence`]
/// writes them, in a vector of exactly their length.
///
/// ```
/// #[derive(cbor_static::Encode)]
/// #[cbor(sequence)]
/// struct Pair {
///     a: u8,
///     b: &'static str,
/// }
///
/// let encoded = cbor_static::to_sequence_vec(&Pair { a: 1, b: "hi" })?;
/// assert_eq!(encoded, b"\x01\x62hi");
/// assert_eq!(encoded.capacity(), encoded.len());
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Errors
/// As [`to_vec`].
pub fn to_sequence_vec<T: SequenceEncode>(value: &T) -> Result<Vec<u8>, Error> {
    use crate::engine::sequenced;

    to_vec(sequenced(value))
}

/// The length of `value`'s indefinite-length encoding, counted by an encoder that is gone before
/// the encoding is written.
fn indefinite_len<T: Encode>(value: &T) -> Result<usize, Error> {
    use crate::engine::IndefiniteEncoder;
    use crate::sizes::counted;

    let mut encoder = IndefiniteEncoder::new(value);
    counted(|out| encoder.resume(out))
}

/// A vector from `alloc` of `len` bytes, which `write` fills, cut to what it wrote.
fn sized_in<A: Allocator>(
    len: usize,
    alloc: A,
    write: impl FnOnce(&mut [u8]) -> Result<usize, Error>,
) -> Result<Vec<u8, A>, Error> {
    use crate::engine::zeroed;

    let mut out = Vec::new_in(alloc);
    let written = write(zeroed(&mut out, len).map_err(|kind| Error::new(kind, 0, 0))?)?;
    out.truncate(written);
    Ok(out)
}
