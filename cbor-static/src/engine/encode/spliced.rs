//! A sequence's flattened last field, a `Vec` of `array` structs: each element's group of items,
//! one after another, with no head.

use super::{Child, EncOps, Opened, State};
use crate::stack::Frames;

pub static SPLICED: EncOps = EncOps {
    open,
    next: super::seq::next,
};

fn open(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    use super::opened;
    use crate::engine::push;
    use crate::error::ErrorKind;
    use crate::schema::EncKind;
    use crate::stack::{Frame, Phase};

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
