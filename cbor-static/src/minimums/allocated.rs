use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::{AtLeast, AtLeastBytes, AtLeastDecode, between, reachable};
use crate::allocated::glue;
use crate::engine::{
    AtLeastForms, BYTES_HEAP, BetweenForms, HeapLimited, TEXT_HEAP, append_bytes,
    append_bytes_limited, append_text, append_text_limited, at_heap, at_heap_limited, drop_fn,
    empty, finish_at_least,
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
            ops: &HeapLimited::<N>::TEXT,
            begin: empty::<String>,
            drop: drop_fn::<String>(),
            append: append_text_limited::<N>,
            finish: finish_at_least::<M>,
        }
    };
}

impl<'de, T: Decode<'de>, const M: usize> AtLeastDecode<'de> for AtLeast<Vec<T>, M> {
    const DECODE: &'static DecKind = &{
        reachable::<Vec<T>, M>();
        DecKind::Seq {
            ops: &AtLeastForms::<M>::SEQ_HEAP,
            begin: empty::<Vec<T>>,
            drop: drop_fn::<Vec<T>>(),
            elem: T::DECODE,
            at: at_heap::<T>,
        }
    };
}

impl<'de, T: Decode<'de>, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<Vec<T>, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<Vec<T>, M, N>();
        DecKind::Seq {
            ops: &BetweenForms::<M, N>::SEQ_HEAP,
            begin: empty::<Vec<T>>,
            drop: drop_fn::<Vec<T>>(),
            elem: T::DECODE,
            at: at_heap_limited::<T, N>,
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
            ops: &AtLeastForms::<M>::BTREE_MAP,
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<BTreeMap<K, V>>(),
            value: V::DECODE,
            glue: &glue::<K, V>(at_heap::<(K, V)>),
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
            ops: &BetweenForms::<M, N>::BTREE_MAP,
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<BTreeMap<K, V>>(),
            value: V::DECODE,
            glue: &glue::<K, V>(at_heap_limited::<(K, V), N>),
        }
    };
}

impl<const M: usize> AtLeastBytes for AtLeast<Vec<u8>, M> {
    const DECODE_BYTES: &'static DecKind = &{
        reachable::<Vec<u8>, M>();
        DecKind::Owned {
            ops: &BYTES_HEAP,
            begin: empty::<Vec<u8>>,
            drop: drop_fn::<Vec<u8>>(),
            append: append_bytes,
            finish: finish_at_least::<M>,
        }
    };
}

impl<const M: usize, const N: usize> AtLeastBytes for AtLeast<Limited<Vec<u8>, N>, M> {
    const DECODE_BYTES: &'static DecKind = &{
        between::<Vec<u8>, M, N>();
        DecKind::Owned {
            ops: &HeapLimited::<N>::BYTES,
            begin: empty::<Vec<u8>>,
            drop: drop_fn::<Vec<u8>>(),
            append: append_bytes_limited::<N>,
            finish: finish_at_least::<M>,
        }
    };
}
