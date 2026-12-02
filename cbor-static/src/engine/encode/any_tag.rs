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
use crate::wire::INVALID_TAG;

/// The descriptor of an `AnyTag<T>`.
pub struct AnyTagEncoding<T>(PhantomData<T>);

impl<T: Encode> AnyTagEncoding<T> {
    pub const ENCODE: &'static EncKind = &EncKind::Tagged {
        ops: &EncOps {
            open: open::<T>,
            next: tag::next,
        },
        inner: T::ENCODE,
        tag: &INVALID_TAG,
    };
}

/// Whether `kind` may write an [`AnyTag`] first: as itself, an `Option`'s payload or any enum
/// variant's. Its descriptor's tag number, which its encoding never reads, is one no valid tag has.
#[must_use]
pub const fn holds_any_tag(kind: &EncKind) -> bool {
    match kind {
        EncKind::Tagged { tag, .. } => **tag == INVALID_TAG,
        EncKind::Option { some, .. } => holds_any_tag(some),
        EncKind::Enum { payloads, .. } => any_payload_holds_any_tag(payloads),
        EncKind::Leaf { .. }
        | EncKind::Struct { .. }
        | EncKind::Array { .. }
        | EncKind::Chunks { .. }
        | EncKind::Seq { .. }
        | EncKind::Map { .. }
        | EncKind::Select { .. } => false,
        #[cfg(feature = "alloc")]
        EncKind::Ordered { .. } => false,
    }
}

const fn any_payload_holds_any_tag(payloads: &[Option<&EncKind>]) -> bool {
    match payloads {
        [] => false,
        [Some(payload), ..] if holds_any_tag(payload) => true,
        [_, rest @ ..] => any_payload_holds_any_tag(rest),
    }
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
