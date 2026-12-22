//! `Option<T>` of a nested `T`: an untagged choice between null (`None`) and `T`, made on the
//! initial byte. `T` decodes into the slot, then moves into `Some`; frame `field` 0 is `None`.

use super::{After, Begin, DecOps, OnChildDone, State, Stepped, expect};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::{Frame, Frames, Phase};

pub static OPTION: DecOps = holding_nothing(Begin::Peek(value), child_done);

fn value(state: &mut State, frames: &mut Frames, initial: u8) -> Stepped {
    use super::{open, top};
    use crate::engine::NULL_ITEM;
    use crate::wire::NULL_INITIAL;

    let DecKind::Option { some, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    let dst = state.target.dst;
    open(state, frames, Phase::EnumPayload, 0)?;
    let some_follows = initial != NULL_INITIAL;
    top(state.depth, frames)?.field = u8::from(some_follows);
    Ok(expect(
        state,
        if some_follows { some } else { &NULL_ITEM },
        dst,
    ))
}

/// The ops of a form whose one payload, which `value` begins, is all it holds: `child_done` finishes
/// it, and a frame still pending has nothing to drop.
pub(super) const fn holding_nothing(value: Begin, child_done: OnChildDone) -> DecOps {
    use super::unnamed;

    DecOps {
        value,
        entry: payload_only,
        named: unnamed,
        child_done,
        close: done,
        drop: holds_nothing,
    }
}

/// The frame never takes an entry of its own: its payload completes it.
pub(super) fn payload_only(_: &mut State, _: &mut Frames, _: &mut Input) -> Stepped {
    Err(ErrorKind::Unsupported)
}

fn child_done(frame: &mut Frame) -> Result<After, ErrorKind> {
    use super::desc;

    match (desc(frame), frame.field) {
        (
            DecKind::Option {
                default: Some(none),
                ..
            },
            0,
        ) => unsafe { none(frame.base) },
        (DecKind::Option { assemble, .. }, _) => unsafe { assemble(frame.base) },
        _ => return Err(ErrorKind::Unsupported),
    }
    frame.phase = Phase::EnumDone;
    Ok(After::Close)
}

#[expect(clippy::unnecessary_wraps, reason = "DecOps::close can fail")]
pub(super) const fn done(_: &mut Frame) -> Result<(), ErrorKind> {
    Ok(())
}

/// The value is written whole when its payload completes, so a pending frame holds nothing.
const fn holds_nothing(_: &Frame) {}
