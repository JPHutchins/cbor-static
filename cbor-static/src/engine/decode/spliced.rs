//! A sequence's flattened last field, a heapless `Vec` of `array` structs: each element's fields
//! as consecutive items, one group after another, as long as the next item's head starts a group.

use core::mem::MaybeUninit;

use super::{Flow, State, seq};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::Frame;

#[cfg(feature = "heapless")]
pub static SPLICED: super::DecOps = super::DecOps {
    value: super::Begin::Peek(value),
    entry,
    named: super::unnamed,
    child_done: seq::child_done,
    close: super::option::done,
    drop: seq::drop,
};

pub(super) fn value(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    _: u8,
) -> Result<Flow, ErrorKind> {
    use super::open;
    use crate::stack::Phase;

    let DecKind::Seq { begin, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    unsafe { begin(state.target.dst) };
    open(state, frames, Phase::Value, 0)
}

/// Decodes the next group into the next slot, unless the input ends or the next item's head starts
/// no group. A head that does not parse goes to a group, whose decoding reports where it fails.
pub(super) fn entry(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    input: &mut Input,
) -> Result<Flow, ErrorKind> {
    use super::sequence::starts_group;
    use super::{desc, end, expect, top};

    let frame = top(state.depth, frames)?;
    let DecKind::Seq { elem, at, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    let DecKind::Struct { layout, .. } = elem else {
        return Err(ErrorKind::Unsupported);
    };
    match (input.rest(), Input::new(input.rest()).take_head()) {
        ([], _) => end(state, frames),
        (_, Ok(Some(header))) if !starts_group(layout, header) => end(state, frames),
        _ => Ok(expect(state, elem, seq::slot(*at, frame.base, frame.seen)?)),
    }
}
