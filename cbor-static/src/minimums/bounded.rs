use heapless::{LenType, LinearMap, String, Vec};

use super::{AtLeast, AtLeastBytes, AtLeastDecode, between, reachable};
use crate::bounded::glue;
use crate::engine::{
    AtMost, BYTES_OWNED, TEXT_OWNED, Unbounded, append_string, append_vec, at, drop_fn, empty,
    finish_at_least, map_bounded, sequence_bounded, string_bounded,
};
use crate::limits::Limited;
use crate::schema::{DecKind, Decode, Encode};

impl<const CAP: usize, L: LenType, const M: usize> AtLeastDecode<'_>
    for AtLeast<String<CAP, L>, M>
{
    const DECODE: &'static DecKind = &{
        reachable::<String<CAP, L>, M>();
        DecKind::Owned {
            ops: &TEXT_OWNED,
            begin: empty::<String<CAP, L>>,
            drop: drop_fn::<String<CAP, L>>(),
            append: append_string::<CAP, L, Unbounded>,
            finish: finish_at_least::<M>,
        }
    };
}

impl<const CAP: usize, L: LenType, const M: usize, const N: usize> AtLeastDecode<'_>
    for AtLeast<Limited<String<CAP, L>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<String<CAP, L>, M, N>();
        DecKind::Owned {
            ops: &string_bounded::<true, AtMost<N>>(),
            begin: empty::<String<CAP, L>>,
            drop: drop_fn::<String<CAP, L>>(),
            append: append_string::<CAP, L, AtMost<N>>,
            finish: finish_at_least::<M>,
        }
    };
}

impl<'de, T: Decode<'de>, const CAP: usize, L: LenType, const M: usize> AtLeastDecode<'de>
    for AtLeast<Vec<T, CAP, L>, M>
{
    const DECODE: &'static DecKind = &{
        reachable::<Vec<T, CAP, L>, M>();
        DecKind::Seq {
            ops: &sequence_bounded::<false, M, Unbounded>(),
            begin: empty::<Vec<T, CAP, L>>,
            drop: drop_fn::<Vec<T, CAP, L>>(),
            elem: T::DECODE,
            at: at::<T, CAP, L, Unbounded>,
        }
    };
}

impl<'de, T: Decode<'de>, const CAP: usize, L: LenType, const M: usize, const N: usize>
    AtLeastDecode<'de> for AtLeast<Limited<Vec<T, CAP, L>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<Vec<T, CAP, L>, M, N>();
        DecKind::Seq {
            ops: &sequence_bounded::<false, M, AtMost<N>>(),
            begin: empty::<Vec<T, CAP, L>>,
            drop: drop_fn::<Vec<T, CAP, L>>(),
            elem: T::DECODE,
            at: at::<T, CAP, L, AtMost<N>>,
        }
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
        DecKind::Map {
            ops: &map_bounded::<false, M, Unbounded>(),
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<LinearMap<K, V, CAP>>(),
            value: V::DECODE,
            glue: &glue::<K, V, CAP>(at::<(K, V), CAP, usize, Unbounded>),
        }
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
        DecKind::Map {
            ops: &map_bounded::<false, M, AtMost<N>>(),
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<LinearMap<K, V, CAP>>(),
            value: V::DECODE,
            glue: &glue::<K, V, CAP>(at::<(K, V), CAP, usize, AtMost<N>>),
        }
    };
}

impl<const CAP: usize, L: LenType, const M: usize> AtLeastBytes for AtLeast<Vec<u8, CAP, L>, M> {
    const DECODE_BYTES: &'static DecKind = &{
        reachable::<Vec<u8, CAP, L>, M>();
        DecKind::Owned {
            ops: &BYTES_OWNED,
            begin: empty::<Vec<u8, CAP, L>>,
            drop: drop_fn::<Vec<u8, CAP, L>>(),
            append: append_vec::<CAP, L, Unbounded>,
            finish: finish_at_least::<M>,
        }
    };
}

impl<const CAP: usize, L: LenType, const M: usize, const N: usize> AtLeastBytes
    for AtLeast<Limited<Vec<u8, CAP, L>, N>, M>
{
    const DECODE_BYTES: &'static DecKind = &{
        between::<Vec<u8, CAP, L>, M, N>();
        DecKind::Owned {
            ops: &string_bounded::<false, AtMost<N>>(),
            begin: empty::<Vec<u8, CAP, L>>,
            drop: drop_fn::<Vec<u8, CAP, L>>(),
            append: append_vec::<CAP, L, AtMost<N>>,
            finish: finish_at_least::<M>,
        }
    };
}
