//! A sequence of `T` (heapless or alloc `Vec`): an array whose elements decode in place, each
//! committed to the sequence's length as it completes, so the sequence's own drop drops exactly
//! what was decoded. The frame's `seen` counts the elements decoded.

use super::array::{Element, element};
use super::option::done;
use super::{
    After, Begin, DecOps, Flow, State, Step, Stepped, desc, end, entries, expect, open, top,
    unnamed,
};
use crate::engine::AtFn;
use crate::engine::input::Input;
use crate::engine::limited::{Bound, Unbounded};
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::{Frame, Frames, Phase};
use crate::wire::{Header, Major};

#[cfg(feature = "heapless")]
pub static SEQ: DecOps = ops::<false, 0, Unbounded>();
#[cfg(feature = "alloc")]
pub static SEQ_HEAP: DecOps = ops::<true, 0, Unbounded>();

/// A sequence of `MIN` to `MAX` elements, whose slots are reserved as they are needed when `HEAP`.
pub const fn ops<const HEAP: bool, const MIN: usize, MAX: Bound>() -> DecOps {
    DecOps {
        value: Begin::Header(if MAX::MOST.is_none() {
            value
        } else {
            value_within::<MAX>
        }),
        entry: if !HEAP && MIN == 0 && MAX::MOST.is_none() {
            entry
        } else {
            entry_within::<HEAP, MIN, MAX>
        },
        named: unnamed,
        child_done,
        close: done,
        drop,
    }
}

fn value_within<MAX: Bound>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
    header: Header,
) -> Stepped {
    use crate::engine::limited::fits;

    fits::<MAX>(header, Major::Array)?;
    value(state, frames, input, header)
}

fn entry_within<const HEAP: bool, const MIN: usize, MAX: Bound>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
) -> Stepped {
    bounded::<HEAP, MIN, MAX>(state, frames, input, entry)
}

fn value(state: &mut State, frames: &mut Frames, _: &mut Input, header: Header) -> Stepped {
    let DecKind::Seq { begin, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    match header.major {
        Major::Array => entries(header).and_then(|remaining| {
            unsafe { begin(state.target.dst) };
            open(state, frames, Phase::Value, remaining)
        }),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

fn entry(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    match element(state, frames, input)? {
        Element::Wait => return Ok(Flow::NeedInput),
        Element::End => return end(state, frames),
        Element::Next => {}
    }
    let frame = top(state.depth, frames)?;
    let DecKind::Seq { elem, at, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(state, elem, slot(*at, frame.base, frame.seen)?))
}

pub(super) fn child_done(frame: &mut Frame) -> Result<After, ErrorKind> {
    let DecKind::Seq { at, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    commit(frame, *at);
    Ok(After::Entry)
}

pub(super) fn drop(frame: &Frame) {
    if let DecKind::Seq {
        drop: Some(drop), ..
    } = desc(frame)
    {
        unsafe { drop(frame.base) };
    }
}

/// Counts one more element or entry complete, and commits it to the container's length.
pub(super) fn commit(frame: &mut Frame, at: AtFn) {
    frame.seen += 1;
    frame.field = u8::try_from(frame.seen).unwrap_or(u8::MAX);
    unsafe { at(frame.base, index(frame.seen)) };
}

/// The slot of element `len`, after committing the `len` before it.
///
/// # Errors
/// [`ErrorKind::OutOfRange`] at capacity.
pub(super) fn slot(at: AtFn, base: *mut u8, len: u64) -> Result<*mut u8, ErrorKind> {
    let slot = unsafe { at(base, index(len)) };
    if slot.is_null() {
        Err(ErrorKind::OutOfRange)
    } else {
        Ok(slot)
    }
}

pub(super) fn index(count: u64) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

/// A container's own `entry` step within its bounds. One that ends holding fewer than `MIN` is
/// refused before its close sees it. A slot refused once the container holds `MAX` is over the
/// limit, since its `at` refuses no earlier one, and any other refused on the heap cannot be
/// reserved.
pub(super) fn bounded<const HEAP: bool, const MIN: usize, MAX: Bound>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
    entry: Step,
) -> Stepped {
    if MIN > 0 && ends(state, frames, input)? && index(top(state.depth, frames)?.seen) < MIN {
        return Err(ErrorKind::OutOfRange);
    }
    match entry(state, frames, input) {
        Err(ErrorKind::OutOfRange)
            if MAX::MOST.is_some_and(|most| {
                top(state.depth, frames).is_ok_and(|frame| index(frame.seen) >= most)
            }) =>
        {
            Err(ErrorKind::LimitExceeded)
        }
        Err(ErrorKind::OutOfRange) if HEAP => Err(ErrorKind::OutOfMemory),
        step => step,
    }
}

/// Whether the top frame's container ends at the cursor: a definite one with nothing left, or an
/// indefinite one at its break. A map ends only where a key could begin.
fn ends(state: &State, frames: &mut Frames, input: &Input) -> Result<bool, ErrorKind> {
    use crate::wire::{BREAK, UNTIL_BREAK};

    let frame = top(state.depth, frames)?;
    Ok(
        (!matches!(desc(frame), DecKind::Map { .. }) || frame.phase == Phase::Key)
            && match frame.remaining {
                0 => true,
                UNTIL_BREAK => state.carry.initial(input) == Some(BREAK),
                _ => false,
            },
    )
}
