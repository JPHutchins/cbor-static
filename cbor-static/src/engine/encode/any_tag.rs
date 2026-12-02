//! [`crate::AnyTag`]'s encoding: the head of the value's own tag number, then the value, which lies
//! first in it, as a fixed tag's.

use core::marker::PhantomData;
use core::mem::MaybeUninit;

use super::{Child, EncOps, State, opened, tag};
use crate::any_tag::AnyTag;
use crate::engine::push;
use crate::error::ErrorKind;
use crate::schema::{EncKind, Encode};
use crate::stack::{Frame, Phase};
use crate::wire::ENCODED_CBOR;

/// The descriptor of an `AnyTag<T>`.
pub struct AnyTagEncoding<T>(PhantomData<T>);

impl<T: Encode> AnyTagEncoding<T> {
    pub const ENCODE: &'static EncKind = &EncKind::Tagged {
        ops: &EncOps {
            open: open::<T>,
            next: tag::next,
        },
        inner: T::ENCODE,
        tag: &ENCODED_CBOR,
    };
}

fn open<T: Encode>(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    use crate::wire::Major;

    const { AnyTag::<T>::VALUE_FIRST };
    state
        .pending
        .head(Major::Tag, unsafe { (*at.cast::<AnyTag<T>>()).number });
    push(
        frames,
        &mut state.depth,
        Frame {
            remaining: 1,
            ..opened(kind, at, 0, Phase::Value)
        },
    )
    .map(|()| None)
}
