use heapless::{LenType, LinearMap, String, Vec};

use super::{AtLeast, AtLeastBytes, AtLeastDecode, between, reachable};
use crate::bounded::{bytes, map, sequence, text};
use crate::engine::{AtMost, Unbounded};
use crate::limits::Limited;
use crate::schema::{DecKind, Decode, Encode};

impl<const CAP: usize, L: LenType, const M: usize> AtLeastDecode<'_>
    for AtLeast<String<CAP, L>, M>
{
    const DECODE: &'static DecKind = &{
        reachable::<String<CAP, L>, M>();
        text::<CAP, L, M, Unbounded>()
    };
}

impl<const CAP: usize, L: LenType, const M: usize, const N: usize> AtLeastDecode<'_>
    for AtLeast<Limited<String<CAP, L>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<String<CAP, L>, M, N>();
        text::<CAP, L, M, AtMost<N>>()
    };
}

impl<'de, T: Decode<'de>, const CAP: usize, L: LenType, const M: usize> AtLeastDecode<'de>
    for AtLeast<Vec<T, CAP, L>, M>
{
    const DECODE: &'static DecKind = &{
        reachable::<Vec<T, CAP, L>, M>();
        sequence::<T, CAP, L, M, Unbounded>()
    };
}

impl<'de, T: Decode<'de>, const CAP: usize, L: LenType, const M: usize, const N: usize>
    AtLeastDecode<'de> for AtLeast<Limited<Vec<T, CAP, L>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<Vec<T, CAP, L>, M, N>();
        sequence::<T, CAP, L, M, AtMost<N>>()
    };
}

impl<'de, K, V, const CAP: usize, const M: usize> AtLeastDecode<'de>
    for AtLeast<LinearMap<K, V, CAP>, M>
where
    LinearMap<K, V, CAP>: Decode<'de>,
    K: Decode<'de> + Encode + Eq,
    V: Decode<'de>,
{
    const DECODE: &'static DecKind = &{
        reachable::<LinearMap<K, V, CAP>, M>();
        map::<K, V, CAP, M, Unbounded>()
    };
}

impl<'de, K, V, const CAP: usize, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<LinearMap<K, V, CAP>, N>, M>
where
    LinearMap<K, V, CAP>: Decode<'de>,
    K: Decode<'de> + Encode + Eq,
    V: Decode<'de>,
{
    const DECODE: &'static DecKind = &{
        between::<LinearMap<K, V, CAP>, M, N>();
        map::<K, V, CAP, M, AtMost<N>>()
    };
}

impl<const CAP: usize, L: LenType, const M: usize> AtLeastBytes for AtLeast<Vec<u8, CAP, L>, M> {
    const DECODE_BYTES: &'static DecKind = &{
        reachable::<Vec<u8, CAP, L>, M>();
        bytes::<CAP, L, M, Unbounded>()
    };
}

impl<const CAP: usize, L: LenType, const M: usize, const N: usize> AtLeastBytes
    for AtLeast<Limited<Vec<u8, CAP, L>, N>, M>
{
    const DECODE_BYTES: &'static DecKind = &{
        between::<Vec<u8, CAP, L>, M, N>();
        bytes::<CAP, L, M, AtMost<N>>()
    };
}
