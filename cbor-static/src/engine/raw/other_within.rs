//! The `other` captures under `#[cbor(max_len = N)]`: each refuses entry `N + 1` before anything
//! else is done with it, so the duplicate check a capture runs on each new entry stays within `N`
//! entries, whatever the input holds.
#![expect(
    clippy::cast_ptr_alignment,
    reason = "a field pointer is a descriptor offset taken with offset_of!, so it is aligned"
)]

use super::other::Skipped;
use crate::engine::{ENCODE_SKIPPED, Item, Next, write_default};
use crate::error::ErrorKind;
use crate::limits::{Limited, LimitedOther};
use crate::schema::{DecKind, EncKind, Payload, sealed};

impl<const N: usize> sealed::LimitedOther for Limited<Skipped, N> {}

/// Counts up to `N` entries no field claims; one more is [`ErrorKind::LimitExceeded`]. It is never
/// written, so encoding refuses no count.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug)]
/// struct Header {
///     id: u8,
///     #[cbor(other, max_len = 1)]
///     unknown: cbor_static::Skipped,
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let header: &mut Header = cbor_static::decode_into(b"\xa2\x62id\x07\x01\x02", &mut slot)?;
/// assert_eq!(header.unknown.count(), 1);
///
/// let mut slot = core::mem::MaybeUninit::<Header>::uninit();
/// assert_eq!(
///     cbor_static::decode_into(b"\xa3\x62id\x07\x01\x02\x03\x04", &mut slot).map(|_| ()).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::LimitExceeded)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
impl<const N: usize> LimitedOther for Limited<Skipped, N> {
    const ENCODE_OTHER: &'static EncKind = &ENCODE_SKIPPED;
    const DECODE_OTHER: &'static DecKind = &DecKind::Leaf {
        decode: count_within::<N>,
        default: Some(write_default::<Skipped>),
        drop: None,
        payload: Payload::Refused,
    };
}

unsafe fn count_within<const N: usize>(dst: *mut u8, item: &Item<'_>) -> Result<Next, ErrorKind> {
    use super::other::count;

    within::<N>(
        usize::try_from(unsafe { dst.cast::<Skipped>().read() }.count()).unwrap_or(usize::MAX),
    )?;
    unsafe { count(dst, item) }
}

const fn within<const N: usize>(held: usize) -> Result<(), ErrorKind> {
    if held < N {
        Ok(())
    } else {
        Err(ErrorKind::LimitExceeded)
    }
}

#[cfg(feature = "heapless")]
mod captured {
    use heapless::{LenType, Vec};

    use super::super::RawCbor;
    use crate::engine::{EntriesWithin, Item, Next, RawEntry, drop_fn, view, write_default};
    use crate::error::ErrorKind;
    use crate::limits::{Limited, LimitedOther, allowed};
    use crate::schema::{DecKind, EncKind, Encode, Payload, sealed};

    impl<const CAP: usize, L: LenType, const N: usize> sealed::LimitedOther
        for Limited<Vec<RawEntry<'_>, CAP, L>, N>
    {
    }

    /// Up to `N` captured entries, `N` at most the capacity; one more is
    /// [`ErrorKind::LimitExceeded`], refused before it is compared with the entries held, and
    /// encoding more than `N` is refused alike.
    ///
    /// ```
    /// use cbor_static::RawEntry;
    ///
    /// #[derive(cbor_static::Cbor, Debug)]
    /// struct Header<'a> {
    ///     id: u8,
    ///     #[cbor(other, max_len = 1)]
    ///     rest: heapless::Vec<RawEntry<'a>, 4>,
    /// }
    ///
    /// let mut slot = core::mem::MaybeUninit::<Header>::uninit();
    /// assert_eq!(
    ///     cbor_static::decode_into(b"\xa3\x62id\x07\x01\x02\x03\x04", &mut slot).map(|_| ()).map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::LimitExceeded)
    /// );
    ///
    /// let mut slot = core::mem::MaybeUninit::uninit();
    /// let header: &mut Header = cbor_static::decode_into(b"\xa2\x62id\x07\x01\x02", &mut slot)?;
    /// header.rest.push(header.rest[0]).expect("room");
    /// assert_eq!(
    ///     cbor_static::to_slice(&*header, &mut [0u8; 16]).map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::LimitExceeded)
    /// );
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    ///
    /// A limit above the capacity does not compile:
    ///
    /// ```compile_fail,E0080
    /// #[derive(cbor_static::Cbor)]
    /// struct Header<'a> {
    ///     #[cbor(other, max_len = 5)]
    ///     rest: heapless::Vec<cbor_static::RawEntry<'a>, 4>,
    /// }
    ///
    /// let mut slot = core::mem::MaybeUninit::<Header>::uninit();
    /// let _ = cbor_static::decode_into(b"\xa0", &mut slot);
    /// ```
    ///
    /// Nor in a type that is only encoded:
    ///
    /// ```compile_fail,E0080
    /// #[derive(cbor_static::Encode)]
    /// struct Header<'a> {
    ///     #[cbor(other, max_len = 5)]
    ///     rest: heapless::Vec<cbor_static::RawEntry<'a>, 4>,
    /// }
    ///
    /// let _ = cbor_static::to_slice(&Header { rest: heapless::Vec::new() }, &mut [0u8; 4]);
    /// ```
    impl<'de, const CAP: usize, L: LenType, const N: usize> LimitedOther
        for Limited<Vec<RawEntry<'de>, CAP, L>, N>
    {
        const ENCODE_OTHER: &'static EncKind = &{
            allowed::<Vec<RawEntry<'de>, CAP, L>, N>();
            EncKind::Seq {
                ops: &EntriesWithin::<N>::ENTRIES,
                elem: <RawCbor<'de> as Encode>::ENCODE,
                stride: size_of::<RawEntry<'de>>(),
                view: view::<RawEntry<'de>, CAP, L>,
            }
        };
        const DECODE_OTHER: &'static DecKind = &{
            allowed::<Vec<RawEntry<'de>, CAP, L>, N>();
            DecKind::Leaf {
                decode: capture_within::<CAP, L, N>,
                default: Some(write_default::<Vec<RawEntry<'de>, CAP, L>>),
                drop: drop_fn::<Vec<RawEntry<'de>, CAP, L>>(),
                payload: Payload::Taken,
            }
        };
    }

    unsafe fn capture_within<const CAP: usize, L: LenType, const N: usize>(
        dst: *mut u8,
        item: &Item<'_>,
    ) -> Result<Next, ErrorKind> {
        use super::super::other::captured::capture;
        use super::within;

        within::<N>(unsafe { &*dst.cast::<Vec<RawEntry<'_>, CAP, L>>() }.len())?;
        unsafe { capture::<CAP, L>(dst, item) }
    }
}

#[cfg(feature = "alloc")]
mod allocated {
    use alloc::alloc::Allocator;
    use alloc::vec::Vec;

    use super::super::RawCbor;
    use crate::engine::{EntriesWithin, Item, Next, RawEntry, drop_fn, new_in, view_heap};
    use crate::error::ErrorKind;
    use crate::limits::{Limited, LimitedOther};
    use crate::schema::{DecKind, EncKind, Encode, Payload, sealed};

    impl<A: Allocator, const N: usize> sealed::LimitedOther for Limited<Vec<RawEntry<'_>, A>, N> {}

    /// Up to `N` captured entries; one more is [`ErrorKind::LimitExceeded`], refused before it is
    /// compared with the entries held, which bounds the duplicate check's work by `N`. Encoding more
    /// than `N` is refused alike.
    ///
    /// ```
    /// use cbor_static::RawEntry;
    ///
    /// #[derive(cbor_static::Cbor, Debug)]
    /// struct Header<'a> {
    ///     id: u8,
    ///     #[cbor(other, max_len = 1)]
    ///     rest: Vec<RawEntry<'a>>,
    /// }
    ///
    /// assert_eq!(
    ///     cbor_static::from_slice::<Header>(b"\xa3\x62id\x07\x01\x02\x03\x04").map_err(|e| e.kind).err(),
    ///     Some(cbor_static::ErrorKind::LimitExceeded)
    /// );
    /// let header: Header = cbor_static::from_slice(b"\xa2\x62id\x07\x01\x02")?;
    /// assert_eq!(header.rest.len(), 1);
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    impl<'de, A: Allocator + Default, const N: usize> LimitedOther
        for Limited<Vec<RawEntry<'de>, A>, N>
    {
        const ENCODE_OTHER: &'static EncKind = &EncKind::Seq {
            ops: &EntriesWithin::<N>::ENTRIES,
            elem: <RawCbor<'de> as Encode>::ENCODE,
            stride: size_of::<RawEntry<'de>>(),
            view: view_heap::<RawEntry<'de>, A>,
        };
        const DECODE_OTHER: &'static DecKind = &DecKind::Leaf {
            decode: capture_within::<A, N>,
            default: Some(new_in::<RawEntry<'de>, A>),
            drop: drop_fn::<Vec<RawEntry<'de>, A>>(),
            payload: Payload::Taken,
        };
    }

    unsafe fn capture_within<A: Allocator, const N: usize>(
        dst: *mut u8,
        item: &Item<'_>,
    ) -> Result<Next, ErrorKind> {
        use super::super::other::allocated::capture;
        use super::within;

        within::<N>(unsafe { &*dst.cast::<Vec<RawEntry<'_>, A>>() }.len())?;
        unsafe { capture::<A>(dst, item) }
    }
}

#[cfg(test)]
mod tests {
    use super::within;

    #[test]
    fn an_entry_short_of_the_limit_is_within_it() {
        assert_eq!(within::<2>(1), Ok(()));
    }

    #[test]
    fn an_entry_past_the_limit_exceeds_it() {
        use crate::error::ErrorKind;

        assert_eq!(within::<2>(2), Err(ErrorKind::LimitExceeded));
    }
}
