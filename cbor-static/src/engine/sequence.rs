//! A `#[cbor(sequence)]` struct: its fields are consecutive top-level items (RFC 8742), with no
//! array head, so it is never an item of its own and implements neither codec trait. Nested in
//! another type it would be unreadable, so only the sequence entry points and `Wrapped` take it,
//! through [`Sequenced`], the root that implements the codec traits for it.

use core::mem::MaybeUninit;
use core::ptr;

use crate::lead::Lead;
use crate::schema::{DecKind, Decode, EncKind, Encode, Order};
use crate::stack::Level;

use super::DeterministicOps;

/// Encodes as a CBOR sequence through the engine via a constant descriptor; implemented by
/// `#[derive(Encode)]` for a `#[cbor(sequence)]` struct, which has no `Encode` impl, so it is
/// encoded only whole, by [`crate::to_sequence`], or inside [`crate::Wrapped`].
///
/// A sequence is not an item, so it nests in no other type:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Encode)]
/// #[cbor(sequence)]
/// struct Group {
///     a: u8,
/// }
///
/// let _ = cbor_static::to_slice(&Some(Group { a: 1 }), &mut [0u8; 4]);
/// ```
///
#[cfg_attr(
    feature = "alloc",
    doc = r"
nor in a `Vec`:

```compile_fail,E0277
extern crate alloc;

#[derive(cbor_static::Encode)]
#[cbor(sequence)]
struct Group {
    a: u8,
}

let _ = cbor_static::to_vec(&alloc::vec![Group { a: 1 }]);
```
"
)]
/// # Safety
/// As [`Encode`]'s: `ENCODE` describes `Self` exactly, its ops writing no head, and `Stack` holds
/// `MAX_DEPTH` frames.
#[allow(unsafe_code)]
pub unsafe trait SequenceEncode: Sized {
    #[doc(hidden)]
    const ENCODE: &'static EncKind;
    #[doc(hidden)]
    type Stack;
    #[doc(hidden)]
    const MAX_DEPTH: usize;
    #[doc(hidden)]
    const DETERMINISTIC: Option<&'static DeterministicOps> = None;
    #[doc(hidden)]
    const ORDER: Order = Order::Any;
}

/// Decodes a CBOR sequence through the engine via a constant descriptor; implemented by
/// `#[derive(Decode)]` for a `#[cbor(sequence)]` struct, which has no `Decode` impl, so it is
/// decoded only from contiguous input, by [`crate::from_sequence`] and its siblings, or inside
/// [`crate::Wrapped`]. Its item count is known only at the input's end, so a [`crate::Decoder`],
/// which takes input in chunks, refuses it at compile time:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Decode)]
/// #[cbor(sequence)]
/// struct Group {
///     a: u8,
/// }
///
/// let mut slot = core::mem::MaybeUninit::<Group>::uninit();
/// let _ = cbor_static::Decoder::new(&mut slot);
/// ```
///
/// # Safety
/// As [`Decode`]'s: `DECODE` describes `Self` exactly, `Stack` holds `MAX_DEPTH` frames, and
/// `NESTED_DECODERS` counts the decoders `DECODE` nests.
#[allow(unsafe_code)]
pub unsafe trait SequenceDecode<'de>: Sized {
    #[doc(hidden)]
    const DECODE: &'static DecKind;
    #[doc(hidden)]
    type Stack;
    #[doc(hidden)]
    const MAX_DEPTH: usize;
    /// As [`Decode::NESTED_DECODERS`].
    #[doc(hidden)]
    const NESTED_DECODERS: usize;
}

/// A sequence as the root of an encoding or a decoding: laid out as the `T` it holds, and coded
/// through `T`'s sequence descriptors.
#[doc(hidden)]
#[repr(transparent)]
pub struct Sequenced<T>(pub T);

#[allow(unsafe_code)]
unsafe impl<T: SequenceEncode> Encode for Sequenced<T> {
    const ENCODE: &'static EncKind = T::ENCODE;
    type Stack = T::Stack;
    const MAX_DEPTH: usize = T::MAX_DEPTH;
    const DETERMINISTIC: Option<&'static DeterministicOps> = T::DETERMINISTIC;
    const ORDER: Order = T::ORDER;
}

#[allow(unsafe_code)]
unsafe impl<'de, T: SequenceDecode<'de>> Decode<'de> for Sequenced<T> {
    const DECODE: &'static DecKind = T::DECODE;
    type Stack = T::Stack;
    const MAX_DEPTH: usize = T::MAX_DEPTH;
    type OptionStack = Level<Self::Stack>;
    const WRAPPED_DECODE: &'static DecKind = if may_be_empty(T::DECODE) {
        super::WrappedSequenceDecoding::<'de, T>::DECODE
    } else {
        super::WrappedDecoding::<'de, Self>::DECODE
    };
    const LEAD: Lead = Lead::ANY;
    const CONTIGUOUS: bool = true;
    const NESTED_DECODERS: usize = T::NESTED_DECODERS;
}

/// Whether a sequence described by `kind` may hold no items: every field it has may be absent.
const fn may_be_empty(kind: &DecKind) -> bool {
    use crate::schema::holds_written;

    match kind {
        DecKind::Struct { layout, .. } => !holds_written(layout),
        _ => false,
    }
}

/// The sequence of no items, each field its default, when `T` may hold none.
pub(crate) fn no_items<'de, T: SequenceDecode<'de>>() -> Option<T> {
    const { may_be_empty(T::DECODE) }.then_some(())?;
    let DecKind::Struct { layout, kinds, .. } = T::DECODE else {
        return None;
    };
    let mut slot = MaybeUninit::<T>::uninit();
    kinds
        .iter()
        .zip(layout.fields)
        .try_for_each(|(kind, place)| {
            let field = slot
                .as_mut_ptr()
                .cast::<u8>()
                .wrapping_add(usize::try_from(place.offset).ok()?);
            unsafe { kind.default_fn()?(field) };
            Some(())
        })?;
    Some(unsafe { slot.assume_init() })
}

/// What [`crate::Wrapped`] encodes as its contents: a type laid out as `Self` that implements
/// `Encode`, `Self` itself or, for a sequence, its [`Sequenced`] root.
///
/// # Safety
/// `Root` is laid out exactly as `Self`.
#[doc(hidden)]
#[allow(unsafe_code)]
pub unsafe trait EncodeContents {
    type Root: Encode;
}

#[allow(unsafe_code)]
unsafe impl<T: Encode> EncodeContents for T {
    type Root = T;
}

/// What [`crate::Wrapped`] decodes its contents as: as [`EncodeContents`].
///
/// # Safety
/// `Root` is laid out exactly as `Self`.
#[doc(hidden)]
#[allow(unsafe_code)]
pub unsafe trait DecodeContents<'de> {
    type Root: Decode<'de>;
}

#[allow(unsafe_code)]
unsafe impl<'de, T: Decode<'de>> DecodeContents<'de> for T {
    type Root = T;
}

/// `value` as the root of its encoding.
pub(crate) const fn sequenced<T>(value: &T) -> &Sequenced<T> {
    const { laid_out_alike::<T>() };
    unsafe { &*ptr::from_ref(value).cast::<Sequenced<T>>() }
}

/// `slot` as the root of a decoding into it.
pub(crate) const fn sequenced_slot<T>(slot: &mut MaybeUninit<T>) -> &mut MaybeUninit<Sequenced<T>> {
    const { laid_out_alike::<T>() };
    unsafe { &mut *ptr::from_mut(slot).cast::<MaybeUninit<Sequenced<T>>>() }
}

const fn laid_out_alike<T>() {
    assert!(
        size_of::<Sequenced<T>>() == size_of::<T>()
            && align_of::<Sequenced<T>>() == align_of::<T>(),
        "cbor-static: a sequence's root is laid out as the sequence"
    );
}
