#![deny(unsafe_code)]
//! `#[cbor(range = ..)]` and `#[cbor(literal = ..)]`: the field types they take, and the kinds such
//! a field has, which a type without them never names. The derive writes each field's range or
//! literal as a type of its own that [`Admits`] the values the field may hold.

use core::marker::PhantomData;

use crate::engine::{DECODE_OPTION, dec_admitted, dec_some_admitted, drop_fn, none, some};
use crate::int::Int;
use crate::schema::{DecKind, Decode, EncKind};
use crate::simple::Simple;

/// Whether a field's `range` or `literal` admits a value of the field's type `T`.
pub trait Admits<T> {
    fn admits(value: &T) -> bool;
}

/// A type `literal` takes, and the value in it that the literal is compared with: none for a
/// `None`, which every literal admits. Sealed: only the types cbor-static decodes as one leaf, which
/// the check can read once written, are admissible.
///
/// ```compile_fail,E0277
/// #[derive(Clone, Copy)]
/// struct Mine;
///
/// impl cbor_static::__private::Admissible for Mine {
///     type Leaf = Self;
///     fn leaf(&self) -> Option<&Self> {
///         Some(self)
///     }
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`literal` does not take `{Self}`",
    note = "it takes integers, `Int`, `bool`, `Simple`, `&str` and `&[u8]`, and an `Option` of one"
)]
pub trait Admissible: Copy + sealed::Admissible {
    type Leaf;
    fn leaf(&self) -> Option<&Self::Leaf>;
}

/// A type `range` takes, and the type of its range's bounds. Sealed, as [`Admissible`] is:
///
/// ```compile_fail,E0277
/// #[derive(Clone, Copy)]
/// struct Mine;
///
/// impl cbor_static::__private::Ranged for Mine {
///     type Bound = Self;
/// }
/// ```
#[diagnostic::on_unimplemented(
    message = "`range` does not take `{Self}`",
    note = "it takes integers and `Int`, and an `Option` of one"
)]
pub trait Ranged: Admissible<Leaf = Self::Bound> + sealed::Ranged {
    type Bound;
}

/// The types cbor-static admits, so that no other crate adds one.
mod sealed {
    pub trait Admissible {}
    pub trait Ranged {}
}

/// The value a `literal` field's literal is compared with.
pub fn literal<T: Admissible>(value: &T) -> Option<&T::Leaf> {
    value.leaf()
}

/// The value a `range` field's range is checked to contain.
pub fn ranged<T: Ranged>(value: &T) -> Option<&T::Leaf> {
    value.leaf()
}

/// The kinds of a `T` field whose range or literal is `M`.
pub struct Admitted<T, M>(PhantomData<(T, M)>);

/// An `Admitted` field's kind for decoding: `T`'s own, which then checks the value.
#[diagnostic::on_unimplemented(message = "`range` and `literal` do not take this field's type")]
pub trait AdmittedDecode<'de> {
    const DECODE: &'static DecKind;
}

/// `inner`, a `T` field's own kind, behind `M`'s check of its value.
#[must_use]
pub const fn encode_admitted<T, M: Admits<T>>(inner: &'static EncKind) -> EncKind {
    use crate::engine::admitted;

    EncKind::admitted(inner, admitted::<T, M>)
}

/// Each type as its own leaf: its decoder, then the check.
macro_rules! admissible {
    ($([$($generics:tt)*] $ty:ty),+ $(,)?) => {$(
        impl<$($generics)*> sealed::Admissible for $ty {}

        impl<$($generics)*> Admissible for $ty {
            type Leaf = Self;
            fn leaf(&self) -> Option<&Self> {
                Some(self)
            }
        }

        impl<'de, $($generics)* M: Admits<$ty>> AdmittedDecode<'de> for Admitted<$ty, M>
        where
            $ty: Decode<'de>,
        {
            const DECODE: &'static DecKind =
                &<$ty as Decode<'de>>::DECODE.leaf_decoded_by(dec_admitted::<$ty, M>);
        }
    )+};
}

macro_rules! ranged {
    ($($ty:ty),+ $(,)?) => {
        admissible!($([] $ty),+);
        $(
            impl sealed::Ranged for $ty {}
            impl Ranged for $ty {
                type Bound = Self;
            }
        )+
    };
}

ranged!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, Int);
admissible!([] bool, ['a,] &'a str, ['a,] &'a [u8], [] Simple);

impl<T: Admissible<Leaf = T>> sealed::Admissible for Option<T> {}

impl<T: Admissible<Leaf = T>> Admissible for Option<T> {
    type Leaf = T;
    fn leaf(&self) -> Option<&T> {
        self.as_ref()
    }
}

impl<T: Ranged<Bound = T>> sealed::Ranged for Option<T> {}

impl<T: Ranged<Bound = T>> Ranged for Option<T> {
    type Bound = T;
}

/// `T`'s `Option`, as [`Decode::OPTION_DECODE`] gives it, its `T` checked as a `Some`: a leaf for a
/// scalar, whose `Option` is one, and otherwise one frame around the checked `T`.
impl<'de, T: Decode<'de> + Admissible<Leaf = T>, M: Admits<Option<T>>> AdmittedDecode<'de>
    for Admitted<Option<T>, M>
{
    const DECODE: &'static DecKind = match T::OPTION_DECODE {
        DecKind::Option { .. } => &DecKind::Option {
            ops: &DECODE_OPTION,
            default: Some(none::<T>),
            drop: drop_fn::<Option<T>>(),
            some: &T::DECODE.leaf_decoded_by(dec_some_admitted::<T, M>),
            assemble: some::<T>,
        },
        frameless => &frameless.leaf_decoded_by(dec_admitted::<Option<T>, M>),
    };
}
