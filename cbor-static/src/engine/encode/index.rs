//! Integer-indexed enums (`#[cbor(index)]`, D-10a): a unit variant is its discriminant alone, any
//! other `[discriminant, payload]`, or for a positional variant `[discriminant, fields...]`. The
//! layout holds each discriminant pre-encoded.

use core::mem::MaybeUninit;

use super::enums::{named, next};
use super::{BEFORE_FIRST, Child, EncOps, State, array, counted, desc, opened};
use crate::engine::{frame_mut, push};
use crate::error::ErrorKind;
use crate::schema::EncKind;
use crate::stack::{Depth, Frame, Phase};
use crate::wire::Major;

pub static INDEX: EncOps = EncOps { open, next };

fn open(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    named(state, frames, kind, at, Major::Array, 2)
}

pub static INDEX_POSITIONAL: EncOps = EncOps {
    open: positional,
    next,
};

/// A positional variant's fields, every one up to the last present.
pub static INDEXED: EncOps = EncOps {
    open: indexed,
    next: array::next,
};

/// A positional variant's fields, its absent omissible ones left out.
pub static INDEXED_COUNTED: EncOps = EncOps {
    open: indexed_counted,
    next: counted::next,
};

fn positional(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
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

fn indexed(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    let len = array::written(layout, kinds, *field_ptr, at);
    headed(state, frames, len)?;
    push(
        frames,
        &mut state.depth,
        Frame {
            remaining: len,
            ..opened(kind, at, BEFORE_FIRST, Phase::Value)
        },
    )
    .map(|()| None)
}

fn indexed_counted(
    state: &mut State,
    frames: &mut [MaybeUninit<Frame>],
    kind: &'static EncKind,
    at: *const u8,
) -> Result<Option<Child>, ErrorKind> {
    let EncKind::Struct {
        layout,
        kinds,
        field_ptr,
        ..
    } = kind
    else {
        return Err(ErrorKind::Unsupported);
    };
    headed(
        state,
        frames,
        counted::written(layout, kinds, *field_ptr, at)?,
    )?;
    push(
        frames,
        &mut state.depth,
        opened(kind, at, BEFORE_FIRST, Phase::Value),
    )
    .map(|()| None)
}

/// The index array's head over the discriminant and `len` fields, then the discriminant, which
/// the enum's frame below names.
fn headed(state: &mut State, frames: &mut [MaybeUninit<Frame>], len: u64) -> Result<(), ErrorKind> {
    state.pending.head(Major::Array, len + 1);
    state.pending.tail(discriminant(frames, state.depth)?);
    Ok(())
}

fn discriminant(
    frames: &mut [MaybeUninit<Frame>],
    depth: Depth,
) -> Result<&'static [u8], ErrorKind> {
    let frame = frame_mut(frames, depth.checked_sub(1).ok_or(ErrorKind::Unsupported)?)?;
    let EncKind::Enum { layout, .. } = desc(frame) else {
        return Err(ErrorKind::Unsupported);
    };
    Ok(layout.name_item(frame.field))
}
