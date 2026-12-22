#![forbid(unsafe_code)]
//! Engine stack storage derived from the type: one [`Frame`] per nesting level.

use core::mem::{ManuallyDrop, MaybeUninit, size_of};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    Key,
    /// A map's key, while its internally tagged enum's tag entry is still ahead.
    TagAhead,
    Value,
    EnumUnit,
    EnumName,
    EnumPayload,
    EnumDone,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Frame {
    pub(crate) remaining: u64,
    pub(crate) seen: u64,
    pub(crate) desc: *const (),
    pub(crate) base: *mut u8,
    pub(crate) field: u8,
    pub(crate) phase: Phase,
}

pub(crate) type Depth = u8;

/// A stack's slots, of which its depth says how many hold a frame.
pub(crate) type Frames = [MaybeUninit<Frame>];

pub(crate) const MAX_FRAMES: usize = Depth::MAX as usize;

#[repr(C)]
pub struct Level<Children> {
    _frame: MaybeUninit<Frame>,
    _children: MaybeUninit<Children>,
}

#[repr(C)]
pub union Widest<A, B> {
    _a: ManuallyDrop<A>,
    _b: ManuallyDrop<B>,
}

/// Two stacks side by side: room to encode two values at once.
#[cfg(any(feature = "heapless", feature = "alloc"))]
#[repr(C)]
pub struct Twice<S> {
    _first: MaybeUninit<S>,
    _second: MaybeUninit<S>,
}

/// A stack's levels below its first: those of a map-form struct's fields, which a struct that
/// flattens it holds in its own frame's place.
pub trait Unlevel {
    type Children;
}

impl<Children> Unlevel for Level<Children> {
    type Children = Children;
}

impl Unlevel for () {
    type Children = ();
}

#[must_use]
pub const fn deeper(a: usize, b: usize) -> usize {
    if a > b { a } else { b }
}

/// Whether `nested` decoders fit as many levels as a type's stack may hold: the derive asserts it
/// of a decoded type where it is defined, and a decoder of its type where it is decoded, so a type
/// that holds itself through a raw view, in a field it decodes, does not compile.
///
/// A path from the crate root:
///
/// ```compile_fail,E0391
/// use cbor_static::ArrayRef;
///
/// #[derive(cbor_static::Cbor)]
/// struct Node<'a> {
///     children: ArrayRef<'a, crate::Node<'a>>,
/// }
/// # fn main() {}
/// ```
///
/// Another type that holds it:
///
/// ```compile_fail,E0391
/// use cbor_static::ArrayRef;
///
/// #[derive(cbor_static::Cbor)]
/// struct Tree<'a> {
///     branches: ArrayRef<'a, Branch<'a>>,
/// }
///
/// #[derive(cbor_static::Cbor)]
/// struct Branch<'a> {
///     trees: ArrayRef<'a, Tree<'a>>,
/// }
/// # fn main() {}
/// ```
///
/// A generic type that holds it in its type parameter:
///
/// ```compile_fail,E0391
/// use cbor_static::ArrayRef;
///
/// #[derive(cbor_static::Cbor)]
/// struct Labelled<T> {
///     inner: Option<T>,
/// }
///
/// #[derive(cbor_static::Cbor)]
/// struct Node<'a> {
///     children: ArrayRef<'a, Labelled<Node<'a>>>,
/// }
/// # fn main() {}
/// ```
///
/// A sequence in a byte string:
///
/// ```compile_fail,E0391
/// use cbor_static::{ArrayRef, Wrapped};
///
/// type Alias<'a> = Group<'a>;
///
/// #[derive(cbor_static::Cbor)]
/// #[cbor(sequence)]
/// struct Group<'a> {
///     id: u8,
///     groups: ArrayRef<'a, Wrapped<Alias<'a>>>,
/// }
/// # fn main() {}
/// ```
///
/// And a generic type that holds itself, where it is decoded:
///
/// ```compile_fail,E0391
/// use cbor_static::ArrayRef;
///
/// type Same<'a, const N: usize> = Node<'a, N>;
///
/// #[derive(cbor_static::Cbor)]
/// struct Node<'a, const N: usize> {
///     id: [u8; N],
///     children: ArrayRef<'a, Same<'a, N>>,
/// }
///
/// let _ = cbor_static::from_slice::<Node<1>>(b"\xa0");
/// ```
///
/// A type that nests more raw views than a stack holds frames does not compile where it is defined,
///
/// ```compile_fail,E0080
/// #![recursion_limit = "1024"]
/// # use cbor_static::ArrayRef;
/// # type By2<'a, T> = ArrayRef<'a, ArrayRef<'a, T>>;
/// # type By4<'a, T> = By2<'a, By2<'a, T>>;
/// # type By8<'a, T> = By4<'a, By4<'a, T>>;
/// # type By16<'a, T> = By8<'a, By8<'a, T>>;
/// # type By32<'a, T> = By16<'a, By16<'a, T>>;
/// # type By64<'a, T> = By32<'a, By32<'a, T>>;
/// # type By128<'a, T> = By64<'a, By64<'a, T>>;
/// type Views256<'a> = By128<'a, By128<'a, u8>>;
///
/// #[derive(cbor_static::Cbor)]
/// struct Deep<'a> {
///     views: Views256<'a>,
/// }
/// # fn main() {}
/// ```
///
/// nor where it is decoded:
///
/// ```compile_fail,E0080
/// #![recursion_limit = "1024"]
/// # use cbor_static::ArrayRef;
/// # type By2<'a, T> = ArrayRef<'a, ArrayRef<'a, T>>;
/// # type By4<'a, T> = By2<'a, By2<'a, T>>;
/// # type By8<'a, T> = By4<'a, By4<'a, T>>;
/// # type By16<'a, T> = By8<'a, By8<'a, T>>;
/// # type By32<'a, T> = By16<'a, By16<'a, T>>;
/// # type By64<'a, T> = By32<'a, By32<'a, T>>;
/// # type By128<'a, T> = By64<'a, By64<'a, T>>;
/// type Views256<'a> = By128<'a, By128<'a, u8>>;
///
/// let _ = cbor_static::from_slice::<Views256>(b"\x80");
/// ```
#[must_use]
pub const fn nests_within(nested: usize) -> bool {
    nested <= MAX_FRAMES
}

/// The frames `S` holds.
pub(crate) const fn depth_of<S>() -> usize {
    size_of::<S>() / size_of::<Frame>()
}

pub(crate) const fn fits<S>(depth: usize) -> bool {
    use core::mem::align_of;

    depth <= MAX_FRAMES
        && size_of::<S>() == depth * size_of::<Frame>()
        && (depth == 0 || align_of::<S>() == align_of::<Frame>())
}

#[cfg(test)]
mod tests {
    use super::{Frame, Level, Widest, fits};

    type Leaf = Level<Widest<(), ()>>;
    type Mid = Level<Widest<Leaf, ()>>;
    type Top = Level<Widest<Mid, Widest<Leaf, ()>>>;

    #[test]
    fn stack_size_is_depth_times_frame() {
        use super::deeper;

        assert!(fits::<()>(0));
        assert!(fits::<Leaf>(1));
        assert!(fits::<Mid>(2));
        assert!(fits::<Top>(1 + deeper(2, 1)));
        assert!(!fits::<Top>(2));
        assert_eq!(size_of::<Top>(), 3 * size_of::<Frame>());
    }

    #[test]
    fn a_stack_holds_at_most_255_frames() {
        use super::MAX_FRAMES;

        assert_eq!(MAX_FRAMES, 255);
        assert!(fits::<[Frame; 255]>(255));
        assert!(!fits::<[Frame; 256]>(256));
    }
}
