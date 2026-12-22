//! Forms of types that allocate (feature `alloc`): strings copied as their payload arrives, under
//! a frame whose drop frees what the copy had grown when decoding fails partway, a `Vec`'s spliced
//! sequences, and boxes.

use super::option::{done, payload_only};
use super::{
    After, Begin, DecOps, Flow, State, Stepped, desc, expect, owned, seq, spliced, top, unnamed,
};
use crate::engine::input::Input;
use crate::engine::limited::{Bound, Unbounded};
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::{Frame, Frames};
use crate::wire::Header;

pub static TEXT: DecOps = string::<true, Unbounded>();
pub static BYTES: DecOps = string::<false, Unbounded>();

/// [`owned::ops`], its string held under a frame whose drop frees what the copy had grown.
pub const fn string<const TEXT: bool, MAX: Bound>() -> DecOps {
    DecOps {
        value: Begin::Header(held::<TEXT, MAX>),
        child_done: copied,
        drop,
        ..owned::ops::<TEXT, MAX>()
    }
}

fn held<const TEXT: bool, MAX: Bound>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
    header: Header,
) -> Stepped {
    owned::value::<TEXT, MAX>(state, frames, input, header)?;
    hold(state, frames).map(|()| Flow::Continue)
}

/// [`spliced::SPLICED`] for an alloc `Vec`.
pub static SPLICED: DecOps = DecOps {
    value: Begin::Peek(spliced::value),
    entry: spliced_element,
    named: unnamed,
    child_done: seq::child_done,
    close: done,
    drop: seq::drop,
};

/// A `Box`: its frame's `seen` is 1 while it holds room for a value still decoding.
pub static BOXED: DecOps = DecOps {
    value: Begin::Peek(boxed),
    entry: payload_only,
    named: unnamed,
    child_done: copied,
    close: done,
    drop: release,
};

fn boxed(state: &mut State, frames: &mut Frames, _: u8) -> Stepped {
    let DecKind::Boxed {
        inner, allocate, ..
    } = state.target.kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    hold(state, frames)?;
    let room = unsafe { allocate(state.target.dst) };
    if room.is_null() {
        return Err(ErrorKind::OutOfMemory);
    }
    top(state.depth, frames)?.seen = 1;
    Ok(expect(state, inner, room))
}

/// Frees room whose value did not complete; that value's own frames drop what it holds.
fn release(frame: &Frame) {
    if let (DecKind::Boxed { release, .. }, 1) = (desc(frame), frame.seen) {
        unsafe { release(frame.base) };
    }
}

/// Pushes a frame for the current target, which errors still report as the enclosing field.
fn hold(state: &mut State, frames: &mut Frames) -> Result<(), ErrorKind> {
    use core::ptr;

    use crate::engine::{push, top_field};
    use crate::stack::Phase;

    let field = top_field(frames, state.depth);
    push(
        frames,
        &mut state.depth,
        Frame {
            remaining: 0,
            seen: 0,
            desc: ptr::from_ref(state.target.kind).cast(),
            base: state.target.dst,
            field,
            phase: Phase::Value,
        },
    )
}

/// The copy or the boxed value is complete, and the container with it.
#[expect(clippy::unnecessary_wraps, reason = "DecOps::child_done can fail")]
const fn copied(_: &mut Frame) -> Result<After, ErrorKind> {
    Ok(After::Close)
}

fn drop(frame: &Frame) {
    if let DecKind::Owned {
        drop: Some(drop), ..
    } = desc(frame)
    {
        unsafe { drop(frame.base) };
    }
}

/// [`spliced::entry`], whose slot is refused only when it cannot be reserved.
fn spliced_element(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    unreserved(spliced::entry(state, frames, input))
}

fn unreserved(step: Stepped) -> Stepped {
    match step {
        Err(ErrorKind::OutOfRange) => Err(ErrorKind::OutOfMemory),
        step => step,
    }
}
