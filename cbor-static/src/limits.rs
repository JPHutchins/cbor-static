#![deny(unsafe_code)]
//! `#[cbor(max_len = N)]`: the types whose `len()` it bounds, and the kinds a field of
//! one takes under it, which a type without such fields never names.

use core::marker::PhantomData;

use crate::engine::{AtMost, DECODE_OPTION, DecodeFn, dec_within, drop_fn, limited, none, some};
use crate::schema::{DecKind, Decode, EncKind, Payload};
use crate::sizes::{MaxEncodedLen, container_len, larger};

/// A type whose `len()` a field's `max_len` bounds: bytes for strings, elements for sequences,
/// entries for maps.
#[diagnostic::on_unimplemented(
    message = "`max_len` and `min_len` do not bound `{Self}`",
    note = "it bounds `&str`, `&[u8]`, alloc or heapless `String` and `Vec`, `BTreeMap`, heapless `LinearMap`, and an `Option` of one"
)]
pub trait Limit {
    /// The longest `len()` the type itself allows.
    const BUILT_IN: usize;
    fn length(&self) -> usize;

    /// Whether `min_len = min` admits the value.
    fn reaches(&self, min: usize) -> bool {
        self.length() >= min
    }
}

/// The kinds and bound of a `T` field under `max_len = N`.
pub struct Limited<T, const N: usize>(PhantomData<T>);

/// A `Limited` field's kind for decoding.
#[diagnostic::on_unimplemented(message = "`max_len` does not bound this field's type")]
pub trait LimitedDecode<'de> {
    const DECODE: &'static DecKind;
}

/// The kinds of an `#[cbor(other, max_len = N)]` field, which takes at most `N` entries. Sealed, as
/// [`crate::Other`] is.
///
/// ```compile_fail,E0277
/// struct Mine;
///
/// impl cbor_static::__private::LimitedOther for Mine {
///     const ENCODE_OTHER: &'static cbor_static::__private::EncKind =
///         &cbor_static::__private::ENCODE_SKIPPED;
///     const DECODE_OTHER: &'static cbor_static::__private::DecKind =
///         <cbor_static::Skipped as cbor_static::Other>::DECODE_OTHER;
/// }
/// ```
#[diagnostic::on_unimplemented(message = "`max_len` does not bound an `other` field of this type")]
pub trait LimitedOther: crate::schema::sealed::LimitedOther {
    const ENCODE_OTHER: &'static EncKind;
    const DECODE_OTHER: &'static DecKind;
}

/// `inner`, a `T` field's own kind or its byte string's, behind the check of its length against
/// `max_len = N`.
#[must_use]
pub const fn encode_limited<T: Limit, const N: usize>(inner: &'static EncKind) -> EncKind {
    allowed::<T, N>();
    EncKind::limited(inner, limited::<T, N>)
}

/// `len()` itself, under the type's own limit.
macro_rules! limit {
    ($([$($generics:tt)*] $ty:ty => $built_in:expr),+ $(,)?) => {$(
        impl<$($generics)*> $crate::limits::Limit for $ty {
            const BUILT_IN: usize = $built_in;
            fn length(&self) -> usize {
                self.len()
            }
        }
    )+};
}

limit!([] &str => usize::MAX, [] &[u8] => usize::MAX);

/// A `None` is no longer than any limit.
impl<T: Limit> Limit for Option<T> {
    const BUILT_IN: usize = T::BUILT_IN;
    fn length(&self) -> usize {
        self.as_ref().map_or(0, T::length)
    }

    /// A `None` has no length to bound.
    fn reaches(&self, min: usize) -> bool {
        self.as_ref().is_none_or(|value| value.reaches(min))
    }
}

impl<'de: 'a, 'a, const N: usize> LimitedDecode<'de> for Limited<&'a str, N> {
    const DECODE: &'static DecKind = &borrowed(dec_within::<true, 0, AtMost<N>>);
}

impl<'de: 'a, 'a, const N: usize> LimitedDecode<'de> for Limited<&'a [u8], N> {
    const DECODE: &'static DecKind = &borrowed(dec_within::<false, 0, AtMost<N>>);
}

impl<'de, T: Decode<'de>, const N: usize> LimitedDecode<'de> for Limited<Option<T>, N>
where
    Limited<T, N>: LimitedDecode<'de>,
{
    const DECODE: &'static DecKind = &optional::<T>(<Limited<T, N> as LimitedDecode<'de>>::DECODE);
}

impl<const N: usize> MaxEncodedLen for Limited<&str, N> {
    const MAX_ENCODED_LEN: usize = container_len(N, 1);
}

impl<const N: usize> MaxEncodedLen for Limited<&[u8], N> {
    const MAX_ENCODED_LEN: usize = container_len(N, 1);
}

impl<T, const N: usize> MaxEncodedLen for Limited<Option<T>, N>
where
    Limited<T, N>: MaxEncodedLen,
{
    const MAX_ENCODED_LEN: usize = larger(
        <() as MaxEncodedLen>::MAX_ENCODED_LEN,
        <Limited<T, N> as MaxEncodedLen>::MAX_ENCODED_LEN,
    );
}

/// A borrowed string's kind, which `decode` bounds.
pub(crate) const fn borrowed(decode: DecodeFn) -> DecKind {
    DecKind::Leaf {
        decode,
        default: None,
        drop: None,
        payload: Payload::Taken,
    }
}

/// `T`'s `Option`, as [`Decode::OPTION_DECODE`] gives it, around the `bounded` `T`.
pub(crate) const fn optional<'de, T: Decode<'de>>(bounded: &'static DecKind) -> DecKind {
    DecKind::Option {
        ops: &DECODE_OPTION,
        default: Some(none::<T>),
        drop: drop_fn::<Option<T>>(),
        some: bounded,
        assemble: some::<T>,
    }
}

/// The decoding of `#[cbor(bytes)]` under `max_len = N`.
pub trait LimitedBytes {
    const DECODE_BYTES: &'static DecKind;
}

pub(crate) const fn allowed<T: Limit, const N: usize>() {
    assert!(
        N <= T::BUILT_IN,
        "cbor-static: `max_len` is above the field type's own limit"
    );
}

#[cfg(feature = "heapless")]
mod bounded {
    use heapless::{LenType, LinearMap, String, Vec};

    use super::{Limited, LimitedBytes, LimitedDecode, allowed};
    use crate::bounded::glue;
    use crate::engine::{
        AtMost, append_string, append_vec, at, drop_fn, empty, finish_at_least, map_bounded,
        sequence_bounded, string_bounded,
    };
    use crate::schema::{DecKind, Decode, Encode};
    use crate::sizes::{MaxEncodedLen, container_len};

    limit!(
        [const CAP: usize, L: LenType] String<CAP, L> => CAP,
        [T, const CAP: usize, L: LenType] Vec<T, CAP, L> => CAP,
        [K: Eq, V, const CAP: usize] LinearMap<K, V, CAP> => CAP,
    );

    impl<const CAP: usize, L: LenType, const N: usize> LimitedDecode<'_>
        for Limited<String<CAP, L>, N>
    {
        const DECODE: &'static DecKind = &{
            allowed::<String<CAP, L>, N>();
            DecKind::Owned {
                ops: &string_bounded::<true, AtMost<N>>(),
                begin: empty::<String<CAP, L>>,
                drop: drop_fn::<String<CAP, L>>(),
                append: append_string::<CAP, L, AtMost<N>>,
                finish: finish_at_least::<0>,
            }
        };
    }

    impl<'de, T: Decode<'de>, const CAP: usize, L: LenType, const N: usize> LimitedDecode<'de>
        for Limited<Vec<T, CAP, L>, N>
    {
        const DECODE: &'static DecKind = &{
            allowed::<Vec<T, CAP, L>, N>();
            DecKind::Seq {
                ops: &sequence_bounded::<false, 0, AtMost<N>>(),
                begin: empty::<Vec<T, CAP, L>>,
                drop: drop_fn::<Vec<T, CAP, L>>(),
                elem: T::DECODE,
                at: at::<T, CAP, L, AtMost<N>>,
            }
        };
    }

    impl<'de, K, V, const CAP: usize, const N: usize> LimitedDecode<'de>
        for Limited<LinearMap<K, V, CAP>, N>
    where
        LinearMap<K, V, CAP>: Decode<'de>,
        K: Decode<'de> + Encode + Eq,
        V: Decode<'de>,
    {
        const DECODE: &'static DecKind = &{
            allowed::<LinearMap<K, V, CAP>, N>();
            DecKind::Map {
                ops: &map_bounded::<false, 0, AtMost<N>>(),
                key: <K as Decode<'de>>::DECODE,
                drop: drop_fn::<LinearMap<K, V, CAP>>(),
                value: V::DECODE,
                glue: &glue::<K, V, CAP>(at::<(K, V), CAP, usize, AtMost<N>>),
            }
        };
    }

    impl<const CAP: usize, L: LenType, const N: usize> LimitedBytes for Limited<Vec<u8, CAP, L>, N> {
        const DECODE_BYTES: &'static DecKind = &{
            allowed::<Vec<u8, CAP, L>, N>();
            DecKind::Owned {
                ops: &string_bounded::<false, AtMost<N>>(),
                begin: empty::<Vec<u8, CAP, L>>,
                drop: drop_fn::<Vec<u8, CAP, L>>(),
                append: append_vec::<CAP, L, AtMost<N>>,
                finish: finish_at_least::<0>,
            }
        };
    }

    impl<const CAP: usize, L: LenType, const N: usize> MaxEncodedLen for Limited<String<CAP, L>, N> {
        const MAX_ENCODED_LEN: usize = container_len(N, 1);
    }

    impl<T: MaxEncodedLen, const CAP: usize, L: LenType, const N: usize> MaxEncodedLen
        for Limited<Vec<T, CAP, L>, N>
    {
        const MAX_ENCODED_LEN: usize = container_len(N, T::MAX_ENCODED_LEN);
    }

    impl<K: MaxEncodedLen, V: MaxEncodedLen, const CAP: usize, const N: usize> MaxEncodedLen
        for Limited<LinearMap<K, V, CAP>, N>
    {
        const MAX_ENCODED_LEN: usize = container_len(N, K::MAX_ENCODED_LEN + V::MAX_ENCODED_LEN);
    }
}

#[cfg(feature = "alloc")]
mod allocated {
    use alloc::alloc::{Allocator, Global};
    use alloc::collections::BTreeMap;
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{Limited, LimitedBytes, LimitedDecode};
    use crate::allocated::glue;
    use crate::engine::{
        AtMost, append_bytes, append_text, at_heap, drop_fn, empty, finish_at_least, map_bounded,
        new_in, sequence_bounded, string_heap,
    };
    use crate::schema::{DecKind, Decode, Encode};
    use crate::sizes::{MaxEncodedLen, container_len};

    limit!(
        [] String => usize::MAX,
        [T, A: Allocator] Vec<T, A> => usize::MAX,
        [K, V] BTreeMap<K, V> => usize::MAX,
    );

    impl<const N: usize> LimitedDecode<'_> for Limited<String, N> {
        const DECODE: &'static DecKind = &DecKind::Owned {
            ops: &string_heap::<true, AtMost<N>>(),
            begin: empty::<String>,
            drop: drop_fn::<String>(),
            append: append_text::<AtMost<N>>,
            finish: finish_at_least::<0>,
        };
    }

    impl<'de, T: Decode<'de>, A: Allocator + Default, const N: usize> LimitedDecode<'de>
        for Limited<Vec<T, A>, N>
    {
        const DECODE: &'static DecKind = &DecKind::Seq {
            ops: &sequence_bounded::<true, 0, AtMost<N>>(),
            begin: new_in::<T, A>,
            drop: drop_fn::<Vec<T, A>>(),
            elem: T::DECODE,
            at: at_heap::<T, A, AtMost<N>>,
        };
    }

    impl<A: Allocator + Default, const N: usize> LimitedBytes for Limited<Vec<u8, A>, N> {
        const DECODE_BYTES: &'static DecKind = &DecKind::Owned {
            ops: &string_heap::<false, AtMost<N>>(),
            begin: new_in::<u8, A>,
            drop: drop_fn::<Vec<u8, A>>(),
            append: append_bytes::<A, AtMost<N>>,
            finish: finish_at_least::<0>,
        };
    }

    impl<'de, K, V, const N: usize> LimitedDecode<'de> for Limited<BTreeMap<K, V>, N>
    where
        BTreeMap<K, V>: Decode<'de>,
        K: Decode<'de> + Encode + Ord,
        V: Decode<'de>,
    {
        const DECODE: &'static DecKind = &DecKind::Map {
            ops: &map_bounded::<true, 0, AtMost<N>>(),
            key: <K as Decode<'de>>::DECODE,
            drop: drop_fn::<BTreeMap<K, V>>(),
            value: V::DECODE,
            glue: &glue::<K, V>(at_heap::<(K, V), Global, AtMost<N>>),
        };
    }

    impl<const N: usize> MaxEncodedLen for Limited<String, N> {
        const MAX_ENCODED_LEN: usize = container_len(N, 1);
    }

    impl<T: MaxEncodedLen, A: Allocator, const N: usize> MaxEncodedLen for Limited<Vec<T, A>, N> {
        const MAX_ENCODED_LEN: usize = container_len(N, T::MAX_ENCODED_LEN);
    }

    impl<K: MaxEncodedLen, V: MaxEncodedLen, const N: usize> MaxEncodedLen
        for Limited<BTreeMap<K, V>, N>
    {
        const MAX_ENCODED_LEN: usize = container_len(N, K::MAX_ENCODED_LEN + V::MAX_ENCODED_LEN);
    }
}
