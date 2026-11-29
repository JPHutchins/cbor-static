//! The per-type side of `#[cbor(min_len = M)]`: the length check encoding runs before a value, the
//! borrowed strings' decoders, and the check an owned string's payload ends with. Each refuses
//! fewer than `M` bytes, elements or entries as out of range.

use super::{DecodeFn, Item, Next, leaf};
use crate::error::ErrorKind;

/// The value at `at`, or null when it is shorter than `M`.
///
/// # Safety
/// `at` points to a valid `T`.
pub unsafe fn at_least<T: crate::limits::Limit, const M: usize>(at: *const u8) -> *const u8 {
    use core::ptr;

    if unsafe { &*at.cast::<T>() }.reaches(M) {
        at
    } else {
        ptr::null()
    }
}

pub const fn str_at_least<const M: usize>() -> DecodeFn {
    dec_at_least::<M, true>
}

pub const fn bytes_at_least<const M: usize>() -> DecodeFn {
    dec_at_least::<M, false>
}

pub const fn str_between<const M: usize, const N: usize>() -> DecodeFn {
    dec_between::<M, N, true>
}

pub const fn bytes_between<const M: usize, const N: usize>() -> DecodeFn {
    dec_between::<M, N, false>
}

unsafe fn dec_at_least<const M: usize, const TEXT: bool>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<Next, ErrorKind> {
    if TEXT {
        unsafe { leaf::dec_str(dst, item) }
    } else {
        unsafe { leaf::dec_bytes(dst, item) }
    }
    .and_then(|next| reached::<M>(item.payload.len()).map(|()| next))
}

unsafe fn dec_between<const M: usize, const N: usize, const TEXT: bool>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<Next, ErrorKind> {
    if TEXT {
        unsafe { super::str_limited::<N>()(dst, item) }
    } else {
        unsafe { super::bytes_limited::<N>()(dst, item) }
    }
    .and_then(|next| reached::<M>(item.payload.len()).map(|()| next))
}

/// An owned string's [`FinishFn`](super::FinishFn): its payload has ended `total` bytes long.
///
/// # Safety
/// None: the value is not read.
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub unsafe fn finish_at_least<const M: usize>(
    _: *mut u8,
    total: usize,
    _: Option<&'static super::StrictOps>,
) -> Result<(), ErrorKind> {
    reached::<M>(total)
}

const fn reached<const M: usize>(len: usize) -> Result<(), ErrorKind> {
    if len >= M {
        Ok(())
    } else {
        Err(ErrorKind::OutOfRange)
    }
}

#[cfg(test)]
mod tests {
    use super::reached;
    use crate::error::ErrorKind;

    #[test]
    fn a_length_short_of_the_minimum_is_out_of_range() {
        assert_eq!(reached::<2>(1), Err(ErrorKind::OutOfRange));
    }

    #[test]
    fn a_length_at_the_minimum_is_reached() {
        assert_eq!(reached::<2>(2), Ok(()));
    }
}
