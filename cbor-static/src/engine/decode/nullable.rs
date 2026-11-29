//! [`crate::Nullable`] of a `T` whose `Option` takes a frame: the `Option` itself, decoded in the
//! same slot, behind a descriptor with no default, so that a missing value is never `None`.

use core::mem::MaybeUninit;

use super::option::{done, holds_nothing, payload_only};
use super::owned::never_a_parent;
use super::{Begin, DecOps, Flow, State, expect, unnamed};
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::Frame;

pub static NULLABLE: DecOps = DecOps {
    value: Begin::Peek(value),
    entry: payload_only,
    named: unnamed,
    child_done: never_a_parent,
    close: done,
    drop: holds_nothing,
};

fn value(state: &mut State, _: &mut [MaybeUninit<Frame>], _: u8) -> Result<Flow, ErrorKind> {
    let DecKind::Described { inner, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(state, inner, state.target.dst))
}
