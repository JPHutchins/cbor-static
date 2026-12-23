//! Structs as positional arrays (`#[cbor(array)]`) and tuples: element `i` is field `i`. A
//! struct's fields after the last element take their defaults, and a tuple has none.

use super::{After, Begin, DecOps, State, Step, Stepped, expect, top};
use crate::engine::input::Input;
use crate::error::ErrorKind;
use crate::stack::{Frame, Frames};
use crate::wire::Header;

pub static ARRAY: DecOps = ops::<false>();

/// A struct's fields by position under an array's head, which omits absent omissible ones when
/// `OMITS`.
pub(super) const fn ops<const OMITS: bool>() -> DecOps {
    in_order(Begin::Header(value::<OMITS>), entry::<OMITS>)
}

/// A struct whose fields `entry` reads in declaration order, once `value` has begun them.
pub(super) const fn in_order(value: Begin, entry: Step) -> DecOps {
    DecOps {
        value,
        entry,
        named: super::unnamed,
        child_done,
        close: super::map::close,
        drop: super::map::drop,
    }
}

/// A tuple: an array of exactly as many elements as it has fields.
pub static TUPLE: DecOps = DecOps {
    value: Begin::Header(whole),
    close: closed,
    ..ops::<false>()
};

fn whole(state: &mut State, frames: &mut Frames, _: &mut Input, header: Header) -> Stepped {
    use super::{entries, open};
    use crate::schema::DecKind;
    use crate::stack::Phase;
    use crate::wire::{Major, UNTIL_BREAK, length};

    let DecKind::Struct { kinds, .. } = state.target.kind else {
        return Err(ErrorKind::Unsupported);
    };
    match header.major {
        Major::Array => match entries(header)? {
            count if count == UNTIL_BREAK || length(count) == Ok(kinds.len()) => {
                open(state, frames, Phase::Value, count)
            }
            _ => Err(ErrorKind::TypeMismatch),
        },
        _ => Err(ErrorKind::TypeMismatch),
    }
}

fn closed(frame: &mut Frame) -> Result<(), ErrorKind> {
    use super::desc;
    use crate::schema::DecKind;

    match desc(frame) {
        DecKind::Struct { kinds, .. } if usize::from(frame.field) == kinds.len() => Ok(()),
        _ => Err(ErrorKind::TypeMismatch),
    }
}

fn value<const OMITS: bool>(
    state: &mut State,
    frames: &mut Frames,
    _: &mut Input,
    header: Header,
) -> Stepped {
    use super::{entries, open};
    use crate::stack::Phase;
    use crate::wire::{Major, UNTIL_BREAK};

    match header.major {
        Major::Array => match entries(header)? {
            UNTIL_BREAK if OMITS => Err(ErrorKind::Unsupported),
            count => open(state, frames, Phase::Value, count),
        },
        _ => Err(ErrorKind::TypeMismatch),
    }
}

pub(super) fn entry<const OMITS: bool>(
    state: &mut State,
    frames: &mut Frames,
    input: &mut Input,
) -> Stepped {
    use super::{Flow, at, desc, end};
    use crate::schema::DecKind;

    match element(state, frames, input)? {
        Element::Wait => return Ok(Flow::NeedInput),
        Element::End => return end(state, frames),
        Element::Next => {}
    }
    let frame = top(state.depth, frames)?;
    let DecKind::Struct { layout, kinds, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    if OMITS {
        use super::counted::next_present;

        frame.field = next_present(
            layout,
            frame.field,
            frame.remaining + u64::from(frame.seen.count_ones()) + 1,
        )
        .ok_or(ErrorKind::TypeMismatch)?;
    }
    Ok(expect(
        state,
        kinds
            .get(usize::from(frame.field))
            .ok_or(ErrorKind::TypeMismatch)?,
        at(frame.base, layout, frame.field),
    ))
}

#[expect(clippy::unnecessary_wraps, reason = "DecOps::child_done can fail")]
fn child_done(frame: &mut Frame) -> Result<After, ErrorKind> {
    use crate::engine::bit;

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
