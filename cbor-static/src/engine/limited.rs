//! A value's bounds, chiefly the per-type side of `#[cbor(max_len = N)]`: the checks encoding runs
//! before a value, and the decoders and copies that stop at `N`, a borrowed string's with its
//! `min_len` too.

use core::ptr;

use super::{Item, Next, leaf};
use crate::error::ErrorKind;
use crate::limits::Limit;
use crate::wire::{Header, Major};

/// The value at `at`, or null when it is longer than `N`.
///
/// # Safety
/// `at` points to a valid `T`.
pub unsafe fn limited<T: Limit, const N: usize>(at: *const u8) -> *const u8 {
    if unsafe { &*at.cast::<T>() }.length() <= N {
        at
    } else {
        ptr::null()
    }
}

/// Whether a `major` item's declared length is within `MAX`. An indefinite one declares none, and
/// an item of another major type is its form's to reject.
///
/// # Errors
/// [`ErrorKind::LimitExceeded`] for a longer one.
pub fn fits<MAX: Bound>(header: Header, major: Major) -> Result<(), ErrorKind> {
    if header.major != major
        || header.indefinite()
        || MAX::MOST.is_none_or(|most| usize::try_from(header.arg).is_ok_and(|len| len <= most))
    {
        Ok(())
    } else {
        Err(ErrorKind::LimitExceeded)
    }
}

/// How long a form's value may be: as its type allows, or at most what `max_len` says. A copied
/// string or a container rejects a longer definite one at its head, before anything is copied, and
/// the value's own `append` or `at` bounds an indefinite one as its chunks or elements arrive.
pub trait Bound {
    const MOST: Option<usize>;
}

pub struct Unbounded;
pub struct AtMost<const N: usize>;

impl Bound for Unbounded {
    const MOST: Option<usize> = None;
}

impl<const N: usize> Bound for AtMost<N> {
    const MOST: Option<usize> = Some(N);
}

/// Decodes a borrowed string of `MIN` to `MAX` bytes: text when `TEXT`.
///
/// # Safety
/// `dst` is valid for writes of a `&str` when `TEXT`, or else of a `&[u8]`.
pub unsafe fn dec_within<const TEXT: bool, const MIN: usize, MAX: Bound>(
    dst: *mut u8,
    item: &Item<'_>,
) -> Result<Next, ErrorKind> {
    use super::least::reached;

    fits::<MAX>(item.header, if TEXT { Major::Text } else { Major::Bytes })?;
    if TEXT {
        unsafe { leaf::dec_str(dst, item) }
    } else {
        unsafe { leaf::dec_bytes(dst, item) }
    }
    .and_then(|next| reached::<MIN>(item.payload.len()).map(|()| next))
}

/// Whether a segment `at` bytes into a string keeps it within `N` bytes.
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(super) fn within<const N: usize>(at: usize, segment: &[u8]) -> Result<(), ErrorKind> {
    match at.checked_add(segment.len()) {
        Some(end) if end <= N => Ok(()),
        _ => Err(ErrorKind::LimitExceeded),
    }
}

#[cfg(feature = "heapless")]
pub use bounded::{append_string_limited, append_vec_limited, at_limited};

#[cfg(feature = "heapless")]
mod bounded {
    use core::ptr;

    use heapless::LenType;

    use super::within;
    use crate::engine::{append_string, append_vec, at};
    use crate::error::ErrorKind;

    /// # Safety
    /// As [`append_string`].
    pub unsafe fn append_string_limited<const CAP: usize, L: LenType, const N: usize>(
        dst: *mut u8,
        at: usize,
        segment: &[u8],
    ) -> Result<(), ErrorKind> {
        within::<N>(at, segment)?;
        unsafe { append_string::<CAP, L>(dst, at, segment) }
    }

    /// # Safety
    /// As [`append_vec`].
    pub unsafe fn append_vec_limited<const CAP: usize, L: LenType, const N: usize>(
        dst: *mut u8,
        at: usize,
        segment: &[u8],
    ) -> Result<(), ErrorKind> {
        within::<N>(at, segment)?;
        unsafe { append_vec::<CAP, L>(dst, at, segment) }
    }

    /// [`at`], with no slot past element `N`.
    ///
    /// # Safety
    /// As [`at`].
    pub unsafe fn at_limited<T, const CAP: usize, L: LenType, const N: usize>(
        vec: *mut u8,
        len: usize,
    ) -> *mut u8 {
        let slot = unsafe { at::<T, CAP, L>(vec, len) };
        if len < N { slot } else { ptr::null_mut() }
    }
}
