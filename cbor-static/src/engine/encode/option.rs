//! `Option<T>` of a nested `T`: null, or `T` itself.

use super::{Child, EncOps, OnOpen, Opened, Part, State};
use crate::engine::pending::Pending;
use crate::error::ErrorKind;
use crate::stack::{Frame, Frames};

pub static OPTION: EncOps = frameless(open);

fn open(state: &mut State, _: &mut Frames, Child { kind, at }: Child) -> Opened {
    use crate::schema::EncKind;
    use crate::wire::{Major, NULL};

    let EncKind::Option { some, some_ptr, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    let payload = unsafe { some_ptr(at) };
    if payload.is_null() {
        state.pending.head(Major::Simple, NULL.into());
        return Ok(None);
    }
    Ok(Some(Child {
        kind: some,
        at: payload,
    }))
}

/// The ops of a form that opens no frame, so it is never asked for a next part.
pub(super) const fn frameless(open: OnOpen) -> EncOps {
    EncOps {
        open,
        next: finished,
    }
}

#[expect(clippy::unnecessary_wraps, reason = "EncOps::next can fail")]
const fn finished(_: &mut Pending, _: &mut Frame) -> Result<Part, ErrorKind> {
    Ok(Part::Finished)
}
