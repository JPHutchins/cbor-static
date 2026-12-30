//! What a map-form struct's `#[cbor(other)]` field holds: the entries of its map
//! that no field claims, counted, or captured whole and borrowed, which encode back
//! verbatim. The kinds here are reached only from the `*_OTHER` map ops.
#![expect(
    clippy::cast_ptr_alignment,
    reason = "a field pointer is a descriptor offset taken with offset_of!, so it is aligned"
)]

use super::RawCbor;
use crate::engine::{ENCODE_SKIPPED, Item, Next, write_default};
use crate::error::ErrorKind;
use crate::schema::{DecKind, EncKind, Order, Other, Payload, sealed};

/// An entry of a map that no field claims, captured by `#[cbor(other)]`: its key and its value,
/// each the item it arrived as, which it encodes back as, verbatim.
///
/// ```
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let key: &mut cbor_static::RawCbor = cbor_static::decode_into(b"\x61z", &mut slot)?;
/// let entry = cbor_static::RawEntry { key: *key, value: *key };
/// assert_eq!(entry.key.as_bytes(), b"\x61z");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawEntry<'de> {
    pub key: RawCbor<'de>,
    pub value: RawCbor<'de>,
}

/// How many entries of a map no field claimed, counted by `#[cbor(other)]` up to `u32::MAX`,
/// which it then keeps. It is never written. It keeps no keys, so a repeated key counts again.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug)]
/// struct Header {
///     id: u8,
///     #[cbor(other)]
///     unknown: cbor_static::Skipped,
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let header: &mut Header = cbor_static::decode_into(b"\xa3\x01\x02\x62id\x07\x61z\xf5", &mut slot)?;
/// assert_eq!((header.id, header.unknown.count()), (7, 2));
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let header: &mut Header = cbor_static::decode_into(b"\xa3\x20\x01\x62id\x07\x20\x02", &mut slot)?;
/// assert_eq!(header.unknown.count(), 2);
///
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&*header, &mut out)?;
/// assert_eq!(&out[..len], b"\xa1\x62id\x07");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skipped(u32);

impl Skipped {
    /// The entries counted.
    ///
    /// ```
    /// assert_eq!(cbor_static::Skipped::default().count(), 0);
    /// ```
    #[must_use]
    pub const fn count(self) -> u32 {
        self.0
    }
}

impl sealed::Other for Skipped {}

impl Other for Skipped {
    const ENCODE_OTHER: &'static EncKind = &ENCODE_SKIPPED;
    const DECODE_OTHER: &'static DecKind = &DecKind::Leaf {
        decode: count,
        default: Some(write_default::<Self>),
        drop: None,
        payload: Payload::Refused,
    };
    const ORDER: Order = Order::Any;
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    const CONTIGUOUS: bool = Self::DECODE_OTHER.takes_payload();
}

/// Counts one more entry, which its map then skips.
#[expect(clippy::unnecessary_wraps, reason = "a DecodeFn")]
pub(super) unsafe fn count(dst: *mut u8, _: &Item<'_>) -> Result<Next, ErrorKind> {
    unsafe {
        dst.cast::<Skipped>()
            .write(Skipped(dst.cast::<Skipped>().read().0.saturating_add(1)));
    }
    Ok(Next::Done)
}

/// The entry the payload holds whole, key then value, and its length; an empty payload is an entry
/// this chunk does not hold whole.
///
/// # Safety
/// As [`borrowed`](super::codec::borrowed): the payload outlives the entry.
#[cfg(any(feature = "heapless", feature = "alloc"))]
unsafe fn whole<'de>(item: &Item<'_>) -> Result<(RawEntry<'de>, usize), ErrorKind> {
    use super::codec::borrowed;
    use crate::engine::skip::item_len;

    let entry = unsafe { borrowed(item.payload) };
    if entry.is_empty() {
        return Err(ErrorKind::NeedContiguous);
    }
    let (key, value) = entry
        .split_at_checked(item_len(entry)?)
        .ok_or(ErrorKind::Unsupported)?;
    Ok((
        RawEntry {
            key: RawCbor { bytes: key },
            value: RawCbor { bytes: value },
        },
        entry.len(),
    ))
}

/// Refuses `key` when it is the key of an entry `captured` holds, compared as values.
#[cfg(any(feature = "heapless", feature = "alloc"))]
#[inline(never)]
pub(crate) fn distinct(captured: &[RawEntry<'_>], key: RawCbor<'_>) -> Result<(), ErrorKind> {
    captured
        .iter()
        .try_for_each(|earlier| distinct_from(key, earlier.key.as_bytes()))
}

/// Refuses `key` when it is the key `claimed` encodes, compared as values.
#[cfg(any(feature = "heapless", feature = "alloc"))]
#[inline(never)]
pub(crate) fn distinct_from(key: RawCbor<'_>, claimed: &[u8]) -> Result<(), ErrorKind> {
    if super::equal::same(key.as_bytes(), claimed)? {
        Err(ErrorKind::DuplicateKey)
    } else {
        Ok(())
    }
}

#[cfg(feature = "heapless")]
pub(super) mod captured {
    use heapless::{LenType, Vec};

    use super::super::RawCbor;
    use super::RawEntry;
    use crate::engine::{ENCODE_ENTRIES, Item, Next, drop_fn, view, write_default};
    use crate::error::ErrorKind;
    use crate::schema::{DecKind, EncKind, Encode, Order, Other, Payload, sealed};
    use crate::stack::Level;

    impl<const N: usize, L: LenType> sealed::Other for Vec<RawEntry<'_>, N, L> {}

    /// Up to `N` entries no field claims, each taken whole from the chunk that holds it: an entry
    /// split across chunks is [`ErrorKind::NeedContiguous`], one more than `N` is
    /// [`ErrorKind::LimitExceeded`], and a key it already holds is [`ErrorKind::DuplicateKey`].
    /// They encode back in their field's place, verbatim; so under deterministic encoding, which
    /// they cannot be sorted for, they are a compile error.
    ///
    /// ```
    /// use cbor_static::RawEntry;
    ///
    /// #[derive(cbor_static::Cbor, Debug)]
    /// struct Header<'a> {
    ///     id: u8,
    ///     #[cbor(other)]
    ///     rest: heapless::Vec<RawEntry<'a>, 2>,
    /// }
    ///
    /// let input = b"\xa3\x62id\x07\x01\x02\x61z\xf5";
    /// let mut slot = core::mem::MaybeUninit::uninit();
    /// let header: &mut Header = cbor_static::decode_into(input, &mut slot)?;
    /// assert_eq!(header.rest.len(), 2);
    /// assert_eq!(header.rest[1].key.as_bytes(), b"\x61z");
    ///
    /// let mut out = [0u8; 16];
    /// let len = cbor_static::to_slice(&*header, &mut out)?;
    /// assert_eq!(&out[..len], input);
    ///
    /// let mut slot = core::mem::MaybeUninit::<Header>::uninit();
    /// assert_eq!(
    ///     cbor_static::decode_into(b"\xa3\x01\x02\x03\x04\x05\x06", &mut slot).map(|_| ()).map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::LimitExceeded)
    /// );
    ///
    /// let mut slot = core::mem::MaybeUninit::<Header>::uninit();
    /// assert_eq!(
    ///     cbor_static::decode_into(b"\xa3\x62id\x07\x20\x01\x20\x02", &mut slot).map(|_| ()).map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::DuplicateKey)
    /// );
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    impl<'de, const N: usize, L: LenType> Other for Vec<RawEntry<'de>, N, L> {
        const ENCODE_OTHER: &'static EncKind = &EncKind::Seq {
            ops: &ENCODE_ENTRIES,
            elem: <RawCbor<'de> as Encode>::ENCODE,
            stride: size_of::<RawEntry<'de>>(),
            view: view::<RawEntry<'de>, N, L>,
        };
        const DECODE_OTHER: &'static DecKind = &DecKind::Leaf {
            decode: capture::<N, L>,
            default: Some(write_default::<Self>),
            drop: drop_fn::<Self>(),
            payload: Payload::Taken,
        };
        const ORDER: Order = Order::Conflict;
        type Stack = Level<()>;
        const MAX_DEPTH: usize = 1;
        const CONTIGUOUS: bool = Self::DECODE_OTHER.takes_payload();
    }

    pub(in crate::engine::raw) unsafe fn capture<const N: usize, L: LenType>(
        dst: *mut u8,
        item: &Item<'_>,
    ) -> Result<Next, ErrorKind> {
        use super::{distinct, whole};

        let (entry, len) = unsafe { whole(item) }?;
        let captured = unsafe { &mut *dst.cast::<Vec<RawEntry<'_>, N, L>>() };
        distinct(captured, entry.key)?;
        captured.push(entry).map_err(|_| ErrorKind::LimitExceeded)?;
        Ok(Next::Took(len))
    }
}

#[cfg(feature = "alloc")]
pub(super) mod allocated {
    use alloc::alloc::Allocator;
    use alloc::vec::Vec;

    use super::super::RawCbor;
    use super::RawEntry;
    use crate::engine::{ENCODE_ENTRIES, Item, Next, drop_fn, new_in, view_heap};
    use crate::error::ErrorKind;
    use crate::schema::{DecKind, EncKind, Encode, Order, Other, Payload, sealed};
    use crate::stack::Level;

    impl<A: Allocator> sealed::Other for Vec<RawEntry<'_>, A> {}

    /// Every entry no field claims, each taken whole from the chunk that holds it: an entry split
    /// across chunks is [`ErrorKind::NeedContiguous`], and a key it already holds is
    /// [`ErrorKind::DuplicateKey`]. They encode back in their field's place, verbatim; so under
    /// deterministic encoding, which they cannot be sorted for, they are a compile error.
    ///
    /// ```
    /// use cbor_static::RawEntry;
    ///
    /// #[derive(cbor_static::Cbor, Debug)]
    /// struct Header<'a> {
    ///     id: u8,
    ///     #[cbor(other)]
    ///     rest: Vec<RawEntry<'a>>,
    /// }
    ///
    /// let input = b"\xa4\x62id\x07\x01\x02\x61z\xf5\x03\x80";
    /// let header: Header = cbor_static::from_slice(input)?;
    /// assert_eq!(header.rest.len(), 3);
    /// assert_eq!(header.rest[1].key.as_bytes(), b"\x61z");
    ///
    /// let mut out = [0u8; 16];
    /// let len = cbor_static::to_slice(&header, &mut out)?;
    /// assert_eq!(&out[..len], input);
    ///
    /// assert_eq!(
    ///     cbor_static::from_slice::<Header>(b"\xa3\x62id\x07\x20\x01\x20\x02").map(|_| ()).map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::DuplicateKey)
    /// );
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    impl<'de, A: Allocator + Default> Other for Vec<RawEntry<'de>, A> {
        const ENCODE_OTHER: &'static EncKind = &EncKind::Seq {
            ops: &ENCODE_ENTRIES,
            elem: <RawCbor<'de> as Encode>::ENCODE,
            stride: size_of::<RawEntry<'de>>(),
            view: view_heap::<RawEntry<'de>, A>,
        };
        const DECODE_OTHER: &'static DecKind = &DecKind::Leaf {
            decode: capture::<A>,
            default: Some(new_in::<RawEntry<'de>, A>),
            drop: drop_fn::<Self>(),
            payload: Payload::Taken,
        };
        const ORDER: Order = Order::Conflict;
        type Stack = Level<()>;
        const MAX_DEPTH: usize = 1;
        const CONTIGUOUS: bool = Self::DECODE_OTHER.takes_payload();
    }

    pub(in crate::engine::raw) unsafe fn capture<A: Allocator>(
        dst: *mut u8,
        item: &Item<'_>,
    ) -> Result<Next, ErrorKind> {
        use super::{distinct, whole};
        use crate::engine::push_heap;

        let (entry, len) = unsafe { whole(item) }?;
        let captured = unsafe { &mut *dst.cast::<Vec<RawEntry<'_>, A>>() };
        distinct(captured, entry.key)?;
        push_heap(captured, entry)?;
        Ok(Next::Took(len))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(any(feature = "heapless", feature = "alloc"))]
    mod keys {
        use super::super::RawCbor;
        use crate::error::ErrorKind;

        #[test]
        fn a_key_is_refused_only_when_held() {
            use super::super::{RawEntry, distinct};

            let held = [RawEntry {
                key: RawCbor { bytes: b"\x20" },
                value: RawCbor { bytes: b"\x01" },
            }];
            assert_eq!(
                (
                    distinct(&held, RawCbor { bytes: b"\x38\x00" }),
                    distinct(&held, RawCbor { bytes: b"\x21" }),
                    distinct(&[], RawCbor { bytes: b"\x20" }),
                    distinct(
                        &[RawEntry {
                            key: RawCbor {
                                bytes: b"\xa2\x00\x00\x01\x01",
                            },
                            value: RawCbor { bytes: b"\x01" },
                        }],
                        RawCbor {
                            bytes: b"\xa2\x01\x01\x00\x00"
                        }
                    ),
                ),
                (
                    Err(ErrorKind::DuplicateKey),
                    Ok(()),
                    Ok(()),
                    Err(ErrorKind::Unsupported)
                )
            );
        }

        #[test]
        fn a_key_is_refused_only_when_claimed() {
            use super::super::distinct_from;

            let key = RawCbor { bytes: b"\x01" };
            assert_eq!(
                (
                    distinct_from(key, b"\x18\x01"),
                    distinct_from(key, b"\x02"),
                    distinct_from(key, b""),
                ),
                (
                    Err(ErrorKind::DuplicateKey),
                    Ok(()),
                    Err(ErrorKind::UnexpectedEnd)
                )
            );
        }
    }

    #[test]
    fn the_count_saturates_at_its_most() {
        use super::{Skipped, count};
        use crate::engine::Item;
        use crate::wire::{Header, Major};

        let mut skipped = Skipped(u32::MAX - 1);
        let item = Item {
            header: Header {
                major: Major::Uint,
                info: 0,
                arg: 0,
            },
            payload: &[],
            strict: None,
        };
        for _ in 0..2 {
            assert!(unsafe { count(core::ptr::from_mut(&mut skipped).cast(), &item) }.is_ok());
        }
        assert_eq!(skipped.count(), u32::MAX);
    }
}
