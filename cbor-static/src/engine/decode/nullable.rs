//! [`crate::Nullable`] of a `T` whose `Option` takes a frame: the `Option` itself, decoded in the
//! same slot, behind a descriptor with no default, so that a missing value is never `None`.

use super::option::holding_nothing;
use super::owned::never_a_parent;
use super::{Begin, DecOps, State, Stepped, expect};
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::Frames;

pub static NULLABLE: DecOps = holding_nothing(Begin::Peek(value), never_a_parent);

fn value(state: &mut State, _: &mut Frames, _: u8) -> Stepped {
    let DecKind::Described { inner, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(state, inner, state.target.dst))
}
