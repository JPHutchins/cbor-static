//! Counting a frame's container entries against its length or its break.

use super::{State, Stepped};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::stack::Frames;
use crate::wire::{Header, UNTIL_BREAK};

pub(super) enum Entry {
    Item(Header),
    End,
    Wait,
}

pub(super) fn next_entry(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
) -> Result<Entry, ErrorKind> {
    use super::top;

    if top(state.depth, frames)?.remaining == 0 {
        return Ok(Entry::End);
    }
    let Some(header) = state.carry.header(input, state.strict)? else {
        return Ok(Entry::Wait);
    };
    let frame = top(state.depth, frames)?;
    match (frame.remaining, header.is_break()) {
        (UNTIL_BREAK, true) => Ok(Entry::End),
        (UNTIL_BREAK, false) => Ok(Entry::Item(header)),
        (_, _) if header.misplaced_break() => Err(ErrorKind::NotWellFormed),
        (_, _) => {
            frame.remaining -= 1;
            Ok(Entry::Item(header))
        }
    }
}

pub(super) fn unnamed(_: &mut State, _: &mut Frames, _: Option<u8>) -> Stepped {
    Err(ErrorKind::Unsupported)
}

pub(crate) fn entries(header: Header) -> Result<u64, ErrorKind> {
    match (header.indefinite(), header.arg) {
        (true, _) => Ok(UNTIL_BREAK),
        (false, UNTIL_BREAK) => Err(ErrorKind::LimitExceeded),
        (false, arg) => Ok(arg),
    }
}
