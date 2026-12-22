use alloc::alloc::{Allocator, Global};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::{AtLeast, AtLeastBytes, AtLeastDecode, between, reachable};
use crate::allocated::glue;
use crate::engine::{
    AtMost, BYTES_HEAP, TEXT_HEAP, Unbounded, append_bytes, append_bytes_limited, append_text,
    append_text_limited, at_heap, at_heap_limited, drop_fn, empty, finish_at_least, map_bounded,
    new_in, sequence_bounded, string_heap,
};
use crate::limits::Limited;
use crate::schema::{DecKind, Decode, Encode};

impl<const M: usize> AtLeastDecode<'_> for AtLeast<String, M> {
    const DECODE: &'static DecKind = &{
        reachable::<String, M>();
        DecKind::Owned {
            ops: &TEXT_HEAP,
            begin: empty::<String>,
            drop: drop_fn::<String>(),
            append: append_text,
            finish: finish_at_least::<M>,
        }
    };
}

impl<const M: usize, const N: usize> AtLeastDecode<'_> for AtLeast<Limited<String, N>, M> {
    const DECODE: &'static DecKind = &{
        between::<String, M, N>();
        DecKind::Owned {
            ops: &string_heap::<true, AtMost<N>>(),
            begin: empty::<String>,
            drop: drop_fn::<String>(),
            append: append_text_limited::<N>,
            finish: finish_at_least::<M>,
        }
    };
}

impl<'de, T: Decode<'de>, A: Allocator + Default, const M: usize> AtLeastDecode<'de>
    for AtLeast<Vec<T, A>, M>
{
    const DECODE: &'static DecKind = &{
        reachable::<Vec<T, A>, M>();
        DecKind::Seq {
            ops: &sequence_bounded::<true, M, Unbounded>(),
            begin: new_in::<T, A>,
            drop: drop_fn::<Vec<T, A>>(),
            elem: T::DECODE,
            at: at_heap::<T, A>,
        }
    };
}

impl<'de, T: Decode<'de>, A: Allocator + Default, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<Vec<T, A>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<Vec<T, A>, M, N>();
        DecKind::Seq {
            ops: &sequence_bounded::<true, M, AtMost<N>>(),
            begin: new_in::<T, A>,
            drop: drop_fn::<Vec<T, A>>(),
            elem: T::DECODE,
            at: at_heap_limited::<T, A, N>,
        }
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
        DecKind::Map {
            ops: &map_bounded::<true, M, Unbounded>(),
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<BTreeMap<K, V>>(),
            value: V::DECODE,
            glue: &glue::<K, V>(at_heap::<(K, V), Global>),
        }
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
        DecKind::Map {
            ops: &map_bounded::<true, M, AtMost<N>>(),
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<BTreeMap<K, V>>(),
            value: V::DECODE,
            glue: &glue::<K, V>(at_heap_limited::<(K, V), Global, N>),
        }
    };
}

impl<A: Allocator + Default, const M: usize> AtLeastBytes for AtLeast<Vec<u8, A>, M> {
    const DECODE_BYTES: &'static DecKind = &{
        reachable::<Vec<u8, A>, M>();
        DecKind::Owned {
            ops: &BYTES_HEAP,
            begin: new_in::<u8, A>,
            drop: drop_fn::<Vec<u8, A>>(),
            append: append_bytes::<A>,
            finish: finish_at_least::<M>,
        }
    };
}

impl<A: Allocator + Default, const M: usize, const N: usize> AtLeastBytes
    for AtLeast<Limited<Vec<u8, A>, N>, M>
{
    const DECODE_BYTES: &'static DecKind = &{
        between::<Vec<u8, A>, M, N>();
        DecKind::Owned {
            ops: &string_heap::<false, AtMost<N>>(),
            begin: new_in::<u8, A>,
            drop: drop_fn::<Vec<u8, A>>(),
            append: append_bytes_limited::<A, N>,
            finish: finish_at_least::<M>,
        }
    };
}
