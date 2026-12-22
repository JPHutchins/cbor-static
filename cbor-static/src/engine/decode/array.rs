//! Structs as positional arrays (`#[cbor(array)]`) and tuples: element `i` is field `i`, and
//! fields after the last element take their defaults.

use super::{
    After, Begin, DecOps, Flow, State, Stepped, at, desc, end, entries, expect, open, top,
};
use crate::engine::bit;
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::schema::DecKind;
use crate::stack::{Frame, Frames, Phase};
use crate::wire::{Header, Major};

pub static ARRAY: DecOps = DecOps {
    value: Begin::Header(value),
    entry,
    named: super::unnamed,
    child_done,
    close: super::map::close,
    drop: super::map::drop,
};

fn value(state: &mut State, frames: &mut Frames, _: &mut Input, header: Header) -> Stepped {
    match header.major {
        Major::Array => open(state, frames, Phase::Value, entries(header)?),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

pub(super) fn entry(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    match element(state, frames, input)? {
        Element::Wait => return Ok(Flow::NeedInput),
        Element::End => return end(state, frames),
        Element::Next => {}
    }
    let frame = top(state.depth, frames)?;
    let DecKind::Struct { layout, kinds, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(expect(
        state,
        kinds
            .get(usize::from(frame.field))
            .ok_or(ErrorKind::TypeMismatch)?,
        at(frame.base, layout, frame.field),
    ))
}

#[expect(clippy::unnecessary_wraps, reason = "DecOps::child_done can fail")]
pub(super) fn child_done(frame: &mut Frame) -> Result<After, ErrorKind> {
    frame.seen |= bit(frame.field);
    frame.field += 1;
    Ok(After::Entry)
}

/// Whether the top frame's array has another element, which the value step reads.
pub(super) enum Element {
    Next,
    End,
    Wait,
}

/// Counts the top frame's next element, or takes the break that ends an indefinite array.
pub(super) fn element(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
) -> Result<Element, ErrorKind> {
    use crate::wire::{BREAK, UNTIL_BREAK};

    let frame = top(state.depth, frames)?;
    match (frame.remaining, state.carry.initial(input)) {
        (0, _) => Ok(Element::End),
        (UNTIL_BREAK, None) => Ok(Element::Wait),
        (UNTIL_BREAK, Some(BREAK)) => state
            .carry
            .header(input, state.strict)
            .map(|_| Element::End),
        (UNTIL_BREAK, Some(_)) => Ok(Element::Next),
        (_, _) => {
            frame.remaining -= 1;
            Ok(Element::Next)
        }
    }
}
