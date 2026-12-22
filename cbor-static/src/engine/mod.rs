#![allow(unsafe_code)]
//! The one module that dereferences descriptor offsets. Every other module denies `unsafe`, except
//! to declare or implement the codec traits.

mod admitted;
#[cfg(feature = "heapless")]
mod capacity;
mod choice;
mod chunks;
mod decode;
mod encode;
mod glue;
#[cfg(feature = "alloc")]
mod heap;
mod indefinite;
mod input;
mod leaf;
mod least;
mod limited;
mod pending;
mod raw;
mod sequence;
mod skip;
mod storage;
pub(crate) mod strict;
mod strings;
mod text;

use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ptr;

pub use admitted::{admitted, dec_admitted, dec_some_admitted};
#[cfg(feature = "heapless")]
pub(crate) use capacity::{assemble as assemble_map, at, entry, fresh, len_of, shadow_fits, view};
pub use choice::{ChosenDecoding, ChosenEncoding};
pub use chunks::{Chunk, ChunkIter, Chunks};
pub(crate) use decode::AnyTagDecoding;
pub use decode::{
    ADJACENT as DECODE_ADJACENT, ARRAY as DECODE_ARRAY, AppendFn, BYTES_OWNED, BeginFn,
    CBOR_TAG as DECODE_CBOR_TAG, COUNTED as DECODE_COUNTED, DEFAULTED as DECODE_DEFAULTED, DecOps,
    ELEMENTS as DECODE_ELEMENTS, EXTERNAL as DECODE_EXTERNAL, FinishFn, INDEX as DECODE_INDEX,
    INDEX_POSITIONAL as DECODE_INDEX_POSITIONAL, INTERNAL as DECODE_INTERNAL, Item,
    MAP as DECODE_MAP, MAP_CHOICE as DECODE_MAP_CHOICE, MAP_DENY as DECODE_MAP_DENY,
    MAP_DENY_CHOICE as DECODE_MAP_DENY_CHOICE, MAP_INT as DECODE_MAP_INT,
    MAP_INT_CHOICE as DECODE_MAP_INT_CHOICE, MAP_INT_DENY as DECODE_MAP_INT_DENY,
    MAP_INT_DENY_CHOICE as DECODE_MAP_INT_DENY_CHOICE, MAP_INT_OTHER as DECODE_MAP_INT_OTHER,
    MAP_INT_OTHER_CHOICE as DECODE_MAP_INT_OTHER_CHOICE, MAP_MIXED as DECODE_MAP_MIXED,
    MAP_MIXED_CHOICE as DECODE_MAP_MIXED_CHOICE, MAP_MIXED_DENY as DECODE_MAP_MIXED_DENY,
    MAP_MIXED_DENY_CHOICE as DECODE_MAP_MIXED_DENY_CHOICE,
    MAP_MIXED_OTHER as DECODE_MAP_MIXED_OTHER,
    MAP_MIXED_OTHER_CHOICE as DECODE_MAP_MIXED_OTHER_CHOICE, MAP_OTHER as DECODE_MAP_OTHER,
    MAP_OTHER_CHOICE as DECODE_MAP_OTHER_CHOICE, NULLABLE as DECODE_NULLABLE, Next,
    OPTION as DECODE_OPTION, RAW as DECODE_RAW, SELF_DESCRIBED as DECODE_SELF_DESCRIBED,
    SEQUENCE as DECODE_SEQUENCE, SEQUENCE_HEADED as DECODE_SEQUENCE_HEADED,
    SEQUENCE_HEADED_NARROW as DECODE_SEQUENCE_HEADED_NARROW, StoreFn, TEXT_OWNED,
    UNTAGGED as DECODE_UNTAGGED, UNTAGGED_KEYS as DECODE_UNTAGGED_KEYS,
    UNTAGGED_KEYS_TAGS as DECODE_UNTAGGED_KEYS_TAGS, UNTAGGED_TAGS as DECODE_UNTAGGED_TAGS,
};
#[cfg(feature = "alloc")]
pub(crate) use decode::{
    BOXED as DECODE_BOXED, BTREE_MAP as DECODE_BTREE_MAP, BYTES_HEAP, SEQ_HEAP, SPLICED_HEAP,
    TEXT_HEAP, string_heap,
};
#[cfg(feature = "heapless")]
pub(crate) use decode::{
    LINEAR_MAP as DECODE_LINEAR_MAP, SEQ as DECODE_SEQ, SPLICED as DECODE_SPLICED, string_bounded,
};
pub use decode::{MapKeys, holds_choice};
pub(crate) use decode::{entries, item_index, variant_at};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use decode::{map_bounded, sequence_bounded};
#[cfg(feature = "alloc")]
pub(crate) use encode::BTREE_MAP as ENCODE_BTREE_MAP;
pub use encode::KeysEncoding;
#[cfg(feature = "heapless")]
pub(crate) use encode::LINEAR_MAP as ENCODE_LINEAR_MAP;
pub use encode::holds_any_tag;
pub use encode::{
    ADJACENT as ENCODE_ADJACENT, ADMITTED as ENCODE_ADMITTED, ARRAY as ENCODE_ARRAY, BYTEWISE,
    CBOR_TAG as ENCODE_CBOR_TAG, COUNTED as ENCODE_COUNTED, DeterministicOps,
    ELEMENTS as ENCODE_ELEMENTS, EXTERNAL as ENCODE_EXTERNAL, EncOps, INDEX as ENCODE_INDEX,
    INDEX_POSITIONAL as ENCODE_INDEX_POSITIONAL, INDEXED as ENCODE_INDEXED,
    INDEXED_COUNTED as ENCODE_INDEXED_COUNTED, INTERNAL as ENCODE_INTERNAL, LENGTH_FIRST,
    LIMITED as ENCODE_LIMITED, MAP as ENCODE_MAP, MAP_OTHER as ENCODE_MAP_OTHER,
    OPTION as ENCODE_OPTION, SEQUENCE as ENCODE_SEQUENCE,
    SEQUENCE_HEADED as ENCODE_SEQUENCE_HEADED, TAG as ENCODE_TAG, UNTAGGED as ENCODE_UNTAGGED,
    WithEncode, WithEncoding,
};
pub(crate) use encode::{AnyTagEncoding, EmbeddedEncoding, WrappedEncoding, WrappedOptionEncoding};
use encode::{BYTE_CHUNKS, TEXT_CHUNKS};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use encode::{ENTRIES as ENCODE_ENTRIES, EntriesWithin};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use encode::{SEQ as ENCODE_SEQ, SPLICED as ENCODE_SPLICED};
pub use encode::{
    SEQUENCE_HEADED_CLAIMED as ENCODE_SEQUENCE_HEADED_CLAIMED,
    SEQUENCE_HEADED_CLAIMED_NARROW as ENCODE_SEQUENCE_HEADED_CLAIMED_NARROW,
    UNTAGGED_CLAIMED as ENCODE_UNTAGGED_CLAIMED,
    UNTAGGED_CLAIMED_NARROW as ENCODE_UNTAGGED_CLAIMED_NARROW,
};
#[cfg(feature = "alloc")]
pub use glue::{AfterFn, SettleFn};
pub use glue::{
    AtFn, EntryFn, FieldPtrFn, FreshFn, IndexFn, LenFn, SomeFn, ViewFn, WriteFn, assemble, drop_fn,
    field_ptr_of, index_of, index_tag, offset, some, some_ptr, wraps, write_default, write_made,
    write_tag,
};
#[cfg(feature = "alloc")]
pub use heap::AllocateFn;
#[cfg(feature = "alloc")]
pub(crate) use heap::{
    after, assemble as assemble_btree, deferred, entry as entry_btree, len_of as len_btree, settle,
    shadow_fits as shadow_fits_btree,
};
#[cfg(feature = "alloc")]
pub(crate) use heap::{
    allocate, append_bytes, append_bytes_limited, append_text, append_text_limited, at as at_heap,
    at_limited as at_heap_limited, new_in, push as push_heap, release, unboxed, view as view_heap,
    zeroed,
};
pub(crate) use indefinite::IndefiniteEncoder;
pub(crate) use input::Input;
pub use leaf::ENC_SKIPPED as ENCODE_SKIPPED;
pub(crate) use leaf::{
    AbsentFn, DEC_BYTES, DEC_STR, DecodeFn, ENC_BYTES, ENC_STR, EncodeFn, NULL_ITEM, absent_option,
    dec_i128, dec_option, dec_scalar, dec_skipped, dec_tagged, dec_u128, enc_i128, enc_option,
    enc_scalar, enc_u128, none,
};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use least::finish_at_least;
pub(crate) use least::{at_least, bytes_at_least, bytes_between, str_at_least, str_between};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use limited::{AtMost, Unbounded};
#[cfg(feature = "heapless")]
pub use limited::{append_string_limited, append_vec_limited, at_limited};
pub use limited::{bytes_limited, limited, str_limited};
pub use pending::Pending;
pub use raw::{
    ArrayIter, ArrayRef, MapIter, MapRef, RawCbor, RawEntry, Skipped, WithDecode, WithDecoding,
};
pub(crate) use raw::{
    ENC_RAW as ENCODE_RAW, EmbeddedDecoding, VerbatimDecoding, WrappedDecoding,
    WrappedOptionDecoding, WrappedSequenceDecoding,
};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use raw::{distinct, distinct_from};
pub(crate) use sequence::no_items;
pub use sequence::{DecodeContents, EncodeContents, SequenceDecode, SequenceEncode, Sequenced};
pub(crate) use sequence::{sequenced, sequenced_slot};
pub(crate) use skip::Skip;
#[cfg(any(test, feature = "serde"))]
pub(crate) use skip::item_len;
pub use storage::{as_slice, filled, gathered, get, set};
use strict::STRICT;
pub(crate) use strict::StrictOps;
#[cfg(feature = "alloc")]
pub(crate) use strings::enc_text;
pub(crate) use strings::{DEC_CHAR, ENC_CHAR, enc_view, exactly, nothing, within};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub(crate) use strings::{any_length, empty};
#[cfg(feature = "heapless")]
pub(crate) use strings::{append_string, append_vec, enc_string};
pub(crate) use text::utf8;

use crate::error::{Error, ErrorKind};
use crate::schema::{Decode, Encode};
use crate::stack::{Depth, Frame, fits};

/// Encoding as far as the last output buffer allowed: the bytes written, and whether more follow.
///
/// ```
/// let mut encoder = cbor_static::Encoder::new(&[1u8, 2]);
/// assert_eq!(encoder.resume(&mut [0u8; 2])?, cbor_static::Progress::NeedSpace(2));
/// assert_eq!(encoder.resume(&mut [0u8; 2])?, cbor_static::Progress::Done(1));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Done(usize),
    NeedSpace(usize),
}

/// Decoding as far as the last input chunk allowed: done, with the bytes of that chunk the item
/// used, or in need of more.
///
/// ```
/// let mut slot = core::mem::MaybeUninit::<[u8; 2]>::uninit();
/// let mut decoder = cbor_static::Decoder::new(&mut slot);
/// assert_eq!(decoder.feed(b"\x82\x01")?, cbor_static::Fed::NeedInput);
/// assert_eq!(decoder.feed(b"\x02\xf6")?, cbor_static::Fed::Done(1));
/// # Ok::<(), cbor_static::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fed {
    Done(usize),
    NeedInput,
}

/// Resumable encoder: each [`Encoder::resume`] fills one output buffer.
///
/// ```
/// let mut encoder = cbor_static::Encoder::new(&1_000_000u32);
/// let mut chunk = [0u8; 2];
/// assert_eq!(encoder.resume(&mut chunk)?, cbor_static::Progress::NeedSpace(2));
/// assert_eq!(chunk, [0x1a, 0x00]);
/// assert_eq!(encoder.resume(&mut chunk)?, cbor_static::Progress::NeedSpace(2));
/// assert_eq!(encoder.resume(&mut chunk)?, cbor_static::Progress::Done(1));
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Its type's stack is inside it, so a `static` holds all of an encoding's state:
///
/// ```
/// use std::sync::Mutex;
///
/// use cbor_static::{Encoder, Progress};
///
/// static READING: (u16, bool) = (500, true);
/// static ENCODER: Mutex<Option<Encoder<'static, (u16, bool)>>> = Mutex::new(None);
///
/// let mut guard = ENCODER.lock().unwrap();
/// let encoder = guard.insert(Encoder::new(&READING));
/// let mut mtu = [0u8; 3];
/// assert_eq!(encoder.resume(&mut mtu)?, Progress::NeedSpace(3));
/// assert_eq!(mtu, *b"\x82\x19\x01");
/// assert_eq!(encoder.resume(&mut mtu)?, Progress::Done(2));
/// assert_eq!(mtu[..2], *b"\xf4\xf5");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// It is `Send` where its value may be shared between threads, and not otherwise:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Encode)]
/// struct Counted {
///     id: u32,
///     #[cbor(skip)]
///     uses: core::cell::Cell<u32>,
/// }
///
/// fn send(_: impl Send) {}
///
/// send(cbor_static::Encoder::new(&Counted { id: 1, uses: core::cell::Cell::new(0) }));
/// ```
pub struct Encoder<'v, T: Encode> {
    state: encode::State,
    stack: MaybeUninit<T::Stack>,
    value: PhantomData<&'v T>,
}

/// Resumable decoder into a caller-owned slot: each [`Decoder::feed`] consumes one chunk.
///
/// ```
/// let mut slot = core::mem::MaybeUninit::<u64>::uninit();
/// let mut decoder = cbor_static::Decoder::new(&mut slot);
/// assert_eq!(decoder.feed(&[0x1b, 0, 0, 0])?, cbor_static::Fed::NeedInput);
/// assert_eq!(decoder.feed(&[1, 0, 0, 0, 0])?, cbor_static::Fed::Done(5));
/// assert_eq!(*decoder.finish()?, 1 << 32);
/// assert!(decoder.finish().is_err());
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// It is `Send` where its value may move between threads, and not otherwise:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Decode)]
/// struct Shared {
///     id: u32,
///     #[cbor(skip)]
///     owner: Option<std::rc::Rc<u32>>,
/// }
///
/// fn send(_: impl Send) {}
///
/// let mut slot = core::mem::MaybeUninit::<Shared>::uninit();
/// send(cbor_static::Decoder::new(&mut slot));
/// ```
pub struct Decoder<'de, 's, T: Decode<'de>> {
    state: decode::State,
    stack: MaybeUninit<T::Stack>,
    slot: PhantomData<(&'s mut T, &'de [u8])>,
}

unsafe impl<T: Encode + Sync> Send for Encoder<'_, T> {}

unsafe impl<'de, T: Decode<'de> + Send> Send for Decoder<'de, '_, T> {}

impl<'v, T: Encode> Encoder<'v, T> {
    /// An encoder of `value`, which writes nothing until resumed.
    ///
    /// ```
    /// use cbor_static::Progress;
    ///
    /// let mut encoder = cbor_static::Encoder::new(&"hello");
    /// let mut mtu = [0u8; 4];
    /// let mut sent = Vec::new();
    /// loop {
    ///     match encoder.resume(&mut mtu)? {
    ///         Progress::NeedSpace(n) => sent.extend_from_slice(&mtu[..n]),
    ///         Progress::Done(n) => break sent.extend_from_slice(&mtu[..n]),
    ///     }
    /// }
    /// assert_eq!(sent, b"\x65hello");
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    pub fn new(value: &'v T) -> Self {
        Self {
            state: match T::DETERMINISTIC {
                None => encode::State::new(T::ENCODE, ptr::from_ref(value).cast()),
                Some(ops) => {
                    encode::State::deterministic(T::ENCODE, ptr::from_ref(value).cast(), ops)
                }
            },
            stack: MaybeUninit::uninit(),
            value: PhantomData,
        }
    }

    /// An encoder of `value` under the deterministic encoding `deterministic` names, which an
    /// embedded value's encoder takes from its root's, so both count and write it alike.
    pub(crate) const fn under(
        value: &'v T,
        deterministic: Option<&'static DeterministicOps>,
    ) -> Self {
        Self {
            state: encode::State::under(T::ENCODE, ptr::from_ref(value).cast(), deterministic),
            stack: MaybeUninit::uninit(),
            value: PhantomData,
        }
    }

    /// Writes the next part of the encoding into `out`.
    ///
    /// ```
    /// #[derive(cbor_static::Encode)]
    /// struct Name<'a> {
    ///     #[cbor(max_len = 2)]
    ///     name: &'a str,
    /// }
    ///
    /// let mut encoder = cbor_static::Encoder::new(&Name { name: "abc" });
    /// let mut out = [0u8; 16];
    /// for _ in 0..2 {
    ///     assert_eq!(
    ///         encoder.resume(&mut out).map_err(|e| e.kind),
    ///         Err(cbor_static::ErrorKind::LimitExceeded)
    ///     );
    /// }
    /// ```
    ///
    /// # Errors
    /// [`ErrorKind::LimitExceeded`] for a field longer than its `#[cbor(max_len = N)]`, and
    /// [`ErrorKind::OutOfRange`] for one shorter than its `#[cbor(min_len = M)]` or outside its
    /// `range` or `literal`, which every later call returns too, writing nothing; any other error
    /// indicates a corrupt descriptor.
    pub fn resume(&mut self, out: &mut [u8]) -> Result<Progress, Error> {
        const { assert!(fits::<T::Stack>(T::MAX_DEPTH)) };
        encode::resume(&mut self.state, frames(&mut self.stack, T::MAX_DEPTH), out)
    }
}

impl<'de, 's, T: Decode<'de>> Decoder<'de, 's, T> {
    /// A decoder into `slot`, which it writes as chunks arrive.
    ///
    /// ```
    /// #[derive(cbor_static::Decode, Debug, PartialEq)]
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    ///
    /// let mut slot = core::mem::MaybeUninit::uninit();
    /// let mut decoder = cbor_static::Decoder::<Point>::new(&mut slot);
    /// for chunk in b"\xa2\x61x\x01\x61y\x02".chunks(3) {
    ///     decoder.feed(chunk)?;
    /// }
    /// assert_eq!(*decoder.finish()?, Point { x: 1, y: 2 });
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    pub fn new(slot: &'s mut MaybeUninit<T>) -> Self {
        Self {
            state: decode::State::new(T::DECODE, slot.as_mut_ptr().cast()),
            stack: MaybeUninit::uninit(),
            slot: PhantomData,
        }
    }

    /// A decoder under the `Strict` profile: it accepts only what RFC 8949 §4.2.1's
    /// deterministic encoding writes, and rejects entries no field claims. Key order is checked
    /// against the type's own keys, so input may still arrive in chunks.
    ///
    /// ```
    /// #[derive(cbor_static::Decode, Debug, PartialEq)]
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    ///
    /// let mut slot = core::mem::MaybeUninit::uninit();
    /// let mut decoder = cbor_static::Decoder::<Point>::new_strict(&mut slot);
    /// assert_eq!(decoder.feed(b"\xa2\x61x")?, cbor_static::Fed::NeedInput);
    /// assert_eq!(decoder.feed(b"\x01\x61y\x02")?, cbor_static::Fed::Done(4));
    /// assert_eq!(*decoder.finish()?, Point { x: 1, y: 2 });
    ///
    /// let mut slot = core::mem::MaybeUninit::uninit();
    /// let mut decoder = cbor_static::Decoder::<Point>::new_strict(&mut slot);
    /// assert_eq!(decoder.feed(b"\xa2\x61y\x02").map(|_| ()), Ok(()));
    /// assert_eq!(
    ///     decoder.feed(b"\x61x\x01").map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::NotDeterministic)
    /// );
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    pub fn new_strict(slot: &'s mut MaybeUninit<T>) -> Self {
        Self {
            state: decode::State::strict(T::DECODE, slot.as_mut_ptr().cast()),
            stack: MaybeUninit::uninit(),
            slot: PhantomData,
        }
    }

    /// A decoder under the profile `strict` names, which a raw view's own decoder passes on to the
    /// decoders that check its elements, so firmware without `Strict` links none of it.
    pub(crate) fn under(slot: &'s mut MaybeUninit<T>, strict: Option<&'static StrictOps>) -> Self {
        Self {
            state: decode::State::under(T::DECODE, slot.as_mut_ptr().cast(), strict),
            stack: MaybeUninit::uninit(),
            slot: PhantomData,
        }
    }

    /// Consumes `chunk`, returning how much of it the item used once complete.
    ///
    /// ```
    /// let mut slot = core::mem::MaybeUninit::<[bool; 2]>::uninit();
    /// let mut decoder = cbor_static::Decoder::new(&mut slot);
    /// assert_eq!(decoder.feed(b"\x82\xf5")?, cbor_static::Fed::NeedInput);
    /// assert_eq!(
    ///     decoder.feed(b"\x01").map_err(|e| (e.kind, e.offset)),
    ///     Err((cbor_static::ErrorKind::TypeMismatch, 3))
    /// );
    /// assert_eq!(
    ///     decoder.feed(b"\xf4").map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::TypeMismatch)
    /// );
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    ///
    /// # Errors
    /// Any decode error; the fields decoded so far are dropped and later calls repeat it.
    pub fn feed(&mut self, chunk: &'de [u8]) -> Result<Fed, Error> {
        const { assert!(fits::<T::Stack>(T::MAX_DEPTH)) };
        const { assert!(crate::stack::nests_within(T::NESTED_DECODERS)) };
        decode::feed(
            &mut self.state,
            frames(&mut self.stack, T::MAX_DEPTH),
            chunk,
        )
    }

    /// The decoded value, once [`Decoder::feed`] has returned [`Fed::Done`]; at most once.
    ///
    /// ```
    /// let mut slot = core::mem::MaybeUninit::<u16>::uninit();
    /// let mut decoder = cbor_static::Decoder::new(&mut slot);
    /// assert_eq!(decoder.feed(b"\x19\x01")?, cbor_static::Fed::NeedInput);
    /// assert_eq!(
    ///     decoder.finish().map_err(|e| e.kind),
    ///     Err(cbor_static::ErrorKind::UnexpectedEnd)
    /// );
    /// # Ok::<(), cbor_static::Error>(())
    /// ```
    ///
    /// # Errors
    /// [`crate::ErrorKind::UnexpectedEnd`] before then; an error on every later call.
    pub fn finish(&mut self) -> Result<&'s mut T, Error> {
        decode::take(&mut self.state).map(|root| unsafe { &mut *root.cast::<T>() })
    }
}

#[cfg(any(feature = "embedded-io", feature = "std"))]
impl<T: for<'de> Decode<'de>> Decoder<'static, '_, T> {
    /// [`Decoder::feed`], of a chunk that need outlive only this call: what `from_reader` feeds
    /// from the one buffer it reads into.
    pub(crate) fn feed_transient(&mut self, chunk: &[u8]) -> Result<Fed, Error> {
        crate::resumable::resumable::<T>();
        const {
            assert!(fits::<<T as Decode<'static>>::Stack>(
                <T as Decode<'static>>::MAX_DEPTH
            ));
        };
        const {
            assert!(crate::stack::nests_within(
                <T as Decode<'static>>::NESTED_DECODERS
            ));
        };
        decode::feed(
            &mut self.state,
            frames(&mut self.stack, <T as Decode<'static>>::MAX_DEPTH),
            chunk,
        )
    }
}

impl<'de, T: Decode<'de>> Drop for Decoder<'de, '_, T> {
    fn drop(&mut self) {
        const { assert!(fits::<T::Stack>(T::MAX_DEPTH)) };
        const { assert!(crate::stack::nests_within(T::NESTED_DECODERS)) };
        decode::abandon(&mut self.state, frames(&mut self.stack, T::MAX_DEPTH));
    }
}

/// The value `decode` writes into a slot of its own, moved out, with what else `decode` returns.
/// Only a reference to the slot itself, such as [`Decoder::finish`] gives, shows it initialized.
pub(crate) fn by_value<T, R, E>(
    decode: impl for<'s> FnOnce(&'s mut MaybeUninit<T>) -> Result<(&'s mut T, R), E>,
    cbor: impl FnOnce(Error) -> E,
) -> Result<(T, R), E> {
    let mut slot = MaybeUninit::uninit();
    let (value, rest) = decode(&mut slot)?;
    if ptr::eq(ptr::from_mut(value), slot.as_ptr()) {
        Ok((unsafe { slot.assume_init() }, rest))
    } else {
        Err(cbor(Error::new(ErrorKind::Unsupported, 0, 0)))
    }
}

fn frames<S>(stack: &mut MaybeUninit<S>, depth: usize) -> &mut [MaybeUninit<Frame>] {
    if depth == 0 {
        &mut []
    } else {
        unsafe { core::slice::from_raw_parts_mut(stack.as_mut_ptr().cast(), depth) }
    }
}

pub(crate) fn bit(index: u8) -> u64 {
    #[cfg(kani)]
    kani::assert(index < 64, "a bit index names one of 64 levels");
    1u64.checked_shl(u32::from(index)).unwrap_or(0)
}

fn frame_mut(frames: &mut [MaybeUninit<Frame>], index: Depth) -> Result<&mut Frame, ErrorKind> {
    frames
        .get_mut(usize::from(index))
        .map(|slot| unsafe { slot.assume_init_mut() })
        .ok_or(ErrorKind::Unsupported)
}

#[cfg(not(feature = "lean-errors"))]
fn top_field(frames: &mut [MaybeUninit<Frame>], depth: Depth) -> u8 {
    depth
        .checked_sub(1)
        .and_then(|top| frame_mut(frames, top).ok())
        .map_or(0, |frame| frame.field)
}

#[cfg(feature = "lean-errors")]
const fn top_field(_: &mut [MaybeUninit<Frame>], _: Depth) -> u8 {
    0
}

fn push(
    frames: &mut [MaybeUninit<Frame>],
    depth: &mut Depth,
    frame: Frame,
) -> Result<(), ErrorKind> {
    frames
        .get_mut(usize::from(*depth))
        .ok_or(ErrorKind::LimitExceeded)?
        .write(frame);
    *depth += 1;
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod proofs;
