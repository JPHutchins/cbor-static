//! A value the self-describe tag 55799 may precede (RFC 8949 §3.4.6). The form reads one whole head:
//! the tag, which it drops, or the value's own head, which it gives back so the value reads it
//! again. A tag between 256 and 65535 starts with the same byte as 55799, so the initial byte alone
//! cannot tell them apart.

use super::option::holding_nothing;
use super::owned::never_a_parent;
use super::{Begin, DecOps, State, Stepped};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::stack::Frames;
use crate::wire::Header;

pub static SELF_DESCRIBED: DecOps = holding_nothing(Begin::Header(value), never_a_parent);

fn value(state: &mut State, _: &mut Frames, input: &mut Input, header: Header) -> Stepped {
    use super::expect;
    use crate::schema::DecKind;
    use crate::wire::{Major, SELF_DESCRIBE};

    let DecKind::Described { inner, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    if (header.major, header.arg) != (Major::Tag, SELF_DESCRIBE) {
        give_back(state, input, header)?;
    }
    Ok(expect(state, inner, state.target.dst))
}

/// Gives back the head just read, so the next read returns it again: from this chunk when it lies
/// whole in it, else from the carry, which a chunk boundary left holding it.
pub(super) fn give_back(
    state: &mut State,
    input: &mut Input,
    header: Header,
) -> Result<(), ErrorKind> {
    let len = header.head_len()?;
    match input.at.checked_sub(len) {
        Some(start) => input.at = start,
        None => state.carry.restore(len),
    }
    Ok(())
}
