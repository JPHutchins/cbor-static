//! Integer-indexed enums (`#[cbor(index)]`): a unit variant is its discriminant alone, any
//! other `[discriminant, payload]`, or for a positional variant `[discriminant, fields...]`. The
//! layout holds each discriminant pre-encoded.

use super::array::{Head, ops};
use super::enums::{named, next};
use super::{Child, EncOps, Opened, State};
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Depth, Frames};
use crate::wire::Major;

pub static INDEX: EncOps = EncOps { open, next };

fn open(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    named(state, frames, kind, at, Major::Array, 2)
}

pub static INDEX_POSITIONAL: EncOps = EncOps {
    open: positional,
    next,
};

/// A positional variant's fields, every one up to the last present.
pub static INDEXED: EncOps = ops::<IndexHead, false>();

/// A positional variant's fields, its absent omissible ones left out.
pub static INDEXED_COUNTED: EncOps = ops::<IndexHead, true>();

fn positional(state: &mut State, frames: &mut Frames, Child { kind, at }: Child) -> Opened {
    use super::opened;
    use crate::engine::push;
    use crate::stack::Phase;

    let EncKind::Enum { layout, index, .. } = kind else {
        return Err(ErrorKind::Unsupported);
    };
    let variant = unsafe { index(at) };
    if !layout.positional(variant) {
        return named(state, frames, kind, at, Major::Array, 2);
    }
    push(
        frames,
        &mut state.depth,
        opened(kind, at, variant, Phase::EnumPayload),
    )
    .map(|()| None)
}

/// The index array's head over the discriminant and the fields, then the discriminant, which the
/// enum's frame below names.
struct IndexHead;

impl Head for IndexHead {
    const COUNTS: bool = true;

    fn write(state: &mut State, frames: &mut Frames, len: u64) -> Result<(), ErrorKind> {
        state.pending.head(Major::Array, len + 1);
        state.pending.tail(discriminant(frames, state.depth)?);
        Ok(())
    }
}

fn discriminant(frames: &mut Frames, depth: Depth) -> Result<&'static [u8], ErrorKind> {
    use super::desc;
    use crate::engine::frame_mut;

    let frame = frame_mut(frames, depth.checked_sub(1).ok_or(ErrorKind::Unsupported)?)?;
    let EncKind::Enum { layout, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(layout.name_item(frame.field))
}
