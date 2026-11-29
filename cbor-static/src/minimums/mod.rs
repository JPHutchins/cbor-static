#![deny(unsafe_code)]
//! `#[cbor(min_len = M)]`: the kinds a field takes under it, alone or beside `max_len = N`, which a
//! type without such fields never names. It bounds the same types [`Limit`] lists, by the same
//! `len()`.

use core::marker::PhantomData;

use crate::engine::{DECODE_OPTION, at_least, bytes_at_least, bytes_between, drop_fn, none, some};
use crate::engine::{str_at_least, str_between};
use crate::limits::{Limit, Limited, allowed, encode_limited};
use crate::schema::{DecKind, Decode, EncKind, Payload};

/// The kinds of a `T` field under `min_len = M`; `T` is `Limited<U, N>` when `max_len = N` bounds
/// it too.
pub struct AtLeast<T, const M: usize>(PhantomData<T>);

/// An `AtLeast` field's kind for decoding.
#[diagnostic::on_unimplemented(message = "`min_len` does not bound this field's type")]
pub trait AtLeastDecode<'de> {
    const DECODE: &'static DecKind;
}

/// The decoding of `#[cbor(bytes)]` under `min_len = M`.
pub trait AtLeastBytes {
    const DECODE_BYTES: &'static DecKind;
}

/// `inner`, a `T` field's own kind or its byte string's, behind the check of its length against
/// `min_len = M`.
#[must_use]
pub const fn encode_at_least<T: Limit, const M: usize>(inner: &'static EncKind) -> EncKind {
    reachable::<T, M>();
    EncKind::admitted(inner, at_least::<T, M>)
}

/// `at_least`, a `T` field's kind under `min_len = M`, behind the check of `max_len = N`: a longer
/// value is over the limit, a shorter one out of range.
#[must_use]
pub const fn encode_between<T: Limit, const M: usize, const N: usize>(
    at_least: &'static EncKind,
) -> EncKind {
    between::<T, M, N>();
    encode_limited::<T, N>(at_least)
}

const fn reachable<T: Limit, const M: usize>() {
    assert!(M > 0, "cbor-static: `min_len = 0` admits every length");
    assert!(
        M <= T::BUILT_IN,
        "cbor-static: `min_len` is above the field type's own limit"
    );
}

const fn between<T: Limit, const M: usize, const N: usize>() {
    reachable::<T, M>();
    assert!(M <= N, "cbor-static: `min_len` is above `max_len`");
    allowed::<T, N>();
}

impl<'de: 'a, 'a, const M: usize> AtLeastDecode<'de> for AtLeast<&'a str, M> {
    const DECODE: &'static DecKind = &{
        reachable::<&str, M>();
        borrowed(str_at_least::<M>())
    };
}

impl<'de: 'a, 'a, const M: usize> AtLeastDecode<'de> for AtLeast<&'a [u8], M> {
    const DECODE: &'static DecKind = &{
        reachable::<&[u8], M>();
        borrowed(bytes_at_least::<M>())
    };
}

impl<'de: 'a, 'a, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<&'a str, N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<&str, M, N>();
        borrowed(str_between::<M, N>())
    };
}

impl<'de: 'a, 'a, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<&'a [u8], N>, M>
{
    const DECODE: &'static DecKind = &{
        between::<&[u8], M, N>();
        borrowed(bytes_between::<M, N>())
    };
}

/// `T`'s `Option` around the bounded `T`: a `None` has no length to bound.
impl<'de, T: Decode<'de>, const M: usize> AtLeastDecode<'de> for AtLeast<Option<T>, M>
where
    AtLeast<T, M>: AtLeastDecode<'de>,
{
    const DECODE: &'static DecKind = &optional::<T>(<AtLeast<T, M> as AtLeastDecode<'de>>::DECODE);
}

impl<'de, T: Decode<'de>, const M: usize, const N: usize> AtLeastDecode<'de>
    for AtLeast<Limited<Option<T>, N>, M>
where
    AtLeast<Limited<T, N>, M>: AtLeastDecode<'de>,
{
    const DECODE: &'static DecKind =
        &optional::<T>(<AtLeast<Limited<T, N>, M> as AtLeastDecode<'de>>::DECODE);
}

const fn borrowed(decode: crate::engine::DecodeFn) -> DecKind {
    DecKind::Leaf {
        decode,
        default: None,
        drop: None,
        payload: Payload::Taken,
    }
}

const fn optional<'de, T: Decode<'de>>(bounded: &'static DecKind) -> DecKind {
    DecKind::Option {
        ops: &DECODE_OPTION,
        default: Some(none::<T>),
        drop: drop_fn::<Option<T>>(),
        some: bounded,
        assemble: some::<T>,
    }
}

#[cfg(feature = "heapless")]
mod bounded;

#[cfg(feature = "alloc")]
mod allocated;
