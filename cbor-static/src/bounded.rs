#![deny(unsafe_code)]
//! Fixed-capacity containers from heapless 0.9, behind feature `heapless`.

use heapless::{LenType, LinearMap, String, Vec};

use crate::engine::{
    AtFn, Bound, DECODE_SPLICED, ENCODE_LINEAR_MAP, ENCODE_SEQ, ENCODE_SPLICED, Unbounded, at,
    drop_fn, empty, enc_string, enc_view, entry, finish_at_least, len_of, string_bounded, view,
};
use crate::lead::Lead;
use crate::schema::{ByteString, DecKind, Decode, EncKind, Encode, MapGlue, Order, sealed};
use crate::sizes::ByteCapacity;
use crate::stack::{Level, Twice, Widest, deeper};

#[allow(unsafe_code)]
unsafe impl<T: Encode, const N: usize, L: LenType> Encode for Vec<T, N, L> {
    const ENCODE: &'static EncKind = &EncKind::Seq {
        ops: &ENCODE_SEQ,
        elem: T::ENCODE,
        stride: size_of::<T>(),
        view: view::<T, N, L>,
    };
    const SPLICED_ENCODE: &'static EncKind = &EncKind::Seq {
        ops: &ENCODE_SPLICED,
        elem: T::GROUP_ENCODE,
        stride: size_of::<T>(),
        view: view::<T, N, L>,
    };
    type Stack = Level<T::Stack>;
    const MAX_DEPTH: usize = 1 + T::MAX_DEPTH;
    const ORDER: Order = T::ORDER;
}

/// An array of up to `N` elements, each decoded in place; without `#[cbor(bytes)]`, a `Vec<u8>` is
/// one too, as in serde.
///
/// ```
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let values: &mut heapless::Vec<u16, 4, u8> = cbor_static::decode_into(b"\x9f\x01\x19\x01\x00\xff", &mut slot)?;
/// assert_eq!(values, &[1, 256]);
///
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&*values, &mut out)?;
/// assert_eq!(&out[..len], b"\x82\x01\x19\x01\x00");
///
/// let mut slot = core::mem::MaybeUninit::<heapless::Vec<u16, 1>>::uninit();
/// assert_eq!(
///     cbor_static::decode_into(b"\x82\x01\x02", &mut slot).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::OutOfRange)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Flattened as a `#[cbor(sequence)]` struct's last field, an alloc `Vec`'s too, its elements are
/// `array` structs whose fields follow one another as items, until the input ends or an item
/// starts no element. An element's `skip_serializing_if` field is present when the next item's head
/// starts its value, which then starts no item the fields it may stand before start, the next
/// element's first among them:
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(array)]
/// struct Ead<'a> {
///     label: i64,
///     #[serde(skip_serializing_if = "Option::is_none")]
///     value: Option<&'a [u8]>,
/// }
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[cbor(sequence)]
/// struct Message<'a> {
///     method: u8,
///     #[cbor(flatten)]
///     ead: heapless::Vec<Ead<'a>, 4>,
/// }
///
/// let message = cbor_static::from_sequence::<Message>(b"\x01\x05\x20\x41\x00")?;
/// assert_eq!(
///     message.ead.as_slice(),
///     [Ead { label: 5, value: None }, Ead { label: -1, value: Some(b"\x00") }]
/// );
/// assert!(cbor_static::from_sequence::<Message>(b"\x01")?.ead.is_empty());
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// ```compile_fail,E0080
/// #[derive(cbor_static::Decode)]
/// #[cbor(array)]
/// struct Ead {
///     label: i64,
///     #[serde(skip_serializing_if = "Option::is_none")]
///     value: Option<i64>,
/// }
///
/// #[derive(cbor_static::Decode)]
/// #[cbor(sequence)]
/// struct Message {
///     method: u8,
///     #[cbor(flatten)]
///     ead: heapless::Vec<Ead, 4>,
/// }
///
/// let _ = cbor_static::from_sequence::<Message>(b"\x01\x05");
/// ```
#[allow(unsafe_code)]
unsafe impl<'de, T: Decode<'de>, const N: usize, L: LenType> Decode<'de> for Vec<T, N, L> {
    const DECODE: &'static DecKind = &sequence::<T, N, L, 0, Unbounded>();
    const SPLICED_DECODE: &'static DecKind = &DecKind::Seq {
        ops: &DECODE_SPLICED,
        begin: empty::<Self>,
        drop: drop_fn::<Self>(),
        elem: T::GROUP_DECODE,
        at: at::<T, N, L, Unbounded>,
    };
    type Stack = Level<T::Stack>;
    const MAX_DEPTH: usize = 1 + T::MAX_DEPTH;
    type OptionStack = Level<Self::Stack>;
    const LEAD: Lead = Lead::ARRAY;
    const CONTIGUOUS: bool = T::CONTIGUOUS;
    const NESTED_DECODERS: usize = T::NESTED_DECODERS;
}

/// A map of its entries in their order; under a deterministic root, in their keys' order,
/// found as each entry is written by encoding the keys on room the map's stack keeps for two of
/// `K`'s encoders, which is none for a scalar or string key.
///
/// ```
/// use heapless::LinearMap;
///
/// #[derive(cbor_static::Encode)]
/// #[cbor(deterministic)]
/// struct Sorted(LinearMap<u16, bool, 4>);
///
/// let map: LinearMap<u16, bool, 4> = [(1000, true), (5, false)].into_iter().collect();
/// let mut out = [0u8; 8];
/// let len = cbor_static::to_slice(&map, &mut out)?;
/// assert_eq!(&out[..len], b"\xa2\x19\x03\xe8\xf5\x05\xf4");
/// let len = cbor_static::to_slice(&Sorted(map), &mut out)?;
/// assert_eq!(&out[..len], b"\xa2\x05\xf4\x19\x03\xe8\xf5");
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[allow(unsafe_code)]
unsafe impl<K: Encode + Eq, V: Encode, const N: usize> Encode for LinearMap<K, V, N> {
    const ENCODE: &'static EncKind = &EncKind::Map {
        ops: &ENCODE_LINEAR_MAP,
        key: K::ENCODE,
        value: V::ENCODE,
        len: len_of::<K, V, N>,
        entry: entry::<K, V, N>,
    };
    type Stack = Level<Widest<Widest<K::Stack, V::Stack>, Twice<K::Stack>>>;
    const MAX_DEPTH: usize = 1 + deeper(deeper(K::MAX_DEPTH, V::MAX_DEPTH), 2 * K::MAX_DEPTH);
    const ORDER: Order = K::ORDER.join(V::ORDER);
}

/// A map of up to `N` entries, in input order, whose keys differ. Under `Strict`, each key's
/// encoding must also sort after the one before it: comparing them encodes both keys, on room the
/// map's own stack keeps for two of `K`'s encoders, which is none for a scalar or string key.
///
/// ```
/// use heapless::LinearMap;
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let map: &mut LinearMap<u8, bool, 4> = cbor_static::decode_into(b"\xa2\x02\xf5\x01\xf4", &mut slot)?;
/// assert_eq!(map.iter().collect::<heapless::Vec<_, 4>>(), [(&2, &true), (&1, &false)]);
///
/// let mut slot = core::mem::MaybeUninit::<LinearMap<u8, bool, 4>>::uninit();
/// assert_eq!(
///     cbor_static::decode_into(b"\xa2\x01\xf5\x01\xf4", &mut slot).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::DuplicateKey)
/// );
///
/// assert_eq!(
///     cbor_static::decode_strict_into(b"\xa2\x01\xf5\x01\xf4", &mut slot).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::NotDeterministic)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// As [`crate::RawCbor`], 0.0 and -0.0 are equal, though their encodings rise:
///
/// ```
/// use cbor_static::RawCbor;
/// use heapless::LinearMap;
///
/// let mut slot = core::mem::MaybeUninit::<LinearMap<RawCbor, bool, 4>>::uninit();
/// assert_eq!(
///     cbor_static::decode_strict_into(b"\xa2\xf9\x00\x00\xf5\xf9\x80\x00\xf4", &mut slot)
///         .map(|_| ())
///         .map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::DuplicateKey)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[allow(unsafe_code)]
unsafe impl<'de, K: Decode<'de> + Encode + Eq, V: Decode<'de>, const N: usize> Decode<'de>
    for LinearMap<K, V, N>
{
    const DECODE: &'static DecKind = &map::<K, V, N, 0, Unbounded>();
    type Stack =
        Level<Widest<Widest<<K as Decode<'de>>::Stack, V::Stack>, Twice<<K as Encode>::Stack>>>;
    const MAX_DEPTH: usize = 1 + deeper(
        deeper(<K as Decode<'de>>::MAX_DEPTH, V::MAX_DEPTH),
        2 * <K as Encode>::MAX_DEPTH,
    );
    type OptionStack = Level<Self::Stack>;
    const LEAD: Lead = Lead::MAP;
    const CONTIGUOUS: bool = <K as Decode<'de>>::CONTIGUOUS || V::CONTIGUOUS;
    const NESTED_DECODERS: usize = deeper(<K as Decode<'de>>::NESTED_DECODERS, V::NESTED_DECODERS);
}

#[allow(unsafe_code)]
unsafe impl<const N: usize, L: LenType> Encode for String<N, L> {
    const ENCODE: &'static EncKind = &EncKind::Leaf {
        encode: enc_string::<N, L>,
        absent: None,
    };
    type Stack = ();
    const MAX_DEPTH: usize = 0;
}

/// Any text string of at most `N` bytes, definite or in chunks, which may arrive in chunks of
/// input too.
///
/// ```
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let name: &mut heapless::String<4> = cbor_static::decode_into(b"\x7f\x62ab\x61c\xff", &mut slot)?;
/// assert_eq!(name.as_str(), "abc");
///
/// let mut slot = core::mem::MaybeUninit::<heapless::String<2>>::uninit();
/// assert_eq!(
///     cbor_static::decode_into(b"\x63abc", &mut slot).map_err(|e| e.kind),
///     Err(cbor_static::ErrorKind::OutOfRange)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[allow(unsafe_code)]
unsafe impl<const N: usize, L: LenType> Decode<'_> for String<N, L> {
    const DECODE: &'static DecKind = &text::<N, L, 0, Unbounded>();
    type Stack = ();
    const MAX_DEPTH: usize = 0;
    type OptionStack = Level<()>;
    const LEAD: Lead = Lead::TEXT;
    const CONTIGUOUS: bool = Self::DECODE.takes_payload();
    const NESTED_DECODERS: usize = 0;
}

/// `#[cbor(bytes)]`: any byte string of at most `N` bytes; without it, an array.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Frame {
///     #[cbor(bytes)]
///     payload: heapless::Vec<u8, 8>,
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let frame: &mut Frame = cbor_static::decode_into(b"\xa1\x67payload\x5f\x41\x01\x42\x02\x03\xff", &mut slot)?;
/// assert_eq!(frame.payload, [1, 2, 3]);
///
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice(&*frame, &mut out)?;
/// assert_eq!(&out[..len], b"\xa1\x67payload\x43\x01\x02\x03");
/// # Ok::<(), cbor_static::Error>(())
/// ```
impl<const N: usize, L: LenType> sealed::ByteString for Vec<u8, N, L> {}

impl<const N: usize, L: LenType> ByteString for Vec<u8, N, L> {
    const ENCODE_BYTES: &'static EncKind = &EncKind::Leaf {
        encode: enc_view::<Self>,
        absent: None,
    };
    const DECODE_BYTES: &'static DecKind = &bytes::<N, L, 0, Unbounded>();
    type Stack = ();
    const MAX_DEPTH: usize = 0;
}

impl<const N: usize, L: LenType> ByteCapacity for Vec<u8, N, L> {
    const CAPACITY: usize = N;
}

pub(crate) const fn text<const N: usize, L: LenType, const MIN: usize, MAX: Bound>() -> DecKind {
    use crate::engine::append_string;

    DecKind::Owned {
        ops: const { &string_bounded::<true, MAX>() },
        begin: empty::<String<N, L>>,
        drop: drop_fn::<String<N, L>>(),
        append: append_string::<N, L, MAX>,
        finish: finish_at_least::<MIN>,
    }
}

pub(crate) const fn bytes<const N: usize, L: LenType, const MIN: usize, MAX: Bound>() -> DecKind {
    use crate::engine::append_vec;

    DecKind::Owned {
        ops: const { &string_bounded::<false, MAX>() },
        begin: empty::<Vec<u8, N, L>>,
        drop: drop_fn::<Vec<u8, N, L>>(),
        append: append_vec::<N, L, MAX>,
        finish: finish_at_least::<MIN>,
    }
}

pub(crate) const fn sequence<
    'de,
    T: Decode<'de>,
    const N: usize,
    L: LenType,
    const MIN: usize,
    MAX: Bound,
>() -> DecKind {
    use crate::engine::sequence_bounded;

    DecKind::Seq {
        ops: const { &sequence_bounded::<false, MIN, MAX>() },
        begin: empty::<Vec<T, N, L>>,
        drop: drop_fn::<Vec<T, N, L>>(),
        elem: T::DECODE,
        at: at::<T, N, L, MAX>,
    }
}

pub(crate) const fn map<
    'de,
    K: Decode<'de> + Encode + Eq,
    V: Decode<'de>,
    const N: usize,
    const MIN: usize,
    MAX: Bound,
>() -> DecKind {
    use crate::engine::map_bounded;

    DecKind::Map {
        ops: const { &map_bounded::<false, MIN, MAX>() },
        key: <K as Decode<'de>>::DECODE,
        drop: drop_fn::<LinearMap<K, V, N>>(),
        value: V::DECODE,
        glue: const { &glue::<K, V, N>(at::<(K, V), N, usize, MAX>) },
    }
}

const fn glue<K: Encode + Eq, V, const N: usize>(at: AtFn) -> MapGlue {
    use crate::engine::{assemble_map, fresh, shadow_fits};
    use core::mem::offset_of;

    assert!(
        shadow_fits::<K, V, N>(),
        "cbor-static: a LinearMap's slot cannot hold its entries"
    );
    MapGlue {
        begin: empty::<Vec<(K, V), N>>,
        at,
        key_at: offset_of!((K, V), 0),
        value_at: offset_of!((K, V), 1),
        stride: size_of::<(K, V)>(),
        fresh: fresh::<K, V, N>,
        drop_key: drop_fn::<K>(),
        drop_shadow: drop_fn::<Vec<(K, V), N>>(),
        assemble: assemble_map::<K, V, N>,
        #[cfg(feature = "alloc")]
        settle: None,
        key_encode: <K as Encode>::ENCODE,
    }
}
