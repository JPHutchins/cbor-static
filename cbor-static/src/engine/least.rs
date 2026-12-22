//! The per-type side of `#[cbor(min_len = M)]`: the length check encoding runs before a value, and
//! the check a string's payload ends with, a borrowed one's in `limited`. Each refuses fewer than `M`
//! bytes, elements or entries as out of range.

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

pub(super) const fn reached<const M: usize>(len: usize) -> Result<(), ErrorKind> {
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
