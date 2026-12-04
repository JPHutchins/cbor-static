//! The per-type side of the containers that allocate (feature `alloc`, #5 Q9, Q10).
#![expect(
    clippy::cast_ptr_alignment,
    reason = "every container pointer is a descriptor offset taken with offset_of!, so it is aligned"
)]

use alloc::alloc::{Allocator, Layout};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::ptr;

use super::limited::within;
use crate::error::ErrorKind;

/// Commits the `len` elements before slot `len`, then returns that slot, reserving it first when
/// the vector is full; null when it cannot be reserved.
///
/// # Safety
/// `vec` points to a valid `Vec<T, A>`, whose first `len` elements, up to its capacity, are
/// initialized.
pub unsafe fn at<T, A: Allocator>(vec: *mut u8, len: usize) -> *mut u8 {
    let vec = unsafe { &mut *vec.cast::<Vec<T, A>>() };
    unsafe { vec.set_len(len) };
    if vec.len() == vec.capacity() && vec.try_reserve(1).is_err() {
        return ptr::null_mut();
    }
    unsafe { vec.as_mut_ptr().add(len) }.cast()
}

/// Appends `item`, reserving its slot first.
///
/// # Errors
/// [`ErrorKind::OutOfMemory`] when the slot cannot be reserved.
pub fn push<T, A: Allocator>(vec: &mut Vec<T, A>, item: T) -> Result<(), ErrorKind> {
    vec.try_reserve(1).map_err(|_| ErrorKind::OutOfMemory)?;
    vec.spare_capacity_mut()
        .first_mut()
        .ok_or(ErrorKind::OutOfMemory)?
        .write(item);
    unsafe { vec.set_len(vec.len() + 1) };
    Ok(())
}

/// `len` zeroed bytes appended to `vec`, which reserves exactly them.
///
/// # Errors
/// [`ErrorKind::OutOfMemory`] when they cannot be reserved.
pub fn zeroed<A: Allocator>(vec: &mut Vec<u8, A>, len: usize) -> Result<&mut [u8], ErrorKind> {
    vec.try_reserve_exact(len)
        .map_err(|_| ErrorKind::OutOfMemory)?;
    vec.spare_capacity_mut()
        .iter_mut()
        .take(len)
        .for_each(|byte| {
            byte.write(0);
        });
    let start = vec.len();
    unsafe { vec.set_len(start + len) };
    vec.get_mut(start..).ok_or(ErrorKind::Unsupported)
}

/// [`at`], with no slot past element `N`, which it refuses before reserving.
///
/// # Safety
/// As [`at`].
pub unsafe fn at_limited<T, A: Allocator, const N: usize>(vec: *mut u8, len: usize) -> *mut u8 {
    if len < N {
        unsafe { at::<T, A>(vec, len) }
    } else {
        unsafe { (*vec.cast::<Vec<T, A>>()).set_len(len) };
        ptr::null_mut()
    }
}

/// # Safety
/// `vec` points to a valid `Vec<T, A>`.
pub unsafe fn view<T, A: Allocator>(vec: *const u8) -> (*const u8, usize) {
    let vec = unsafe { &*vec.cast::<Vec<T, A>>() };
    (vec.as_ptr().cast(), vec.len())
}

/// Copies the next segment of a byte string into its vector.
///
/// # Safety
/// `dst` points to a valid `Vec<u8, A>`.
pub unsafe fn append_bytes<A: Allocator>(
    dst: *mut u8,
    _: usize,
    segment: &[u8],
) -> Result<(), ErrorKind> {
    extend(unsafe { &mut *dst.cast::<Vec<u8, A>>() }, segment)
}

/// Copies the next segment of text.
///
/// # Safety
/// `dst` points to a valid `String`.
pub unsafe fn append_text(dst: *mut u8, _: usize, segment: &[u8]) -> Result<(), ErrorKind> {
    extend(
        unsafe { (*dst.cast::<alloc::string::String>()).as_mut_vec() },
        segment,
    )
}

/// [`append_bytes`], which keeps the byte string within `N` bytes.
///
/// # Safety
/// As [`append_bytes`].
pub unsafe fn append_bytes_limited<A: Allocator, const N: usize>(
    dst: *mut u8,
    at: usize,
    segment: &[u8],
) -> Result<(), ErrorKind> {
    within::<N>(at, segment)?;
    unsafe { append_bytes::<A>(dst, at, segment) }
}

/// [`append_text`], which keeps the text within `N` bytes.
///
/// # Safety
/// As [`append_text`].
pub unsafe fn append_text_limited<const N: usize>(
    dst: *mut u8,
    at: usize,
    segment: &[u8],
) -> Result<(), ErrorKind> {
    within::<N>(at, segment)?;
    unsafe { append_text(dst, at, segment) }
}

fn extend<A: Allocator>(vec: &mut Vec<u8, A>, segment: &[u8]) -> Result<(), ErrorKind> {
    vec.try_reserve(segment.len())
        .map_err(|_| ErrorKind::OutOfMemory)?;
    vec.spare_capacity_mut()
        .iter_mut()
        .zip(segment)
        .for_each(|(slot, byte)| {
            slot.write(*byte);
        });
    unsafe { vec.set_len(vec.len() + segment.len()) };
    Ok(())
}

/// Makes room for a `T`, whose `Box` it writes into the slot, and returns the room; null when
/// refused.
pub type AllocateFn = unsafe fn(*mut u8) -> *mut u8;

/// # Safety
/// `dst` is valid for writes of a `Vec<T, A>`.
pub unsafe fn new_in<T, A: Allocator + Default>(dst: *mut u8) {
    unsafe { dst.cast::<Vec<T, A>>().write(Vec::new_in(A::default())) };
}

/// An [`AllocateFn`] for a `Box<T, A>`. A zero-sized `T` takes no allocation.
///
/// # Safety
/// `slot` is valid for writes of a `Box<T, A>`.
pub unsafe fn allocate<T, A: Allocator + Default>(slot: *mut u8) -> *mut u8 {
    use core::ptr::NonNull;

    let alloc = A::default();
    (if size_of::<T>() == 0 {
        Ok(NonNull::<T>::dangling())
    } else {
        alloc.allocate(Layout::new::<T>()).map(NonNull::cast)
    })
    .map_or(ptr::null_mut(), |room| {
        let boxed = slot.cast::<Box<T, A>>();
        unsafe { boxed.write(Box::from_raw_in(room.as_ptr(), alloc)) };
        Box::as_mut_ptr(unsafe { &mut *boxed }).cast()
    })
}

/// Frees the room [`allocate`] wrote into `slot`, without dropping anything in it.
///
/// # Safety
/// `slot` holds what [`allocate`] for `T` and `A` wrote, and nothing there still needs dropping.
pub unsafe fn release<T, A: Allocator>(slot: *mut u8) {
    let (room, alloc) = Box::into_raw_with_allocator(unsafe { slot.cast::<Box<T, A>>().read() });
    drop(unsafe { Box::from_raw_in(room.cast::<core::mem::MaybeUninit<T>>(), alloc) });
}

/// The value a `Box<T, A>` at `boxed` holds.
///
/// # Safety
/// `boxed` points to a valid `Box<T, A>`.
pub unsafe fn unboxed<T, A: Allocator>(boxed: *const u8) -> *const u8 {
    ptr::from_ref::<T>(unsafe { &*boxed.cast::<Box<T, A>>() }).cast()
}

/// # Safety
/// `map` points to a valid `BTreeMap<K, V>`.
pub unsafe fn len_of<K, V>(map: *const u8) -> usize {
    unsafe { &*map.cast::<BTreeMap<K, V>>() }.len()
}

/// The entry `index` places in, found by walking the map: what a deterministic encoding, which
/// compares every key, needs.
///
/// # Safety
/// As [`len_of`].
pub unsafe fn entry<K, V>(map: *const u8, index: usize) -> (*const u8, *const u8) {
    pair(unsafe { &*map.cast::<BTreeMap<K, V>>() }.iter().nth(index))
}

/// # Safety
/// As [`len_of`], and `before` is null or points to a `K`.
pub unsafe fn after<K: Ord, V>(map: *const u8, before: *const u8) -> (*const u8, *const u8) {
    use core::ops::Bound;

    let map = unsafe { &*map.cast::<BTreeMap<K, V>>() };
    pair(match unsafe { before.cast::<K>().as_ref() } {
        None => map.first_key_value(),
        Some(before) => map
            .range((Bound::Excluded(before), Bound::Unbounded))
            .next(),
    })
}

fn pair<K, V>(entry: Option<(&K, &V)>) -> (*const u8, *const u8) {
    entry.map_or((ptr::null(), ptr::null()), |(key, value)| {
        (ptr::from_ref(key).cast(), ptr::from_ref(value).cast())
    })
}

/// A shadow's keys are checked once the map closes.
pub const fn deferred(_: *const u8, _: usize) -> bool {
    true
}

/// Sorts the shadow `Vec<(K, V)>` in `slot` by key, and fails if two keys are equal.
///
/// # Safety
/// `slot` holds a valid `Vec<(K, V)>`, and can hold a `BTreeMap<K, V>`.
pub unsafe fn settle<K: Ord, V>(slot: *mut u8) -> Result<(), ErrorKind> {
    let shadow = unsafe { &mut *slot.cast::<Vec<(K, V)>>() };
    shadow.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    if shadow.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        Err(ErrorKind::DuplicateKey)
    } else {
        Ok(())
    }
}

/// Takes the sorted shadow `Vec<(K, V)>` out of `slot`, leaving an empty one there while the map is
/// built, then writes the `BTreeMap<K, V>` in its place.
///
/// # Safety
/// As [`settle`], once it has passed.
pub unsafe fn assemble<K: Ord, V>(slot: *mut u8) {
    let mut map = BTreeMap::new();
    map.extend(core::mem::take(unsafe { &mut *slot.cast::<Vec<(K, V)>>() }));
    unsafe { slot.cast::<BTreeMap<K, V>>().write(map) };
}

/// Whether a `BTreeMap<K, V>`'s slot can hold its shadow `Vec<(K, V)>`.
#[must_use]
pub const fn shadow_fits<K, V>() -> bool {
    size_of::<Vec<(K, V)>>() <= size_of::<BTreeMap<K, V>>()
        && align_of::<Vec<(K, V)>>() <= align_of::<BTreeMap<K, V>>()
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;
    use core::cell::Cell;

    use super::zeroed;

    #[test]
    fn zeroed_appends_and_returns_only_the_new_bytes() {
        let mut vec = Vec::from([1u8, 2]);
        assert_eq!(zeroed(&mut vec, 3).map(|new| new.len()), Ok(3));
        assert_eq!(vec, [1, 2, 0, 0, 0]);
    }

    struct Counted<'a>(&'a Cell<usize>);

    impl Drop for Counted<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn release_frees_the_room_without_dropping_its_value() {
        use alloc::alloc::Global;
        use alloc::boxed::Box;
        use core::mem::MaybeUninit;
        use core::ptr::NonNull;

        use super::{allocate, release};

        let drops = Cell::new(0);
        let mut slot = MaybeUninit::<Box<Counted<'_>, Global>>::uninit();
        let room =
            NonNull::new(unsafe { allocate::<Counted<'_>, Global>(slot.as_mut_ptr().cast()) })
                .expect("the global heap makes room");
        unsafe { room.cast::<Counted<'_>>().write(Counted(&drops)) };
        unsafe { release::<Counted<'_>, Global>(slot.as_mut_ptr().cast()) };
        assert_eq!(drops.get(), 0);
    }
}
