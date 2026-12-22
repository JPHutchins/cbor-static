//! The steps shared by forms whose entries are named by text or may be skipped: they link the key
//! matcher, UTF-8 validation and the iterative skip only into firmware whose forms start them.

use super::{Flow, Scratch, State, Stepped, desc, ops, top};
use crate::engine::input::Input;
use crate::schema::Layout;
use crate::stack::Frames;
use crate::wire::Header;

/// Continues matching a text key or name, then hands the match to the top frame's form.
pub(super) fn name(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    use crate::error::ErrorKind;

    let kind = desc(top(state.depth, frames)?);
    let layout = kind.layout().ok_or(ErrorKind::Unsupported)?;
    let key = unsafe { &mut state.scratch.assume_init_mut().key };
    key.feed(layout, input.take_segment(key.left())?);
    if key.left() > 0 {
        return Ok(Flow::NeedInput);
    }
    let matched = key.finish()?;
    (ops(kind)?.named)(state, frames, matched)
}

/// Skips the rest of an unwanted entry, then returns to the top frame's next entry.
fn skip(state: &mut State, frames: &mut Frames, input: &mut Input) -> Stepped {
    let skipping = unsafe { &mut state.scratch.assume_init_mut().skip };
    loop {
        skipping.payload(input.take_segment(skipping.payload_left())?)?;
        if skipping.payload_left() > 0 {
            return Ok(Flow::NeedInput);
        }
        if skipping.done() {
            state.step = ops(desc(top(state.depth, frames)?))?.entry;
            return Ok(Flow::Continue);
        }
        let Some(header) = state.carry.header(input, state.strict)? else {
            return Ok(Flow::NeedInput);
        };
        skipping.on_header(header)?;
    }
}

/// Matches a text item of `len` bytes against `layout`'s names, chunk by chunk.
pub(super) fn start_name(state: &mut State, layout: &Layout, len: u64) -> Flow {
    use crate::engine::text::KeyMatch;

    state.scratch.write(Scratch {
        key: KeyMatch::start(layout, len),
    });
    state.step = name;
    Flow::Continue
}

/// Skips the rest of an entry no field claims, which `Strict` admits only as an internally tagged
/// map's tag.
pub(super) fn skip_unknown(
    state: &mut State,
    frames: &mut Frames,
    items: u64,
    header: Option<Header>,
) -> Stepped {
    if let Some(strict) = state.strict {
        (strict.unknown)(frames, state.depth)?;
    }
    start_skip(state, items, header)
}

/// Skips `items` whole items, the first of which may already have begun with `header`.
pub(super) fn start_skip(state: &mut State, items: u64, header: Option<Header>) -> Stepped {
    use crate::engine::skip::Skip;

    let skipping = unsafe {
        &mut state
            .scratch
            .write(Scratch {
                skip: Skip::started(items),
            })
            .skip
    };
    if let Some(header) = header {
        skipping.on_header(header)?;
    }
    state.step = skip;
    Ok(Flow::Continue)
}
