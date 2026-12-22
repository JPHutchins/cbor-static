use alloc::alloc::Allocator;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::{AtLeast, AtLeastBytes, AtLeastDecode, between, reachable};
use crate::allocated::{bytes, map, sequence, text};
use crate::engine::{AtMost, Unbounded};
use crate::limits::Limited;
use crate::schema::{DecKind, Decode, Encode};

impl<const M: usize> AtLeastDecode<'_> for AtLeast<String, M> {
    const DECODE: &'static DecKind = &{
        reachable::<String, M>();
        text::<M, Unbounded>()
    };
}

impl<const M: usize, const N: usize> AtLeastDecode<'_> for AtLeast<Limited<String, N>, M> {
    const DECODE: &'static DecKind = &{
        between::<String, M, N>();
        text::<M, AtMost<N>>()
    };
}

impl<'de, T: Decode<'de>, A: Allocator + Default, const M: usize> AtLeastDecode<'de>
    for AtLeast<Vec<T, A>, M>
{
    const DECODE: &'static DecKind = &{
        reachable::<Vec<T, A>, M>();
        sequence::<T, A, M, Unbounded>()
    };
}

impl<'de, T: Decode<'de>, A: Allocator + Default, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<Vec<T, A>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<Vec<T, A>, M, N>();
        sequence::<T, A, M, AtMost<N>>()
    };
}

impl<'de, K, V, const M: usize> AtLeastDecode<'de> for AtLeast<BTreeMap<K, V>, M>
where
    BTreeMap<K, V>: Decode<'de>,
    K: Decode<'de> + Encode + Ord,
    V: Decode<'de>,
{
    const DECODE: &'static DecKind = &{
        reachable::<BTreeMap<K, V>, M>();
        map::<K, V, M, Unbounded>()
    };
}

impl<'de, K, V, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<BTreeMap<K, V>, N>, M>
where
    BTreeMap<K, V>: Decode<'de>,
    K: Decode<'de> + Encode + Ord,
    V: Decode<'de>,
{
    const DECODE: &'static DecKind = &{
        between::<BTreeMap<K, V>, M, N>();
        map::<K, V, M, AtMost<N>>()
    };
}

impl<A: Allocator + Default, const M: usize> AtLeastBytes for AtLeast<Vec<u8, A>, M> {
    const DECODE_BYTES: &'static DecKind = &{
        reachable::<Vec<u8, A>, M>();
        bytes::<A, M, Unbounded>()
    };
}

impl<A: Allocator + Default, const M: usize, const N: usize> AtLeastBytes
    for AtLeast<Limited<Vec<u8, A>, N>, M>
{
    const DECODE_BYTES: &'static DecKind = &{
        between::<Vec<u8, A>, M, N>();
        bytes::<A, M, AtMost<N>>()
    };
}
