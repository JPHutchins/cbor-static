//! A sequence's flattened last field, a `Vec` of `array` structs: each element's group of items,
//! one after another, with no head.

use core::mem::MaybeUninit;

use super::{Child, EncOps, State, opened};
use crate::engine::push;
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Frame, Phase};

pub static SPLICED: EncOps = EncOps {
    open,
    next: super::seq::next,
};

fn open(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    let EncKind::Seq { view, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    let (first, len) = unsafe { view(at) };
    push(
        frames,
        &mut state.depth,
        Frame {
            remaining: u64::try_from(len).unwrap_or(u64::MAX),
            ..opened(kind, first, 0, Phase::Value)
        },
    )
    .map(|()| None)
}
