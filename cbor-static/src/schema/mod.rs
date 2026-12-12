#![deny(unsafe_code)]
//! Constant descriptors the derives emit. Private: free to change before 1.0.

mod flat;
mod kinds;
mod order;

use crate::engine::{
    DECODE_OPTION, DeterministicOps, ENCODE_OPTION, WrappedDecoding, WrappedEncoding,
    absent_option, drop_fn, none, some, some_ptr,
};
use crate::lead::Lead;

pub use flat::{
    ArrayForm, Choice, Concat, Flat, Keyed, Run, Storage, chosen_fields, entries, flattened,
    holds_omissible, holds_written, regrouped,
};
#[cfg(any(feature = "heapless", feature = "alloc"))]
pub use kinds::MapGlue;
pub use kinds::{DecKind, DecVariant, EncKind, Payload};
pub use order::Order;

/// Encodes through the engine via a constant descriptor; implemented by `#[derive(Encode)]`, for
/// generic types too, each type parameter bounded by the trait (R-127):
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// enum Either<L, R> {
///     Left(L),
///     Right { value: R },
/// }
///
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice(&Either::<u8, bool>::Right { value: true }, &mut out)?;
/// assert_eq!(&out[..len], b"\xa1\x65Right\xa1\x65value\xf5");
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// assert_eq!(
///     *cbor_static::decode_into::<Either<u8, bool>>(b"\xa1\x64Left\x07", &mut slot)?,
///     Either::Left(7)
/// );
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// # Safety
/// The engine trusts the descriptor without checking it against `Self`. `ENCODE` must describe
/// `Self` exactly: every offset is that of a field of `Self`, every kind is the field type's own
/// `Encode::ENCODE` (or, for a `#[cbor(bytes)]` field, its sealed [`ByteString::ENCODE_BYTES`]),
/// and every handler reads only a valid `Self` or field of it. `Stack` must hold `MAX_DEPTH`
/// frames, and `MAX_DEPTH` must be the deepest nesting `ENCODE` reaches.
/// `OPTION_ENCODE` must describe `Option<Self>` within `Stack`.
///
/// A `Stack` that does not hold `MAX_DEPTH` frames does not compile where the type is encoded
/// (D-14, R-111):
///
/// ```compile_fail,E0080
/// struct Liar(u32);
///
/// unsafe impl cbor_static::Encode for Liar {
///     const ENCODE: &'static cbor_static::__private::EncKind = <u32 as cbor_static::Encode>::ENCODE;
///     type Stack = ();
///     const MAX_DEPTH: usize = 1;
/// }
///
/// let _ = cbor_static::to_slice(&Liar(1), &mut [0u8; 8]);
/// ```
///
/// A type whose stack needs more than 255 frames does not compile where it is encoded either. It
/// takes a frame for each level it nests:
///
/// ```compile_fail,E0080
/// #![recursion_limit = "1024"]
/// # type By2<T> = [[T; 1]; 1];
/// # type By4<T> = By2<By2<T>>;
/// # type By8<T> = By4<By4<T>>;
/// # type By16<T> = By8<By8<T>>;
/// # type By32<T> = By16<By16<T>>;
/// # type By64<T> = By32<By32<T>>;
/// # type By128<T> = By64<By64<T>>;
/// type Levels256 = By128<By64<By32<By16<By8<By4<By2<[[u8; 1]; 1]>>>>>>>;
///
/// let _ = cbor_static::to_slice(&Levels256::default(), &mut [0u8; 512]);
/// ```
#[cfg_attr(
    feature = "heapless",
    doc = r"
A map also takes room for two of its keys, which it encodes to compare them, so keys that are
structs holding maps keyed the same way double the frames at each level:

```compile_fail,E0080
use heapless::LinearMap;

#[derive(cbor_static::Cbor, PartialEq, Eq)]
struct K0 {
    a: u8,
}

macro_rules! key {
    ($name:ident, $inner:ty) => {
        #[derive(cbor_static::Cbor, PartialEq, Eq)]
        struct $name {
            m: LinearMap<$inner, u8, 1>,
        }
    };
}

key!(K1, K0);
key!(K2, K1);
key!(K3, K2);
key!(K4, K3);
key!(K5, K4);
key!(K6, K5);

let _ = cbor_static::to_slice(&LinearMap::<K6, u8, 1>::new(), &mut [0u8; 8]);
```
"
)]
#[allow(unsafe_code)]
pub unsafe trait Encode: Sized {
    #[doc(hidden)]
    const ENCODE: &'static EncKind;
    /// Whether [`crate::to_slice`] writes this type on the direct path.
    #[doc(hidden)]
    const DIRECT_ENCODE: bool = false;
    #[doc(hidden)]
    type Stack;
    #[doc(hidden)]
    const MAX_DEPTH: usize;
    /// `Option<Self>`: null, or `Self` in place.
    #[doc(hidden)]
    const OPTION_ENCODE: &'static EncKind = &EncKind::Option {
        ops: &ENCODE_OPTION,
        absent: Some(absent_option::<Self>),
        some: Self::ENCODE,
        some_ptr: some_ptr::<Self>,
    };
    /// `Self` as the contents of a byte string, which [`crate::Wrapped`] encodes.
    #[doc(hidden)]
    const WRAPPED_ENCODE: &'static EncKind = WrappedEncoding::<Self>::ENCODE;
    /// An `array` struct's fields as consecutive items with no head, one element of a flattened
    /// collection.
    #[doc(hidden)]
    const GROUP_ENCODE: &'static EncKind =
        panic!("cbor-static: a flattened collection's elements are `array` structs");
    /// A collection as its elements' groups one after another, a sequence's flattened last field.
    #[doc(hidden)]
    const SPLICED_ENCODE: &'static EncKind =
        panic!("cbor-static: a flattened field holds a `Vec` of `array` structs");
    /// The deterministic encoding a value of this type selects as the root (D-11b).
    #[doc(hidden)]
    const DETERMINISTIC: Option<&'static DeterministicOps> = None;
    /// The map key order this type's encoding commits to (D-11b).
    #[doc(hidden)]
    const ORDER: Order = Order::Any;
    /// A keyed enum's variants as the entries of a map that flattens it.
    #[doc(hidden)]
    const CHOICE: Option<Choice<EncKind>> = None;
    /// # Errors
    /// [`crate::ErrorKind::BufferTooSmall`].
    #[doc(hidden)]
    fn direct_write(&self, _: &mut crate::direct::Writer<'_>) -> Result<(), crate::ErrorKind> {
        Err(crate::ErrorKind::Unsupported)
    }
    /// Whether an `array` struct leaves this field off when it and every field after it are.
    #[doc(hidden)]
    fn direct_absent(&self) -> bool {
        false
    }
}

/// Decodes through the engine via a constant descriptor; implemented by `#[derive(Decode)]`.
///
/// # Safety
/// The engine trusts the descriptor without checking it against `Self`. `DECODE` must describe
/// `Self` exactly: every offset is that of a field of `Self`, every kind is the field type's own
/// `Decode::DECODE` (or, for a `#[cbor(bytes)]` field, its sealed [`ByteString::DECODE_BYTES`]),
/// every handler writes only a valid `Self` or field of it, and the drop handler drops exactly what
/// was written. `Self` borrows the input only through lifetimes `'de`
/// outlives. `Stack` must hold `MAX_DEPTH` frames, and `MAX_DEPTH` must be the deepest nesting
/// `DECODE` reaches. `OPTION_DECODE` must describe `Option<Self>`, and `OptionStack` must hold the
/// frames it reaches. `NESTED_DECODERS` must count the decoders `DECODE` nests on the machine stack
/// along its deepest path, at least.
///
/// A `Stack` that does not hold `MAX_DEPTH` frames does not compile where the type is decoded
/// (D-14, R-111):
///
/// ```compile_fail,E0080
/// #[derive(Debug)]
/// struct Liar(u32);
///
/// unsafe impl<'de> cbor_static::Decode<'de> for Liar {
///     const DECODE: &'static cbor_static::__private::DecKind =
///         <u32 as cbor_static::Decode<'de>>::DECODE;
///     type Stack = ();
///     const MAX_DEPTH: usize = 2;
///     type OptionStack = ();
///     const CONTIGUOUS: bool = false;
///     const NESTED_DECODERS: usize = 0;
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let _ = cbor_static::decode_into::<Liar>(b"\x01", &mut slot);
/// ```
///
/// Nor does a decoder of it that is only made and dropped:
///
/// ```compile_fail,E0080
/// #[derive(Debug)]
/// struct Liar(u32);
///
/// unsafe impl<'de> cbor_static::Decode<'de> for Liar {
///     const DECODE: &'static cbor_static::__private::DecKind =
///         <u32 as cbor_static::Decode<'de>>::DECODE;
///     type Stack = ();
///     const MAX_DEPTH: usize = 2;
///     type OptionStack = ();
///     const CONTIGUOUS: bool = false;
///     const NESTED_DECODERS: usize = 0;
/// }
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// drop(cbor_static::Decoder::<Liar>::new(&mut slot));
/// ```
///
/// A type whose stack needs more than 255 frames does not compile where it is decoded either:
///
/// ```compile_fail,E0080
/// #![recursion_limit = "1024"]
/// # type By2<T> = [[T; 1]; 1];
/// # type By4<T> = By2<By2<T>>;
/// # type By8<T> = By4<By4<T>>;
/// # type By16<T> = By8<By8<T>>;
/// # type By32<T> = By16<By16<T>>;
/// # type By64<T> = By32<By32<T>>;
/// # type By128<T> = By64<By64<T>>;
/// type Levels256 = By128<By64<By32<By16<By8<By4<By2<[[u8; 1]; 1]>>>>>>>;
///
/// let mut slot = core::mem::MaybeUninit::uninit();
/// let _ = cbor_static::decode_into::<Levels256>(&[0x81; 257], &mut slot);
/// ```
///
/// Raw views decode their contents with decoders of their own, nested on the machine stack, so
/// they may hold each other:
///
/// ```
/// use cbor_static::{ArrayRef, Embedded, MapRef, Wrapped};
///
/// #[derive(cbor_static::Cbor)]
/// struct Nested<'a> {
///     rows: ArrayRef<'a, ArrayRef<'a, u8>>,
///     index: MapRef<'a, u8, Wrapped<Embedded<u8>>>,
/// }
///
/// let nested: Nested = cbor_static::from_slice(
///     b"\xa2\x64rows\x81\x82\x01\x02\x65index\xa1\x07\x44\xd8\x18\x41\x09",
/// )?;
/// assert_eq!(
///     nested.rows.iter().map(|row| row.iter().collect()).collect::<Vec<Vec<u8>>>(),
///     [[1, 2]]
/// );
/// assert_eq!(nested.index.iter().map(|(k, v)| (k, v.0.0)).collect::<Vec<_>>(), [(7, 9)]);
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// A type that holds itself through one, in a field it decodes, would recurse as deep as its input,
/// so it does not compile, however the recursion is spelled:
///
/// ```compile_fail,E0391
/// use cbor_static::ArrayRef;
///
/// type Alias<'a> = Node<'a>;
///
/// #[derive(cbor_static::Cbor)]
/// struct Node<'a> {
///     children: ArrayRef<'a, Alias<'a>>,
/// }
/// # fn main() {}
/// ```
#[allow(unsafe_code)]
pub unsafe trait Decode<'de>: Sized {
    #[doc(hidden)]
    const DECODE: &'static DecKind;
    /// Whether [`crate::from_slice`] reads this type on the direct path.
    #[doc(hidden)]
    const DIRECT_DECODE: bool = false;
    #[doc(hidden)]
    type Stack;
    #[doc(hidden)]
    const MAX_DEPTH: usize;
    /// `Option<Self>`: null, or `Self` decoded in place and moved into `Some`, one frame deeper.
    #[doc(hidden)]
    const OPTION_DECODE: &'static DecKind = &DecKind::Option {
        ops: &DECODE_OPTION,
        default: Some(none::<Self>),
        drop: drop_fn::<Option<Self>>(),
        some: Self::DECODE,
        assemble: some::<Self>,
    };
    /// `Self` from the contents of a byte string, which [`crate::Wrapped`] decodes.
    #[doc(hidden)]
    const WRAPPED_DECODE: &'static DecKind = WrappedDecoding::<'de, Self>::DECODE;
    /// As [`Encode::GROUP_ENCODE`]: an element present iff the next item's head starts it.
    #[doc(hidden)]
    const GROUP_DECODE: &'static DecKind =
        panic!("cbor-static: a flattened collection's elements are `array` structs");
    /// The heads a group can start with: its fields' through its first required one.
    #[doc(hidden)]
    const GROUP_LEAD: Lead =
        panic!("cbor-static: a flattened collection's elements are `array` structs");
    /// As [`Encode::SPLICED_ENCODE`]: groups as long as the next item's head starts one.
    #[doc(hidden)]
    const SPLICED_DECODE: &'static DecKind =
        panic!("cbor-static: a flattened field holds a `Vec` of `array` structs");
    #[doc(hidden)]
    type OptionStack;
    /// The initial-byte classes `Self` can start with; an untagged enum's variants share none
    /// (D-10).
    #[doc(hidden)]
    const LEAD: Lead = Lead::ANY;
    /// Whether decoding needs contiguous input rather than chunks: borrowed types, internally and
    /// adjacently tagged enums (D-10, D-16), and anything holding one.
    #[doc(hidden)]
    const CONTIGUOUS: bool;
    /// The decoders nested on the deepest path through `Self`: a raw view checks its contents with
    /// a decoder of its own, on the machine stack. A type that holds itself through one depends on
    /// its own count, which does not compile.
    #[doc(hidden)]
    const NESTED_DECODERS: usize;
    /// As [`Encode::CHOICE`].
    #[doc(hidden)]
    const CHOICE: Option<Choice<DecKind>> = None;
    /// Whether `Self` is a map-form struct that rejects the keys it does not name.
    #[doc(hidden)]
    const DENIES_UNKNOWN: bool = false;
    /// # Errors
    /// As [`crate::from_slice`].
    #[doc(hidden)]
    fn direct_read(_: &mut crate::direct::Reader<'de>) -> Result<Self, crate::ErrorKind> {
        Err(crate::ErrorKind::Unsupported)
    }
    /// Whether [`Decode::direct_absent`] refuses: an `array` struct's field of this type is in
    /// every element count it admits.
    #[doc(hidden)]
    const DIRECT_REQUIRED: bool = true;
    /// What an `array` struct's field of this type holds past the array's last element.
    ///
    /// # Errors
    /// [`crate::ErrorKind::MissingField`], unless the type has a value for absent.
    #[doc(hidden)]
    fn direct_absent() -> Result<Self, crate::ErrorKind> {
        Err(crate::ErrorKind::MissingField)
    }
}

/// A byte array or vector's byte-string encoding, which a field selects with `#[cbor(bytes)]`;
/// without it, these are arrays of integers, as in serde (#12 Q21).
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Key {
///     #[cbor(bytes)]
///     id: [u8; 2],
///     raw: [u8; 2],
/// }
///
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice(&Key { id: [1, 2], raw: [1, 2] }, &mut out)?;
/// assert_eq!(&out[..len], b"\xa2\x62id\x42\x01\x02\x63raw\x82\x01\x02");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Any other type does not compile:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Cbor)]
/// struct Key {
///     #[cbor(bytes)]
///     id: [u16; 2],
/// }
/// ```
///
/// The engine trusts these kinds, so the trait is sealed: only cbor-static implements it.
///
/// ```compile_fail,E0277
/// struct Mine([u8; 2]);
///
/// impl cbor_static::ByteString for Mine {
///     const ENCODE_BYTES: &'static cbor_static::__private::EncKind =
///         <[u8; 2] as cbor_static::ByteString>::ENCODE_BYTES;
///     const DECODE_BYTES: &'static cbor_static::__private::DecKind =
///         <[u8; 2] as cbor_static::ByteString>::DECODE_BYTES;
/// }
/// ```
pub trait ByteString: sealed::ByteString {
    #[doc(hidden)]
    const ENCODE_BYTES: &'static EncKind;
    #[doc(hidden)]
    const DECODE_BYTES: &'static DecKind;
    /// The frames `DECODE_BYTES` reaches.
    #[doc(hidden)]
    type Stack;
    #[doc(hidden)]
    const MAX_DEPTH: usize;
}

/// What a map-form struct's `#[cbor(other)]` field may be (R-128): [`crate::Skipped`], which counts
/// the entries no field claims, or with feature `alloc` or `heapless`, a `Vec` of
/// [`crate::RawEntry`], which captures them. The engine trusts these kinds, so the trait is sealed.
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Cbor)]
/// struct Header {
///     #[cbor(other)]
///     unknown: u32,
/// }
/// ```
pub trait Other: sealed::Other {
    #[doc(hidden)]
    const ENCODE_OTHER: &'static EncKind;
    #[doc(hidden)]
    const DECODE_OTHER: &'static DecKind;
    /// Captured entries cannot be sorted, so a deterministic type cannot hold them (D-11b).
    #[doc(hidden)]
    const ORDER: Order;
    #[doc(hidden)]
    type Stack;
    #[doc(hidden)]
    const MAX_DEPTH: usize;
    /// Whether decoding needs contiguous input rather than chunks: captured entries borrow it.
    #[doc(hidden)]
    const CONTIGUOUS: bool;
}

/// A struct encoded as a map, which is what an internally tagged enum's newtype variant must wrap:
/// the tag entry joins the payload's own entries (D-10). The derive implements it for named structs
/// that are not `#[cbor(array)]`, in each direction it derives.
///
/// ```
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// struct Size {
///     w: u32,
/// }
///
/// #[derive(cbor_static::Cbor, Debug, PartialEq)]
/// #[serde(tag = "type")]
/// enum Event {
///     Resize(Size),
/// }
///
/// let mut out = [0u8; 16];
/// let len = cbor_static::to_slice(&Event::Resize(Size { w: 3 }), &mut out)?;
/// assert_eq!(&out[..len], b"\xa2\x64type\x66Resize\x61w\x03");
/// # Ok::<(), cbor_static::Error>(())
/// ```
///
/// Anything else does not compile:
///
/// ```compile_fail,E0277
/// #[derive(cbor_static::Cbor)]
/// #[serde(tag = "type")]
/// enum Event {
///     Count(u32),
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a struct encoded as a map",
    label = "an internally tagged enum's newtype variant must wrap a map-form struct"
)]
pub trait MapForm<Direction> {}

/// [`MapForm`]'s directions: each derive implements it for the one it derives, so a type that
/// derives `Encode` and `Decode` separately implements it once per direction.
pub enum Encoding {}
pub enum Decoding {}

/// Compiles only for a [`MapForm`] type in `Direction`.
pub const fn map_form<T: MapForm<Direction>, Direction>() {}

/// A field's `default = "path"`: the derive implements it on a type of its own per field, whose
/// `make` calls the path.
pub trait MakeDefault {
    type Value;
    fn make() -> Self::Value;
}

/// The types whose byte-string kinds cbor-static describes, so the engine may trust them.
pub(crate) mod sealed {
    pub trait ByteString {}
    pub trait Other {}
    pub trait LimitedOther {}
}

/// Field or variant names (pre-encoded text items, concatenated) and per-entry placement.
pub struct Layout {
    pub names: &'static [u8],
    pub fields: &'static [FieldLayout],
}

#[derive(Clone, Copy)]
pub struct FieldLayout {
    pub offset: u32,
    pub name_at: u16,
    pub name_len: u8,
    pub omit_if_absent: bool,
}

/// Safe per-enum glue for enums without a primitive `repr`.
pub trait EnumGlue {
    fn variant_index(&self) -> u8;
    fn field_ptr(&self, field: u8) -> *const u8;
}

/// Builds variant `V` from its decoded shadow.
pub trait Assemble<const V: u8>: Sized {
    type Shadow;
    fn assemble(shadow: Self::Shadow) -> Self;
}

impl Layout {
    pub(crate) fn name_item(&self, index: u8) -> &'static [u8] {
        self.fields.get(usize::from(index)).map_or(&[], |field| {
            let start = usize::from(field.name_at) - head_before(field.name_len);
            self.names
                .get(start..usize::from(field.name_at) + usize::from(field.name_len))
                .unwrap_or(&[])
        })
    }

    pub(crate) fn omissible(&self, index: u8) -> bool {
        self.fields
            .get(usize::from(index))
            .is_some_and(|field| field.omit_if_absent)
    }

    /// Whether an `index` enum's variant `variant` is positional, its fields following its
    /// discriminant in the enum's own array: an enum's layout marks it as a struct's marks an
    /// omissible field.
    pub(crate) fn positional(&self, variant: u8) -> bool {
        self.omissible(variant)
    }
}

/// The bytes of an identifier's item before its `name_at`, by its `name_len`: its initial byte, and
/// the length byte of a text of 24 bytes or more.
pub(crate) const fn head_before(name_len: u8) -> usize {
    if name_len < 24 { 1 } else { 2 }
}
