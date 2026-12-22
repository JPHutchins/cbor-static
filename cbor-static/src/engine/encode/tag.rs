//! A value wrapped in a CBOR tag: the tag's head, then the value itself. The head drains before
//! the value begins, so a value as long as `Pending` holds still fits after any tag.

use super::{Child, EncOps, Opened, Part, State};
use crate::engine::pending::Pending;
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Frame, Frames};

pub static TAG: EncOps = EncOps { open, next };

fn open(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    use super::opened;
    use crate::engine::push;
    use crate::stack::Phase;
    use crate::wire::Major;

    let EncKind::Tagged { tag, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    state.pending.head(Major::Tag, **tag);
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

pub(super) fn next(_: &mut Pending, frame: &mut Frame) -> Result<Part, ErrorKind> {
    use super::desc;

    let EncKind::Tagged { inner, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    if frame.seen >= frame.remaining {
        return Ok(Part::Finished);
    }
    frame.seen += 1;
    Ok(Part::Child(Child {
        kind: inner,
        at: frame.base.cast_const(),
    }))
}
