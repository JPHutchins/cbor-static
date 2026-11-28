//! The per-type side of `#[cbor(range = ..)]` and `#[cbor(literal = ..)]`: the check encoding runs
//! before a value, and the leaf decoders that check the value they wrote.

use super::{Item, Next};
use crate::admits::Admits;
use crate::error::ErrorKind;
use crate::schema::Decode;

/// The value at `at`, or null when `M` refuses it.
///
/// # Safety
/// `at` points to a valid `T`.
pub unsafe fn admitted<T, M: Admits<T>>(at: *const u8) -> *const u8 {
    use core::ptr;

    if M::admits(unsafe { &*at.cast::<T>() }) {
        at
    } else {
        ptr::null()
    }
}

/// `T`'s own leaf decoding, then `M`'s check of the `T` it wrote.
///
/// # Safety
/// As `T`'s leaf decoding: `dst` is valid for an aligned write of `T`.
pub unsafe fn dec_admitted<'de, T: Decode<'de>, M: Admits<T>>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<Next, ErrorKind> {
    checked(
        &unsafe { (const { T::DECODE.leaf_decode() })(dst, item) }?,
        || M::admits(unsafe { &*dst.cast::<T>() }),
    )
}

/// `T`'s own leaf decoding as the payload of an `Option<T>`, then `M`'s check of that `Some`.
///
/// # Safety
/// As [`dec_admitted`].
pub unsafe fn dec_some_admitted<'de, T: Decode<'de> + Copy, M: Admits<Option<T>>>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<Next, ErrorKind> {
    checked(
        &unsafe { (const { T::DECODE.leaf_decode() })(dst, item) }?,
        || M::admits(&Some(unsafe { *dst.cast::<T>() })),
    )
}

/// A leaf's value, once written whole, if `admits` it.
fn checked(written: &Next, admits: impl FnOnce() -> bool) -> Result<Next, ErrorKind> {
    match written {
        Next::Done if admits() => Ok(Next::Done),
        Next::Done => Err(ErrorKind::OutOfRange),
        Next::Then(_) | Next::Took(_) => Err(ErrorKind::Unsupported),
    }
}
